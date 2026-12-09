use image::RgbaImage;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::asset_kit::composite_stamp_into_layer;
use crate::color::Color;
use crate::color_intel::{ResolvedControlStyle, resolve_button_style_v2_scaled};
use crate::craft_primitives::{
    ContourPolicy, DieCutTelemetry, SurfaceEdgeSpec, WidgetInteractionState,
    load_silhouette_override_alpha, render_craft_contour_surface_scaled,
    render_interaction_state_veil_scaled, render_sandwich_dock_back, render_sandwich_dock_front,
    rgba_to_alpha_mask, solve_contour_policy_scaled,
};
use crate::crowns_widgets::{
    draw_flat_pill, render_eq_curve, render_hero_crown_and_assets, render_hero_stage,
    render_hero_stat, render_list_item, render_mini_radar, render_section_card_stitch,
    render_slider, render_titled_divider, render_toggle_switch,
};
use crate::error::{Result, UiComposerError};
use crate::layout::{
    ContrastReport, LayoutNode, LayoutTree, Rect, best_text_on, effective_badge_colors,
    effective_badge_style_v2_scaled, effective_button_colors, effective_progress_style_v2_scaled,
    effective_progress_text_color, effective_slot_badge_colors, effective_tab_colors,
    effective_tab_style_v2_scaled, effective_timeline_clip_colors, effective_timeline_header_bg,
    effective_timeline_lane_bg, effective_title_colors, effective_title_style_v2_scaled,
    evaluate_contrast, label_font_size, measure_rich_text_spans, panel_surface_color,
    panel_title_bar_height, progress_fill_color, progress_trough_color, skinned_button_text_color,
    solve_layout,
};
use crate::nineslice::{
    NineSliceMetadata, compute_nine_slice_metadata, compute_nine_slice_metadata_scaled,
};
use crate::render_audit::{AuditInputs, RenderAudit, audit_render};
use crate::node_skin::{
    NodeSkin, composite_node_caps_only, composite_node_image_skin_scaled, composite_node_ornaments,
    composite_node_skin_caps, composite_node_svg_skin_scaled,
};
use crate::sdf::{
    comic_wobble_delta, coverage, eval_bevel_height, eval_ornament, eval_slot_emblem, sd_diamond,
    sd_rounded_box, sd_rounded_box_asymmetric, sd_speech_bubble, sd_ui_shape,
};
use crate::spec::{
    BubbleTail, ButtonVariant, InteractionState, ItemRarity, LabelRole, PanelStyle, ProgressStyle,
    SlotEmblem, SlotFrameStyle, SplitDirection, TextAlign, TextSpan, TrackClip, TrackClipStyle,
    UINode, UISpec,
};
use crate::style_dna::{
    BevelProfile, CornerStyle, OrnamentKind, StrokeGrammar, StyleDNA, SurfaceKind,
};
use crate::surface::sample_surface;
use crate::text::{FontEngine, TextDrawParams};

/// Tight glyph box (layer pixels), face colour and content of one line of text drawn into a layer.
#[derive(Debug, Clone, PartialEq)]
pub struct TextMark {
    pub rect: Rect,
    pub color: Color,
    pub text: String,
    pub overlap_group: Option<String>,
    pub owner_item: Option<usize>,
}

/// Floating-point straight-alpha RGBA image layer (`[r, g, b, a]` in `[0.0, 1.0]`).
#[derive(Debug, Clone)]
pub struct LayerBuffer {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<[f32; 4]>,
    /// Every text line drawn into this layer, so the render audit can attribute glyph pixels to
    /// the text that drew them.
    pub text_marks: Vec<TextMark>,
}

impl LayerBuffer {
    pub fn new(width: u32, height: u32) -> Result<Self> {
        if width == 0 || height == 0 {
            return Err(UiComposerError::InvalidDimensions {
                width,
                height,
                reason: "dimensions must be >= 1x1".to_owned(),
            });
        }
        let len = (width as usize)
            .checked_mul(height as usize)
            .ok_or_else(|| UiComposerError::InvalidDimensions {
                width,
                height,
                reason: "pixel count overflow".to_owned(),
            })?;
        Ok(Self {
            width,
            height,
            pixels: vec![[0.0, 0.0, 0.0, 0.0]; len],
            text_marks: Vec::new(),
        })
    }

    pub fn fill(&mut self, color: Color) {
        let px = color.to_rgba_f32();
        self.pixels.fill(px);
    }

    #[inline]
    pub fn blend_over_px(&mut self, x: u32, y: u32, src: [f32; 4]) {
        if x >= self.width || y >= self.height || src[3] <= 1e-6 {
            return;
        }
        let idx = (y * self.width + x) as usize;
        self.pixels[idx] = blend_over(src, self.pixels[idx]);
    }

    #[inline]
    pub fn blend_add_px(&mut self, x: u32, y: u32, rgb: [f32; 3], strength: f32) {
        if x >= self.width || y >= self.height || strength <= 1e-6 {
            return;
        }
        let idx = (y * self.width + x) as usize;
        let d = self.pixels[idx];
        let a = strength.clamp(0.0, 1.0);
        let out_a = (d[3] + a * (1.0 - d[3])).clamp(0.0, 1.0);
        if out_a <= 1e-6 {
            return;
        }
        let premul_r = d[0] * d[3] + rgb[0] * a;
        let premul_g = d[1] * d[3] + rgb[1] * a;
        let premul_b = d[2] * d[3] + rgb[2] * a;
        let inv = 1.0 / out_a;
        self.pixels[idx] = [
            (premul_r * inv).clamp(0.0, 1.0),
            (premul_g * inv).clamp(0.0, 1.0),
            (premul_b * inv).clamp(0.0, 1.0),
            out_a,
        ];
    }

    /// Composite `top` over `self` using straight-alpha SourceOver blending.
    pub fn composite_over(&mut self, top: &Self) {
        if self.width != top.width || self.height != top.height {
            return;
        }
        self.text_marks.extend_from_slice(&top.text_marks);
        self.pixels
            .par_iter_mut()
            .zip(top.pixels.par_iter())
            .for_each(|(dst, &src)| {
                if src[3] > 1e-6 {
                    *dst = blend_over(src, *dst);
                }
            });
    }

    /// Convert to 8-bit `image::RgbaImage` in parallel across CPU cores.
    pub fn to_rgba_image(&self) -> RgbaImage {
        let mut raw = vec![0u8; self.pixels.len() * 4];
        raw.par_chunks_exact_mut(4)
            .zip(self.pixels.par_iter())
            .for_each(|(dst, src)| {
                dst[0] = (src[0].clamp(0.0, 1.0) * 255.0).round() as u8;
                dst[1] = (src[1].clamp(0.0, 1.0) * 255.0).round() as u8;
                dst[2] = (src[2].clamp(0.0, 1.0) * 255.0).round() as u8;
                dst[3] = (src[3].clamp(0.0, 1.0) * 255.0).round() as u8;
            });
        RgbaImage::from_raw(self.width, self.height, raw)
            .unwrap_or_else(|| RgbaImage::new(self.width, self.height))
    }

    /// Returns `true` if any pixel has alpha > 0.
    pub fn has_visible_pixels(&self) -> bool {
        self.pixels.iter().any(|p| p[3] > 0.004)
    }
}

#[inline]
pub fn blend_over(src: [f32; 4], dst: [f32; 4]) -> [f32; 4] {
    let sa = src[3].clamp(0.0, 1.0);
    if sa <= 1e-6 {
        return dst;
    }
    let da = dst[3].clamp(0.0, 1.0);
    let out_a = sa + da * (1.0 - sa);
    if out_a <= 1e-6 {
        return [0.0; 4];
    }
    let inv = 1.0 / out_a;
    let inv_sa = 1.0 - sa;
    [
        ((src[0] * sa + dst[0] * da * inv_sa) * inv).clamp(0.0, 1.0),
        ((src[1] * sa + dst[1] * da * inv_sa) * inv).clamp(0.0, 1.0),
        ((src[2] * sa + dst[2] * da * inv_sa) * inv).clamp(0.0, 1.0),
        out_a.clamp(0.0, 1.0),
    ]
}

/// Exact minimal-alpha `SourceOver` factorization:
/// computes RGBA `[r, g, b, a]` such that `blend_over(out, [base, 1.0]) == [target, 1.0]`.
#[inline]
fn solve_over_delta(base: [f32; 3], target: [f32; 3], mask: f32) -> [f32; 4] {
    if mask <= 1e-4 {
        return [0.0; 4];
    }
    let mut a_req = 0.0_f32;
    for i in 0..3 {
        let b = base[i].clamp(0.0, 1.0);
        let t = target[i].clamp(0.0, 1.0);
        let req = if t > b + 1e-4 {
            (t - b) / (1.0 - b).max(1e-4)
        } else if t < b - 1e-4 {
            (b - t) / b.max(1e-4)
        } else {
            0.0
        };
        if req > a_req {
            a_req = req;
        }
    }
    let a = a_req.clamp(0.0, 1.0);
    if a <= 1e-4 {
        return [0.0; 4];
    }
    let inv = 1.0 / a;
    let r = ((target[0] - base[0] * (1.0 - a)) * inv).clamp(0.0, 1.0);
    let g = ((target[1] - base[1] * (1.0 - a)) * inv).clamp(0.0, 1.0);
    let b = ((target[2] - base[2] * (1.0 - a)) * inv).clamp(0.0, 1.0);
    [r, g, b, (a * mask).clamp(0.0, 1.0)]
}

/// Seven separated, artist-editable RGBA layers produced by `craft-ui-composer`.
#[derive(Debug, Clone)]
pub struct RenderedLayers {
    pub drop_shadow: RgbaImage,
    pub base_surface: RgbaImage,
    pub micro_texture: RgbaImage,
    pub bevel_lighting: RgbaImage,
    pub ornaments: RgbaImage,
    pub components_overlay: RgbaImage,
    pub typography: RgbaImage,
}

impl RenderedLayers {
    /// Ordered layer `(name, image)` pairs from bottom (`01_drop_shadow`) to top (`07_typography`).
    pub fn named_layers(&self) -> [(&'static str, &RgbaImage); 7] {
        [
            ("01_drop_shadow", &self.drop_shadow),
            ("02_base_surface", &self.base_surface),
            ("03_micro_texture", &self.micro_texture),
            ("04_bevel_lighting", &self.bevel_lighting),
            ("05_ornaments", &self.ornaments),
            ("06_components_overlay", &self.components_overlay),
            ("07_typography", &self.typography),
        ]
    }
}

/// Single layer entry in a PhotoCraft PSD assembly recipe JSON.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhotoCraftLayerEntry {
    pub index: usize,
    pub name: String,
    pub filename: String,
    pub blend_mode: String,
    pub opacity: f32,
    pub visible: bool,
    pub role: String,
}

/// PhotoCraft Layer Recipe JSON enabling instant assembly of a true multi-layer `.psd` document.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhotoCraftLayerRecipe {
    pub schema_version: u32,
    pub document_name: String,
    pub style_name: String,
    pub width: u32,
    pub height: u32,
    pub layers: Vec<PhotoCraftLayerEntry>,
}

/// Complete compilation output for a `UISpec` + `StyleDNA`.
#[derive(Debug, Clone)]
pub struct RenderOutcome {
    pub composite: RgbaImage,
    pub layers: RenderedLayers,
    pub recipe: PhotoCraftLayerRecipe,
    pub layout: LayoutTree,
    pub contrast: ContrastReport,
    pub nine_slice: NineSliceMetadata,
    pub die_cut_telemetry: Vec<DieCutTelemetry>,
    /// Pixel-level audit of the baked screen (rendered WCAG under real skins, flat-surface share).
    pub render_audit: Option<RenderAudit>,
}

pub(crate) struct LayerStack {
    pub(crate) backdrop: LayerBuffer,
    pub(crate) drop_shadow: LayerBuffer,
    pub(crate) base_surface: LayerBuffer,
    pub(crate) micro_texture: LayerBuffer,
    pub(crate) bevel_lighting: LayerBuffer,
    pub(crate) ornaments: LayerBuffer,
    pub(crate) components_overlay: LayerBuffer,
    pub(crate) typography: LayerBuffer,
    pub(crate) die_cut_telemetry: Vec<DieCutTelemetry>,
}

impl LayerStack {
    fn new(w: u32, h: u32) -> Result<Self> {
        Ok(Self {
            backdrop: LayerBuffer::new(w, h)?,
            drop_shadow: LayerBuffer::new(w, h)?,
            base_surface: LayerBuffer::new(w, h)?,
            micro_texture: LayerBuffer::new(w, h)?,
            bevel_lighting: LayerBuffer::new(w, h)?,
            ornaments: LayerBuffer::new(w, h)?,
            components_overlay: LayerBuffer::new(w, h)?,
            typography: LayerBuffer::new(w, h)?,
            die_cut_telemetry: Vec::new(),
        })
    }

    /// Composite every layer below `07_typography` into `backdrop`, run the optional render audit
    /// on that exact under-text composite, then composite typography on top.
    fn composite_all(&mut self, audit: Option<&AuditInputs<'_>>) -> Option<RenderAudit> {
        let comp = &mut self.backdrop;
        comp.composite_over(&self.drop_shadow);
        comp.composite_over(&self.base_surface);
        comp.composite_over(&self.micro_texture);
        comp.composite_over(&self.bevel_lighting);
        comp.composite_over(&self.ornaments);
        comp.composite_over(&self.components_overlay);
        let report = audit.map(|inputs| audit_render(inputs, comp, &self.typography));
        comp.composite_over(&self.typography);
        report
    }

    fn finalize_composite_only(mut self, audit: Option<&AuditInputs<'_>>) -> (RgbaImage, Option<RenderAudit>) {
        let report = self.composite_all(audit);
        (self.backdrop.to_rgba_image(), report)
    }

    fn finalize(self, document_name: &str, style_name: &str) -> (RgbaImage, RenderedLayers, PhotoCraftLayerRecipe) {
        let (composite, layers, recipe, _) = self.finalize_audited(document_name, style_name, None);
        (composite, layers, recipe)
    }

    fn finalize_audited(
        mut self,
        document_name: &str,
        style_name: &str,
        audit: Option<&AuditInputs<'_>>,
    ) -> (RgbaImage, RenderedLayers, PhotoCraftLayerRecipe, Option<RenderAudit>) {
        let w = self.base_surface.width;
        let h = self.base_surface.height;
        let report = self.composite_all(audit);
        let comp = self.backdrop;

        let layers = RenderedLayers {
            drop_shadow: self.drop_shadow.to_rgba_image(),
            base_surface: self.base_surface.to_rgba_image(),
            micro_texture: self.micro_texture.to_rgba_image(),
            bevel_lighting: self.bevel_lighting.to_rgba_image(),
            ornaments: self.ornaments.to_rgba_image(),
            components_overlay: self.components_overlay.to_rgba_image(),
            typography: self.typography.to_rgba_image(),
        };

        let recipe = PhotoCraftLayerRecipe {
            schema_version: 1,
            document_name: document_name.to_owned(),
            style_name: style_name.to_owned(),
            width: w,
            height: h,
            layers: vec![
                PhotoCraftLayerEntry {
                    index: 1,
                    name: "01_drop_shadow".to_owned(),
                    filename: "layers/01_drop_shadow.png".to_owned(),
                    blend_mode: "normal".to_owned(),
                    opacity: 1.0,
                    visible: true,
                    role: "Ambient drop shadow and outer accent glow".to_owned(),
                },
                PhotoCraftLayerEntry {
                    index: 2,
                    name: "02_base_surface".to_owned(),
                    filename: "layers/02_base_surface.png".to_owned(),
                    blend_mode: "normal".to_owned(),
                    opacity: 1.0,
                    visible: true,
                    role: "Panel silhouette, gradient fill, and outer/inner frame base".to_owned(),
                },
                PhotoCraftLayerEntry {
                    index: 3,
                    name: "03_micro_texture".to_owned(),
                    filename: "layers/03_micro_texture.png".to_owned(),
                    blend_mode: "normal".to_owned(),
                    opacity: 1.0,
                    visible: true,
                    role: "Procedural tactile surface grain (metal, stone, carbon, glass)".to_owned(),
                },
                PhotoCraftLayerEntry {
                    index: 4,
                    name: "04_bevel_lighting".to_owned(),
                    filename: "layers/04_bevel_lighting.png".to_owned(),
                    blend_mode: "normal".to_owned(),
                    opacity: 1.0,
                    visible: true,
                    role: "Pseudo-3D heightfield normals, metallic specular, rim light, inner AO"
                        .to_owned(),
                },
                PhotoCraftLayerEntry {
                    index: 5,
                    name: "05_ornaments".to_owned(),
                    filename: "layers/05_ornaments.png".to_owned(),
                    blend_mode: "normal".to_owned(),
                    opacity: 1.0,
                    visible: true,
                    role: "Sculpted corner brackets, rivets, filigree, tech notches, glow bars"
                        .to_owned(),
                },
                PhotoCraftLayerEntry {
                    index: 6,
                    name: "06_components_overlay".to_owned(),
                    filename: "layers/06_components_overlay.png".to_owned(),
                    blend_mode: "normal".to_owned(),
                    opacity: 1.0,
                    visible: true,
                    role: "Interactive widgets, progress fills, rarity slots, emblems, dividers"
                        .to_owned(),
                },
                PhotoCraftLayerEntry {
                    index: 7,
                    name: "07_typography".to_owned(),
                    filename: "layers/07_typography.png".to_owned(),
                    blend_mode: "normal".to_owned(),
                    opacity: 1.0,
                    visible: true,
                    role: "Crisp TrueType text with readability shadow and outline".to_owned(),
                },
            ],
        };

        (comp.to_rgba_image(), layers, recipe, report)
    }
}

/// Compile a declarative `UISpec` using `StyleDNA` into a full 7-layer + composite render,
/// deterministic Auto-Layout tree, WCAG contrast report, and 9-slice metadata.
pub fn compile_ui(spec: &UISpec, style: &StyleDNA) -> Result<RenderOutcome> {
    compile_ui_scaled(spec, style, 1.0)
}

/// Compile a declarative `UISpec` + `StyleDNA` into full 7-layer output at an explicit HiDPI/Retina
/// pixel multiplier (`scale` in `[0.25, 3.0]`, e.g. `2.0` for crisp `2560×1440` 2K exports).
/// Always solves and returns exact logical `1.0×` `layout` and `contrast`, plus `nine_slice`
/// metadata carrying both 1× logical borders and physical `scale×` borders when `scale != 1.0`,
/// while rasterizing vector SVGs, typography, bevels, and sprites at full `scale×` sharpness.
pub fn compile_ui_scaled(spec: &UISpec, style: &StyleDNA, scale: f32) -> Result<RenderOutcome> {
    style.validate()?;
    if spec.canvas_width < 16 || spec.canvas_height < 16 {
        return Err(UiComposerError::InvalidDimensions {
            width: spec.canvas_width,
            height: spec.canvas_height,
            reason: "canvas must be at least 16x16".to_owned(),
        });
    }

    let s = if scale.is_finite() {
        scale.clamp(0.25, 3.0)
    } else {
        1.0
    };
    let fonts = FontEngine::from_typography(&style.typography, &style.name);
    let layout = solve_layout(spec, style, &fonts);
    let contrast = evaluate_contrast(spec, style);

    let (render_w, render_h, render_root, render_style) = if (s - 1.0).abs() < 0.01 {
        (spec.canvas_width, spec.canvas_height, layout.root.clone(), style.clone())
    } else {
        let rw = ((spec.canvas_width as f32 * s).round() as u32).max(16);
        let rh = ((spec.canvas_height as f32 * s).round() as u32).max(16);
        (rw, rh, scale_layout_node(&layout.root, s), scale_style_for_preview(style, s))
    };

    let mut stack = LayerStack::new(render_w, render_h)?;

    if let Some(bg) = spec.backdrop_color {
        render_backdrop(&mut stack.backdrop, bg, spec.backdrop_vignette, &render_style);
    }

    let root_bg = spec
        .backdrop_color
        .unwrap_or(render_style.palette.bg_primary)
        .with_alpha(255);
    render_node_recursive(
        &spec.root,
        &render_root,
        &render_style,
        &fonts,
        root_bg,
        true,
        s,
        &mut stack,
    );

    let die_cut_telemetry = std::mem::take(&mut stack.die_cut_telemetry);
    let audit_inputs = AuditInputs {
        spec,
        style,
        layout: &layout,
        contrast: &contrast,
        root_bg,
        scale: s,
    };
    let (composite, layers, recipe, render_audit) =
        stack.finalize_audited("game_ui_screen", &style.name, Some(&audit_inputs));
    let nine_slice =
        compute_nine_slice_metadata_scaled(style, spec.canvas_width, spec.canvas_height, s);

    Ok(RenderOutcome {
        composite,
        layers,
        recipe,
        layout,
        contrast,
        nine_slice,
        die_cut_telemetry,
        render_audit,
    })
}

/// Lightweight interactive preview produced by [`compile_ui_fast`] for smooth 60–144 FPS editing.
/// Keeps exact full-scale `1.0×` `layout`, `contrast`, and `nine_slice` metadata while rendering
/// only the composite image at `scale` (e.g. `0.5` during slider scrub, `1.0` when idle),
/// skipping all 7 separated `RgbaImage` conversions.
#[derive(Debug, Clone)]
pub struct FastUiPreview {
    pub composite: RgbaImage,
    pub scale: f32,
    pub layout: LayoutTree,
    pub contrast: ContrastReport,
    pub nine_slice: NineSliceMetadata,
    pub die_cut_telemetry: Vec<DieCutTelemetry>,
    /// Pixel-level audit, measured only for full-quality bakes (`scale >= 1.0`); `None` for
    /// low-resolution scrub previews whose glyphs are too small to judge.
    pub render_audit: Option<RenderAudit>,
}

fn scale_layout_node(node: &LayoutNode, s: f32) -> LayoutNode {
    LayoutNode {
        id: node.id.clone(),
        kind: node.kind.clone(),
        rect: Rect::new(
            node.rect.x * s,
            node.rect.y * s,
            (node.rect.width * s).max(1.0),
            (node.rect.height * s).max(1.0),
        ),
        content_rect: Rect::new(
            node.content_rect.x * s,
            node.content_rect.y * s,
            (node.content_rect.width * s).max(1.0),
            (node.content_rect.height * s).max(1.0),
        ),
        semantic_id: node.semantic_id.clone(),
        data_binding: node.data_binding.clone(),
        children: node.children.iter().map(|c| scale_layout_node(c, s)).collect(),
    }
}

pub(crate) fn scale_style_for_preview(style: &StyleDNA, s: f32) -> StyleDNA {
    let mut out = style.clone();
    out.geometry.corner_radius *= s;
    out.geometry.outer_border_width = if out.geometry.outer_border_width > 0.0 {
        (out.geometry.outer_border_width * s).max(0.5)
    } else {
        0.0
    };
    out.geometry.inner_border_width *= s;
    out.geometry.inner_inset *= s;
    out.geometry.ornament_size *= s;
    out.geometry.ink_outline_width *= s;
    // `surface.rs` divides pixel coordinates by `(24.0 * grain_scale)`, so multiply by `s` to keep
    // micro-texture spatial frequency invariant across 1×, 2×, and 3× Retina bakes.
    out.surface.grain_scale = (out.surface.grain_scale * s).clamp(0.1, 16.0);
    out.lighting.bevel_width = if out.lighting.bevel_width > 0.0 {
        (out.lighting.bevel_width * s).max(0.5)
    } else {
        0.0
    };
    out.lighting.outer_glow_radius *= s;
    out.lighting.drop_shadow_offset = [
        out.lighting.drop_shadow_offset[0] * s,
        out.lighting.drop_shadow_offset[1] * s,
    ];
    out.lighting.drop_shadow_blur *= s;
    out.typography.title_size = (out.typography.title_size * s).max(6.0);
    out.typography.body_size = (out.typography.body_size * s).max(6.0);
    out.typography.label_size = (out.typography.label_size * s).max(6.0);
    out.typography.text_shadow_offset = [
        out.typography.text_shadow_offset[0] * s,
        out.typography.text_shadow_offset[1] * s,
    ];
    out.typography.text_outline_width *= s;
    out
}

/// Fast composite-only UI bake for interactive editors (`scale` in `[0.25, 3.0]`, supporting `0.5×`
/// live slider scrubbing, `1.0×` standard, and `2.0×`/`3.0×` crisp HiDPI/Retina previews).
/// Always solves and returns exact `1.0×` `layout` and `contrast`, plus scale-aware `nine_slice`,
/// so selection boxes and hit-testing remain 100% pixel-accurate at any bake scale.
pub fn compile_ui_fast(spec: &UISpec, style: &StyleDNA, scale: f32) -> Result<FastUiPreview> {
    style.validate()?;
    if spec.canvas_width < 16 || spec.canvas_height < 16 {
        return Err(UiComposerError::InvalidDimensions {
            width: spec.canvas_width,
            height: spec.canvas_height,
            reason: "canvas must be at least 16x16".to_owned(),
        });
    }
    let s = if scale.is_finite() {
        scale.clamp(0.25, 3.0)
    } else {
        1.0
    };
    let fonts = FontEngine::from_typography(&style.typography, &style.name);
    let layout = solve_layout(spec, style, &fonts);
    let contrast = evaluate_contrast(spec, style);
    let nine_slice =
        compute_nine_slice_metadata_scaled(style, spec.canvas_width, spec.canvas_height, s);

    let (render_w, render_h, render_root, render_style) = if (s - 1.0).abs() < 0.01 {
        (spec.canvas_width, spec.canvas_height, layout.root.clone(), style.clone())
    } else {
        let rw = ((spec.canvas_width as f32 * s).round() as u32).max(16);
        let rh = ((spec.canvas_height as f32 * s).round() as u32).max(16);
        (rw, rh, scale_layout_node(&layout.root, s), scale_style_for_preview(style, s))
    };

    let mut stack = LayerStack::new(render_w, render_h)?;
    if let Some(bg) = spec.backdrop_color {
        render_backdrop(&mut stack.backdrop, bg, spec.backdrop_vignette, &render_style);
    }
    let root_bg = spec
        .backdrop_color
        .unwrap_or(render_style.palette.bg_primary)
        .with_alpha(255);
    render_node_recursive(
        &spec.root,
        &render_root,
        &render_style,
        &fonts,
        root_bg,
        true,
        s,
        &mut stack,
    );
    let die_cut_telemetry = std::mem::take(&mut stack.die_cut_telemetry);
    let audit_inputs = AuditInputs {
        spec,
        style,
        layout: &layout,
        contrast: &contrast,
        root_bg,
        scale: s,
    };
    let (composite, render_audit) =
        stack.finalize_composite_only((s >= 0.99).then_some(&audit_inputs));

    Ok(FastUiPreview {
        composite,
        scale: s,
        layout,
        contrast,
        nine_slice,
        die_cut_telemetry,
        render_audit,
    })
}

/// Bake a standalone 9-slice-ready Panel component with all 7 separated RGBA layers.
pub fn bake_panel_standalone(
    style: &StyleDNA,
    width: u32,
    height: u32,
    recessed: bool,
    nine_slice_safe: bool,
) -> Result<(RgbaImage, RenderedLayers, PhotoCraftLayerRecipe, NineSliceMetadata)> {
    style.validate()?;
    if width < 32 || height < 32 {
        return Err(UiComposerError::InvalidDimensions {
            width,
            height,
            reason: "standalone panel must be at least 32x32".to_owned(),
        });
    }
    let mut stack = LayerStack::new(width, height)?;
    let shadow_pad = compute_shadow_pad(style);
    let rect = Rect::new(
        shadow_pad.left,
        shadow_pad.top,
        (width as f32 - shadow_pad.left - shadow_pad.right).max(16.0),
        (height as f32 - shadow_pad.top - shadow_pad.bottom).max(16.0),
    );

    let params = BoxStyleParams::for_panel(style, recessed, nine_slice_safe);
    bake_sculpted_box_separated(rect, &params, style, &mut stack);

    let (composite, layers, recipe) = stack.finalize("nine_slice_panel", &style.name);
    let nine_slice = compute_nine_slice_metadata(style, width, height);
    Ok((composite, layers, recipe, nine_slice))
}

/// Bake a standalone Game UI Button with all 7 separated layers in a specific variant and state.
pub fn bake_button_standalone(
    style: &StyleDNA,
    label: &str,
    variant: ButtonVariant,
    state: InteractionState,
    width: u32,
    height: u32,
) -> Result<(RgbaImage, RenderedLayers, PhotoCraftLayerRecipe)> {
    style.validate()?;
    if width < 32 || height < 20 {
        return Err(UiComposerError::InvalidDimensions {
            width,
            height,
            reason: "button must be at least 32x20".to_owned(),
        });
    }
    let fonts = FontEngine::from_typography(&style.typography, &style.name);
    let mut stack = LayerStack::new(width, height)?;
    let pad = 10.0_f32.min(width as f32 * 0.12).min(height as f32 * 0.16);
    let rect = Rect::new(
        pad,
        pad,
        (width as f32 - pad * 2.0).max(16.0),
        (height as f32 - pad * 2.0).max(12.0),
    );
    let parent_bg = style.palette.bg_primary.with_alpha(255);
    render_button_separated(
        rect,
        label,
        variant,
        state,
        None,
        style,
        &fonts,
        parent_bg,
        true,
        1.0,
        &mut stack,
    );
    let (composite, layers, recipe) = stack.finalize("ui_button", &style.name);
    Ok((composite, layers, recipe))
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ShadowPad {
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
}

pub(crate) fn compute_shadow_pad(style: &StyleDNA) -> ShadowPad {
    let blur = style.lighting.drop_shadow_blur.max(0.0);
    let glow = if style.lighting.outer_glow_strength > 0.01 {
        style.lighting.outer_glow_radius.max(0.0)
    } else {
        0.0
    };
    let ox = style.lighting.drop_shadow_offset[0];
    let oy = style.lighting.drop_shadow_offset[1];
    let base = glow.max(blur * 0.85).max(3.0);
    ShadowPad {
        left: (base + (-ox).max(0.0)).ceil().clamp(3.0, 22.0),
        right: (base + ox.max(0.0)).ceil().clamp(3.0, 22.0),
        top: (base + (-oy).max(0.0)).ceil().clamp(3.0, 22.0),
        bottom: (base + oy.max(0.0)).ceil().clamp(3.0, 22.0),
    }
}

fn render_backdrop(buf: &mut LayerBuffer, base: Color, vignette: bool, style: &StyleDNA) {
    let w = buf.width as f32;
    let h = buf.height as f32;
    let b = base.to_rgb_f32();
    let accent = style.palette.accent_glow.to_rgb_f32();
    let light_wash = style.is_light_theme();
    buf.pixels.par_chunks_mut(buf.width as usize).enumerate().for_each(|(y, row)| {
        let v = (y as f32 + 0.5) / h;
        for (x, px) in row.iter_mut().enumerate() {
            let u = (x as f32 + 0.5) / w;
            if vignette && light_wash {
                // Soft ink-wash celadon-sage watercolor atmosphere with distant misty mountain bands!
                let dx = (u - 0.5) * 1.35;
                let dy = (v - 0.42) * 1.25;
                let r2 = dx * dx + dy * dy;
                let soft_vig = (1.06 - r2 * 0.22).clamp(0.76, 1.08);
                // Warm sunlit rice-paper haze near top center
                let sun_haze = (-((u - 0.5).powi(2) * 2.2 + (v - 0.16).powi(2) * 3.8)).exp() * 0.11;
                // Gentle rolling ink-wash mountain silhouettes along upper mist horizon
                let ridge1 = 0.19 + (u * 5.2).sin() * 0.032 + (u * 11.4 + 1.1).sin() * 0.012;
                let ridge2 = 0.27 + (u * 4.1 + 2.0).sin() * 0.026 + (u * 9.3).sin() * 0.010;
                let mtn1 = if v > ridge1 {
                    ((v - ridge1) * 16.0).clamp(0.0, 1.0) * (1.0 - ((v - ridge1) * 3.5).clamp(0.0, 1.0)) * 0.065
                } else {
                    0.0
                };
                let mtn2 = if v > ridge2 {
                    ((v - ridge2) * 14.0).clamp(0.0, 1.0) * (1.0 - ((v - ridge2) * 3.2).clamp(0.0, 1.0)) * 0.055
                } else {
                    0.0
                };
                let mist_shade = 1.0 - mtn1 - mtn2;
                *px = [
                    (b[0] * soft_vig * mist_shade + 0.98 * sun_haze).clamp(0.0, 1.0),
                    (b[1] * soft_vig * mist_shade + 0.96 * sun_haze).clamp(0.0, 1.0),
                    (b[2] * soft_vig * mist_shade + 0.88 * sun_haze).clamp(0.0, 1.0),
                    1.0,
                ];
            } else if vignette {
                let dx = (u - 0.5) * 1.45;
                let dy = (v - 0.45) * 1.35;
                let r2 = dx * dx + dy * dy;
                let vig = (1.0 - r2 * 0.52).clamp(0.32, 1.15);
                // Soft atmospheric studio back-glow matching style accent (makes frosted glass pop!)
                let halo = (-((u - 0.28).powi(2) + (v - 0.24).powi(2)) * 4.5).exp() * 0.14
                    + (-((u - 0.78).powi(2) + (v - 0.72).powi(2)) * 5.0).exp() * 0.09;
                // Subtle architectural studio micro-grid
                let gx = ((x % 32) == 0) as u8 as f32;
                let gy = ((y % 32) == 0) as u8 as f32;
                let grid = (gx.max(gy)) * 0.022 * vig;
                *px = [
                    (b[0] * vig + accent[0] * halo + grid).clamp(0.0, 1.0),
                    (b[1] * vig + accent[1] * halo + grid).clamp(0.0, 1.0),
                    (b[2] * vig + accent[2] * halo + grid).clamp(0.0, 1.0),
                    1.0,
                ];
            } else {
                *px = [b[0], b[1], b[2], f32::from(base.a) / 255.0];
            }
        }
    });
}

fn translate_layout_node(lnode: &LayoutNode, dx: f32, dy: f32) -> LayoutNode {
    LayoutNode {
        id: lnode.id.clone(),
        kind: lnode.kind.clone(),
        rect: Rect::new(lnode.rect.x + dx, lnode.rect.y + dy, lnode.rect.width, lnode.rect.height),
        content_rect: Rect::new(
            lnode.content_rect.x + dx,
            lnode.content_rect.y + dy,
            lnode.content_rect.width,
            lnode.content_rect.height,
        ),
        semantic_id: lnode.semantic_id.clone(),
        data_binding: lnode.data_binding.clone(),
        children: lnode
            .children
            .iter()
            .map(|c| translate_layout_node(c, dx, dy))
            .collect(),
    }
}

#[inline]
fn sample_layer_bilinear(buf: &LayerBuffer, sx: f32, sy: f32) -> [f32; 4] {
    if sx < -0.5 || sy < -0.5 || sx > buf.width as f32 - 0.5 || sy > buf.height as f32 - 0.5 {
        return [0.0, 0.0, 0.0, 0.0];
    }
    let cx = sx.clamp(0.0, (buf.width - 1) as f32);
    let cy = sy.clamp(0.0, (buf.height - 1) as f32);
    let x0 = cx.floor() as u32;
    let y0 = cy.floor() as u32;
    let x1 = (x0 + 1).min(buf.width - 1);
    let y1 = (y0 + 1).min(buf.height - 1);
    let fx = cx - x0 as f32;
    let fy = cy - y0 as f32;
    let w00 = (1.0 - fx) * (1.0 - fy);
    let w10 = fx * (1.0 - fy);
    let w01 = (1.0 - fx) * fy;
    let w11 = fx * fy;
    let w = buf.width as usize;
    let p00 = buf.pixels[y0 as usize * w + x0 as usize];
    let p10 = buf.pixels[y0 as usize * w + x1 as usize];
    let p01 = buf.pixels[y1 as usize * w + x0 as usize];
    let p11 = buf.pixels[y1 as usize * w + x1 as usize];
    let a = p00[3] * w00 + p10[3] * w10 + p01[3] * w01 + p11[3] * w11;
    if a <= 1e-5 {
        return [0.0, 0.0, 0.0, 0.0];
    }
    let mut rgb = [0.0f32; 3];
    for c in 0..3 {
        let pm = p00[c] * p00[3] * w00
            + p10[c] * p10[3] * w10
            + p01[c] * p01[3] * w01
            + p11[c] * p11[3] * w11;
        rgb[c] = (pm / a).clamp(0.0, 1.0);
    }
    [rgb[0], rgb[1], rgb[2], a.clamp(0.0, 1.0)]
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn sample_layer_rotated_2x(
    buf: &LayerBuffer,
    gx: f32,
    gy: f32,
    pivot_gx: f32,
    pivot_gy: f32,
    pivot_lx: f32,
    pivot_ly: f32,
    cos_a: f32,
    sin_a: f32,
) -> [f32; 4] {
    // 2x2 supersampled premultiplied-alpha lookup keeps hand-inked contours crisp under rotation.
    const OFF: [(f32, f32); 4] = [(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)];
    let mut pm = [0.0f32; 3];
    let mut a_sum = 0.0f32;
    for (ox, oy) in OFF {
        let dx = (gx + ox) - pivot_gx;
        let dy = (gy + oy) - pivot_gy;
        let lx = pivot_lx + dx * cos_a + dy * sin_a;
        let ly = pivot_ly - dx * sin_a + dy * cos_a;
        let s = sample_layer_bilinear(buf, lx, ly);
        if s[3] > 1e-5 {
            pm[0] += s[0] * s[3];
            pm[1] += s[1] * s[3];
            pm[2] += s[2] * s[3];
            a_sum += s[3];
        }
    }
    let a = a_sum * 0.25;
    if a <= 1e-5 {
        return [0.0, 0.0, 0.0, 0.0];
    }
    [
        (pm[0] / a_sum).clamp(0.0, 1.0),
        (pm[1] / a_sum).clamp(0.0, 1.0),
        (pm[2] / a_sum).clamp(0.0, 1.0),
        a.clamp(0.0, 1.0),
    ]
}

fn rotate_rect_aabb(r: Rect, pivot_x: f32, pivot_y: f32, cos_a: f32, sin_a: f32) -> Rect {
    let corners = [
        (r.x, r.y),
        (r.right(), r.y),
        (r.x, r.bottom()),
        (r.right(), r.bottom()),
    ];
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for (cx, cy) in corners {
        let dx = cx - pivot_x;
        let dy = cy - pivot_y;
        let rx = pivot_x + dx * cos_a - dy * sin_a;
        let ry = pivot_y + dx * sin_a + dy * cos_a;
        min_x = min_x.min(rx);
        min_y = min_y.min(ry);
        max_x = max_x.max(rx);
        max_y = max_y.max(ry);
    }
    Rect::new(min_x, min_y, (max_x - min_x).max(1.0), (max_y - min_y).max(1.0))
}

#[allow(clippy::too_many_arguments)]
fn render_rotated_anchor_item(
    item_idx: usize,
    item: &crate::spec::AnchorItem,
    cl: &LayoutNode,
    style: &StyleDNA,
    fonts: &FontEngine,
    parent_bg: Color,
    preview_scale: f32,
    stack: &mut LayerStack,
) {
    let ps = preview_scale.clamp(0.25, 3.0);
    let pad = (cl.rect.width.max(cl.rect.height) * 0.25 + 24.0 * ps).ceil();
    let ox = cl.rect.x.floor() - pad;
    let oy = cl.rect.y.floor() - pad;
    let lw = (cl.rect.width.ceil() + pad * 2.0).max(4.0) as u32;
    let lh = (cl.rect.height.ceil() + pad * 2.0).max(4.0) as u32;
    let Ok(mut local) = LayerStack::new(lw, lh) else {
        return;
    };
    let local_cl = translate_layout_node(cl, -ox, -oy);
    render_node_recursive(
        &item.node,
        &local_cl,
        style,
        fonts,
        parent_bg,
        false,
        preview_scale,
        &mut local,
    );
    stack.die_cut_telemetry.append(&mut local.die_cut_telemetry);

    let rad = item.rotation_deg.to_radians();
    let cos_a = rad.cos();
    let sin_a = rad.sin();
    let pivot_gx = cl.rect.center_x();
    let pivot_gy = cl.rect.center_y();
    let pivot_lx = pivot_gx - ox;
    let pivot_ly = pivot_gy - oy;

    let g_bounds = rotate_rect_aabb(
        Rect::new(ox, oy, lw as f32, lh as f32),
        pivot_gx,
        pivot_gy,
        cos_a,
        sin_a,
    );
    let gx0 = g_bounds.x.floor().max(0.0) as u32;
    let gy0 = g_bounds.y.floor().max(0.0) as u32;
    let gx1 = g_bounds.right().ceil().min(stack.base_surface.width as f32) as u32;
    let gy1 = g_bounds.bottom().ceil().min(stack.base_surface.height as f32) as u32;
    let mask_prior = item.overlap_group.is_some();

    for gy in gy0..gy1 {
        let fy = gy as f32 + 0.5;
        let row_off = gy as usize * stack.base_surface.width as usize;
        for gx in gx0..gx1 {
            let fx = gx as f32 + 0.5;
            let idx = row_off + gx as usize;

            let s_ds = sample_layer_rotated_2x(&local.drop_shadow, fx, fy, pivot_gx, pivot_gy, pivot_lx, pivot_ly, cos_a, sin_a);
            let s_bs = sample_layer_rotated_2x(&local.base_surface, fx, fy, pivot_gx, pivot_gy, pivot_lx, pivot_ly, cos_a, sin_a);
            let s_mt = sample_layer_rotated_2x(&local.micro_texture, fx, fy, pivot_gx, pivot_gy, pivot_lx, pivot_ly, cos_a, sin_a);
            let s_bl = sample_layer_rotated_2x(&local.bevel_lighting, fx, fy, pivot_gx, pivot_gy, pivot_lx, pivot_ly, cos_a, sin_a);
            let s_or = sample_layer_rotated_2x(&local.ornaments, fx, fy, pivot_gx, pivot_gy, pivot_lx, pivot_ly, cos_a, sin_a);
            let s_co = sample_layer_rotated_2x(&local.components_overlay, fx, fy, pivot_gx, pivot_gy, pivot_lx, pivot_ly, cos_a, sin_a);
            let s_ty = sample_layer_rotated_2x(&local.typography, fx, fy, pivot_gx, pivot_gy, pivot_lx, pivot_ly, cos_a, sin_a);

            if mask_prior {
                // Prevent rear overlapping card's higher layers (05/06/07) from bleeding over this foreground card's body.
                let mut front_a = 0.0f32;
                for a in [s_bs[3], s_mt[3], s_bl[3], s_or[3], s_co[3], s_ty[3]] {
                    front_a = front_a + a * (1.0 - front_a);
                }
                if front_a > 1e-4 {
                    let keep = (1.0 - front_a).clamp(0.0, 1.0);
                    stack.ornaments.pixels[idx][3] *= keep;
                    stack.components_overlay.pixels[idx][3] *= keep;
                    stack.typography.pixels[idx][3] *= keep;
                }
            }

            if s_ds[3] > 1e-4 {
                stack.drop_shadow.pixels[idx] = blend_over(s_ds, stack.drop_shadow.pixels[idx]);
            }
            if s_bs[3] > 1e-4 {
                stack.base_surface.pixels[idx] = blend_over(s_bs, stack.base_surface.pixels[idx]);
            }
            if s_mt[3] > 1e-4 {
                stack.micro_texture.pixels[idx] = blend_over(s_mt, stack.micro_texture.pixels[idx]);
            }
            if s_bl[3] > 1e-4 {
                stack.bevel_lighting.pixels[idx] = blend_over(s_bl, stack.bevel_lighting.pixels[idx]);
            }
            if s_or[3] > 1e-4 {
                stack.ornaments.pixels[idx] = blend_over(s_or, stack.ornaments.pixels[idx]);
            }
            if s_co[3] > 1e-4 {
                stack.components_overlay.pixels[idx] =
                    blend_over(s_co, stack.components_overlay.pixels[idx]);
            }
            if s_ty[3] > 1e-4 {
                stack.typography.pixels[idx] = blend_over(s_ty, stack.typography.pixels[idx]);
            }
        }
    }

    for mut mark in local.typography.text_marks {
        let g_rect = Rect::new(mark.rect.x + ox, mark.rect.y + oy, mark.rect.width, mark.rect.height);
        mark.rect = rotate_rect_aabb(g_rect, pivot_gx, pivot_gy, cos_a, sin_a);
        mark.overlap_group = item.overlap_group.clone();
        mark.owner_item = Some(item_idx);
        stack.typography.text_marks.push(mark);
    }
}

fn resolve_dock_anchor_slots(node: &UINode, lnode: &LayoutNode) -> Option<(Rect, Rect)> {
    if let UINode::Panel { children, .. } = node
        && children.len() == 1
        && matches!(children[0], UINode::Row { .. })
        && lnode.children.len() == 1
        && !lnode.children[0].children.is_empty()
    {
        let row_children = &lnode.children[0].children;
        return Some((
            row_children[0].rect,
            row_children[row_children.len() - 1].rect,
        ));
    }
    if !lnode.children.is_empty() {
        return Some((
            lnode.children[0].rect,
            lnode.children[lnode.children.len() - 1].rect,
        ));
    }
    Some((lnode.rect, lnode.rect))
}

#[allow(clippy::too_many_arguments)]
fn render_node_recursive(
    node: &UINode,
    lnode: &LayoutNode,
    style: &StyleDNA,
    fonts: &FontEngine,
    parent_bg: Color,
    is_root_panel_tier: bool,
    preview_scale: f32,
    stack: &mut LayerStack,
) {
    match node {
        UINode::Column { children, .. }
        | UINode::Stack { children, .. }
        | UINode::Grid { children, .. } => {
            for (ch, cl) in children.iter().zip(lnode.children.iter()) {
                render_node_recursive(
                    ch,
                    cl,
                    style,
                    fonts,
                    parent_bg,
                    is_root_panel_tier,
                    preview_scale,
                    stack,
                );
            }
        }
        UINode::Row {
            id,
            skin,
            children,
            ..
        } => {
            let skin_ref = skin.as_ref();
            let dock = skin_ref
                .and_then(|s| s.sandwich_dock.as_ref())
                .filter(|d| d.is_configured());
            let anchor_slots = dock.and_then(|_| resolve_dock_anchor_slots(node, lnode));

            if let (Some(d), Some((first_r, last_r))) = (dock, anchor_slots) {
                let back_target = if is_root_panel_tier {
                    &mut stack.base_surface
                } else {
                    &mut stack.components_overlay
                };
                render_sandwich_dock_back(
                    d,
                    first_r,
                    last_r,
                    preview_scale,
                    &mut stack.drop_shadow,
                    back_target,
                );
            }

            if let Some(sk) = skin_ref {
                if sk.has_svg_skin() {
                    composite_node_svg_skin_scaled(
                        &mut stack.base_surface,
                        lnode.rect,
                        sk,
                        style,
                        preview_scale,
                    );
                } else if sk.has_image_skin() {
                    composite_node_image_skin_scaled(
                        &mut stack.base_surface,
                        lnode.rect,
                        sk,
                        InteractionState::Normal,
                        preview_scale,
                    );
                } else if sk.has_contour_policy() || sk.has_surface_edge() {
                    let ps = preview_scale.clamp(0.25, 3.0);
                    let policy = sk.contour.clone().unwrap_or(ContourPolicy::FixedRounded {
                        radius_px: style.geometry.corner_radius / ps,
                    });
                    let local_rect = Rect::new(0.0, 0.0, lnode.rect.width, lnode.rect.height);
                    let resolved = solve_contour_policy_scaled(
                        &policy,
                        None,
                        local_rect,
                        local_rect,
                        id,
                        ps,
                    );
                    if matches!(policy, ContourPolicy::ConstrainedDieCut(_)) {
                        stack.die_cut_telemetry.push(resolved.telemetry.clone());
                    }
                    let base_c = sk.bg_override.unwrap_or(style.palette.surface_elevated);
                    let surface_target = if is_root_panel_tier {
                        &mut stack.base_surface
                    } else {
                        &mut stack.components_overlay
                    };
                    render_craft_contour_surface_scaled(
                        lnode.rect,
                        &resolved,
                        sk.surface_edge.as_ref(),
                        WidgetInteractionState::Default,
                        [base_c.brighten(0.05), base_c.darken(0.06)],
                        style,
                        ps,
                        &mut stack.drop_shadow,
                        surface_target,
                    );
                }
                if sk.has_caps() {
                    let target = if is_root_panel_tier {
                        &mut stack.base_surface
                    } else {
                        &mut stack.components_overlay
                    };
                    composite_node_skin_caps(target, lnode.rect, sk, preview_scale);
                }
                if sk.has_ornaments() {
                    composite_node_ornaments(&mut stack.ornaments, lnode.rect, sk, preview_scale);
                }
            }

            let child_root_tier = if dock.is_some() {
                false
            } else {
                is_root_panel_tier
            };
            for (ch, cl) in children.iter().zip(lnode.children.iter()) {
                render_node_recursive(
                    ch,
                    cl,
                    style,
                    fonts,
                    parent_bg,
                    child_root_tier,
                    preview_scale,
                    stack,
                );
            }

            if let (Some(d), Some((first_r, last_r))) = (dock, anchor_slots) {
                render_sandwich_dock_front(
                    d,
                    first_r,
                    last_r,
                    preview_scale,
                    &mut stack.components_overlay,
                );
            }
        }
        UINode::Panel {
            id,
            title,
            panel_style,
            nine_slice,
            close_button,
            skin,
            bubble_tail,
            children,
            ..
        } => {
            let is_hero_root = is_root_panel_tier && *panel_style == PanelStyle::Elevated;
            let skin_ref = skin.as_ref();
            let panel_bg = skin_ref
                .and_then(|s| s.bg_override)
                .map_or_else(
                    || panel_surface_color(*panel_style, parent_bg, style),
                    |c| c.over(parent_bg),
                );

            let dock = skin_ref
                .and_then(|s| s.sandwich_dock.as_ref())
                .filter(|d| d.is_configured());
            let dock_anchors = dock.and_then(|_| resolve_dock_anchor_slots(node, lnode));

            let has_svg_skin = skin_ref.is_some_and(NodeSkin::has_svg_skin);
            let has_image_skin = skin_ref.is_some_and(NodeSkin::has_image_skin);
            let mut svg_skin_rendered = false;
            if has_svg_skin
                && let Some(sk) = skin_ref
            {
                svg_skin_rendered = composite_node_svg_skin_scaled(
                    &mut stack.base_surface,
                    lnode.rect,
                    sk,
                    style,
                    preview_scale,
                );
            } else if has_image_skin
                && let Some(sk) = skin_ref
            {
                svg_skin_rendered = composite_node_image_skin_scaled(
                    &mut stack.base_surface,
                    lnode.rect,
                    sk,
                    InteractionState::Normal,
                    preview_scale,
                );
            }

            let has_custom_9slice = skin_ref.is_some_and(NodeSkin::has_nine_slice_bg);
            let mut skin_bg_rendered = svg_skin_rendered;
            if !svg_skin_rendered
                && has_custom_9slice
                && let Some(sk) = skin_ref
            {
                let target_layer = if is_hero_root {
                    &mut stack.base_surface
                } else {
                    &mut stack.components_overlay
                };
                skin_bg_rendered =
                    composite_node_skin_caps(target_layer, lnode.rect, sk, preview_scale);
            }

            if !skin_bg_rendered
                && let Some(sk) = skin_ref
                && (sk.has_contour_policy() || sk.has_surface_edge())
            {
                let ps = preview_scale.clamp(0.25, 3.0);
                let policy = sk.contour.clone().unwrap_or(ContourPolicy::FixedRounded {
                    radius_px: style.geometry.corner_radius / ps,
                });
                let local_rect = Rect::new(0.0, 0.0, lnode.rect.width, lnode.rect.height);
                let resolved = solve_contour_policy_scaled(
                    &policy,
                    None,
                    local_rect,
                    local_rect,
                    id,
                    ps,
                );
                if matches!(policy, ContourPolicy::ConstrainedDieCut(_)) {
                    stack.die_cut_telemetry.push(resolved.telemetry.clone());
                }
                let target_layer = if is_hero_root {
                    &mut stack.base_surface
                } else {
                    &mut stack.components_overlay
                };
                skin_bg_rendered = render_craft_contour_surface_scaled(
                    lnode.rect,
                    &resolved,
                    sk.surface_edge.as_ref(),
                    WidgetInteractionState::Default,
                    [panel_bg.brighten(0.06), panel_bg.darken(0.06)],
                    style,
                    ps,
                    &mut stack.drop_shadow,
                    target_layer,
                );
            }

            if !skin_bg_rendered {
                match *panel_style {
                    PanelStyle::Frameless => {
                        if let Some(bg_col) = skin_ref.and_then(|s| s.bg_override) {
                            let params = BoxStyleParams::for_panel_tier(
                                style,
                                *panel_style,
                                false,
                                *nine_slice,
                                parent_bg,
                                lnode.rect,
                                skin_ref,
                                *bubble_tail,
                            );
                            let mut flat_params = params;
                            flat_params.body_color = bg_col;
                            bake_sculpted_box_into_overlay(
                                lnode.rect,
                                &flat_params,
                                style,
                                &mut stack.components_overlay,
                            );
                        }
                    }
                    PanelStyle::ToolbarStrip => {
                        let border_col = skin_ref
                            .and_then(|s| s.border_override)
                            .unwrap_or(style.palette.frame_outer);
                        let target = if is_root_panel_tier {
                            &mut stack.base_surface
                        } else {
                            &mut stack.components_overlay
                        };
                        render_toolbar_strip(lnode.rect, panel_bg, border_col, target);
                    }
                    _ => {
                        let params = BoxStyleParams::for_panel_tier(
                            style,
                            *panel_style,
                            is_hero_root,
                            *nine_slice,
                            parent_bg,
                            lnode.rect,
                            skin_ref,
                            *bubble_tail,
                        );
                        if is_hero_root {
                            bake_sculpted_box_separated(lnode.rect, &params, style, stack);
                        } else {
                            bake_sculpted_box_into_overlay(
                                lnode.rect,
                                &params,
                                style,
                                &mut stack.components_overlay,
                            );
                            if *panel_style == PanelStyle::SectionCard
                                && style.hierarchy.subpanel_dashed_stitch
                            {
                                render_section_card_stitch(
                                    lnode.rect,
                                    style,
                                    &mut stack.components_overlay,
                                );
                            }
                        }
                    }
                }
            }

            // Composite per-node 3-slice endcaps & ornaments!
            // When a parametric SVG skin owns `02_base_surface`, caps and ornaments both land cleanly on `05_ornaments`.
            if let Some(sk) = skin_ref {
                if svg_skin_rendered && sk.has_caps() {
                    composite_node_caps_only(&mut stack.ornaments, lnode.rect, sk, preview_scale);
                } else if !skin_bg_rendered && sk.has_caps() {
                    let target = if is_hero_root {
                        &mut stack.base_surface
                    } else {
                        &mut stack.components_overlay
                    };
                    composite_node_skin_caps(target, lnode.rect, sk, preview_scale);
                }
                if sk.has_ornaments() {
                    composite_node_ornaments(&mut stack.ornaments, lnode.rect, sk, preview_scale);
                }
            }

            let mut title_handled = false;
            if is_hero_root && !*nine_slice {
                let show_close = close_button.unwrap_or(style.hierarchy.close_button_straddle);
                title_handled = render_hero_crown_and_assets(
                    lnode.rect,
                    title.as_deref(),
                    panel_bg,
                    show_close,
                    style,
                    fonts,
                    preview_scale,
                    stack,
                );
            }

            if !title_handled
                && let Some(title_text) = title
            {
                render_panel_title_banner(
                    lnode.rect,
                    title_text,
                    panel_bg,
                    style,
                    fonts,
                    is_root_panel_tier,
                    preview_scale,
                    stack,
                );
            }

            if let (Some(d), Some((first_r, last_r))) = (dock, dock_anchors) {
                let back_target = if is_hero_root {
                    &mut stack.base_surface
                } else {
                    &mut stack.components_overlay
                };
                render_sandwich_dock_back(
                    d,
                    first_r,
                    last_r,
                    preview_scale,
                    &mut stack.drop_shadow,
                    back_target,
                );
            }

            for (ch, cl) in children.iter().zip(lnode.children.iter()) {
                render_node_recursive(ch, cl, style, fonts, panel_bg, false, preview_scale, stack);
            }

            if let (Some(d), Some((first_r, last_r))) = (dock, dock_anchors) {
                render_sandwich_dock_front(
                    d,
                    first_r,
                    last_r,
                    preview_scale,
                    &mut stack.components_overlay,
                );
            }
        }
        UINode::Button {
            id,
            label,
            variant,
            state,
            widget_state,
            contour,
            surface_edge,
            text_align,
            skin,
            visible_label,
            ..
        } => {
            if let Some(sk) = skin.as_ref().filter(|s| s.has_custom_skin()) {
                let eff_state = widget_state.map_or(*state, |ws| ws.to_legacy());
                render_skinned_button(
                    lnode.rect,
                    label,
                    *visible_label != Some(false),
                    *variant,
                    eff_state,
                    *text_align,
                    sk,
                    style,
                    fonts,
                    parent_bg,
                    preview_scale,
                    stack,
                );
            } else if widget_state.is_none() && contour.is_none() && surface_edge.is_none() {
                render_button_separated(
                    lnode.rect,
                    label,
                    *variant,
                    *state,
                    *text_align,
                    style,
                    fonts,
                    parent_bg,
                    false,
                    preview_scale,
                    stack,
                );
            } else {
                let eff_state =
                    widget_state.unwrap_or_else(|| WidgetInteractionState::from_legacy(*state));
                render_button_with_primitives(
                    lnode.rect,
                    id,
                    label,
                    *variant,
                    eff_state,
                    contour.as_ref(),
                    surface_edge.as_ref(),
                    *text_align,
                    style,
                    fonts,
                    parent_bg,
                    preview_scale,
                    stack,
                );
            }
        }
        UINode::ProgressBar {
            value,
            label,
            fill_style,
            segments,
            ..
        } => {
            render_progress_bar(
                lnode.rect,
                *value,
                label.as_deref(),
                *fill_style,
                *segments,
                style,
                fonts,
                parent_bg,
                preview_scale,
                stack,
            );
        }
        UINode::IconSlot {
            id,
            rarity,
            badge,
            emblem,
            label,
            stamp_key,
            frame_style,
            alert_dot,
            contour,
            surface_edge,
            interaction_state,
            skin,
            ..
        } => {
            if let Some(sk) = skin.as_ref().filter(|s| s.has_custom_skin()) {
                // The skin replaces the tile frame; the engine still draws emblem, badge and label.
                let label_h = if label.is_some() {
                    style.typography.label_size + 6.0
                } else {
                    0.0
                };
                let box_sz = lnode.rect.width.min((lnode.rect.height - label_h).max(24.0));
                let tile = Rect::new(
                    lnode.rect.x + (lnode.rect.width - box_sz) * 0.5,
                    lnode.rect.y,
                    box_sz,
                    box_sz,
                );
                if sk.has_svg_skin() {
                    composite_node_svg_skin_scaled(&mut stack.components_overlay, tile, sk, style, preview_scale);
                } else {
                    composite_node_image_skin_scaled(
                        &mut stack.components_overlay,
                        tile,
                        sk,
                        interaction_state.to_legacy(),
                        preview_scale,
                    );
                }
                render_icon_slot(
                    lnode.rect,
                    id,
                    *rarity,
                    badge.as_deref(),
                    *emblem,
                    label.as_deref(),
                    stamp_key.as_deref(),
                    SlotFrameStyle::Borderless,
                    *alert_dot,
                    preview_scale,
                    parent_bg,
                    style,
                    fonts,
                    stack,
                );
            } else if contour.is_none() && surface_edge.is_none() && !interaction_state.is_non_default() {
                render_icon_slot(
                    lnode.rect,
                    id,
                    *rarity,
                    badge.as_deref(),
                    *emblem,
                    label.as_deref(),
                    stamp_key.as_deref(),
                    *frame_style,
                    *alert_dot,
                    preview_scale,
                    parent_bg,
                    style,
                    fonts,
                    stack,
                );
            } else {
                render_icon_slot_with_primitives(
                    lnode.rect,
                    id,
                    *rarity,
                    badge.as_deref(),
                    *emblem,
                    label.as_deref(),
                    stamp_key.as_deref(),
                    *frame_style,
                    *alert_dot,
                    contour.as_ref(),
                    surface_edge.as_ref(),
                    *interaction_state,
                    preview_scale,
                    parent_bg,
                    style,
                    fonts,
                    stack,
                );
            }
        }
        UINode::TabBar {
            tabs,
            active_index,
            notification_dots,
            ..
        } => {
            render_tab_bar(
                lnode.rect,
                tabs,
                *active_index,
                notification_dots,
                parent_bg,
                style,
                fonts,
                preview_scale,
                stack,
            );
        }
        UINode::Badge { text, accent, .. } => {
            render_badge(
                lnode.rect,
                text,
                *accent,
                style,
                fonts,
                parent_bg,
                preview_scale,
                stack,
            );
        }
        UINode::Divider { title, .. } => {
            if let Some(t) = title {
                render_titled_divider(lnode.rect, t, parent_bg, style, fonts, stack);
            } else {
                render_divider(lnode.rect, style, &mut stack.components_overlay);
            }
        }
        UINode::Label {
            text,
            role,
            align,
            color_override,
            ..
        } => {
            let fs = label_font_size(*role, style);
            let color = color_override.unwrap_or(match role {
                LabelRole::Title | LabelRole::Subtitle | LabelRole::Body => {
                    style.palette.text_primary
                }
                LabelRole::Caption => style.palette.text_secondary,
            });
            draw_styled_text_role(
                &mut stack.typography,
                fonts,
                text,
                lnode.rect,
                fs,
                color,
                *align,
                style,
                *role == LabelRole::Title,
            );
        }
        UINode::ToggleSwitch {
            label,
            description,
            checked,
            ..
        } => {
            render_toggle_switch(
                lnode.rect,
                label,
                description.as_deref(),
                *checked,
                parent_bg,
                style,
                fonts,
                stack,
            );
        }
        UINode::Slider {
            label,
            value,
            value_text,
            ..
        } => {
            render_slider(
                lnode.rect,
                label,
                *value,
                value_text.as_deref(),
                parent_bg,
                style,
                fonts,
                stack,
            );
        }
        UINode::ListItem {
            id,
            title,
            subtitle,
            badge_text,
            action_label,
            selected,
            accent,
            emblem,
            stamp_key,
            pill_style,
            ..
        } => {
            render_list_item(
                lnode.rect,
                id,
                title,
                subtitle.as_deref(),
                badge_text.as_deref(),
                action_label.as_deref(),
                *selected,
                *accent,
                *emblem,
                stamp_key.as_deref(),
                *pill_style,
                preview_scale,
                parent_bg,
                style,
                fonts,
                stack,
            );
        }
        UINode::HeroStage {
            id,
            title,
            subtitle,
            level_badge,
            stars,
            max_stars,
            emblem,
            power_text,
            stamp_key,
            ..
        } => {
            render_hero_stage(
                lnode.rect,
                id,
                title,
                subtitle.as_deref(),
                level_badge.as_deref(),
                *stars,
                *max_stars,
                *emblem,
                power_text.as_deref(),
                stamp_key.as_deref(),
                parent_bg,
                style,
                fonts,
                preview_scale,
                stack,
            );
        }
        UINode::AnchorOverlay { items, .. } => {
            for (item_idx, (item, cl)) in items.iter().zip(lnode.children.iter()).enumerate() {
                if item.rotation_deg.abs() < 0.05 && item.overlap_group.is_none() {
                    render_node_recursive(
                        &item.node,
                        cl,
                        style,
                        fonts,
                        parent_bg,
                        false,
                        preview_scale,
                        stack,
                    );
                } else {
                    render_rotated_anchor_item(
                        item_idx,
                        item,
                        cl,
                        style,
                        fonts,
                        parent_bg,
                        preview_scale,
                        stack,
                    );
                }
            }
        }
        UINode::DockSplit {
            direction,
            divider_width,
            panes,
            ..
        } => {
            for (pane, cl) in panes.iter().zip(lnode.children.iter()) {
                render_node_recursive(
                    &pane.node,
                    cl,
                    style,
                    fonts,
                    parent_bg,
                    false,
                    preview_scale,
                    stack,
                );
            }
            render_dock_split_dividers(
                lnode,
                *direction,
                *divider_width,
                style,
                &mut stack.components_overlay,
            );
        }
        UINode::RichText {
            spans,
            role,
            align,
            ..
        } => {
            render_rich_text(
                lnode.rect,
                spans,
                *role,
                *align,
                parent_bg,
                style,
                fonts,
                stack,
            );
        }
        UINode::TimelineTrack {
            name,
            muted,
            solo,
            accent,
            beat_divisions,
            clips,
            show_ruler,
            playhead,
            clip_style,
            ..
        } => {
            render_timeline_track(
                lnode.rect,
                name,
                *muted,
                *solo,
                *accent,
                *beat_divisions,
                clips,
                *show_ruler,
                *playhead,
                *clip_style,
                parent_bg,
                style,
                fonts,
                stack,
            );
        }
        UINode::MiniRadar {
            zone_label,
            ping_text,
            accent,
            enemies,
            allies,
            ..
        } => {
            render_mini_radar(
                lnode.rect,
                zone_label,
                ping_text.as_deref(),
                *accent,
                enemies,
                allies,
                style,
                fonts,
                stack,
            );
        }
        UINode::HeroStat {
            value_text,
            unit_text,
            caption,
            accent,
            align,
            ..
        } => {
            render_hero_stat(
                lnode.rect,
                value_text,
                unit_text.as_deref(),
                caption.as_deref(),
                *accent,
                *align,
                parent_bg,
                style,
                fonts,
                stack,
            );
        }
        UINode::EqCurve {
            title,
            accent,
            points,
            ..
        } => {
            render_eq_curve(
                lnode.rect,
                title.as_deref(),
                *accent,
                points,
                style,
                fonts,
                stack,
            );
        }
    }
}

/// Complete rendering specification for a sculpted pseudo-3D UI box.
#[derive(Debug, Clone)]
struct BoxStyleParams {
    corner_style: CornerStyle,
    corner_radius: f32,
    outer_border_width: f32,
    inner_border_width: f32,
    inner_inset: f32,
    ink_outline_width: f32,
    ink_outline_color: Color,
    stroke_grammar: StrokeGrammar,
    outer_halo_color: Option<Color>,
    bubble_tail: BubbleTail,
    ornament: OrnamentKind,
    ornament_size: f32,
    nine_slice_safe: bool,
    body_color: Color,
    frame_outer_color: Color,
    frame_inner_color: Color,
    frame_highlight_color: Color,
    accent_glow_color: Color,
    bevel_width: f32,
    bevel_height: f32,
    bevel_profile: BevelProfile,
    is_recessed: bool,
    metallic: f32,
    roughness: f32,
    specular_strength: f32,
    rim_light_strength: f32,
    inner_ao_strength: f32,
    outer_glow_radius: f32,
    outer_glow_strength: f32,
    drop_shadow_offset: [f32; 2],
    drop_shadow_blur: f32,
    drop_shadow_opacity: f32,
    surface_kind: SurfaceKind,
    grain_strength: f32,
    gradient_top_boost: f32,
    gradient_bottom_shade: f32,
    desaturate: f32,
    invert_light: bool,
}

impl BoxStyleParams {
    /// StyleDNA v2/v3 visual-tier builder: enforces automatic visual weight attenuation on nested
    /// `Recessed`, `SectionCard`, and `HeroBanner` panels and realizes `Frameless`, `Hairline`,
    /// `FloatingPill`, `SpeechBubble`, `ToolbarStrip`, `NodeSkin`, `StrokeGrammar`, and `VisualBudget`.
    #[allow(clippy::too_many_arguments)]
    fn for_panel_tier(
        style: &StyleDNA,
        panel_style: PanelStyle,
        is_hero_root: bool,
        nine_slice_safe: bool,
        parent_bg: Color,
        rect: Rect,
        skin: Option<&NodeSkin>,
        bubble_tail: BubbleTail,
    ) -> Self {
        let mut p = Self::for_panel(style, panel_style == PanelStyle::Recessed, nine_slice_safe);
        let h = &style.hierarchy;
        let vb = &h.visual_budget;
        let grammar = style.geometry.stroke_grammar;

        // First handle the 5 specialized PanelStyle variants (they always honor their exact visual role).
        match panel_style {
            PanelStyle::Frameless => {
                p.body_color = skin.and_then(|s| s.bg_override).unwrap_or(Color::TRANSPARENT);
                p.outer_border_width = 0.0;
                p.inner_border_width = 0.0;
                p.inner_inset = 0.0;
                p.ink_outline_width = 0.0;
                p.stroke_grammar = StrokeGrammar::None;
                p.outer_halo_color = None;
                p.ornament = OrnamentKind::None;
                p.bevel_width = 1.0;
                p.bevel_height = 0.0;
                p.specular_strength = 0.0;
                p.rim_light_strength = 0.0;
                p.inner_ao_strength = 0.0;
                p.outer_glow_radius = 0.0;
                p.outer_glow_strength = 0.0;
                p.drop_shadow_opacity = 0.0;
                p.drop_shadow_blur = 0.0;
                p.grain_strength = 0.0;
                p.gradient_top_boost = 0.0;
                p.gradient_bottom_shade = 0.0;
                return p;
            }
            PanelStyle::Hairline => {
                p.body_color = skin
                    .and_then(|s| s.bg_override)
                    .unwrap_or_else(|| panel_surface_color(PanelStyle::Hairline, parent_bg, style));
                p.frame_outer_color = skin
                    .and_then(|s| s.border_override)
                    .unwrap_or(style.palette.frame_outer);
                p.frame_inner_color = p.frame_outer_color;
                p.corner_style = CornerStyle::Rounded;
                p.corner_radius = style.geometry.corner_radius.clamp(0.0, 8.0);
                p.outer_border_width = 1.0;
                p.inner_border_width = 0.0;
                p.inner_inset = 0.0;
                p.ink_outline_width = 0.0;
                p.stroke_grammar = StrokeGrammar::Hairline;
                p.outer_halo_color = None;
                p.ornament = OrnamentKind::None;
                p.bevel_width = 1.0;
                p.bevel_height = 0.0;
                p.specular_strength = 0.0;
                p.rim_light_strength = 0.0;
                p.inner_ao_strength = 0.0;
                p.outer_glow_radius = 0.0;
                p.outer_glow_strength = 0.0;
                p.drop_shadow_opacity = 0.0;
                p.drop_shadow_blur = 0.0;
                p.grain_strength *= 0.15;
                p.gradient_top_boost = 0.0;
                p.gradient_bottom_shade = 0.0;
                return p;
            }
            PanelStyle::FloatingPill => {
                p.corner_style = CornerStyle::Pill;
                p.corner_radius = rect.width.min(rect.height) * 0.48;
                p.body_color = skin
                    .and_then(|s| s.bg_override)
                    .unwrap_or_else(|| panel_surface_color(PanelStyle::FloatingPill, parent_bg, style));
                if let Some(bc) = skin.and_then(|s| s.border_override) {
                    p.frame_outer_color = bc;
                    p.frame_inner_color = bc;
                }
                p.inner_border_width = 0.0;
                p.inner_inset = 0.0;
                p.ornament = OrnamentKind::None;
                match grammar {
                    StrokeGrammar::None => {
                        p.outer_border_width = 0.0;
                        p.ink_outline_width = 0.0;
                        p.bevel_height = 0.0;
                        p.specular_strength = 0.0;
                        p.rim_light_strength = 0.0;
                        p.inner_ao_strength = 0.0;
                        p.drop_shadow_opacity = 0.0;
                    }
                    StrokeGrammar::Hairline => {
                        p.outer_border_width = 1.2;
                        p.ink_outline_width = 0.0;
                        p.bevel_height = 0.0;
                        p.specular_strength = 0.0;
                        p.rim_light_strength = 0.0;
                        p.inner_ao_strength = 0.0;
                        p.drop_shadow_opacity = 0.0;
                    }
                    StrokeGrammar::DoubleInkHalo => {
                        p.ink_outline_width = style.effective_ink_outline_width().max(2.4);
                        p.outer_border_width = p.outer_border_width.min(2.2);
                        p.outer_halo_color = vb
                            .outer_halo_color
                            .or(Some(Color::rgba(255, 255, 255, 235)));
                        p.bevel_height *= 0.45;
                        p.drop_shadow_opacity = p.drop_shadow_opacity.min(0.28);
                    }
                    StrokeGrammar::ComicWobble => {
                        p.ink_outline_width = style.effective_ink_outline_width().max(2.4);
                        p.outer_border_width = p.outer_border_width.min(2.2);
                        p.bevel_height *= 0.45;
                        p.drop_shadow_opacity = p.drop_shadow_opacity.min(0.28);
                    }
                    _ => {
                        p.outer_border_width = p.outer_border_width.clamp(1.2, 2.6);
                        p.bevel_height *= 0.55;
                        p.drop_shadow_opacity = p.drop_shadow_opacity.min(0.32);
                    }
                }
                return p;
            }
            PanelStyle::SpeechBubble => {
                p.corner_style = CornerStyle::Rounded;
                p.corner_radius = style.geometry.corner_radius.clamp(10.0, 22.0);
                p.bubble_tail = bubble_tail;
                p.body_color = skin
                    .and_then(|s| s.bg_override)
                    .unwrap_or_else(|| panel_surface_color(PanelStyle::SpeechBubble, parent_bg, style));
                if let Some(bc) = skin.and_then(|s| s.border_override) {
                    p.frame_outer_color = bc;
                    p.frame_inner_color = bc;
                }
                p.inner_border_width = 0.0;
                p.inner_inset = 0.0;
                p.ornament = OrnamentKind::None;
                match grammar {
                    StrokeGrammar::None => {
                        p.outer_border_width = 0.0;
                        p.ink_outline_width = 0.0;
                        p.bevel_height = 0.0;
                        p.specular_strength = 0.0;
                        p.rim_light_strength = 0.0;
                        p.inner_ao_strength = 0.0;
                    }
                    StrokeGrammar::Hairline => {
                        p.outer_border_width = 1.2;
                        p.ink_outline_width = 0.0;
                        p.bevel_height = 0.0;
                        p.specular_strength = 0.0;
                        p.rim_light_strength = 0.0;
                        p.inner_ao_strength = 0.0;
                        p.drop_shadow_opacity = 0.0;
                    }
                    _ => {
                        p.ink_outline_width = style.effective_ink_outline_width().max(2.4);
                        p.outer_border_width = 0.0;
                        p.bevel_height *= 0.25;
                        p.specular_strength *= 0.2;
                        p.inner_ao_strength *= 0.25;
                        p.grain_strength *= 0.25;
                        if grammar == StrokeGrammar::DoubleInkHalo {
                            p.outer_halo_color = vb
                                .outer_halo_color
                                .or(Some(Color::rgba(255, 255, 255, 235)));
                        }
                    }
                }
                return p;
            }
            PanelStyle::ToolbarStrip => {
                p.corner_style = CornerStyle::Rounded;
                p.corner_radius = 0.0;
                p.body_color = skin
                    .and_then(|s| s.bg_override)
                    .unwrap_or_else(|| panel_surface_color(PanelStyle::ToolbarStrip, parent_bg, style));
                p.frame_outer_color = skin
                    .and_then(|s| s.border_override)
                    .unwrap_or(style.palette.frame_outer);
                p.outer_border_width = 1.0;
                p.inner_border_width = 0.0;
                p.inner_inset = 0.0;
                p.ink_outline_width = 0.0;
                p.bevel_height = 0.0;
                p.specular_strength = 0.0;
                p.rim_light_strength = 0.0;
                p.inner_ao_strength = 0.0;
                p.drop_shadow_opacity = 0.0;
                p.ornament = OrnamentKind::None;
                return p;
            }
            _ => {}
        }

        if let Some(bg) = skin.and_then(|s| s.bg_override) {
            p.body_color = bg;
        }
        if let Some(bc) = skin.and_then(|s| s.border_override) {
            p.frame_outer_color = bc;
            p.frame_inner_color = bc;
        }

        if is_hero_root {
            return p;
        }

        let b_scale = h.subpanel_border_scale.clamp(0.15, 1.0);
        let ink_scale = h.subpanel_ink_scale.clamp(0.0, 1.0);
        let soft_boundary = vb.boundary <= 0.2;
        let is_flat_grammar = matches!(grammar, StrokeGrammar::None | StrokeGrammar::Hairline);

        match panel_style {
            PanelStyle::Elevated => {
                if !is_flat_grammar {
                    p.outer_border_width =
                        (style.geometry.outer_border_width * (b_scale + 0.12)).clamp(1.2, 3.0);
                    p.inner_border_width *= 0.45;
                    p.ink_outline_width = if style.has_ink_outline() {
                        style.effective_ink_outline_width() * ink_scale
                    } else {
                        0.0
                    };
                }
                p.ornament = OrnamentKind::None;
                p.outer_glow_strength = 0.0;
                p.outer_glow_radius = 0.0;
                if !h.subpanel_shadow_enabled {
                    p.drop_shadow_opacity = 0.0;
                    p.drop_shadow_blur = 0.0;
                } else {
                    p.drop_shadow_opacity *= 0.4;
                }
            }
            PanelStyle::Recessed => {
                if !is_flat_grammar {
                    p.outer_border_width =
                        (style.geometry.outer_border_width * b_scale).clamp(1.0, 2.2);
                    p.inner_border_width = (style.geometry.inner_border_width * 0.35).min(0.8);
                    p.inner_inset = (style.geometry.inner_inset * 0.4).min(1.2);
                    p.ink_outline_width = if style.has_ink_outline() {
                        style.effective_ink_outline_width() * ink_scale
                    } else {
                        0.0
                    };
                }
                p.bevel_height *= 0.45;
                p.specular_strength *= 0.25;
                p.rim_light_strength *= 0.25;
                p.inner_ao_strength *= 0.65;
                if !h.subpanel_shadow_enabled {
                    p.drop_shadow_opacity = 0.0;
                    p.drop_shadow_blur = 0.0;
                }
            }
            PanelStyle::SectionCard => {
                // Ultra-clean commercial inner card (`110905.png` / `110514.png`):
                // luminous soft interior, razor-thin hairline border, ZERO heavy ink or shadow!
                p.body_color = skin
                    .and_then(|s| s.bg_override)
                    .unwrap_or_else(|| panel_surface_color(PanelStyle::SectionCard, parent_bg, style));
                p.corner_radius = (style.geometry.corner_radius * 0.66).clamp(6.0, 14.0);
                p.outer_border_width = if grammar == StrokeGrammar::None {
                    0.0
                } else if soft_boundary {
                    0.9
                } else {
                    1.3
                };
                p.inner_border_width = 0.0;
                p.inner_inset = 0.0;
                p.ink_outline_width = 0.0;
                p.outer_halo_color = None;
                p.ornament = OrnamentKind::None;
                p.frame_outer_color = skin.and_then(|s| s.border_override).unwrap_or_else(|| {
                    if style.is_light_theme() {
                        style.palette.frame_inner.with_alpha(if soft_boundary { 95 } else { 150 })
                    } else {
                        style.palette.frame_outer.with_alpha(if soft_boundary { 68 } else { 100 })
                    }
                });
                p.frame_inner_color = p.frame_outer_color;
                p.bevel_width = if is_flat_grammar { 1.0 } else { 2.0 };
                p.bevel_height = if is_flat_grammar { 0.0 } else { 0.28 };
                p.bevel_profile = BevelProfile::Round;
                p.is_recessed = false;
                p.specular_strength = if is_flat_grammar { 0.0 } else { 0.06 };
                p.rim_light_strength = if is_flat_grammar { 0.0 } else { 0.14 };
                p.inner_ao_strength = if is_flat_grammar { 0.0 } else { 0.04 };
                p.outer_glow_radius = 0.0;
                p.outer_glow_strength = 0.0;
                p.drop_shadow_opacity = 0.0;
                p.drop_shadow_blur = 0.0;
                p.grain_strength *= if is_flat_grammar { 0.15 } else { 0.35 };
                p.gradient_top_boost *= if is_flat_grammar { 0.0 } else { 0.35 };
                p.gradient_bottom_shade *= if is_flat_grammar { 0.0 } else { 0.35 };
            }
            PanelStyle::HeroBanner => {
                // Warm focal banner card: soft tinted wash + delicate accent border, zero dark box clutter
                p.body_color = skin
                    .and_then(|s| s.bg_override)
                    .unwrap_or_else(|| panel_surface_color(PanelStyle::HeroBanner, parent_bg, style));
                p.corner_radius = (style.geometry.corner_radius * 0.72).clamp(8.0, 16.0);
                p.outer_border_width = if grammar == StrokeGrammar::None {
                    0.0
                } else if grammar == StrokeGrammar::Hairline {
                    1.2
                } else {
                    1.9
                };
                p.inner_border_width = if is_flat_grammar || soft_boundary { 0.0 } else { 0.8 };
                p.inner_inset = if is_flat_grammar || soft_boundary { 0.0 } else { 1.5 };
                p.ink_outline_width = 0.0;
                p.outer_halo_color = None;
                p.ornament = OrnamentKind::None;
                p.frame_outer_color = skin
                    .and_then(|s| s.border_override)
                    .unwrap_or_else(|| style.palette.accent_primary.with_alpha(185));
                p.frame_inner_color = style.palette.frame_highlight.with_alpha(140);
                p.bevel_width = if is_flat_grammar { 1.0 } else { 3.0 };
                p.bevel_height = if is_flat_grammar { 0.0 } else { 0.55 };
                p.specular_strength = if is_flat_grammar { 0.0 } else { 0.14 };
                p.rim_light_strength = if is_flat_grammar { 0.0 } else { 0.26 };
                p.inner_ao_strength = if is_flat_grammar { 0.0 } else { 0.08 };
                p.outer_glow_radius = 0.0;
                p.outer_glow_strength = 0.0;
                p.drop_shadow_opacity = 0.0;
                p.drop_shadow_blur = 0.0;
                p.grain_strength *= if is_flat_grammar { 0.15 } else { 0.45 };
            }
            PanelStyle::Frameless
            | PanelStyle::Hairline
            | PanelStyle::FloatingPill
            | PanelStyle::SpeechBubble
            | PanelStyle::ToolbarStrip => {}
        }

        if soft_boundary {
            p.outer_border_width = p.outer_border_width.min(1.0);
            p.inner_border_width = 0.0;
            p.inner_inset = 0.0;
        }
        p
    }

    fn for_panel(style: &StyleDNA, recessed: bool, nine_slice_safe: bool) -> Self {
        let body = if recessed {
            style.palette.bg_secondary
        } else {
            style.palette.bg_primary
        };
        let grammar = style.geometry.stroke_grammar;
        let vb = &style.hierarchy.visual_budget;
        let suppress_ornaments = style.ornaments_suppressed();

        let mut out = Self {
            corner_style: style.geometry.corner_style,
            corner_radius: if recessed {
                (style.geometry.corner_radius * 0.72).max(2.0)
            } else {
                style.geometry.corner_radius
            },
            outer_border_width: if recessed {
                (style.geometry.outer_border_width * 0.55).max(2.0)
            } else {
                style.geometry.outer_border_width
            },
            inner_border_width: if recessed {
                style.geometry.inner_border_width * 0.75
            } else {
                style.geometry.inner_border_width
            },
            inner_inset: if recessed {
                style.geometry.inner_inset * 0.6
            } else {
                style.geometry.inner_inset
            },
            ink_outline_width: if style.has_ink_outline() {
                let w = style.effective_ink_outline_width();
                if recessed { (w * 0.72).max(1.5) } else { w }
            } else {
                0.0
            },
            ink_outline_color: style.effective_ink_outline_color(),
            stroke_grammar: grammar,
            outer_halo_color: if grammar == StrokeGrammar::DoubleInkHalo && !recessed {
                vb.outer_halo_color
                    .or(Some(Color::rgba(255, 255, 255, 235)))
            } else if grammar == StrokeGrammar::ComicWobble && !recessed {
                vb.outer_halo_color
            } else {
                None
            },
            bubble_tail: BubbleTail::None,
            ornament: if recessed || suppress_ornaments {
                OrnamentKind::None
            } else {
                style.geometry.ornament
            },
            ornament_size: style.geometry.ornament_size,
            nine_slice_safe,
            body_color: body,
            frame_outer_color: if recessed {
                style.palette.frame_inner
            } else {
                style.palette.frame_outer
            },
            frame_inner_color: style.palette.frame_inner,
            frame_highlight_color: style.palette.frame_highlight,
            accent_glow_color: style.palette.accent_glow,
            bevel_width: if recessed {
                (style.lighting.bevel_width * 0.7).max(3.0)
            } else {
                style.lighting.bevel_width
            },
            bevel_height: if recessed {
                style.lighting.bevel_height * 0.75
            } else {
                style.lighting.bevel_height
            },
            bevel_profile: if recessed {
                BevelProfile::Recessed
            } else {
                style.lighting.bevel_profile
            },
            is_recessed: recessed,
            metallic: style.lighting.metallic,
            roughness: style.lighting.roughness,
            specular_strength: style.lighting.specular_strength,
            rim_light_strength: if recessed {
                style.lighting.rim_light_strength * 0.55
            } else {
                style.lighting.rim_light_strength
            },
            inner_ao_strength: if recessed {
                (style.lighting.inner_ao_strength * 1.35).min(0.95)
            } else {
                style.lighting.inner_ao_strength
            },
            outer_glow_radius: if recessed {
                0.0
            } else {
                style.lighting.outer_glow_radius
            },
            outer_glow_strength: if recessed {
                0.0
            } else {
                style.lighting.outer_glow_strength
            },
            drop_shadow_offset: if recessed {
                [0.0, 1.0]
            } else {
                style.lighting.drop_shadow_offset
            },
            drop_shadow_blur: if recessed {
                2.0
            } else {
                style.lighting.drop_shadow_blur
            },
            drop_shadow_opacity: if recessed {
                0.22
            } else {
                style.lighting.drop_shadow_opacity
            },
            surface_kind: style.surface.kind,
            grain_strength: if nine_slice_safe {
                match style.surface.kind {
                    SurfaceKind::CarbonWeave
                    | SurfaceKind::CarvedStone
                    | SurfaceKind::HammeredMetal
                    | SurfaceKind::Leather => style.surface.grain_strength * 0.24,
                    _ => style.surface.grain_strength * 0.65,
                }
            } else if recessed {
                style.surface.grain_strength * 0.55
            } else {
                style.surface.grain_strength
            },
            gradient_top_boost: style.surface.gradient_top_boost,
            gradient_bottom_shade: style.surface.gradient_bottom_shade,
            desaturate: 0.0,
            invert_light: false,
        };

        // Realize StyleDNA v3 StrokeGrammar faithfully across all panels.
        match grammar {
            StrokeGrammar::Default => {}
            StrokeGrammar::None => {
                out.outer_border_width = 0.0;
                out.inner_border_width = 0.0;
                out.inner_inset = 0.0;
                out.ink_outline_width = 0.0;
                out.ornament = OrnamentKind::None;
                out.bevel_width = 1.0;
                out.bevel_height = 0.0;
                out.specular_strength = 0.0;
                out.rim_light_strength = 0.0;
                out.inner_ao_strength = 0.0;
                out.outer_glow_radius = 0.0;
                out.outer_glow_strength = 0.0;
                out.drop_shadow_opacity = 0.0;
                out.drop_shadow_blur = 0.0;
            }
            StrokeGrammar::Hairline => {
                out.outer_border_width = style.geometry.outer_border_width.clamp(1.0, 1.5);
                out.inner_border_width = 0.0;
                out.inner_inset = 0.0;
                out.ink_outline_width = 0.0;
                out.bevel_width = 1.0;
                out.bevel_height = 0.0;
                out.specular_strength = 0.0;
                out.rim_light_strength = 0.0;
                out.inner_ao_strength = 0.0;
                out.outer_glow_radius = 0.0;
                out.outer_glow_strength = 0.0;
                out.drop_shadow_opacity = 0.0;
                out.drop_shadow_blur = 0.0;
            }
            StrokeGrammar::ComicWobble | StrokeGrammar::DoubleInkHalo => {
                out.ink_outline_width = style.effective_ink_outline_width();
                if recessed {
                    out.ink_outline_width = (out.ink_outline_width * 0.72).max(1.6);
                }
            }
            StrokeGrammar::InkBrush => {
                out.ink_outline_width = if style.geometry.ink_outline_width > 0.1 {
                    style.geometry.ink_outline_width
                } else {
                    2.2
                };
            }
            StrokeGrammar::Neon => {
                if !recessed {
                    out.outer_glow_radius = style.lighting.outer_glow_radius.max(6.0);
                    out.outer_glow_strength = style.lighting.outer_glow_strength.max(0.55);
                }
            }
        }

        if vb.boundary <= 0.2 && recessed {
            out.outer_border_width = out.outer_border_width.min(1.0);
            out.inner_border_width = 0.0;
            out.inner_inset = 0.0;
        }

        out
    }
}

struct BakedBoxBuffers {
    x0: i32,
    y0: i32,
    w: usize,
    h: usize,
    shadow: Option<Vec<[f32; 4]>>,
    base: Vec<[f32; 4]>,
    texture: Option<Vec<[f32; 4]>>,
    lighting: Option<Vec<[f32; 4]>>,
    ornament: Option<Vec<[f32; 4]>>,
}

/// Core `rayon`-parallelized SDF + Heightfield Pseudo-3D Lighting Baker.
fn bake_box_buffers(
    rect: Rect,
    params: &BoxStyleParams,
    style: &StyleDNA,
    canvas_w: u32,
    canvas_h: u32,
) -> Option<BakedBoxBuffers> {
    if rect.width < 2.0 || rect.height < 2.0 {
        return None;
    }
    let glow_pad = if params.outer_glow_strength > 0.01 {
        params.outer_glow_radius * 1.35
    } else {
        0.0
    };
    let sh_pad = params.drop_shadow_blur * 1.45
        + params.drop_shadow_offset[0]
            .abs()
            .max(params.drop_shadow_offset[1].abs());
    let tail_pad = if params.bubble_tail != BubbleTail::None {
        26.0_f32
    } else {
        0.0
    };
    let halo_pad = if params.outer_halo_color.is_some()
        || matches!(
            params.stroke_grammar,
            StrokeGrammar::ComicWobble | StrokeGrammar::DoubleInkHalo
        )
    {
        12.0_f32
    } else {
        0.0
    };
    let pad = glow_pad.max(sh_pad).max(tail_pad).max(halo_pad).max(4.0).ceil();

    let x0 = ((rect.x - pad).floor() as i32).max(0);
    let y0 = ((rect.y - pad).floor() as i32).max(0);
    let x1 = ((rect.right() + pad).ceil() as i32).min(canvas_w as i32);
    let y1 = ((rect.bottom() + pad).ceil() as i32).min(canvas_h as i32);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }

    let w = (x1 - x0) as usize;
    let h = (y1 - y0) as usize;
    let cx = rect.center_x();
    let cy = rect.center_y();
    let hx = rect.width * 0.5;
    let hy = rect.height * 0.5;

    let mut surf_mat = style.surface.clone();
    surf_mat.kind = params.surface_kind;
    surf_mat.grain_strength = params.grain_strength;

    let is_flat_box = matches!(
        params.stroke_grammar,
        StrokeGrammar::None | StrokeGrammar::Hairline
    ) || (params.bevel_height <= 0.001
        && params.specular_strength <= 0.001
        && params.rim_light_strength <= 0.001
        && params.inner_ao_strength <= 0.001);
    let use_wobble = !params.nine_slice_safe
        && matches!(
            params.stroke_grammar,
            StrokeGrammar::ComicWobble | StrokeGrammar::DoubleInkHalo
        );

    // Pass 1 (parallel): compute SDF, micro-surface, ornament mask, and unified continuous heightfield.
    #[derive(Clone, Copy, Default)]
    struct FieldCell {
        sd: f32,
        height: f32,
        albedo_delta: f32,
        roughness_delta: f32,
        sheen_boost: f32,
        orn_metal: f32,
        orn_height: f32,
        orn_glow: f32,
        orn_ao: f32,
    }

    let mut field = vec![FieldCell::default(); w * h];
    field
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(ly, row)| {
            let py_world = (y0 + ly as i32) as f32 + 0.5;
            let py = py_world - cy;
            let v = ((py_world - rect.y) / rect.height).clamp(0.0, 1.0);
            for (lx, cell) in row.iter_mut().enumerate() {
                let px_world = (x0 + lx as i32) as f32 + 0.5;
                let px = px_world - cx;
                let u = ((px_world - rect.x) / rect.width).clamp(0.0, 1.0);
                let mut sd = if params.bubble_tail != BubbleTail::None {
                    sd_speech_bubble(
                        px,
                        py,
                        hx,
                        hy,
                        params.corner_style,
                        params.corner_radius,
                        params.bubble_tail,
                    )
                } else {
                    sd_ui_shape(px, py, hx, hy, params.corner_style, params.corner_radius)
                };
                if use_wobble && sd.abs() < 12.0 {
                    sd += comic_wobble_delta(px, py, style.surface.seed);
                }
                let d_in = (-sd).max(0.0);

                let surf = if sd < 3.0 && params.grain_strength > 0.002 {
                    sample_surface(&surf_mat, px_world, py_world, u, v)
                } else {
                    Default::default()
                };

                let orn = if params.ornament != OrnamentKind::None && sd < 8.0 {
                    eval_ornament(
                        px,
                        py,
                        hx,
                        hy,
                        params.ornament,
                        params.ornament_size,
                        params.outer_border_width + params.ink_outline_width,
                        params.nine_slice_safe,
                    )
                } else {
                    Default::default()
                };

                let d_paint = (d_in - params.ink_outline_width).max(0.0);
                let bevel_h = if !is_flat_box && sd < 2.0 {
                    eval_bevel_height(
                        d_paint,
                        params.bevel_width,
                        params.outer_border_width,
                        params.inner_inset,
                        params.bevel_profile,
                        params.is_recessed,
                    )
                } else {
                    0.0
                };

                // Blend sculpted ornament height cleanly on top of bevel heightfield.
                let combined_h = (bevel_h + surf.height_bump * 0.16)
                    * (1.0 - orn.metal_alpha * 0.5)
                    + orn.height * orn.metal_alpha * 0.85;

                *cell = FieldCell {
                    sd,
                    height: combined_h,
                    albedo_delta: surf.albedo_delta,
                    roughness_delta: surf.roughness_delta,
                    sheen_boost: surf.sheen_boost,
                    orn_metal: orn.metal_alpha,
                    orn_height: orn.height,
                    orn_glow: orn.glow_alpha,
                    orn_ao: orn.socket_ao,
                };
            }
        });

    // Light vector from azimuth & elevation (azimuth -135° = top-left!).
    let az = style.lighting.light_azimuth_deg.to_radians();
    let el = style.lighting.light_elevation_deg.clamp(10.0, 85.0).to_radians();
    let mut lx_dir = az.cos() * el.cos();
    let mut ly_dir = az.sin() * el.cos();
    let lz_dir = el.sin();
    if params.invert_light {
        lx_dir = -lx_dir;
        ly_dir = -ly_dir;
    }
    let l_len = (lx_dir * lx_dir + ly_dir * ly_dir + lz_dir * lz_dir).sqrt().max(1e-5);
    let light = [lx_dir / l_len, ly_dir / l_len, lz_dir / l_len];

    // Secondary bounce light from opposite edge for rich metallic form.
    let bounce_raw = [-light[0], -light[1], (light[2] * 0.7).max(0.25)];
    let b_len = (bounce_raw[0].powi(2) + bounce_raw[1].powi(2) + bounce_raw[2].powi(2))
        .sqrt()
        .max(1e-5);
    let bounce = [
        bounce_raw[0] / b_len,
        bounce_raw[1] / b_len,
        bounce_raw[2] / b_len,
    ];

    // Half-vector H = normalize(L + V) with V = (0, 0, 1).
    let hx_v = light[0];
    let hy_v = light[1];
    let hz_v = light[2] + 1.0;
    let h_len = (hx_v * hx_v + hy_v * hy_v + hz_v * hz_v).sqrt().max(1e-5);
    let half_v = [hx_v / h_len, hy_v / h_len, hz_v / h_len];

    let body_rgba = params.body_color.to_rgba_f32();
    let frame_outer_rgb = params.frame_outer_color.to_rgb_f32();
    let frame_inner_rgb = params.frame_inner_color.to_rgb_f32();
    let frame_hi_rgb = params.frame_highlight_color.to_rgb_f32();
    let ink_rgb = params.ink_outline_color.to_rgb_f32();
    let glow_rgb = params.accent_glow_color.to_rgb_f32();
    let shadow_rgb = style.palette.shadow_color.to_rgb_f32();
    let height_scale = (params.bevel_height * 0.55).clamp(0.4, 8.0);
    let has_ink = params.ink_outline_width > 0.1;
    let accent_gold_rgb = style.palette.accent_primary.to_rgb_f32();
    let outer_halo_rgba = if !params.nine_slice_safe {
        params.outer_halo_color.map(Color::to_rgba_f32)
    } else {
        None
    };

    let need_shadow = params.drop_shadow_opacity > 0.004
        || (params.outer_glow_strength > 0.004 && params.outer_glow_radius > 0.5);
    let need_tex = params.grain_strength > 0.002;
    let need_lit = !is_flat_box;
    let need_orn = params.ornament != OrnamentKind::None;

    let mut shadow_buf = need_shadow.then(|| vec![[0.0_f32; 4]; w * h]);
    let mut base_buf = vec![[0.0_f32; 4]; w * h];
    let mut tex_buf = need_tex.then(|| vec![[0.0_f32; 4]; w * h]);
    let mut lit_buf = need_lit.then(|| vec![[0.0_f32; 4]; w * h]);
    let mut orn_buf = need_orn.then(|| vec![[0.0_f32; 4]; w * h]);

    // Build optional per-row slices so skipped buffers incur zero pixel allocation
    // while keeping `rayon` parallel iteration 100% safe.
    let mut sh_rows: Vec<Option<&mut [[f32; 4]]>> = match shadow_buf.as_mut() {
        Some(buf) => buf.chunks_mut(w).map(Some).collect(),
        None => (0..h).map(|_| None).collect(),
    };
    let mut tx_rows: Vec<Option<&mut [[f32; 4]]>> = match tex_buf.as_mut() {
        Some(buf) => buf.chunks_mut(w).map(Some).collect(),
        None => (0..h).map(|_| None).collect(),
    };
    let mut lt_rows: Vec<Option<&mut [[f32; 4]]>> = match lit_buf.as_mut() {
        Some(buf) => buf.chunks_mut(w).map(Some).collect(),
        None => (0..h).map(|_| None).collect(),
    };
    let mut or_rows: Vec<Option<&mut [[f32; 4]]>> = match orn_buf.as_mut() {
        Some(buf) => buf.chunks_mut(w).map(Some).collect(),
        None => (0..h).map(|_| None).collect(),
    };

    // Pass 2 (parallel): shade drop shadow, base gradient, micro-texture, 3D bevel normals + GGX + rim + AO, and ornaments!
    base_buf
        .par_chunks_mut(w)
        .zip(sh_rows.par_iter_mut())
        .zip(tx_rows.par_iter_mut())
        .zip(lt_rows.par_iter_mut())
        .zip(or_rows.par_iter_mut())
        .enumerate()
        .for_each(|(ly, ((((ba_row, sh_row), tx_row), lt_row), or_row))| {
            let py_world = (y0 + ly as i32) as f32 + 0.5;
            let py = py_world - cy;
            let v = ((py_world - rect.y) / rect.height).clamp(0.0, 1.0);
            let ym = ly.saturating_sub(1);
            let yp = (ly + 1).min(h - 1);

            for lx in 0..w {
                let idx = ly * w + lx;
                let cell = field[idx];
                let px_world = (x0 + lx as i32) as f32 + 0.5;
                let px = px_world - cx;
                let u = ((px_world - rect.x) / rect.width).clamp(0.0, 1.0);

                // --- Layer 01: Drop Shadow + Outer Glow ---
                if let Some(sh_row_mut) = sh_row.as_deref_mut() {
                    let mut sh_px = [0.0_f32; 4];
                    if params.drop_shadow_opacity > 0.004 {
                        let sd_sh = if params.bubble_tail != BubbleTail::None {
                            sd_speech_bubble(
                                px - params.drop_shadow_offset[0],
                                py - params.drop_shadow_offset[1],
                                hx,
                                hy,
                                params.corner_style,
                                params.corner_radius,
                                params.bubble_tail,
                            )
                        } else {
                            sd_ui_shape(
                                px - params.drop_shadow_offset[0],
                                py - params.drop_shadow_offset[1],
                                hx,
                                hy,
                                params.corner_style,
                                params.corner_radius,
                            )
                        };
                        let blur = params.drop_shadow_blur.max(1.0);
                        let fall = if sd_sh <= 0.0 {
                            1.0
                        } else {
                            (-(sd_sh / (blur * 0.65)).powi(2)).exp()
                        };
                        let sa = (fall * params.drop_shadow_opacity).clamp(0.0, 1.0);
                        if sa > 0.003 {
                            sh_px = [shadow_rgb[0], shadow_rgb[1], shadow_rgb[2], sa];
                        }
                    }
                    let glow_sd_gate = if has_ink { 0.0 } else { -1.0 };
                    if params.outer_glow_strength > 0.004
                        && params.outer_glow_radius > 0.5
                        && cell.sd > glow_sd_gate
                    {
                        let g_fall = (-(cell.sd.max(0.0) / (params.outer_glow_radius * 0.55)).powi(2)).exp();
                        let ga = (g_fall * params.outer_glow_strength * 0.72).clamp(0.0, 1.0);
                        if ga > 0.003 {
                            sh_px = blend_over([glow_rgb[0], glow_rgb[1], glow_rgb[2], ga], sh_px);
                        }
                    }
                    sh_row_mut[lx] = sh_px;
                }

                // Crisp offset outer comic sketch halo (DoubleInkHalo / ComicWobble with outer_halo_color)
                let mut halo_px = [0.0_f32; 4];
                if let Some(h_rgba) = outer_halo_rgba
                    && cell.sd > 0.6
                    && cell.sd < 9.0
                {
                    let perim = py.atan2(px) * (hx + hy) * 0.5;
                    // Expressive long comic ink strokes punctuated by tiny crisp hand-drawn sketch gaps!
                    let dash_wave = (perim * 0.072).sin() * (perim * 0.029 + 1.15).cos();
                    let dash_mask = ((dash_wave + 0.76) * 3.8).clamp(0.0, 1.0);
                    let d_halo = (cell.sd - 3.6).abs() - 0.95;
                    let halo_a = (coverage(d_halo) * dash_mask * h_rgba[3]).clamp(0.0, 1.0);
                    if halo_a > 0.004 {
                        halo_px = [h_rgba[0], h_rgba[1], h_rgba[2], halo_a];
                    }
                }

                let cov = coverage(cell.sd);
                if cov <= 0.001 && cell.orn_metal <= 0.001 && cell.orn_glow <= 0.001 {
                    if halo_px[3] > 0.004 {
                        ba_row[lx] = halo_px;
                    }
                    continue;
                }

                // --- Analytic Surface Normal from Heightfield ---
                let (ndotl, ndotb, ndoth) = if need_lit || need_orn {
                    let xm = lx.saturating_sub(1);
                    let xp = (lx + 1).min(w - 1);
                    let dhdx = (field[ly * w + xp].height - field[ly * w + xm].height) * 0.5;
                    let dhdy = (field[yp * w + lx].height - field[ym * w + lx].height) * 0.5;
                    let nx_raw = -dhdx * height_scale;
                    let ny_raw = -dhdy * height_scale;
                    let n_len = (nx_raw * nx_raw + ny_raw * ny_raw + 1.0).sqrt();
                    let normal = [nx_raw / n_len, ny_raw / n_len, 1.0 / n_len];

                    (
                        (normal[0] * light[0] + normal[1] * light[1] + normal[2] * light[2]).clamp(0.0, 1.0),
                        (normal[0] * bounce[0] + normal[1] * bounce[1] + normal[2] * bounce[2]).clamp(0.0, 1.0),
                        (normal[0] * half_v[0] + normal[1] * half_v[1] + normal[2] * half_v[2]).clamp(0.0, 1.0),
                    )
                } else {
                    (light[2], bounce[2], half_v[2])
                };

                if cov > 0.001 {
                    let d_in = (-cell.sd).max(0.0);
                    let ink_w = if params.stroke_grammar == StrokeGrammar::InkBrush && has_ink {
                        let brush_mod =
                            0.84 + 0.34 * ((px * 0.038).cos() * (py * 0.038).sin()).abs();
                        params.ink_outline_width * brush_mod
                    } else {
                        params.ink_outline_width
                    };
                    let ink_mask = if has_ink {
                        (1.0 - (d_in - ink_w).clamp(0.0, 1.0)).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let d_paint = (d_in - ink_w).max(0.0);
                    let bw = params.outer_border_width;
                    let inset_end = bw + params.inner_inset;
                    let inner_trim_end = inset_end + params.inner_border_width;

                    // Smooth anti-aliased zone masks: ink contour | outer painted/metallic frame | recessed groove | inner trim hairline | body
                    let outer_frame_mask = if bw > 0.4 {
                        ((1.0 - (d_paint - bw).clamp(0.0, 1.0)).clamp(0.0, 1.0)) * (1.0 - ink_mask)
                    } else {
                        0.0
                    };
                    let inner_trim_mask = if params.inner_border_width > 0.3 {
                        let d_trim = (d_paint - (inset_end + params.inner_border_width * 0.5)).abs()
                            - params.inner_border_width * 0.5;
                        coverage(d_trim) * (1.0 - ink_mask)
                    } else {
                        0.0
                    };
                    let groove_mask = if params.inner_inset > 0.5 && bw > 0.4 {
                        let d_g = (d_paint - (bw + params.inner_inset * 0.5)).abs()
                            - params.inner_inset * 0.45;
                        coverage(d_g) * (1.0 - outer_frame_mask) * (1.0 - ink_mask)
                    } else {
                        0.0
                    };

                    // Vertical tone shaping (warm light lift at top, grounded shade at bottom)
                    let grad_lift = (1.0 - v) * params.gradient_top_boost - v * params.gradient_bottom_shade;
                    // Subtle center radial glow (disabled on 9-slice or flat/hairline styles to stay razor-clean!)
                    let radial = if params.nine_slice_safe || is_flat_box {
                        0.0
                    } else {
                        let rx = (u - 0.5) * 1.6;
                        let ry = (v - 0.35) * 1.5;
                        (1.0 - (rx * rx + ry * ry).min(1.0)) * 0.045
                    };

                    let mut base_rgb = [
                        (body_rgba[0] * (1.0 + grad_lift + radial)).clamp(0.0, 1.0),
                        (body_rgba[1] * (1.0 + grad_lift + radial)).clamp(0.0, 1.0),
                        (body_rgba[2] * (1.0 + grad_lift + radial)).clamp(0.0, 1.0),
                    ];
                    let base_alpha = (body_rgba[3] * cov).clamp(0.0, 1.0);

                    // Blend outer frame & inner trim base colors cleanly into Layer 02.
                    if groove_mask > 0.01 {
                        let groove_col = if has_ink {
                            // Subtle warm cream-ivory silk highlight groove between celadon frame and rice paper
                            [
                                lerp(frame_hi_rgb[0], base_rgb[0], 0.25),
                                lerp(frame_hi_rgb[1], base_rgb[1], 0.25),
                                lerp(frame_hi_rgb[2], base_rgb[2], 0.25),
                            ]
                        } else {
                            [
                                frame_inner_rgb[0] * 0.38,
                                frame_inner_rgb[1] * 0.38,
                                frame_inner_rgb[2] * 0.38,
                            ]
                        };
                        for c in 0..3 {
                            base_rgb[c] = lerp(base_rgb[c], groove_col[c], groove_mask);
                        }
                    }
                    if inner_trim_mask > 0.01 {
                        for c in 0..3 {
                            base_rgb[c] = lerp(base_rgb[c], frame_inner_rgb[c], inner_trim_mask);
                        }
                    }
                    if outer_frame_mask > 0.01 {
                        // Subtle watercolor vertical gradient across painted frame (flat 1.0 for Hairline!)
                        let f_grad = if params.stroke_grammar == StrokeGrammar::Hairline {
                            1.0
                        } else if has_ink {
                            // Reference Image 3 celadon plaque feel: deep bamboo top lifting gently toward pale celadon bottom
                            1.0 + (v - 0.42) * 0.24
                        } else {
                            1.0 + (0.5 - v) * 0.14
                        };
                        for c in 0..3 {
                            base_rgb[c] = lerp(
                                base_rgb[c],
                                (frame_outer_rgb[c] * f_grad).clamp(0.0, 1.0),
                                outer_frame_mask,
                            );
                        }
                    }
                    if params.stroke_grammar == StrokeGrammar::Neon && d_in < 2.2 {
                        let neon_rim = (1.0 - (d_in / 2.2)).clamp(0.0, 1.0);
                        for c in 0..3 {
                            base_rgb[c] = lerp(base_rgb[c], glow_rgb[c], neon_rim * 0.88);
                        }
                    }
                    if ink_mask > 0.01 {
                        for c in 0..3 {
                            base_rgb[c] = lerp(base_rgb[c], ink_rgb[c], ink_mask);
                        }
                    }

                    // Keep outer frame & ink contour crisp and opaque even on translucent styles.
                    let rim_solid = outer_frame_mask.max(ink_mask);
                    let eff_alpha = if rim_solid > 0.25 {
                        (lerp(body_rgba[3], body_rgba[3].max(0.95), rim_solid) * cov).clamp(0.0, 1.0)
                    } else {
                        base_alpha
                    };

                    if params.desaturate > 0.01 {
                        base_rgb = desaturate_rgb(base_rgb, params.desaturate);
                    }
                    let fg_px = [base_rgb[0], base_rgb[1], base_rgb[2], eff_alpha];
                    ba_row[lx] = if halo_px[3] > 0.004 {
                        blend_over(fg_px, halo_px)
                    } else {
                        fg_px
                    };

                    // --- Layer 03: Procedural Micro-Texture ---
                    let tex_rgb = if let Some(tx_row_mut) = tx_row.as_deref_mut() {
                        let tex_scale = if ink_mask > 0.5 || params.grain_strength <= 0.002 {
                            0.0
                        } else if outer_frame_mask > 0.5 {
                            0.55
                        } else {
                            1.0
                        };
                        let delta = cell.albedo_delta * tex_scale * (1.0 - ink_mask);
                        let mut tr = [
                            (base_rgb[0] + delta).clamp(0.0, 1.0),
                            (base_rgb[1] + delta).clamp(0.0, 1.0),
                            (base_rgb[2] + delta).clamp(0.0, 1.0),
                        ];
                        // Add frosted glass translucent sheen tint cleanly onto texture layer
                        if cell.sheen_boost > 0.005 {
                            let s = cell.sheen_boost * (1.0 - outer_frame_mask * 0.65) * (1.0 - ink_mask);
                            for c in 0..3 {
                                tr[c] = (tr[c] + frame_hi_rgb[c] * s * 0.45).clamp(0.0, 1.0);
                            }
                        }
                        tx_row_mut[lx] = solve_over_delta(base_rgb, tr, cov);
                        tr
                    } else {
                        base_rgb
                    };

                    // --- Layer 04: Pseudo-3D Bevel Normals + GGX Specular + Rim + Inner AO ---
                    if let Some(lt_row_mut) = lt_row.as_deref_mut() {
                        let is_metal_zone = outer_frame_mask.max(inner_trim_mask * 0.8);
                        let metal = (params.metallic * lerp(0.28, 1.0, is_metal_zone)).clamp(0.0, 1.0);
                        let rough = (params.roughness + cell.roughness_delta).clamp(0.06, 0.96);

                        // GGX microfacet specular lobe
                        let a2 = (rough * rough).max(0.004);
                        let denom_ggx = (ndoth * ndoth * (a2 - 1.0) + 1.0).max(1e-4);
                        let ggx = (a2 / (std::f32::consts::PI * denom_ggx * denom_ggx)).min(6.0);
                        let spec_intensity = (ggx * 0.24 * params.specular_strength * (0.45 + 0.85 * is_metal_zone))
                            .clamp(0.0, 1.6);

                        // Specular tint: metals tint toward highlight color; dielectrics stay crisp white/pearl.
                        let spec_col = [
                            lerp(1.0, frame_hi_rgb[0], metal * 0.72),
                            lerp(1.0, frame_hi_rgb[1], metal * 0.72),
                            lerp(1.0, frame_hi_rgb[2], metal * 0.72),
                        ];

                        // Directional diffuse shading relative to neutral flat surface normal (0, 0, 1) -> ndotl0 = light[2].
                        let diffuse_delta = (ndotl - light[2]) * (0.68 + 0.45 * is_metal_zone)
                            + ndotb * 0.14 * is_metal_zone;

                        // Crisp 1.5px catch-light rim on outer bevel ridge and inner trim edge
                        let outer_ridge = (1.0 - ((d_paint - (bw * 0.45).max(1.2)).abs() / 1.8).clamp(0.0, 1.0)).powi(2);
                        let inner_ridge = if params.inner_border_width > 0.3 {
                            (1.0 - ((d_paint - (inset_end + 0.8)).abs() / 1.5).clamp(0.0, 1.0)).powi(2)
                        } else {
                            0.0
                        };
                        let top_left_facing = ((-px / hx.max(1.0)) * light[0] + (-py / hy.max(1.0)) * light[1])
                            .mul_add(0.45, 0.55)
                            .clamp(0.15, 1.0);
                        let rim = (outer_ridge * 0.95 + inner_ridge * 0.72)
                            * params.rim_light_strength
                            * (0.35 + 0.65 * ndotl)
                            * top_left_facing;

                        // Extra clean cream-silk top inner edge highlight for hand-inked Q-version cel-shading!
                        let ink_inner_silk = if has_ink && !params.is_recessed && !params.invert_light {
                            let near_top_rim = (1.0 - ((d_paint - 1.0).abs() / 1.8).clamp(0.0, 1.0)).powi(2);
                            let top_bias = (1.0 - v * 2.2).clamp(0.0, 1.0);
                            near_top_rim * top_bias * 0.42
                        } else {
                            0.0
                        };

                        // Inner cavity AO cast by raised frame & inner trim onto interior surface
                        let inner_ao = if d_paint > inner_trim_end && params.inner_ao_strength > 0.01 {
                            let dist_inside = d_paint - inner_trim_end;
                            let ao_span = (params.bevel_width * 1.4 + 6.0).max(8.0);
                            let decay = (1.0 - (dist_inside / ao_span).clamp(0.0, 1.0)).powf(2.1);
                            let cast_bias = if params.is_recessed { 1.15 } else { 0.85 };
                            (decay * params.inner_ao_strength * 0.58 * cast_bias).clamp(0.0, 0.72)
                        } else {
                            0.0
                        };

                        // Pressed button top-edge inner shadow for tactile depressed feel
                        let pressed_shadow = if params.invert_light && d_paint < 10.0 && py < 0.0 {
                            (1.0 - d_paint / 10.0) * 0.32
                        } else {
                            0.0
                        };

                        let paint_weight = 1.0 - ink_mask;
                        let total_ao = (1.0 - (inner_ao + cell.orn_ao * 0.55 + pressed_shadow) * paint_weight)
                            .clamp(0.22, 1.0);
                        let mut lit_rgb = [0.0_f32; 3];
                        for c in 0..3 {
                            let base_lit = tex_rgb[c] * (1.0 + diffuse_delta * paint_weight) * total_ao;
                            let added = (spec_col[c] * spec_intensity
                                + frame_hi_rgb[c] * (rim * 0.62 + ink_inner_silk))
                                * paint_weight;
                            lit_rgb[c] = (base_lit + added).clamp(0.0, 1.0);
                        }
                        if params.desaturate > 0.01 {
                            lit_rgb = desaturate_rgb(lit_rgb, params.desaturate);
                        }
                        lt_row_mut[lx] = solve_over_delta(tex_rgb, lit_rgb, cov);
                    }
                } else if halo_px[3] > 0.004 {
                    ba_row[lx] = halo_px;
                }

                // --- Layer 05: Sculpted 3D Architectural Ornaments ---
                if let Some(or_row_mut) = or_row.as_deref_mut() {
                    let has_ink_socket = has_ink && cell.orn_ao > 0.02;
                    if cell.orn_metal > 0.002 || cell.orn_glow > 0.002 || has_ink_socket {
                        let mut orn_px = [0.0_f32; 4];
                        if has_ink_socket {
                            // Crisp warm hand-inked outline around Ruyi cloud scrollwork!
                            orn_px = [ink_rgb[0], ink_rgb[1], ink_rgb[2], (cell.orn_ao * 0.92).clamp(0.0, 1.0)];
                        }
                        if cell.orn_metal > 0.002 {
                            let orn_base = if params.ornament == OrnamentKind::RuyiClouds && has_ink {
                                // Imperial gold Ruyi cloud brackets pop vividly against celadon frame & rice paper!
                                accent_gold_rgb
                            } else if params.ornament == OrnamentKind::InkCrossCorners {
                                ink_rgb
                            } else if params.ornament == OrnamentKind::EmeraldFiligree {
                                frame_inner_rgb
                            } else {
                                frame_outer_rgb
                            };
                            let shade = if has_ink || params.ornament == OrnamentKind::InkCrossCorners {
                                (0.84 + ndotl * 0.32 + ndotb * 0.08).clamp(0.68, 1.22)
                            } else {
                                (0.58 + ndotl * 0.65 + ndotb * 0.16).clamp(0.35, 1.45)
                            };
                            let spec = ndoth.powf(28.0) * params.specular_strength * (if has_ink { 0.45 } else { 0.85 });
                            let mut rgb = [
                                (orn_base[0] * shade + frame_hi_rgb[0] * (spec + cell.orn_height * 0.22)).clamp(0.0, 1.0),
                                (orn_base[1] * shade + frame_hi_rgb[1] * (spec + cell.orn_height * 0.22)).clamp(0.0, 1.0),
                                (orn_base[2] * shade + frame_hi_rgb[2] * (spec + cell.orn_height * 0.22)).clamp(0.0, 1.0),
                            ];
                            if params.desaturate > 0.01 {
                                rgb = desaturate_rgb(rgb, params.desaturate);
                            }
                            orn_px = blend_over([rgb[0], rgb[1], rgb[2], cell.orn_metal.clamp(0.0, 1.0)], orn_px);
                        }
                        if cell.orn_glow > 0.002 {
                            let g = cell.orn_glow.clamp(0.0, 1.0);
                            let mut g_rgb = if params.ornament == OrnamentKind::InkCrossCorners {
                                style.palette.danger.to_rgb_f32()
                            } else if params.ornament == OrnamentKind::RuyiClouds && has_ink {
                                // Jade-ivory highlight pearl inside the Ruyi cloud curl
                                [
                                    lerp(frame_outer_rgb[0], 1.0, 0.38),
                                    lerp(frame_outer_rgb[1], 1.0, 0.44),
                                    lerp(frame_outer_rgb[2], 1.0, 0.36),
                                ]
                            } else {
                                let core = (g - 0.55).max(0.0) / 0.45;
                                [
                                    lerp(glow_rgb[0], 1.0, core * 0.58),
                                    lerp(glow_rgb[1], 1.0, core * 0.58),
                                    lerp(glow_rgb[2], 1.0, core * 0.58),
                                ]
                            };
                            if params.desaturate > 0.01 {
                                g_rgb = desaturate_rgb(g_rgb, params.desaturate);
                            }
                            orn_px = blend_over([g_rgb[0], g_rgb[1], g_rgb[2], g], orn_px);
                        }
                        or_row_mut[lx] = orn_px;
                    }
                }
            }
        });

    drop(sh_rows);
    drop(tx_rows);
    drop(lt_rows);
    drop(or_rows);

    Some(BakedBoxBuffers {
        x0,
        y0,
        w,
        h,
        shadow: shadow_buf,
        base: base_buf,
        texture: tex_buf,
        lighting: lit_buf,
        ornament: orn_buf,
    })
}

fn bake_sculpted_box_separated(
    rect: Rect,
    params: &BoxStyleParams,
    style: &StyleDNA,
    stack: &mut LayerStack,
) {
    let Some(baked) = bake_box_buffers(
        rect,
        params,
        style,
        stack.base_surface.width,
        stack.base_surface.height,
    ) else {
        return;
    };
    if let Some(ref shadow) = baked.shadow {
        blit_local(shadow, baked.x0, baked.y0, baked.w, baked.h, &mut stack.drop_shadow);
    }
    blit_local(&baked.base, baked.x0, baked.y0, baked.w, baked.h, &mut stack.base_surface);
    if let Some(ref texture) = baked.texture {
        blit_local(texture, baked.x0, baked.y0, baked.w, baked.h, &mut stack.micro_texture);
    }
    if let Some(ref lighting) = baked.lighting {
        blit_local(lighting, baked.x0, baked.y0, baked.w, baked.h, &mut stack.bevel_lighting);
    }
    if let Some(ref ornament) = baked.ornament {
        blit_local(ornament, baked.x0, baked.y0, baked.w, baked.h, &mut stack.ornaments);
    }
}

fn bake_sculpted_box_into_overlay(
    rect: Rect,
    params: &BoxStyleParams,
    style: &StyleDNA,
    overlay: &mut LayerBuffer,
) {
    let Some(baked) = bake_box_buffers(rect, params, style, overlay.width, overlay.height) else {
        return;
    };
    if let Some(ref shadow) = baked.shadow {
        blit_local(shadow, baked.x0, baked.y0, baked.w, baked.h, overlay);
    }
    blit_local(&baked.base, baked.x0, baked.y0, baked.w, baked.h, overlay);
    if let Some(ref texture) = baked.texture {
        blit_local(texture, baked.x0, baked.y0, baked.w, baked.h, overlay);
    }
    if let Some(ref lighting) = baked.lighting {
        blit_local(lighting, baked.x0, baked.y0, baked.w, baked.h, overlay);
    }
    if let Some(ref ornament) = baked.ornament {
        blit_local(ornament, baked.x0, baked.y0, baked.w, baked.h, overlay);
    }
}

fn blit_local(src: &[[f32; 4]], x0: i32, y0: i32, w: usize, h: usize, dst: &mut LayerBuffer) {
    for ly in 0..h {
        let dy = (y0 + ly as i32) as u32;
        if dy >= dst.height {
            continue;
        }
        let d_row = (dy * dst.width) as usize;
        let s_row = ly * w;
        for lx in 0..w {
            let dx = (x0 + lx as i32) as u32;
            if dx >= dst.width {
                continue;
            }
            let s = src[s_row + lx];
            if s[3] > 1e-6 {
                let di = d_row + dx as usize;
                dst.pixels[di] = blend_over(s, dst.pixels[di]);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_panel_title_banner(
    panel_rect: Rect,
    title: &str,
    panel_bg: Color,
    style: &StyleDNA,
    fonts: &FontEngine,
    is_root: bool,
    preview_scale: f32,
    stack: &mut LayerStack,
) {
    let ps = preview_scale.clamp(0.25, 3.0);
    let frame_pad = (style.geometry.ink_outline_width
        + style.geometry.outer_border_width
        + style.geometry.inner_inset
        + 2.0 * ps)
        .max(6.0 * ps);
    let bar_h = panel_title_bar_height(style);
    let bar_rect = Rect::new(
        panel_rect.x + frame_pad,
        panel_rect.y + frame_pad,
        (panel_rect.width - frame_pad * 2.0).max(20.0 * ps),
        bar_h - 6.0 * ps,
    );

    let v2_res = if style.uses_color_policy_v2() {
        Some(effective_title_style_v2_scaled(panel_bg, style, ps))
    } else {
        None
    };
    let (header_bg, title_fg) = if let Some(ref res_v2) = v2_res {
        (res_v2.fill_mid, res_v2.text_fg)
    } else {
        effective_title_colors(panel_bg, style)
    };

    if matches!(
        style.geometry.stroke_grammar,
        StrokeGrammar::None | StrokeGrammar::Hairline
    ) || style.ornaments_suppressed()
    {
        let target = if is_root {
            &mut stack.ornaments
        } else {
            &mut stack.components_overlay
        };
        let rule_col = style.palette.frame_outer.with_alpha(150).to_rgba_f32();
        let x0 = (bar_rect.x.floor() as i32).max(0) as u32;
        let x1 = (bar_rect.right().ceil() as i32).min(target.width as i32) as u32;
        let rule_y = (bar_rect.bottom() - 1.0).round().max(0.0) as u32;
        if rule_y < target.height && style.geometry.stroke_grammar != StrokeGrammar::None {
            for x in x0..x1 {
                target.blend_over_px(x, rule_y, rule_col);
            }
        }
        draw_styled_text_role(
            &mut stack.typography,
            fonts,
            title,
            bar_rect.inset(1.0, 8.0, 2.0, 8.0),
            style.typography.title_size,
            style.palette.text_primary,
            TextAlign::Left,
            style,
            true,
        );
        return;
    }

    if style.is_light_theme() {
        // Sculpted Chinese Xianxia bamboo-jade scroll plaque with imperial gold trim & warm ink outline!
        let plaque_w = (bar_rect.width * 0.56)
            .max(fonts.measure_line_with_role(title, style.typography.title_size, true).width + 92.0)
            .min(bar_rect.width - 16.0);
        let plaque_h = (bar_rect.height - 2.0).max(34.0);
        let plaque_rect = Rect::new(
            bar_rect.center_x() - plaque_w * 0.5,
            bar_rect.y + 1.0,
            plaque_w,
            plaque_h,
        );

        let target = if is_root {
            &mut stack.ornaments
        } else {
            &mut stack.components_overlay
        };

        // Subtle flanking antique gold brush rules extending left & right from the scroll plaque
        let gold_rgb = style.palette.frame_inner.to_rgb_f32();
        let line_y = plaque_rect.center_y();
        let x0 = (bar_rect.x + 20.0).max(0.0) as u32;
        let x1 = (bar_rect.right() - 20.0).min(target.width as f32) as u32;
        let py0 = (line_y - 2.0).max(0.0) as u32;
        let py1 = (line_y + 3.0).min(target.height as f32) as u32;
        for y in py0..py1 {
            let dy = (y as f32 + 0.5 - line_y).abs();
            for x in x0..x1 {
                let xf = x as f32 + 0.5;
                if xf > plaque_rect.x - 4.0 && xf < plaque_rect.right() + 4.0 {
                    continue;
                }
                let u = ((xf - bar_rect.x) / bar_rect.width.max(1.0)).clamp(0.0, 1.0);
                let edge_fade = (1.0 - ((u - 0.5).abs() * 2.0).powf(2.0)).clamp(0.0, 1.0);
                if dy < 1.3 {
                    let a = (1.0 - dy / 1.3) * edge_fade * 0.72;
                    target.blend_over_px(x, y, [gold_rgb[0], gold_rgb[1], gold_rgb[2], a]);
                }
            }
        }

        let plaque_params = BoxStyleParams {
            corner_style: CornerStyle::Rounded,
            corner_radius: (plaque_h * 0.44).min(18.0),
            outer_border_width: 2.8,
            inner_border_width: 1.2,
            inner_inset: 1.4,
            ink_outline_width: style.geometry.ink_outline_width.max(2.2),
            ink_outline_color: style.effective_ink_outline_color(),
            stroke_grammar: style.geometry.stroke_grammar,
            outer_halo_color: None,
            bubble_tail: BubbleTail::None,
            ornament: OrnamentKind::None,
            ornament_size: 0.0,
            nine_slice_safe: true,
            body_color: header_bg,
            frame_outer_color: style.palette.accent_primary,
            frame_inner_color: style.palette.frame_highlight,
            frame_highlight_color: style.palette.frame_highlight,
            accent_glow_color: style.palette.accent_glow,
            bevel_width: 5.0,
            bevel_height: 1.6,
            bevel_profile: BevelProfile::Pillow,
            is_recessed: false,
            metallic: 0.22,
            roughness: 0.34,
            specular_strength: 0.45,
            rim_light_strength: 0.62,
            inner_ao_strength: 0.16,
            outer_glow_radius: 0.0,
            outer_glow_strength: 0.0,
            drop_shadow_offset: [0.0, 2.5],
            drop_shadow_blur: 4.5,
            drop_shadow_opacity: 0.28,
            surface_kind: SurfaceKind::RicePaper,
            grain_strength: 0.25,
            gradient_top_boost: -0.06,
            gradient_bottom_shade: -0.22,
            desaturate: 0.0,
            invert_light: false,
        };
        bake_sculpted_box_into_overlay(plaque_rect, &plaque_params, style, target);

        // Twin antique imperial-gold Chinese plaque end-studs (左右金钉) on the left & right center of the plaque
        let stud_y = plaque_rect.center_y();
        for stud_x in [plaque_rect.x + 22.0, plaque_rect.right() - 22.0] {
            draw_plaque_gold_stud(stud_x, stud_y, 4.4, style, target);
        }

        if let Some(ref res_v2) = v2_res {
            draw_styled_text_v2(
                &mut stack.typography,
                fonts,
                title,
                plaque_rect.inset(1.0 * ps, 34.0 * ps, 1.0 * ps, 34.0 * ps),
                style.typography.title_size,
                res_v2,
                TextAlign::Center,
                true,
                ps,
            );
        } else {
            draw_styled_text_role(
                &mut stack.typography,
                fonts,
                title,
                plaque_rect.inset(1.0 * ps, 34.0 * ps, 1.0 * ps, 34.0 * ps),
                style.typography.title_size,
                title_fg,
                TextAlign::Center,
                style,
                true,
            );
        }
        return;
    }

    let target = if is_root {
        &mut stack.ornaments
    } else {
        &mut stack.components_overlay
    };

    // Subtle elevated header ribbon with accent bottom hairline & flanking diamonds.
    let top_col = style.palette.surface_elevated.to_rgb_f32();
    let accent = style.palette.accent_glow.to_rgb_f32();
    let x0 = (bar_rect.x.floor() as i32).max(0) as u32;
    let y0 = (bar_rect.y.floor() as i32).max(0) as u32;
    let x1 = (bar_rect.right().ceil() as i32).min(target.width as i32) as u32;
    let y1 = (bar_rect.bottom().ceil() as i32).min(target.height as i32) as u32;

    for y in y0..y1 {
        let v = ((y as f32 + 0.5 - bar_rect.y) / bar_rect.height.max(1.0)).clamp(0.0, 1.0);
        for x in x0..x1 {
            let u = ((x as f32 + 0.5 - bar_rect.x) / bar_rect.width.max(1.0)).clamp(0.0, 1.0);
            let edge_fade = (1.0 - ((u - 0.5).abs() * 2.0).powf(2.4)).clamp(0.0, 1.0);
            // Subtle glossy header sheen
            let band_a = (0.42 * (1.0 - v * 0.45) * (0.5 + 0.5 * edge_fade)).clamp(0.0, 0.52);
            target.blend_over_px(x, y, [top_col[0], top_col[1], top_col[2], band_a]);

            // Luminous bottom divider rule beneath title
            let dist_bot = (bar_rect.bottom() - 2.0 - (y as f32 + 0.5)).abs();
            if dist_bot < 2.2 {
                let line_a = (1.0 - dist_bot / 2.2) * edge_fade * 0.85;
                target.blend_add_px(x, y, accent, line_a * 0.65);
            }
        }
    }

    if let Some(ref res_v2) = v2_res {
        draw_styled_text_v2(
            &mut stack.typography,
            fonts,
            title,
            bar_rect,
            style.typography.title_size,
            res_v2,
            TextAlign::Center,
            true,
            ps,
        );
    } else {
        draw_styled_text_role(
            &mut stack.typography,
            fonts,
            title,
            bar_rect,
            style.typography.title_size,
            title_fg,
            TextAlign::Center,
            style,
            true,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn render_button_separated(
    rect: Rect,
    label: &str,
    variant: ButtonVariant,
    state: InteractionState,
    text_align: Option<TextAlign>,
    style: &StyleDNA,
    fonts: &FontEngine,
    parent_bg: Color,
    use_separated_layers: bool,
    preview_scale: f32,
    stack: &mut LayerStack,
) {
    let ps = preview_scale.clamp(0.25, 3.0);
    let shift_y = if state == InteractionState::Pressed {
        2.0 * ps
    } else {
        0.0
    };
    let eff_rect = Rect::new(rect.x, rect.y + shift_y, rect.width, rect.height);
    let v2_res = if style.uses_color_policy_v2() {
        Some(resolve_button_style_v2_scaled(variant, state, parent_bg, style, ps))
    } else {
        None
    };
    let (body_col, text_col) = if let Some(ref res_v2) = v2_res {
        (res_v2.fill_mid, res_v2.text_fg)
    } else {
        effective_button_colors(variant, state, parent_bg, style)
    };
    let is_ink = style.has_ink_outline();

    let frame_outer = if is_ink {
        match variant {
            ButtonVariant::Primary => style.palette.frame_highlight.lerp(style.palette.accent_primary, 0.25),
            ButtonVariant::Secondary => style.palette.accent_primary.lerp(style.palette.frame_highlight, 0.35),
            ButtonVariant::Danger => Color::rgb(245, 198, 174),
            ButtonVariant::Ghost => style.palette.frame_outer,
        }
    } else {
        match variant {
            ButtonVariant::Primary => style.palette.frame_highlight.lerp(style.palette.accent_primary, 0.45),
            ButtonVariant::Secondary => style.palette.frame_outer,
            ButtonVariant::Danger => style.palette.danger.brighten(0.22),
            ButtonVariant::Ghost => style.palette.frame_inner,
        }
    };
    let glow_col = match variant {
        ButtonVariant::Danger => style.palette.danger.brighten(0.35),
        _ => style.palette.accent_glow,
    };

    let (spec_mul, rim_mul, glow_mul, shadow_mul, desat, invert) = match state {
        InteractionState::Normal => (1.0, 1.0, 0.65, 0.85, 0.0, false),
        InteractionState::Hover => (1.55, 1.45, 1.55, 1.05, 0.0, false),
        InteractionState::Pressed => (0.45, 0.35, 0.25, 0.25, 0.0, true),
        InteractionState::Disabled => (0.25, 0.25, 0.0, 0.35, 0.72, false),
    };

    let grammar = style.geometry.stroke_grammar;
    let is_flat_grammar = matches!(grammar, StrokeGrammar::None | StrokeGrammar::Hairline);
    let suppress_orn = style.ornaments_suppressed();

    let btn_border = if grammar == StrokeGrammar::None {
        0.0
    } else if grammar == StrokeGrammar::Hairline {
        1.0
    } else if is_ink {
        match variant {
            ButtonVariant::Ghost => 1.6,
            ButtonVariant::Primary => 2.6,
            _ => 2.2,
        }
    } else {
        match variant {
            ButtonVariant::Ghost => 1.8,
            ButtonVariant::Primary => (style.geometry.outer_border_width * 0.72).clamp(2.5, 5.5),
            _ => (style.geometry.outer_border_width * 0.62).clamp(2.0, 4.8),
        }
    };

    let mut params = BoxStyleParams {
        corner_style: style.geometry.corner_style,
        corner_radius: style.geometry.corner_radius.min(eff_rect.height * 0.44),
        outer_border_width: btn_border,
        inner_border_width: if variant == ButtonVariant::Ghost || is_ink || is_flat_grammar {
            0.0
        } else {
            1.0
        },
        inner_inset: if variant == ButtonVariant::Ghost || is_ink || is_flat_grammar {
            0.0
        } else {
            2.0
        },
        ink_outline_width: if is_ink {
            (style.effective_ink_outline_width() * 0.92).max(2.0)
        } else {
            0.0
        },
        ink_outline_color: style.effective_ink_outline_color(),
        stroke_grammar: grammar,
        outer_halo_color: if grammar == StrokeGrammar::DoubleInkHalo
            && variant == ButtonVariant::Primary
            && state != InteractionState::Disabled
        {
            style
                .hierarchy
                .visual_budget
                .outer_halo_color
                .or(Some(Color::rgba(255, 255, 255, 235)))
        } else {
            None
        },
        bubble_tail: BubbleTail::None,
        ornament: if variant == ButtonVariant::Primary
            && state != InteractionState::Disabled
            && !is_ink
            && !is_flat_grammar
            && !suppress_orn
        {
            match style.geometry.ornament {
                OrnamentKind::None => OrnamentKind::None,
                OrnamentKind::FiligreeDiamond | OrnamentKind::RuyiClouds => OrnamentKind::Rivets,
                other => other,
            }
        } else {
            OrnamentKind::None
        },
        ornament_size: (style.geometry.ornament_size * 0.52).clamp(4.0, 8.5),
        nine_slice_safe: !matches!(
            grammar,
            StrokeGrammar::ComicWobble | StrokeGrammar::DoubleInkHalo
        ),
        body_color: body_col,
        frame_outer_color: frame_outer,
        frame_inner_color: style.palette.frame_inner,
        frame_highlight_color: style.palette.frame_highlight,
        accent_glow_color: glow_col,
        bevel_width: if is_flat_grammar {
            1.0
        } else {
            (style.lighting.bevel_width * 0.75).clamp(3.0, 9.0)
        },
        bevel_height: if is_flat_grammar {
            0.0
        } else {
            (style.lighting.bevel_height * 0.85).clamp(1.2, 5.0)
        },
        bevel_profile: if state == InteractionState::Pressed {
            BevelProfile::Recessed
        } else if variant == ButtonVariant::Primary || is_ink {
            BevelProfile::Pillow
        } else {
            style.lighting.bevel_profile
        },
        is_recessed: state == InteractionState::Pressed,
        metallic: style.lighting.metallic,
        roughness: if state == InteractionState::Hover {
            (style.lighting.roughness * 0.78).max(0.08)
        } else {
            style.lighting.roughness
        },
        specular_strength: if is_flat_grammar {
            0.0
        } else {
            style.lighting.specular_strength * spec_mul
        },
        rim_light_strength: if is_flat_grammar {
            0.0
        } else {
            style.lighting.rim_light_strength * rim_mul
        },
        inner_ao_strength: if is_flat_grammar {
            0.0
        } else if state == InteractionState::Pressed {
            if is_ink { 0.45 } else { 0.78 }
        } else {
            style.lighting.inner_ao_strength * 0.55
        },
        outer_glow_radius: if is_flat_grammar {
            0.0
        } else if state == InteractionState::Hover {
            (style.lighting.outer_glow_radius + 5.0).max(9.0)
        } else {
            style.lighting.outer_glow_radius * 0.65
        },
        outer_glow_strength: if is_flat_grammar {
            0.0
        } else if is_ink {
            (style.lighting.outer_glow_strength.max(0.18) * glow_mul * 0.8).clamp(0.0, 0.75)
        } else {
            (style.lighting.outer_glow_strength.max(0.28) * glow_mul).clamp(0.0, 1.0)
        },
        drop_shadow_offset: [
            style.lighting.drop_shadow_offset[0] * shadow_mul,
            (style.lighting.drop_shadow_offset[1] * shadow_mul).max(1.0),
        ],
        drop_shadow_blur: if is_flat_grammar {
            0.0
        } else {
            (style.lighting.drop_shadow_blur * 0.72 * shadow_mul).max(1.5)
        },
        drop_shadow_opacity: if is_flat_grammar {
            0.0
        } else {
            style.lighting.drop_shadow_opacity * shadow_mul
        },
        surface_kind: if is_ink || is_flat_grammar {
            style.surface.kind
        } else if variant == ButtonVariant::Primary {
            SurfaceKind::BrushedMetal
        } else {
            style.surface.kind
        },
        grain_strength: if is_flat_grammar {
            0.0
        } else {
            style.surface.grain_strength * 0.55
        },
        gradient_top_boost: if is_flat_grammar {
            0.0
        } else if is_ink && variant == ButtonVariant::Secondary {
            -0.06
        } else if is_ink {
            0.09
        } else {
            style.surface.gradient_top_boost * 1.15
        },
        gradient_bottom_shade: if is_flat_grammar {
            0.0
        } else if is_ink && variant == ButtonVariant::Secondary {
            -0.22
        } else if is_ink {
            0.12
        } else {
            style.surface.gradient_bottom_shade * 1.1
        },
        desaturate: desat,
        invert_light: invert,
    };
    if grammar == StrokeGrammar::Hairline && variant == ButtonVariant::Ghost {
        params.frame_outer_color = style.palette.frame_outer;
    }

    if use_separated_layers {
        bake_sculpted_box_separated(eff_rect, &params, style, stack);
    } else {
        bake_sculpted_box_into_overlay(eff_rect, &params, style, &mut stack.components_overlay);
    }

    // Minimalist flat sidebar navigation indicator: crisp 3.5px vertical accent bar along left edge
    if text_align == Some(TextAlign::Left)
        && grammar == StrokeGrammar::None
        && (variant == ButtonVariant::Secondary || state == InteractionState::Hover)
    {
        let bar_inset = (eff_rect.height * 0.20).clamp(5.0, 10.0);
        let bar_h = (eff_rect.height - bar_inset * 2.0).max(8.0);
        let bar_rect = Rect::new(
            eff_rect.x + 2.5,
            eff_rect.center_y() - bar_h * 0.5,
            3.5,
            bar_h,
        );
        let target = if use_separated_layers {
            &mut stack.ornaments
        } else {
            &mut stack.components_overlay
        };
        draw_flat_pill(bar_rect, style.palette.accent_primary, target);
    }

    let eff_align = text_align.unwrap_or(TextAlign::Center);
    let text_rect = match eff_align {
        TextAlign::Left => eff_rect.inset(2.0 * ps, 12.0 * ps, 2.0 * ps, 14.0 * ps),
        TextAlign::Right => eff_rect.inset(2.0 * ps, 14.0 * ps, 2.0 * ps, 12.0 * ps),
        TextAlign::Center => eff_rect.inset(2.0 * ps, 12.0 * ps, 2.0 * ps, 12.0 * ps),
    };
    if let Some(ref res_v2) = v2_res {
        draw_styled_text_v2(
            &mut stack.typography,
            fonts,
            label,
            text_rect,
            style.typography.body_size,
            res_v2,
            eff_align,
            false,
            ps,
        );
    } else {
        draw_styled_text(
            &mut stack.typography,
            fonts,
            label,
            text_rect,
            style.typography.body_size,
            text_col,
            eff_align,
            style,
        );
    }
}

/// A `Button` whose body is a CraftSVG skin: the skin replaces the procedural body and the engine
/// still draws the label, in the colour the contrast check assumes ([`skinned_button_text_color`]).
#[allow(clippy::too_many_arguments)]
fn render_skinned_button(
    rect: Rect,
    label: &str,
    show_label: bool,
    variant: ButtonVariant,
    state: InteractionState,
    text_align: Option<TextAlign>,
    skin: &NodeSkin,
    style: &StyleDNA,
    fonts: &FontEngine,
    parent_bg: Color,
    preview_scale: f32,
    stack: &mut LayerStack,
) {
    let ps = preview_scale.clamp(0.25, 3.0);
    let shift_y = if state == InteractionState::Pressed { 2.0 * ps } else { 0.0 };
    let eff_rect = Rect::new(rect.x, rect.y + shift_y, rect.width, rect.height);
    if skin.has_svg_skin() {
        composite_node_svg_skin_scaled(&mut stack.components_overlay, eff_rect, skin, style, preview_scale);
    } else {
        composite_node_image_skin_scaled(&mut stack.components_overlay, eff_rect, skin, state, preview_scale);
    }
    if show_label && !label.trim().is_empty() {
        let text_col = skinned_button_text_color(variant, state, skin, parent_bg, style);
        let [t, r, b, l] = skin
            .image_skin
            .as_ref()
            .and_then(|s| s.content_insets)
            .unwrap_or([2.0, 12.0, 2.0, 12.0]);
        draw_styled_text(
            &mut stack.typography,
            fonts,
            label,
            eff_rect.inset(t * ps, r * ps, b * ps, l * ps),
            style.typography.body_size,
            text_col,
            text_align.unwrap_or(TextAlign::Center),
            style,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn render_progress_bar(
    rect: Rect,
    value: f32,
    label: Option<&str>,
    fill_style: ProgressStyle,
    segments: Option<u32>,
    style: &StyleDNA,
    fonts: &FontEngine,
    parent_bg: Color,
    preview_scale: f32,
    stack: &mut LayerStack,
) {
    let ps = preview_scale.clamp(0.25, 3.0);
    let frac = value.clamp(0.0, 1.0);
    let trough_col = progress_trough_color(parent_bg, style);
    let is_ink = style.has_ink_outline();

    // 1. Deep recessed metallic or plump hand-inked capsule trough
    let is_flat_grammar = matches!(
        style.geometry.stroke_grammar,
        StrokeGrammar::None | StrokeGrammar::Hairline
    );
    let mut trough_params = BoxStyleParams::for_panel(style, true, true);
    trough_params.corner_radius = if is_ink {
        rect.height * 0.46
    } else {
        (style.geometry.corner_radius * 0.55).min(rect.height * 0.48)
    };
    if !is_flat_grammar {
        trough_params.outer_border_width = if is_ink { 1.4 } else { 2.2 };
        trough_params.inner_border_width = if is_ink { 0.0 } else { 0.8 };
        trough_params.inner_inset = if is_ink { 0.0 } else { 1.2 };
        if is_ink {
            trough_params.ink_outline_width = 2.0;
            trough_params.frame_outer_color = Color::rgb(96, 86, 74);
        }
        trough_params.bevel_width = 4.0;
        trough_params.inner_ao_strength = if is_ink { 0.48 } else { 0.82 };
    }
    trough_params.body_color = trough_col;
    bake_sculpted_box_into_overlay(rect, &trough_params, style, &mut stack.components_overlay);

    // 2. Luminous glossy liquid/energy bar fill inside trough (or crisp flat fill under StrokeGrammar::None)
    let is_flat_none = style.geometry.stroke_grammar == StrokeGrammar::None;
    let inset = if is_flat_none {
        1.5_f32
    } else if is_ink {
        3.2_f32
    } else {
        3.0_f32
    };
    let inner = rect.inset(inset, inset, inset, inset);
    let fill_col = progress_fill_color(fill_style, style);
    let fill_rgb = fill_col.to_rgb_f32();
    let bright_rgb = fill_col.brighten(0.42).to_rgb_f32();
    let fill_w = (inner.width * frac).max(0.0);

    if fill_w > 1.5 && inner.height > 2.0 {
        let x0 = (inner.x.floor() as i32).max(0) as u32;
        let y0 = (inner.y.floor() as i32).max(0) as u32;
        let x1 = ((inner.x + fill_w + 3.0).ceil() as i32).min(stack.components_overlay.width as i32) as u32;
        let y1 = (inner.bottom().ceil() as i32).min(stack.components_overlay.height as i32) as u32;
        let hx = inner.width * 0.5;
        let hy = inner.height * 0.5;
        let cx = inner.center_x();
        let cy = inner.center_y();
        let rad = (trough_params.corner_radius - inset).max(1.0);

        for y in y0..y1 {
            let py = (y as f32 + 0.5) - cy;
            let v = ((y as f32 + 0.5 - inner.y) / inner.height).clamp(0.0, 1.0);
            // Glossy curved glass/liquid highlight near top 28%, deep rich saturation in middle/bottom
            let top_gloss = if is_flat_none {
                0.0
            } else {
                (1.0 - ((v - 0.16).abs() / 0.22).clamp(0.0, 1.0)).powi(2) * 0.42
            };
            let bottom_depth = if is_flat_none { 0.0 } else { (v * v) * 0.24 };
            for x in x0..x1 {
                let px_f = x as f32 + 0.5;
                let sd_trough = sd_ui_shape(px_f - cx, py, hx, hy, style.geometry.corner_style, rad);
                let trough_cov = coverage(sd_trough);
                if trough_cov <= 0.001 {
                    continue;
                }
                let fill_edge = (inner.x + fill_w) - px_f;
                let fill_cov = (fill_edge + 0.5).clamp(0.0, 1.0) * trough_cov;

                if fill_cov > 0.002 {
                    if is_flat_none {
                        stack.components_overlay.blend_over_px(
                            x,
                            y,
                            [fill_rgb[0], fill_rgb[1], fill_rgb[2], fill_cov],
                        );
                    } else {
                        // Subtle diagonal energy shimmer
                        let u = ((px_f - inner.x) / inner.width.max(1.0)).clamp(0.0, 1.0);
                        let shimmer = (((u * 12.0 - v * 2.5).sin() * 0.5 + 0.5) * 0.08).max(0.0);
                        // Bright glowing leading-edge meniscus spark!
                        let tip_glow = if frac < 0.995 {
                            (1.0 - (fill_edge.abs() / 5.5).clamp(0.0, 1.0)).powi(2) * 0.72
                        } else {
                            0.0
                        };
                        let mut rgb = [0.0_f32; 3];
                        for c in 0..3 {
                            let base = fill_rgb[c] * (1.0 - bottom_depth + shimmer);
                            let hi = lerp(base, bright_rgb[c], top_gloss)
                                + tip_glow * (0.45 + 0.55 * bright_rgb[c]);
                            rgb[c] = hi.clamp(0.0, 1.0);
                        }
                        stack.components_overlay.blend_over_px(x, y, [rgb[0], rgb[1], rgb[2], fill_cov]);
                    }
                }

                // Soft forward bloom right past the leading meniscus tip (disabled on flat StrokeGrammar::None)
                if !is_flat_none && frac < 0.995 && fill_edge < 0.0 && fill_edge > -6.0 {
                    let bloom = (1.0 - (-fill_edge / 6.0)).powi(2) * 0.35 * trough_cov;
                    stack.components_overlay.blend_add_px(x, y, bright_rgb, bloom);
                }
            }
        }
    }

    // 3. Crisp clean dark vertical segment dividers slicing the bar into `n` distinct tactical ticks
    if let Some(segs) = segments
        && segs >= 2
    {
        let seg_w = inner.width / segs as f32;
        let div_cols = if seg_w >= 16.0 { 2u32 } else { 1u32 };
        let div_rgba = if is_flat_none {
            if style.is_light_theme() {
                [0.14, 0.17, 0.24, 0.85]
            } else {
                [0.04, 0.06, 0.10, 0.94]
            }
        } else if style.is_light_theme() {
            [0.12, 0.09, 0.07, 0.74]
        } else {
            [0.03, 0.04, 0.08, 0.90]
        };
        let ty0 = inner.y.floor().max(0.0) as u32;
        let ty1 = inner.bottom().ceil().min(stack.components_overlay.height as f32) as u32;
        for i in 1..segs {
            let tx_center = (inner.x + inner.width * (i as f32 / segs as f32)).round() as u32;
            let tx0 = tx_center.saturating_sub(div_cols / 2);
            for dx in 0..div_cols {
                let tx = tx0 + dx;
                if tx < stack.components_overlay.width {
                    for y in ty0..ty1 {
                        stack.components_overlay.blend_over_px(tx, y, div_rgba);
                    }
                }
            }
            if !is_flat_none && div_cols == 1 && tx0 + 1 < stack.components_overlay.width {
                for y in ty0..ty1 {
                    stack
                        .components_overlay
                        .blend_over_px(tx0 + 1, y, [1.0, 1.0, 1.0, 0.12]);
                }
            }
        }
    }

    // 4. Crisp centered readout label
    if let Some(text) = label {
        if style.uses_color_policy_v2() {
            let res_v2 = effective_progress_style_v2_scaled(fill_col, trough_col, style, ps);
            draw_styled_text_v2(
                &mut stack.typography,
                fonts,
                text,
                rect.inset(1.0 * ps, 8.0 * ps, 1.0 * ps, 8.0 * ps),
                style.typography.label_size,
                &res_v2,
                TextAlign::Center,
                false,
                ps,
            );
        } else {
            let fg = effective_progress_text_color(fill_col, trough_col, style);
            draw_styled_text(
                &mut stack.typography,
                fonts,
                text,
                rect.inset(1.0 * ps, 8.0 * ps, 1.0 * ps, 8.0 * ps),
                style.typography.label_size,
                fg,
                TextAlign::Center,
                style,
            );
        }
    }
}

fn draw_clean_cozy_slot(
    slot_rect: Rect,
    selected_gold: bool,
    target: &mut LayerBuffer,
) {
    let radius = (slot_rect.width.min(slot_rect.height) * 0.22).clamp(8.0, 14.0);
    let pad = if selected_gold { 8.0_f32 } else { 3.0_f32 };
    let x0 = ((slot_rect.x - pad).floor() as i32).max(0) as u32;
    let y0 = ((slot_rect.y - pad).floor() as i32).max(0) as u32;
    let x1 = ((slot_rect.right() + pad).ceil() as i32).min(target.width as i32) as u32;
    let y1 = ((slot_rect.bottom() + pad).ceil() as i32).min(target.height as i32) as u32;

    let cx = slot_rect.center_x();
    let cy = slot_rect.center_y();
    let hx = slot_rect.width * 0.5;
    let hy = slot_rect.height * 0.5;

    let top_col = Color::rgb(0xFF, 0xFB, 0xF0).to_rgb_f32();
    let mid_col = Color::rgb(0xFD, 0xF4, 0xE6).to_rgb_f32();
    let bot_col = Color::rgb(0xF1, 0xDC, 0xC0).to_rgb_f32();
    let tan_border = Color::rgb(0xD6, 0xB4, 0x86).to_rgb_f32();
    let gold_top = Color::rgb(0xFF, 0xEA, 0x3B).to_rgb_f32();
    let gold_mid = Color::rgb(0xFF, 0xCB, 0x05).to_rgb_f32();
    let gold_bot = Color::rgb(0xF0, 0x9F, 0x00).to_rgb_f32();
    let glow_col = Color::rgb(0xFF, 0xD2, 0x1F).to_rgb_f32();
    let border_w = if selected_gold { 3.2_f32 } else { 1.8_f32 };

    for y in y0..y1 {
        let py = y as f32 + 0.5;
        let dy = py - cy;
        let v = ((py - slot_rect.y) / slot_rect.height.max(1.0)).clamp(0.0, 1.0);
        for x in x0..x1 {
            let px = x as f32 + 0.5;
            let dx = px - cx;
            let sd = sd_rounded_box(dx, dy, hx, hy, radius);

            if selected_gold && sd > -0.5 && sd < 7.5 {
                let g_fall = (-(sd.max(0.0) / 3.4).powi(2)).exp();
                let ga = (g_fall * 0.58).clamp(0.0, 1.0);
                if ga > 0.004 {
                    target.blend_over_px(x, y, [glow_col[0], glow_col[1], glow_col[2], ga]);
                }
            }

            let cov = coverage(sd);
            if cov <= 0.002 {
                continue;
            }
            let d_in = (-sd).max(0.0);
            let border_mask = (1.0 - (d_in - border_w).clamp(0.0, 1.0)).clamp(0.0, 1.0);

            let mut rgb = if v < 0.62 {
                let t = v / 0.62;
                [
                    lerp(top_col[0], mid_col[0], t),
                    lerp(top_col[1], mid_col[1], t),
                    lerp(top_col[2], mid_col[2], t),
                ]
            } else {
                let t = (v - 0.62) / 0.38;
                [
                    lerp(mid_col[0], bot_col[0], t),
                    lerp(mid_col[1], bot_col[1], t),
                    lerp(mid_col[2], bot_col[2], t),
                ]
            };

            // Subtle crisp inner highlight ring
            let hi_band = (1.0 - ((d_in - (border_w + 1.2)).abs() / 1.1).clamp(0.0, 1.0))
                * (1.0 - v * 0.65).clamp(0.25, 1.0)
                * 0.62;
            if hi_band > 0.01 {
                for ch in &mut rgb {
                    *ch = lerp(*ch, 1.0, hi_band);
                }
            }

            if border_mask > 0.01 {
                let b_col = if selected_gold {
                    if v < 0.5 {
                        let t = v * 2.0;
                        [
                            lerp(gold_top[0], gold_mid[0], t),
                            lerp(gold_top[1], gold_mid[1], t),
                            lerp(gold_top[2], gold_mid[2], t),
                        ]
                    } else {
                        let t = (v - 0.5) * 2.0;
                        [
                            lerp(gold_mid[0], gold_bot[0], t),
                            lerp(gold_mid[1], gold_bot[1], t),
                            lerp(gold_mid[2], gold_bot[2], t),
                        ]
                    }
                } else {
                    tan_border
                };
                for c in 0..3 {
                    rgb[c] = lerp(rgb[c], b_col[c], border_mask);
                }
            }

            target.blend_over_px(x, y, [rgb[0], rgb[1], rgb[2], cov]);
        }
    }
}

fn draw_arch_tab_card(
    rect: Rect,
    style: &StyleDNA,
    shadow_layer: &mut LayerBuffer,
    target: &mut LayerBuffer,
) {
    let hx = rect.width * 0.5;
    let hy = rect.height * 0.5;
    let r_top = (rect.width * 0.44).min(hx).min(hy * 0.92);
    let r_bot = 14.0_f32.min(hx).min(hy * 0.92);
    let pad = 8.0_f32;
    let x0 = ((rect.x - pad).floor() as i32).max(0) as u32;
    let y0 = ((rect.y - pad).floor() as i32).max(0) as u32;
    let x1 = ((rect.right() + pad).ceil() as i32).min(target.width as i32) as u32;
    let y1 = ((rect.bottom() + pad).ceil() as i32).min(target.height as i32) as u32;

    let cx = rect.center_x();
    let cy = rect.center_y();
    let ink_rgb = style.effective_ink_outline_color().to_rgb_f32();
    let c0 = Color::rgb(0xFF, 0xFD, 0xF8).to_rgb_f32();
    let c1 = Color::rgb(0xFE, 0xF3, 0xE0).to_rgb_f32();
    let c2 = Color::rgb(0xF9, 0xE3, 0xC2).to_rgb_f32();
    let c3 = Color::rgb(0xE9, 0xC7, 0x9B).to_rgb_f32();
    let sh_rgb = Color::rgb(0x4E, 0x2B, 0x11).to_rgb_f32();
    let stroke_w = 2.8_f32;

    for y in y0..y1 {
        let py = y as f32 + 0.5;
        let dy = py - cy;
        let v = ((py - rect.y) / rect.height.max(1.0)).clamp(0.0, 1.0);
        for x in x0..x1 {
            let px = x as f32 + 0.5;
            let dx = px - cx;

            // Soft warm drop shadow
            let sd_sh = sd_rounded_box_asymmetric(dx, dy - 2.2, hx, hy, r_top, r_bot);
            if sd_sh < 6.0 {
                let fall = if sd_sh <= 0.0 {
                    1.0
                } else {
                    (-(sd_sh / 2.6).powi(2)).exp()
                };
                let sa = (fall * 0.18).clamp(0.0, 1.0);
                if sa > 0.004 {
                    shadow_layer.blend_over_px(x, y, [sh_rgb[0], sh_rgb[1], sh_rgb[2], sa]);
                }
            }

            let sd = sd_rounded_box_asymmetric(dx, dy, hx, hy, r_top, r_bot);
            let cov = coverage(sd);
            if cov <= 0.002 {
                continue;
            }
            let d_in = (-sd).max(0.0);
            let ink_mask = (1.0 - (d_in - stroke_w).clamp(0.0, 1.0)).clamp(0.0, 1.0);

            let mut rgb = if v < 0.25 {
                let t = v / 0.25;
                [lerp(c0[0], c1[0], t), lerp(c0[1], c1[1], t), lerp(c0[2], c1[2], t)]
            } else if v < 0.80 {
                let t = (v - 0.25) / 0.55;
                [lerp(c1[0], c2[0], t), lerp(c1[1], c2[1], t), lerp(c1[2], c2[2], t)]
            } else {
                let t = (v - 0.80) / 0.20;
                [lerp(c2[0], c3[0], t), lerp(c2[1], c3[1], t), lerp(c2[2], c3[2], t)]
            };

            // Subtle inner top cream highlight arc
            if v < 0.35 && ink_mask < 0.99 {
                let top_hi = (1.0 - ((d_in - (stroke_w + 1.6)).abs() / 1.4).clamp(0.0, 1.0))
                    * (1.0 - v / 0.35)
                    * 0.84;
                if top_hi > 0.01 {
                    for ch in &mut rgb {
                        *ch = lerp(*ch, 1.0, top_hi);
                    }
                }
            }

            if ink_mask > 0.01 {
                for c in 0..3 {
                    rgb[c] = lerp(rgb[c], ink_rgb[c], ink_mask);
                }
            }

            target.blend_over_px(x, y, [rgb[0], rgb[1], rgb[2], cov]);
        }
    }
}

/// Draw a crisp straddling `#E5322E` notification badge (`!`) with a `1.6px` white outer ring
/// at the top-right corner of `frame_rect`.
fn draw_slot_alert_dot(frame_rect: Rect, target: &mut LayerBuffer) {
    let r = (frame_rect.width.min(frame_rect.height) * 0.16).clamp(11.0, 13.0);
    let ring_w = 1.6_f32;
    let outer_r = r + ring_w;
    let cx = frame_rect.right() - r * 0.35;
    let cy = frame_rect.y + r * 0.35;

    let pad = outer_r + 3.0;
    let x0 = ((cx - pad).floor() as i32).max(0) as u32;
    let y0 = ((cy - pad).floor() as i32).max(0) as u32;
    let x1 = ((cx + pad).ceil() as i32).min(target.width as i32) as u32;
    let y1 = ((cy + pad).ceil() as i32).min(target.height as i32) as u32;

    let red = Color::rgb(0xE5, 0x32, 0x2E).to_rgb_f32();
    let gloss = Color::rgb(0xFF, 0x8A, 0x84).to_rgb_f32();

    // Exclamation mark geometry in local coords around (cx, cy)
    let bar_hx = r * 0.145;
    let bar_hy = r * 0.34;
    let bar_cy = -r * 0.18;
    let dot_cy = r * 0.42;
    let dot_r = r * 0.165;

    for y in y0..y1 {
        let py = y as f32 + 0.5;
        let dy = py - cy;
        for x in x0..x1 {
            let px = x as f32 + 0.5;
            let dx = px - cx;
            let dist = dx.hypot(dy);
            let outer_cov = coverage(dist - outer_r);
            if outer_cov <= 0.002 {
                continue;
            }
            let inner_cov = coverage(dist - r);

            // Start with crisp white outer ring, blend red body inside
            let mut rgb = [1.0_f32, 1.0, 1.0];
            if inner_cov > 0.002 {
                let mut r_col = red;
                // Subtle upper glossy highlight
                let hi = (1.0 - ((dy + r * 0.42) / (r * 0.55)).abs().clamp(0.0, 1.0))
                    * (1.0 - (dx.abs() / (r * 0.72)).clamp(0.0, 1.0))
                    * 0.34;
                if hi > 0.005 {
                    for c in 0..3 {
                        r_col[c] = lerp(r_col[c], gloss[c], hi);
                    }
                }
                for c in 0..3 {
                    rgb[c] = lerp(rgb[c], r_col[c], inner_cov);
                }
            }

            // Bold crisp white `!` (rounded vertical bar + dot)
            let d_bar = sd_rounded_box(dx, dy - bar_cy, bar_hx, bar_hy, bar_hx);
            let d_dot = dx.hypot(dy - dot_cy) - dot_r;
            let excl_cov = coverage(d_bar.min(d_dot));
            if excl_cov > 0.002 {
                for ch in &mut rgb {
                    *ch = lerp(*ch, 1.0, excl_cov);
                }
            }

            target.blend_over_px(x, y, [rgb[0], rgb[1], rgb[2], outer_cov]);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_icon_slot(
    rect: Rect,
    id: &str,
    rarity: ItemRarity,
    badge: Option<&str>,
    emblem: SlotEmblem,
    label: Option<&str>,
    stamp_key: Option<&str>,
    frame_style: SlotFrameStyle,
    alert_dot: bool,
    preview_scale: f32,
    parent_bg: Color,
    style: &StyleDNA,
    fonts: &FontEngine,
    stack: &mut LayerStack,
) {
    let label_h = if label.is_some() {
        style.typography.label_size + 6.0
    } else {
        0.0
    };
    let box_sz = rect.width.min((rect.height - label_h).max(24.0));
    let slot_rect = if frame_style == SlotFrameStyle::ArchTab {
        rect
    } else {
        Rect::new(
            rect.x + (rect.width - box_sz) * 0.5,
            rect.y,
            box_sz,
            box_sz,
        )
    };
    let is_light = style.is_light_theme();
    let is_ink = style.has_ink_outline();

    let (rarity_frame, rarity_glow, default_emblem_primary, default_emblem_accent) = if is_light {
        // Warm Chinese ink-wash Xianxia rarity coding (Celadon / Glaze-Turquoise / Mystic-Orchid / Imperial-Gold)
        match rarity {
            ItemRarity::Common => (
                Color::rgb(120, 148, 128),
                Color::rgb(176, 206, 178),
                Color::rgb(82, 152, 114),
                Color::rgb(218, 78, 60),
            ),
            ItemRarity::Rare => (
                Color::rgb(64, 134, 148),
                Color::rgb(112, 188, 198),
                Color::rgb(242, 204, 102),
                Color::rgb(202, 60, 44),
            ),
            ItemRarity::Epic => (
                Color::rgb(142, 92, 176),
                Color::rgb(196, 148, 228),
                Color::rgb(78, 174, 162),
                Color::rgb(248, 214, 112),
            ),
            ItemRarity::Legendary => (
                Color::rgb(228, 166, 44),
                Color::rgb(252, 212, 106),
                Color::rgb(242, 178, 52),
                Color::rgb(255, 248, 212),
            ),
        }
    } else {
        match rarity {
            ItemRarity::Common => (
                Color::rgb(138, 148, 162),
                Color::rgb(176, 190, 210),
                Color::rgb(196, 206, 220),
                Color::rgb(240, 245, 255),
            ),
            ItemRarity::Rare => (
                Color::rgb(52, 142, 232),
                Color::rgb(78, 190, 255),
                Color::rgb(112, 198, 255),
                Color::rgb(222, 246, 255),
            ),
            ItemRarity::Epic => (
                Color::rgb(168, 76, 238),
                Color::rgb(212, 122, 255),
                Color::rgb(206, 144, 255),
                Color::rgb(250, 226, 255),
            ),
            ItemRarity::Legendary => (
                Color::rgb(238, 174, 42),
                Color::rgb(255, 214, 92),
                Color::rgb(255, 204, 86),
                Color::rgb(255, 250, 214),
            ),
        }
    };

    // Choose deterministic emblem if `SlotEmblem::Auto`
    let resolved_emblem = if emblem == SlotEmblem::Auto {
        if is_light {
            match rarity {
                ItemRarity::Common => SlotEmblem::ElixirGourd,
                ItemRarity::Rare => SlotEmblem::Talisman,
                ItemRarity::Epic => SlotEmblem::JadeSword,
                ItemRarity::Legendary => SlotEmblem::SpiritLotus,
            }
        } else {
            match rarity {
                ItemRarity::Common => SlotEmblem::Shield,
                ItemRarity::Rare => SlotEmblem::Potion,
                ItemRarity::Epic => SlotEmblem::Crystal,
                ItemRarity::Legendary => {
                    if id.contains("core") || style.name.contains("scifi") {
                        SlotEmblem::Core
                    } else {
                        SlotEmblem::Sword
                    }
                }
            }
        }
    } else {
        emblem
    };

    // Tailor authentic two-tone primary/accent colors for Xianxia & universal procedural emblems!
    let (emblem_primary, emblem_accent) = match resolved_emblem {
        SlotEmblem::ElixirGourd => (Color::rgb(78, 158, 114), Color::rgb(214, 72, 56)),
        SlotEmblem::JadeSword => (Color::rgb(74, 168, 160), Color::rgb(240, 186, 62)),
        SlotEmblem::Talisman => (Color::rgb(245, 206, 98), Color::rgb(198, 56, 44)),
        SlotEmblem::SpiritLotus => (Color::rgb(236, 134, 138), Color::rgb(252, 214, 84)),
        SlotEmblem::Boot => (Color::rgb(176, 108, 62), Color::rgb(246, 212, 122)),
        SlotEmblem::Staff => (
            Color::rgb(154, 102, 58),
            rarity_glow.lerp(Color::rgb(86, 224, 255), 0.55),
        ),
        SlotEmblem::Armor => (
            if is_light {
                Color::rgb(96, 124, 156)
            } else {
                Color::rgb(144, 168, 196)
            },
            Color::rgb(242, 196, 82),
        ),
        SlotEmblem::Ring => (Color::rgb(238, 188, 62), Color::rgb(236, 72, 98)),
        SlotEmblem::Scroll => (Color::rgb(242, 222, 174), Color::rgb(204, 68, 56)),
        SlotEmblem::Ore => (
            Color::rgb(134, 148, 168),
            rarity_glow.lerp(Color::rgb(92, 220, 246), 0.50),
        ),
        SlotEmblem::Bolt => (
            if rarity == ItemRarity::Common {
                Color::rgb(255, 206, 62)
            } else {
                default_emblem_primary
            },
            Color::rgb(255, 252, 226),
        ),
        SlotEmblem::Crosshair => (
            default_emblem_primary,
            style.palette.accent_primary.brighten(0.18),
        ),
        SlotEmblem::DashArrow => (
            default_emblem_primary,
            style.palette.accent_glow.lerp(Color::WHITE, 0.30),
        ),
        _ => (default_emblem_primary, default_emblem_accent),
    };

    // Render slot frame according to `frame_style`
    match frame_style {
        SlotFrameStyle::RpgRarity => {
            let mut params = BoxStyleParams::for_panel(style, true, true);
            params.corner_radius = (style.geometry.corner_radius * 0.72).min(box_sz * 0.28);
            params.outer_border_width = if is_ink { 3.4 } else { 3.2 };
            params.inner_border_width = if is_ink { 1.0 } else { 1.2 };
            params.inner_inset = if is_ink { 1.2 } else { 2.0 };
            if is_ink {
                params.ink_outline_width = 2.1;
            }
            params.frame_outer_color = rarity_frame;
            params.frame_inner_color = if is_light {
                Color::rgb(252, 248, 234)
            } else {
                rarity_frame.darken(0.35)
            };
            params.frame_highlight_color = rarity_glow;
            params.accent_glow_color = rarity_glow;
            params.body_color = if is_light {
                // Luminous soft rice-paper well gently tinted by rarity!
                Color::rgb(246, 241, 226).lerp(rarity_glow, 0.16)
            } else {
                style.palette.bg_secondary.darken(0.28)
            };
            params.outer_glow_radius = match rarity {
                ItemRarity::Common => 2.0,
                ItemRarity::Rare => 5.0,
                ItemRarity::Epic => 7.0,
                ItemRarity::Legendary => 10.0,
            };
            params.outer_glow_strength = if is_light {
                match rarity {
                    ItemRarity::Common => 0.08,
                    ItemRarity::Rare => 0.22,
                    ItemRarity::Epic => 0.30,
                    ItemRarity::Legendary => 0.45,
                }
            } else {
                match rarity {
                    ItemRarity::Common => 0.15,
                    ItemRarity::Rare => 0.42,
                    ItemRarity::Epic => 0.56,
                    ItemRarity::Legendary => 0.78,
                }
            };
            params.ornament = if matches!(rarity, ItemRarity::Epic | ItemRarity::Legendary)
                && !style.ornaments_suppressed()
                && !matches!(
                    style.geometry.stroke_grammar,
                    StrokeGrammar::None | StrokeGrammar::Hairline
                ) {
                OrnamentKind::Rivets
            } else {
                OrnamentKind::None
            };
            params.ornament_size = 5.0;
            bake_sculpted_box_into_overlay(
                slot_rect,
                &params,
                style,
                &mut stack.components_overlay,
            );
        }
        SlotFrameStyle::CleanCozy => {
            draw_clean_cozy_slot(
                slot_rect,
                rarity == ItemRarity::Legendary,
                &mut stack.components_overlay,
            );
        }
        SlotFrameStyle::Borderless => {
            // Intentionally draws zero tile box / border.
        }
        SlotFrameStyle::ArchTab => {
            draw_arch_tab_card(
                slot_rect,
                style,
                &mut stack.drop_shadow,
                &mut stack.components_overlay,
            );
        }
    }

    // Draw interior icon area (custom AssetKit SVG/PNG stamp or procedural vector emblem)
    let inner = match frame_style {
        SlotFrameStyle::RpgRarity => slot_rect.inset(8.0, 8.0, 8.0, 8.0),
        SlotFrameStyle::CleanCozy => slot_rect.inset(5.5, 5.5, 5.5, 5.5),
        SlotFrameStyle::Borderless => slot_rect,
        SlotFrameStyle::ArchTab => {
            let icon_h = (slot_rect.height - label_h - 10.0).max(20.0);
            Rect::new(
                slot_rect.x + 6.0,
                slot_rect.y + 8.0,
                (slot_rect.width - 12.0).max(16.0),
                icon_h,
            )
        }
    };
    let cx = inner.center_x();
    let cy = inner.center_y();
    let rad = (inner.width.min(inner.height) * 0.5).max(8.0);
    let glow_rgb = rarity_glow.to_rgb_f32();
    let p_rgb = emblem_primary.to_rgb_f32();
    let a_rgb = emblem_accent.to_rgb_f32();
    let ink_rgb = style.effective_ink_outline_color().to_rgb_f32();

    let x0 = (inner.x.floor() as i32).max(0) as u32;
    let y0 = (inner.y.floor() as i32).max(0) as u32;
    let x1 = (inner.right().ceil() as i32).min(stack.components_overlay.width as i32) as u32;
    let y1 = (inner.bottom().ceil() as i32).min(stack.components_overlay.height as i32) as u32;

    let aura_strength = if frame_style != SlotFrameStyle::RpgRarity {
        0.0
    } else if is_light {
        match rarity {
            ItemRarity::Common => 0.14,
            ItemRarity::Rare => 0.24,
            ItemRarity::Epic => 0.30,
            ItemRarity::Legendary => 0.42,
        }
    } else {
        match rarity {
            ItemRarity::Common => 0.18,
            ItemRarity::Rare => 0.34,
            ItemRarity::Epic => 0.44,
            ItemRarity::Legendary => 0.56,
        }
    };

    // Prefer custom artist/PS-painted/SVG AssetKit icon stamp if bound to `stamp_key` or `id`!
    let used_custom_stamp = style
        .asset_kit
        .find_icon_stamp(stamp_key, id)
        .is_some_and(|st| composite_stamp_into_layer(&mut stack.components_overlay, inner, st, preview_scale));

    if !used_custom_stamp && resolved_emblem != SlotEmblem::None {
        for y in y0..y1 {
            let ny = ((y as f32 + 0.5) - cy) / rad;
            for x in x0..x1 {
                let nx = ((x as f32 + 0.5) - cx) / rad;
                if aura_strength > 0.001 {
                    let r = nx.hypot(ny);
                    if r < 1.15 {
                        let aura = (-(r * r) * 2.2).exp() * aura_strength;
                        if aura > 0.005 {
                            if is_light {
                                stack.components_overlay.blend_over_px(
                                    x,
                                    y,
                                    [glow_rgb[0], glow_rgb[1], glow_rgb[2], aura],
                                );
                            } else {
                                stack.components_overlay.blend_add_px(x, y, glow_rgb, aura);
                            }
                        }
                    }
                }

                // Soft drop shadow behind emblem
                let (sh_m, _) = eval_slot_emblem(nx - 0.06, ny - 0.08, resolved_emblem);
                if sh_m > 0.01 {
                    let sh_alpha = if is_light { sh_m * 0.24 } else { sh_m * 0.55 };
                    stack
                        .components_overlay
                        .blend_over_px(x, y, [0.10, 0.08, 0.06, sh_alpha]);
                }

                // Crisp Q-version hand-inked contour around emblems on ink-outline styles!
                if is_ink {
                    let d = 0.055;
                    let (o1, _) = eval_slot_emblem(nx + d, ny, resolved_emblem);
                    let (o2, _) = eval_slot_emblem(nx - d, ny, resolved_emblem);
                    let (o3, _) = eval_slot_emblem(nx, ny + d, resolved_emblem);
                    let (o4, _) = eval_slot_emblem(nx, ny - d, resolved_emblem);
                    let (o5, _) = eval_slot_emblem(nx + d * 0.7, ny + d * 0.7, resolved_emblem);
                    let (o6, _) = eval_slot_emblem(nx - d * 0.7, ny - d * 0.7, resolved_emblem);
                    let outline_m = o1.max(o2).max(o3).max(o4).max(o5).max(o6);
                    if outline_m > 0.02 {
                        stack.components_overlay.blend_over_px(
                            x,
                            y,
                            [ink_rgb[0], ink_rgb[1], ink_rgb[2], outline_m * 0.94],
                        );
                    }
                }

                let (m_body, m_acc) = eval_slot_emblem(nx, ny, resolved_emblem);
                if m_body > 0.01 {
                    // Subtle top-left sheen across the emblem & glossy glint on golden/accent regions
                    let shade = (1.02 - (nx + ny) * 0.22).clamp(0.72, 1.24);
                    let acc_shade = (0.96 - (nx + ny) * 0.16).clamp(0.84, 1.18);
                    let rgb = [
                        lerp(p_rgb[0] * shade, a_rgb[0] * acc_shade, m_acc).clamp(0.0, 1.0),
                        lerp(p_rgb[1] * shade, a_rgb[1] * acc_shade, m_acc).clamp(0.0, 1.0),
                        lerp(p_rgb[2] * shade, a_rgb[2] * acc_shade, m_acc).clamp(0.0, 1.0),
                    ];
                    stack
                        .components_overlay
                        .blend_over_px(x, y, [rgb[0], rgb[1], rgb[2], m_body]);
                }
            }
        }
    }

    // Optional corner badge pill (e.g. "Lv.9", "x12", "满阶")
    if let Some(b_text) = badge {
        let b_size = (style.typography.label_size * 0.88).max(10.0);
        let tm = fonts.measure_line(b_text, b_size);
        let bw = (tm.width + 10.0).min(slot_rect.width - 6.0).max(24.0);
        let bh = (tm.height + 4.0).max(16.0);
        let b_rect = Rect::new(
            slot_rect.right() - bw - 4.0,
            slot_rect.bottom() - bh - 4.0,
            bw,
            bh,
        );
        let (badge_bg, badge_fg) = effective_slot_badge_colors(parent_bg, style);
        draw_mini_pill(
            b_rect,
            badge_bg,
            rarity_frame,
            &mut stack.components_overlay,
        );
        draw_styled_text(
            &mut stack.typography,
            fonts,
            b_text,
            b_rect,
            b_size,
            badge_fg,
            TextAlign::Center,
            style,
        );
    }

    // Optional straddling red notification badge (`!`) on top-right corner
    if alert_dot {
        draw_slot_alert_dot(slot_rect, &mut stack.components_overlay);
    }

    // Optional item caption under slot (or tucked inside bottom of `ArchTab` card)
    if let Some(lbl) = label {
        let (lbl_rect, lbl_color) = if frame_style == SlotFrameStyle::ArchTab {
            let arch_bg = Color::rgb(0xF5, 0xDF, 0xC0);
            let fg = if crate::color::contrast_ratio(style.palette.text_primary, arch_bg) >= 4.5 {
                style.palette.text_primary
            } else {
                best_text_on(arch_bg, style)
            };
            (
                Rect::new(
                    slot_rect.x + 2.0,
                    slot_rect.bottom() - label_h - 4.0,
                    (slot_rect.width - 4.0).max(16.0),
                    label_h,
                ),
                fg,
            )
        } else {
            (
                Rect::new(
                    rect.x - 4.0,
                    slot_rect.bottom() + 2.0,
                    rect.width + 8.0,
                    label_h,
                ),
                style.palette.text_secondary,
            )
        };
        draw_styled_text(
            &mut stack.typography,
            fonts,
            lbl,
            lbl_rect,
            style.typography.label_size,
            lbl_color,
            TextAlign::Center,
            style,
        );
    }
}

/// Rasterize a procedural `SlotEmblem` into an 8-bit `(alpha_bytes, 64, 64)` mask so
/// `ContourPolicy::ConstrainedDieCut` works directly on built-in procedural emblems as well as PNG/SVG stamps.
fn rasterize_emblem_alpha_mask(emblem: SlotEmblem) -> (Vec<u8>, u32, u32) {
    const DIM: u32 = 64;
    let mut alpha = vec![0u8; (DIM * DIM) as usize];
    let half = DIM as f32 * 0.5;
    for y in 0..DIM {
        let ny = ((y as f32 + 0.5) - half) / (half * 0.88);
        let row = (y * DIM) as usize;
        for x in 0..DIM {
            let nx = ((x as f32 + 0.5) - half) / (half * 0.88);
            let (m_body, _) = eval_slot_emblem(nx, ny, emblem);
            alpha[row + x as usize] = (m_body.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
    (alpha, DIM, DIM)
}

#[allow(clippy::too_many_arguments)]
fn render_button_with_primitives(
    rect: Rect,
    id: &str,
    label: &str,
    variant: ButtonVariant,
    widget_state: WidgetInteractionState,
    contour: Option<&ContourPolicy>,
    surface_edge: Option<&SurfaceEdgeSpec>,
    text_align: Option<TextAlign>,
    style: &StyleDNA,
    fonts: &FontEngine,
    parent_bg: Color,
    preview_scale: f32,
    stack: &mut LayerStack,
) {
    let ps = preview_scale.clamp(0.25, 3.0);
    let legacy = widget_state.to_legacy();
    let mods = widget_state.modifiers();

    if contour.is_none() && surface_edge.is_none() {
        // Use standard sculpted button plus Primitive 4 Focus ring / Cooldown veil + countdown
        // while keeping hitbox and label baseline locked.
        render_button_separated(
            rect,
            label,
            variant,
            legacy,
            text_align,
            style,
            fonts,
            parent_bg,
            false,
            ps,
            stack,
        );
        let local_rect = Rect::new(0.0, 0.0, rect.width, rect.height);
        let logical_radius = (style.geometry.corner_radius / ps).min((rect.height / ps) * 0.44);
        let resolved = solve_contour_policy_scaled(
            &ContourPolicy::FixedRounded {
                radius_px: logical_radius,
            },
            None,
            local_rect,
            local_rect,
            id,
            ps,
        );
        let body_rect = Rect::new(
            rect.x,
            rect.y + mods.body_offset_y * ps,
            rect.width,
            rect.height,
        );
        if mods.ring_color.is_some() {
            let ring_edge = SurfaceEdgeSpec {
                stroke_px: 0.0,
                fill_gradient: Some([Color::TRANSPARENT, Color::TRANSPARENT]),
                ..SurfaceEdgeSpec::default()
            };
            render_craft_contour_surface_scaled(
                body_rect,
                &resolved,
                Some(&ring_edge),
                widget_state,
                [Color::TRANSPARENT, Color::TRANSPARENT],
                style,
                ps,
                &mut stack.drop_shadow,
                &mut stack.components_overlay,
            );
        }
        render_interaction_state_veil_scaled(
            body_rect,
            &resolved,
            widget_state,
            ps,
            &mut stack.components_overlay,
        );
        if let Some(ref cd_txt) = mods.cooldown_text {
            draw_styled_text(
                &mut stack.typography,
                fonts,
                cd_txt,
                rect,
                (style.typography.body_size * 1.1).max(16.0 * ps),
                Color::rgb(0xFF, 0xE8, 0x66),
                TextAlign::Center,
                style,
            );
        }
        return;
    }

    let v2_res = if style.uses_color_policy_v2() {
        Some(resolve_button_style_v2_scaled(
            variant,
            legacy,
            parent_bg,
            style,
            ps,
        ))
    } else {
        None
    };
    let (body_col, text_col) = if let Some(ref r) = v2_res {
        (r.fill_mid, r.text_fg)
    } else {
        effective_button_colors(variant, legacy, parent_bg, style)
    };
    let eff_mode = surface_edge
        .and_then(|e| e.render_mode)
        .unwrap_or_else(|| style.effective_extrusion_mode());
    let unified_bevel = matches!(
        eff_mode,
        crate::craft_primitives::ExtrusionRenderMode::UnifiedSingleContourBevel
    );
    // In UnifiedSingleContourBevel, outer contour & hitbox stay strictly fixed on `rect`;
    // Pressed state shrinks the bottom dark band to 0.40x and sinks top face & content inside.
    let body_rect = if unified_bevel {
        rect
    } else {
        Rect::new(
            rect.x,
            rect.y + mods.body_offset_y * ps,
            rect.width,
            rect.height,
        )
    };
    let local_rect = Rect::new(0.0, 0.0, body_rect.width, body_rect.height);
    let policy = contour.cloned().unwrap_or(ContourPolicy::FixedRounded {
        radius_px: (style.geometry.corner_radius / ps).min((body_rect.height / ps) * 0.44),
    });
    let resolved = solve_contour_policy_scaled(&policy, None, local_rect, local_rect, id, ps);
    if matches!(policy, ContourPolicy::ConstrainedDieCut(_)) {
        stack.die_cut_telemetry.push(resolved.telemetry.clone());
    }

    let fallback_grad = if let Some(ref r) = v2_res {
        [r.fill_top, r.fill_bot]
    } else {
        [body_col.brighten(0.10), body_col.darken(0.10)]
    };

    render_craft_contour_surface_scaled(
        body_rect,
        &resolved,
        surface_edge,
        widget_state,
        fallback_grad,
        style,
        ps,
        &mut stack.drop_shadow,
        &mut stack.components_overlay,
    );
    render_interaction_state_veil_scaled(
        body_rect,
        &resolved,
        widget_state,
        ps,
        &mut stack.components_overlay,
    );

    // Compute paint-layer content shift for UnifiedSingleContourBevel (hitbox/layout rect locked!):
    // center label on the unpressed top face, and gently sink it when Pressed as the band compresses.
    let paint_text_dy = if unified_bevel {
        let logical_h = rect.height / ps;
        let raw_band = surface_edge
            .map(|e| e.thick_edge_px.max(0.0))
            .unwrap_or(0.0);
        let eff_band = if logical_h < style.hierarchy.depth_roles.min_bevel_height_px {
            0.0
        } else {
            (raw_band * ps).min(rect.height * 0.34)
        };
        if matches!(widget_state, WidgetInteractionState::Pressed) {
            let pressed_band = eff_band * mods.thick_scale;
            (eff_band - pressed_band) * 0.5 - eff_band * 0.5
        } else {
            -eff_band * 0.5
        }
    } else {
        0.0
    };

    let eff_align = text_align.unwrap_or(TextAlign::Center);
    let base_text_rect = match eff_align {
        TextAlign::Left => rect.inset(2.0 * ps, 12.0 * ps, 2.0 * ps, 14.0 * ps),
        TextAlign::Right => rect.inset(2.0 * ps, 14.0 * ps, 2.0 * ps, 12.0 * ps),
        TextAlign::Center => rect.inset(2.0 * ps, 12.0 * ps, 2.0 * ps, 12.0 * ps),
    };
    let text_rect = Rect::new(
        base_text_rect.x,
        base_text_rect.y + paint_text_dy,
        base_text_rect.width,
        base_text_rect.height,
    );
    if let Some(ref r) = v2_res
        && surface_edge.is_none()
    {
        draw_styled_text_v2(
            &mut stack.typography,
            fonts,
            label,
            text_rect,
            style.typography.body_size,
            r,
            eff_align,
            false,
            ps,
        );
    } else {
        let fg = if let Some(edge) = surface_edge
            && let Some([_, bot]) = edge.fill_gradient
        {
            if crate::color::contrast_ratio(text_col, bot) >= 4.5 {
                text_col
            } else {
                best_text_on(bot, style)
            }
        } else {
            text_col
        };
        draw_styled_text(
            &mut stack.typography,
            fonts,
            label,
            text_rect,
            style.typography.body_size,
            fg,
            eff_align,
            style,
        );
    }

    if let Some(ref cd_txt) = mods.cooldown_text {
        draw_styled_text(
            &mut stack.typography,
            fonts,
            cd_txt,
            rect,
            (style.typography.body_size * 1.12).max(16.0 * ps),
            Color::rgb(0xFF, 0xE8, 0x66),
            TextAlign::Center,
            style,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn render_icon_slot_with_primitives(
    rect: Rect,
    id: &str,
    rarity: ItemRarity,
    badge: Option<&str>,
    emblem: SlotEmblem,
    label: Option<&str>,
    stamp_key: Option<&str>,
    frame_style: SlotFrameStyle,
    alert_dot: bool,
    contour: Option<&ContourPolicy>,
    surface_edge: Option<&SurfaceEdgeSpec>,
    interaction_state: WidgetInteractionState,
    preview_scale: f32,
    parent_bg: Color,
    style: &StyleDNA,
    fonts: &FontEngine,
    stack: &mut LayerStack,
) {
    let ps = preview_scale.clamp(0.25, 3.0);
    let label_h = if label.is_some() {
        style.typography.label_size + 6.0 * ps
    } else {
        0.0
    };
    let use_full_card =
        contour.is_some() || surface_edge.is_some() || frame_style == SlotFrameStyle::ArchTab;
    let box_sz = rect.width.min((rect.height - label_h).max(24.0 * ps));
    let slot_rect = if use_full_card {
        rect
    } else {
        Rect::new(
            rect.x + (rect.width - box_sz) * 0.5,
            rect.y,
            box_sz,
            box_sz,
        )
    };

    let mods = interaction_state.modifiers();
    // Shift ONLY the visual body + icon; hitbox `slot_rect` and label baseline remain 100% locked!
    let body_rect = Rect::new(
        slot_rect.x,
        slot_rect.y + mods.body_offset_y * ps,
        slot_rect.width,
        slot_rect.height,
    );

    let inner = if use_full_card {
        let icon_h = (body_rect.height - label_h - 10.0 * ps).max(20.0 * ps);
        Rect::new(
            body_rect.x + 6.0 * ps,
            body_rect.y + 6.0 * ps,
            (body_rect.width - 12.0 * ps).max(16.0 * ps),
            icon_h,
        )
    } else {
        body_rect.inset(6.0 * ps, 6.0 * ps, 6.0 * ps, 6.0 * ps)
    };

    let is_light = style.is_light_theme();
    let resolved_emblem = if emblem == SlotEmblem::Auto {
        if is_light {
            match rarity {
                ItemRarity::Common => SlotEmblem::ElixirGourd,
                ItemRarity::Rare => SlotEmblem::Talisman,
                ItemRarity::Epic => SlotEmblem::JadeSword,
                ItemRarity::Legendary => SlotEmblem::SpiritLotus,
            }
        } else {
            match rarity {
                ItemRarity::Common => SlotEmblem::Shield,
                ItemRarity::Rare => SlotEmblem::Potion,
                ItemRarity::Epic => SlotEmblem::Crystal,
                ItemRarity::Legendary => SlotEmblem::Sword,
            }
        }
    } else {
        emblem
    };

    let policy = contour.cloned().unwrap_or(ContourPolicy::FixedRounded {
        radius_px: ((slot_rect.width / ps).min(slot_rect.height / ps) * 0.22).clamp(10.0, 22.0),
    });

    // Resolve optional alpha silhouette for `ConstrainedDieCut`:
    // priority: explicit `silhouette_override_path` -> bound `AssetKit` stamp -> procedural emblem.
    let owned_alpha: Option<(Vec<u8>, u32, u32)> = match &policy {
        ContourPolicy::ConstrainedDieCut(c) => c
            .silhouette_override_path
            .as_deref()
            .and_then(load_silhouette_override_alpha)
            .or_else(|| {
                style
                    .asset_kit
                    .find_icon_stamp(stamp_key, id)
                    .and_then(crate::asset_kit::SpriteStampSpec::resolve_image)
                    .map(|img| rgba_to_alpha_mask(&img))
            })
            .or_else(|| {
                if resolved_emblem != SlotEmblem::None {
                    Some(rasterize_emblem_alpha_mask(resolved_emblem))
                } else {
                    None
                }
            }),
        _ => None,
    };
    let alpha_ref = owned_alpha
        .as_ref()
        .map(|(buf, w, h)| (buf.as_slice(), *w, *h));

    let local_slot = Rect::new(0.0, 0.0, body_rect.width, body_rect.height);
    let local_icon = Rect::new(
        inner.x - body_rect.x,
        inner.y - body_rect.y,
        inner.width,
        inner.height,
    );
    let resolved = solve_contour_policy_scaled(&policy, alpha_ref, local_slot, local_icon, id, ps);
    if matches!(policy, ContourPolicy::ConstrainedDieCut(_)) {
        stack.die_cut_telemetry.push(resolved.telemetry.clone());
    }

    let default_fill = if is_light {
        [Color::rgb(0xFF, 0xFD, 0xF8), Color::rgb(0xE9, 0xC7, 0x9B)]
    } else {
        [
            style.palette.surface_elevated.brighten(0.08),
            style.palette.bg_secondary.darken(0.18),
        ]
    };

    if frame_style != SlotFrameStyle::Borderless || contour.is_some() || surface_edge.is_some() {
        render_craft_contour_surface_scaled(
            body_rect,
            &resolved,
            surface_edge,
            interaction_state,
            default_fill,
            style,
            ps,
            &mut stack.drop_shadow,
            &mut stack.components_overlay,
        );
    }

    // Composite icon stamp or procedural emblem inside `inner`.
    let used_custom_stamp = style
        .asset_kit
        .find_icon_stamp(stamp_key, id)
        .is_some_and(|st| {
            composite_stamp_into_layer(&mut stack.components_overlay, inner, st, ps)
        });

    if !used_custom_stamp && resolved_emblem != SlotEmblem::None {
        let cx = inner.center_x();
        let cy = inner.center_y();
        let rad = (inner.width.min(inner.height) * 0.5).max(8.0);
        let p_col = if mods.desaturate > 0.01 {
            style.palette.accent_primary.desaturate(mods.desaturate)
        } else {
            style.palette.accent_primary
        };
        let a_col = if mods.desaturate > 0.01 {
            style.palette.accent_secondary.desaturate(mods.desaturate)
        } else {
            style.palette.accent_secondary
        };
        let p_rgb = p_col.to_rgb_f32();
        let a_rgb = a_col.to_rgb_f32();
        let x0 = (inner.x.floor() as i32).max(0) as u32;
        let y0 = (inner.y.floor() as i32).max(0) as u32;
        let x1 = (inner.right().ceil() as i32).min(stack.components_overlay.width as i32) as u32;
        let y1 = (inner.bottom().ceil() as i32).min(stack.components_overlay.height as i32) as u32;
        for y in y0..y1 {
            let ny = ((y as f32 + 0.5) - cy) / rad;
            for x in x0..x1 {
                let nx = ((x as f32 + 0.5) - cx) / rad;
                let (m_body, m_acc) = eval_slot_emblem(nx, ny, resolved_emblem);
                if m_body > 0.01 {
                    let shade = (1.02 - (nx + ny) * 0.22).clamp(0.72, 1.24);
                    let rgb = [
                        lerp(p_rgb[0] * shade, a_rgb[0], m_acc).clamp(0.0, 1.0),
                        lerp(p_rgb[1] * shade, a_rgb[1], m_acc).clamp(0.0, 1.0),
                        lerp(p_rgb[2] * shade, a_rgb[2], m_acc).clamp(0.0, 1.0),
                    ];
                    stack
                        .components_overlay
                        .blend_over_px(x, y, [rgb[0], rgb[1], rgb[2], m_body]);
                }
            }
        }
    }

    // Apply clipped interaction state veil (Cooldown sweep / Disabled / Pressed dim) strictly inside contour.
    render_interaction_state_veil_scaled(
        body_rect,
        &resolved,
        interaction_state,
        ps,
        &mut stack.components_overlay,
    );

    if let Some(ref cd_txt) = mods.cooldown_text {
        draw_styled_text(
            &mut stack.typography,
            fonts,
            cd_txt,
            Rect::new(
                slot_rect.x,
                slot_rect.y + 4.0 * ps,
                slot_rect.width,
                slot_rect.height - label_h,
            ),
            (style.typography.body_size * 1.15).max(16.0 * ps),
            Color::rgb(0xFF, 0xE8, 0x66),
            TextAlign::Center,
            style,
        );
    }

    // Optional corner badge pill anchored cleanly to `slot_rect` (never shifts hitbox!).
    if let Some(b_text) = badge {
        let b_size = (style.typography.label_size * 0.88).max(10.0 * ps);
        let tm = fonts.measure_line(b_text, b_size);
        let bw = (tm.width + 10.0 * ps)
            .min(slot_rect.width - 6.0 * ps)
            .max(24.0 * ps);
        let bh = (tm.height + 4.0 * ps).max(16.0 * ps);
        let b_rect = Rect::new(
            slot_rect.right() - bw - 4.0 * ps,
            slot_rect.bottom() - bh - 4.0 * ps,
            bw,
            bh,
        );
        let (badge_bg, badge_fg) = effective_slot_badge_colors(parent_bg, style);
        draw_mini_pill(
            b_rect,
            badge_bg,
            style.palette.frame_outer,
            &mut stack.components_overlay,
        );
        draw_styled_text(
            &mut stack.typography,
            fonts,
            b_text,
            b_rect,
            b_size,
            badge_fg,
            TextAlign::Center,
            style,
        );
    }

    if alert_dot {
        draw_slot_alert_dot(slot_rect, &mut stack.components_overlay);
    }

    // Label baseline stays strictly locked to `slot_rect` (zero vertical jitter across Hover/Pressed/etc.!).
    if let Some(lbl) = label {
        let bot_bg = surface_edge
            .and_then(|e| e.fill_gradient.map(|g| g[1]))
            .unwrap_or(default_fill[1]);
        let (lbl_rect, lbl_color) = if use_full_card {
            let fg = if crate::color::contrast_ratio(style.palette.text_primary, bot_bg) >= 4.5 {
                style.palette.text_primary
            } else {
                best_text_on(bot_bg, style)
            };
            (
                Rect::new(
                    slot_rect.x + 2.0 * ps,
                    slot_rect.bottom() - label_h - 4.0 * ps,
                    (slot_rect.width - 4.0 * ps).max(16.0 * ps),
                    label_h,
                ),
                fg,
            )
        } else {
            (
                Rect::new(
                    rect.x - 4.0 * ps,
                    slot_rect.bottom() + 2.0 * ps,
                    rect.width + 8.0 * ps,
                    label_h,
                ),
                style.palette.text_secondary,
            )
        };
        draw_styled_text(
            &mut stack.typography,
            fonts,
            lbl,
            lbl_rect,
            style.typography.label_size,
            lbl_color,
            TextAlign::Center,
            style,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn render_tab_bar(
    rect: Rect,
    tabs: &[String],
    active_index: usize,
    notification_dots: &[usize],
    parent_bg: Color,
    style: &StyleDNA,
    fonts: &FontEngine,
    preview_scale: f32,
    stack: &mut LayerStack,
) {
    if tabs.is_empty() {
        return;
    }
    let ps = preview_scale.clamp(0.25, 3.0);
    let is_light = style.is_light_theme();
    let is_ink = style.has_ink_outline();
    let gap = (if is_ink { 8.0_f32 } else { 6.0_f32 }) * ps;
    let tab_w = ((rect.width - gap * (tabs.len() - 1) as f32) / tabs.len() as f32).max(24.0 * ps);

    for (idx, title) in tabs.iter().enumerate() {
        let active = idx == active_index;
        let t_rect = Rect::new(
            rect.x + idx as f32 * (tab_w + gap),
            if active { rect.y } else { rect.y + 3.0 * ps },
            tab_w,
            if active {
                rect.height
            } else {
                (rect.height - 3.0 * ps).max(16.0 * ps)
            },
        );
        let v2_res = if style.uses_color_policy_v2() {
            Some(effective_tab_style_v2_scaled(active, parent_bg, style, ps))
        } else {
            None
        };
        let (tab_bg, text_col) = if let Some(ref res_v2) = v2_res {
            (res_v2.fill_mid, res_v2.text_fg)
        } else {
            effective_tab_colors(active, parent_bg, style)
        };

        let mut params = BoxStyleParams::for_panel(style, !active, true);
        params.corner_radius = if is_ink {
            (style.geometry.corner_radius * 0.72).min(t_rect.height * 0.38)
        } else {
            (style.geometry.corner_radius * 0.55).min(t_rect.height * 0.35)
        };
        params.outer_border_width = if is_ink {
            if active { 2.2 } else { 1.4 }
        } else if active {
            2.4
        } else {
            1.4
        };
        params.inner_border_width = if active && !is_ink { 1.0 } else { 0.0 };
        params.inner_inset = if active && !is_ink { 1.5 } else { 0.0 };
        if is_ink {
            params.ink_outline_width = if active { 2.3 } else { 1.8 };
        }
        params.body_color = tab_bg;
        if is_ink && active {
            // Signature Reference Image 3 celadon watercolor gradient: deep bamboo top -> luminous sage bottom
            params.gradient_top_boost = -0.06;
            params.gradient_bottom_shade = -0.24;
        }
        params.frame_outer_color = if active {
            style.palette.accent_primary.lerp(style.palette.frame_highlight, 0.35)
        } else if is_light {
            style.palette.frame_outer.lerp(style.palette.bg_primary, 0.35)
        } else {
            style.palette.frame_inner
        };
        params.outer_glow_radius = if active && !is_light { 6.0 } else { 0.0 };
        params.outer_glow_strength = if active && !is_light { 0.45 } else { 0.0 };
        params.ornament = OrnamentKind::None;
        params.drop_shadow_opacity = if active { 0.32 } else { 0.12 };
        bake_sculpted_box_into_overlay(t_rect, &params, style, &mut stack.components_overlay);

        // Luminous bottom accent rail on the active tab
        if active {
            let accent_rgb = if is_light {
                style.palette.accent_primary.to_rgb_f32()
            } else {
                style.palette.accent_glow.to_rgb_f32()
            };
            let gx0 = (t_rect.x + 12.0).max(0.0) as u32;
            let gx1 = (t_rect.right() - 12.0).min(stack.components_overlay.width as f32) as u32;
            let gy_base = (t_rect.bottom() - 5.0).max(0.0) as u32;
            for y in gy_base.saturating_sub(1)..=(gy_base + 1).min(stack.components_overlay.height.saturating_sub(1)) {
                let dy = (y as f32 - gy_base as f32).abs();
                let a = (1.0 - dy / 2.2).clamp(0.0, 1.0) * 0.92;
                for x in gx0..gx1 {
                    let u = (x - gx0) as f32 / (gx1.saturating_sub(gx0).max(1)) as f32;
                    let fade = (1.0 - ((u - 0.5).abs() * 2.0).powi(2)).clamp(0.25, 1.0);
                    if is_light {
                        stack
                            .components_overlay
                            .blend_over_px(x, y, [accent_rgb[0], accent_rgb[1], accent_rgb[2], a * fade]);
                    } else {
                        stack
                            .components_overlay
                            .blend_add_px(x, y, accent_rgb, a * fade);
                    }
                }
            }
        }

        // Optional cute vermilion red notification dot perched on top-right corner (Reference Image 3!)
        if notification_dots.contains(&idx) {
            draw_notification_dot(
                t_rect.right() - 6.0,
                t_rect.y + 5.0,
                6.0,
                style,
                &mut stack.components_overlay,
            );
        }

        if let Some(ref res_v2) = v2_res {
            draw_styled_text_v2(
                &mut stack.typography,
                fonts,
                title,
                t_rect.inset(2.0 * ps, 6.0 * ps, 3.0 * ps, 6.0 * ps),
                style.typography.body_size * 0.96,
                res_v2,
                TextAlign::Center,
                false,
                ps,
            );
        } else {
            draw_styled_text(
                &mut stack.typography,
                fonts,
                title,
                t_rect.inset(2.0 * ps, 6.0 * ps, 3.0 * ps, 6.0 * ps),
                style.typography.body_size * 0.96,
                text_col,
                TextAlign::Center,
                style,
            );
        }
    }
}

/// Draw a sculpted imperial-gold antique stud / scroll pearl with crisp warm-ink contour.
fn draw_plaque_gold_stud(
    cx: f32,
    cy: f32,
    radius: f32,
    style: &StyleDNA,
    dst: &mut LayerBuffer,
) {
    let r = radius.max(3.0);
    let x0 = ((cx - r - 2.5).floor() as i32).max(0) as u32;
    let y0 = ((cy - r - 2.5).floor() as i32).max(0) as u32;
    let x1 = ((cx + r + 2.5).ceil() as i32).min(dst.width as i32) as u32;
    let y1 = ((cy + r + 2.5).ceil() as i32).min(dst.height as i32) as u32;
    let gold = style.palette.accent_primary.to_rgb_f32();
    let ink = style.effective_ink_outline_color().to_rgb_f32();

    for y in y0..y1 {
        let dy = y as f32 + 0.5 - cy;
        for x in x0..x1 {
            let dx = x as f32 + 0.5 - cx;
            let dist = dx.hypot(dy);
            let cov_outer = coverage(dist - (r + 1.3));
            if cov_outer <= 0.001 {
                continue;
            }
            let cov_inner = coverage(dist - r);
            let spec_d = (dx + r * 0.30).hypot(dy + r * 0.30);
            let spec = (1.0 - (spec_d / (r * 0.52)).clamp(0.0, 1.0)).powi(2) * 0.72;
            let shade = (1.0 - dy / (r * 2.4) * 0.25).clamp(0.75, 1.15);
            let fill = [
                (gold[0] * shade + spec * 0.45).clamp(0.0, 1.0),
                (gold[1] * shade + spec * 0.42).clamp(0.0, 1.0),
                (gold[2] * shade + spec * 0.28).clamp(0.0, 1.0),
            ];
            let rgb = [
                lerp(ink[0], fill[0], cov_inner),
                lerp(ink[1], fill[1], cov_inner),
                lerp(ink[2], fill[2], cov_inner),
            ];
            dst.blend_over_px(x, y, [rgb[0], rgb[1], rgb[2], cov_outer]);
        }
    }
}

/// Draw a glossy cinnabar-vermilion Q-version notification red dot with crisp dark ink ring.
fn draw_notification_dot(
    cx: f32,
    cy: f32,
    radius: f32,
    style: &StyleDNA,
    dst: &mut LayerBuffer,
) {
    let r = radius.max(3.5);
    let x0 = ((cx - r - 3.0).floor() as i32).max(0) as u32;
    let y0 = ((cy - r - 3.0).floor() as i32).max(0) as u32;
    let x1 = ((cx + r + 3.0).ceil() as i32).min(dst.width as i32) as u32;
    let y1 = ((cy + r + 3.0).ceil() as i32).min(dst.height as i32) as u32;
    let red = Color::rgb(226, 70, 56).to_rgb_f32();
    let ink = style.effective_ink_outline_color().to_rgb_f32();

    for y in y0..y1 {
        let dy = y as f32 + 0.5 - cy;
        for x in x0..x1 {
            let dx = x as f32 + 0.5 - cx;
            let dist = dx.hypot(dy);
            let sd_outer = dist - (r + 1.4);
            let cov_outer = coverage(sd_outer);
            if cov_outer <= 0.001 {
                continue;
            }
            let sd_inner = dist - r;
            let cov_inner = coverage(sd_inner);
            // Soft top-left pearl specular highlight on the red dot
            let spec_dist = (dx + r * 0.28).hypot(dy + r * 0.28);
            let spec = (1.0 - (spec_dist / (r * 0.45)).clamp(0.0, 1.0)).powi(2) * 0.62;
            let shade = (1.0 - dy / (r * 2.2) * 0.24).clamp(0.75, 1.12);
            let fill_rgb = [
                (red[0] * shade + spec * 0.65).clamp(0.0, 1.0),
                (red[1] * shade + spec * 0.55).clamp(0.0, 1.0),
                (red[2] * shade + spec * 0.55).clamp(0.0, 1.0),
            ];
            let rgb = [
                lerp(ink[0], fill_rgb[0], cov_inner),
                lerp(ink[1], fill_rgb[1], cov_inner),
                lerp(ink[2], fill_rgb[2], cov_inner),
            ];
            dst.blend_over_px(x, y, [rgb[0], rgb[1], rgb[2], cov_outer]);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_badge(
    rect: Rect,
    text: &str,
    accent: Option<Color>,
    style: &StyleDNA,
    fonts: &FontEngine,
    parent_bg: Color,
    preview_scale: f32,
    stack: &mut LayerStack,
) {
    let ps = preview_scale.clamp(0.25, 3.0);
    if style.uses_color_policy_v2() {
        let res_v2 = effective_badge_style_v2_scaled(accent, parent_bg, style, ps);
        draw_mini_pill(rect, res_v2.fill_mid, res_v2.border, &mut stack.components_overlay);
        draw_styled_text_v2(
            &mut stack.typography,
            fonts,
            text,
            rect.inset(1.0 * ps, 8.0 * ps, 1.0 * ps, 8.0 * ps),
            style.typography.label_size,
            &res_v2,
            TextAlign::Center,
            false,
            ps,
        );
        return;
    }
    let (bg, border, fg) = effective_badge_colors(accent, parent_bg, style);
    draw_mini_pill(rect, bg, border, &mut stack.components_overlay);
    draw_styled_text(
        &mut stack.typography,
        fonts,
        text,
        rect.inset(1.0 * ps, 8.0 * ps, 1.0 * ps, 8.0 * ps),
        style.typography.label_size,
        fg,
        TextAlign::Center,
        style,
    );
}

pub(crate) fn draw_mini_pill(rect: Rect, fill: Color, border: Color, dst: &mut LayerBuffer) {
    let x0 = (rect.x.floor() as i32).max(0) as u32;
    let y0 = (rect.y.floor() as i32).max(0) as u32;
    let x1 = (rect.right().ceil() as i32).min(dst.width as i32) as u32;
    let y1 = (rect.bottom().ceil() as i32).min(dst.height as i32) as u32;
    let cx = rect.center_x();
    let cy = rect.center_y();
    let hx = rect.width * 0.5;
    let hy = rect.height * 0.5;
    let r = hy.min(10.0);
    let f_rgba = fill.to_rgba_f32();
    let b_rgb = border.to_rgb_f32();

    for y in y0..y1 {
        let py = y as f32 + 0.5 - cy;
        let v = ((y as f32 + 0.5 - rect.y) / rect.height.max(1.0)).clamp(0.0, 1.0);
        for x in x0..x1 {
            let px = x as f32 + 0.5 - cx;
            let sd = sd_rounded_box(px, py, hx, hy, r);
            let cov = coverage(sd);
            if cov <= 0.001 {
                continue;
            }
            let is_border = ((-sd) < 1.8) as u8 as f32;
            let top_glint = (1.0 - v * 2.0).max(0.0) * 0.14;
            let rgb = [
                lerp(f_rgba[0] + top_glint, b_rgb[0], is_border * 0.90).clamp(0.0, 1.0),
                lerp(f_rgba[1] + top_glint, b_rgb[1], is_border * 0.90).clamp(0.0, 1.0),
                lerp(f_rgba[2] + top_glint, b_rgb[2], is_border * 0.90).clamp(0.0, 1.0),
            ];
            dst.blend_over_px(x, y, [rgb[0], rgb[1], rgb[2], f_rgba[3] * cov]);
        }
    }
}

fn render_divider(rect: Rect, style: &StyleDNA, dst: &mut LayerBuffer) {
    let cx = rect.center_x();
    let cy = rect.center_y();
    let hx = (rect.width * 0.5).max(8.0);
    let is_light = style.is_light_theme();
    let frame_rgb = if is_light {
        style.palette.frame_inner.to_rgb_f32()
    } else {
        style.palette.frame_outer.to_rgb_f32()
    };
    let glow_rgb = if is_light {
        style.palette.frame_outer.to_rgb_f32()
    } else {
        style.palette.accent_glow.to_rgb_f32()
    };
    let ink_rgb = style.effective_ink_outline_color().to_rgb_f32();

    let x0 = (rect.x.floor() as i32).max(0) as u32;
    let y0 = (rect.y.floor() as i32).max(0) as u32;
    let x1 = (rect.right().ceil() as i32).min(dst.width as i32) as u32;
    let y1 = (rect.bottom().ceil() as i32).min(dst.height as i32) as u32;

    let is_flat_grammar = matches!(
        style.geometry.stroke_grammar,
        StrokeGrammar::None | StrokeGrammar::Hairline
    );
    let suppress_crest = style.ornaments_suppressed() || is_flat_grammar;

    for y in y0..y1 {
        let dy = (y as f32 + 0.5) - cy;
        for x in x0..x1 {
            let dx = (x as f32 + 0.5) - cx;
            let t = (dx.abs() / hx).clamp(0.0, 1.0);
            let taper = if suppress_crest {
                1.0
            } else {
                (1.0 - t * t).powf(1.3)
            };

            // Tapered etched rule (or crisp flat 1px hairline when ornaments are suppressed)
            if suppress_crest {
                if dy.abs() < 0.75 {
                    let line_a = (1.0 - dy.abs() / 0.75) * 0.65;
                    dst.blend_over_px(x, y, [frame_rgb[0], frame_rgb[1], frame_rgb[2], line_a]);
                }
                continue;
            }
            if dy.abs() < 1.4 {
                let line_a = (1.0 - dy.abs() / 1.4) * taper * 0.85;
                dst.blend_over_px(x, y, [frame_rgb[0], frame_rgb[1], frame_rgb[2], line_a]);
            } else if dy > 0.8 && dy < 2.6 {
                let sh_a = (1.0 - (dy - 1.5).abs() / 1.2).clamp(0.0, 1.0) * taper * (if is_light { 0.16 } else { 0.45 });
                dst.blend_over_px(x, y, [ink_rgb[0], ink_rgb[1], ink_rgb[2], sh_a]);
            }

            // Sculpted center diamond / jade-gold cloud crest
            let d_crest = sd_diamond(dx, dy, 8.2, 5.2);
            let d_core = sd_diamond(dx, dy, 3.6, 2.4);
            if is_light {
                let d_outline = sd_diamond(dx, dy, 9.6, 6.4);
                let out_cov = coverage(d_outline);
                if out_cov > 0.01 {
                    dst.blend_over_px(x, y, [ink_rgb[0], ink_rgb[1], ink_rgb[2], out_cov * 0.90]);
                }
            }
            let c_cov = coverage(d_crest);
            if c_cov > 0.01 {
                dst.blend_over_px(x, y, [frame_rgb[0], frame_rgb[1], frame_rgb[2], c_cov]);
            }
            let g_cov = coverage(d_core);
            if g_cov > 0.01 {
                let core_rgb = if is_light {
                    glow_rgb
                } else {
                    [
                        lerp(glow_rgb[0], 1.0, 0.45),
                        lerp(glow_rgb[1], 1.0, 0.45),
                        lerp(glow_rgb[2], 1.0, 0.45),
                    ]
                };
                dst.blend_over_px(x, y, [core_rgb[0], core_rgb[1], core_rgb[2], g_cov]);
            }
            if !is_light && d_core > 0.0 && d_core < 6.0 {
                let halo = (1.0 - d_core / 6.0).powi(2) * 0.38;
                dst.blend_add_px(x, y, glow_rgb, halo);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_styled_text(
    layer: &mut LayerBuffer,
    fonts: &FontEngine,
    text: &str,
    rect: Rect,
    size: f32,
    color: Color,
    align: TextAlign,
    style: &StyleDNA,
) {
    draw_styled_text_role(layer, fonts, text, rect, size, color, align, style, false);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_styled_text_role(
    layer: &mut LayerBuffer,
    fonts: &FontEngine,
    text: &str,
    rect: Rect,
    size: f32,
    color: Color,
    align: TextAlign,
    style: &StyleDNA,
    use_title_font: bool,
) {
    let is_light_ink = color.relative_luminance() > 0.35;
    let is_ink_style = style.has_ink_outline();
    let is_flat_grammar = matches!(
        style.geometry.stroke_grammar,
        StrokeGrammar::None | StrokeGrammar::Hairline
    );

    let (outline_col, outline_w, shadow_col, shadow_off) = if is_flat_grammar {
        // Retina-crisp pro software / minimalist flat typography: zero halo outline or blurry drop shadow!
        (Color::TRANSPARENT, 0.0, Color::TRANSPARENT, [0.0, 0.0])
    } else if is_light_ink {
        // Bright ivory/white text on dark/jade/vermilion plaque -> crisp dark hand-inked outline (Reference Image 3!)
        let out_col = if is_ink_style {
            let ic = style.effective_ink_outline_color();
            Color::rgba(ic.r.saturating_sub(14), ic.g.saturating_sub(14), ic.b.saturating_sub(12), 240)
        } else {
            Color::rgba(8, 10, 16, 215)
        };
        let out_w = if is_ink_style {
            style.typography.text_outline_width.max(1.25)
        } else {
            style.typography.text_outline_width
        };
        let sh_col = Color::rgba(
            style.palette.shadow_color.r,
            style.palette.shadow_color.g,
            style.palette.shadow_color.b,
            210,
        );
        (out_col, out_w, sh_col, style.typography.text_shadow_offset)
    } else if is_ink_style || style.is_light_theme() {
        // Dark warm brush-ink text on light rice-paper or imperial gold -> crisp letterpress clarity (no muddy black shadow!)
        let out_col = Color::rgba(255, 252, 240, 130);
        let out_w = (style.typography.text_outline_width * 0.38).min(0.55);
        let sh_col = Color::rgba(255, 252, 240, 95);
        (out_col, out_w, sh_col, [0.0, 0.8])
    } else {
        let sh_col = Color::rgba(
            style.palette.shadow_color.r,
            style.palette.shadow_color.g,
            style.palette.shadow_color.b,
            210,
        );
        (
            Color::rgba(255, 255, 255, 110),
            style.typography.text_outline_width,
            sh_col,
            style.typography.text_shadow_offset,
        )
    };

    let drawn = fonts.draw_line_into_with_role(
        &mut layer.pixels,
        layer.width,
        layer.height,
        text,
        rect.x,
        rect.y,
        rect.width,
        rect.height,
        TextDrawParams {
            size,
            color,
            align,
            shadow_offset: shadow_off,
            shadow_color: shadow_col,
            outline_width: outline_w,
            outline_color: outline_col,
        },
        use_title_font,
    );
    record_text_mark(layer, drawn, color, text);
}

fn record_text_mark(layer: &mut LayerBuffer, drawn: Option<[f32; 4]>, color: Color, text: &str) {
    if let Some([x0, y0, x1, y1]) = drawn {
        layer.text_marks.push(TextMark {
            rect: Rect::new(x0, y0, (x1 - x0).max(1.0), (y1 - y0).max(1.0)),
            color,
            text: text.to_owned(),
            overlap_group: None,
            owner_item: None,
        });
    }
}

/// Render text directly from a unified v2 [`ResolvedControlStyle`] (single source of truth
/// shared identically with `layout` and `linter`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_styled_text_v2(
    layer: &mut LayerBuffer,
    fonts: &FontEngine,
    text: &str,
    rect: Rect,
    size: f32,
    res: &ResolvedControlStyle,
    align: TextAlign,
    use_title_font: bool,
    preview_scale: f32,
) {
    let ps = preview_scale.clamp(0.25, 3.0);
    let (outline_col, outline_w, shadow_col, shadow_off) = if let Some(sc) = res.text_stroke {
        (
            sc,
            res.text_stroke_px * ps,
            sc.with_alpha(230),
            [0.0, res.text_shadow_dy * ps],
        )
    } else {
        // Clean Hybrid V1 dark-ink or clean white-on-dark: zero muddy stroke/halo!
        (Color::TRANSPARENT, 0.0, Color::TRANSPARENT, [0.0, 0.0])
    };

    let drawn = fonts.draw_line_into_with_role(
        &mut layer.pixels,
        layer.width,
        layer.height,
        text,
        rect.x,
        rect.y,
        rect.width,
        rect.height,
        TextDrawParams {
            size,
            color: res.text_fg,
            align,
            shadow_offset: shadow_off,
            shadow_color: shadow_col,
            outline_width: outline_w,
            outline_color: outline_col,
        },
        use_title_font,
    );
    record_text_mark(layer, drawn, res.text_fg, text);
}

/// Render a flush pro-desktop toolbar strip (`PanelStyle::ToolbarStrip`) with flat surface fill
/// and crisp 1px top/bottom edge divider lines.
fn render_toolbar_strip(rect: Rect, bg: Color, border: Color, dst: &mut LayerBuffer) {
    let x0 = (rect.x.floor() as i32).max(0) as u32;
    let y0 = (rect.y.floor() as i32).max(0) as u32;
    let x1 = (rect.right().ceil() as i32).clamp(0, dst.width as i32) as u32;
    let y1 = (rect.bottom().ceil() as i32).clamp(0, dst.height as i32) as u32;
    if x1 <= x0 || y1 <= y0 {
        return;
    }

    let bg_px = bg.to_rgba_f32();
    let border_px = border.to_rgba_f32();
    let draw_top_line = y0 > 0;
    let draw_bottom_line = y1 < dst.height || y0 == 0;

    for y in y0..y1 {
        let on_top = draw_top_line && y == y0;
        let on_bot = draw_bottom_line && y + 1 == y1;
        let px = if on_top || on_bot { border_px } else { bg_px };
        for x in x0..x1 {
            dst.blend_over_px(x, y, px);
        }
    }
}

/// Render crisp 1px–2px splitter rails between adjacent panes of a `DockSplit`.
fn render_dock_split_dividers(
    lnode: &LayoutNode,
    direction: SplitDirection,
    divider_width: f32,
    style: &StyleDNA,
    dst: &mut LayerBuffer,
) {
    if lnode.children.len() < 2 {
        return;
    }
    let line_col = style.palette.frame_outer.with_alpha(220).to_rgba_f32();
    let div_w = divider_width.clamp(1.0, 4.0);

    for pair in lnode.children.windows(2) {
        let a = &pair[0].rect;
        let b = &pair[1].rect;
        match direction {
            SplitDirection::Horizontal => {
                let mid_x = (a.right() + b.x) * 0.5;
                let half = (div_w * 0.5).max(0.5);
                let x0 = ((mid_x - half).floor() as i32).max(0) as u32;
                let x1 = ((mid_x + half).ceil() as i32).clamp(0, dst.width as i32) as u32;
                let y0 = (lnode.content_rect.y.floor() as i32).max(0) as u32;
                let y1 = (lnode.content_rect.bottom().ceil() as i32).clamp(0, dst.height as i32) as u32;
                for y in y0..y1 {
                    for x in x0..x1 {
                        dst.blend_over_px(x, y, line_col);
                    }
                }
            }
            SplitDirection::Vertical => {
                let mid_y = (a.bottom() + b.y) * 0.5;
                let half = (div_w * 0.5).max(0.5);
                let y0 = ((mid_y - half).floor() as i32).max(0) as u32;
                let y1 = ((mid_y + half).ceil() as i32).clamp(0, dst.height as i32) as u32;
                let x0 = (lnode.content_rect.x.floor() as i32).max(0) as u32;
                let x1 = (lnode.content_rect.right().ceil() as i32).clamp(0, dst.width as i32) as u32;
                for y in y0..y1 {
                    for x in x0..x1 {
                        dst.blend_over_px(x, y, line_col);
                    }
                }
            }
        }
    }
}

/// Draw a compact rounded keycap / pill badge for `RichText` keycap spans and `TimelineTrack` `M`/`S` toggles.
fn draw_rounded_keycap(
    rect: Rect,
    fill: Color,
    border: Color,
    radius: f32,
    dst: &mut LayerBuffer,
) {
    let x0 = (rect.x.floor() as i32).max(0) as u32;
    let y0 = (rect.y.floor() as i32).max(0) as u32;
    let x1 = (rect.right().ceil() as i32).clamp(0, dst.width as i32) as u32;
    let y1 = (rect.bottom().ceil() as i32).clamp(0, dst.height as i32) as u32;
    if x1 <= x0 || y1 <= y0 {
        return;
    }

    let cx = rect.center_x();
    let cy = rect.center_y();
    let hx = (rect.width * 0.5).max(1.0);
    let hy = (rect.height * 0.5).max(1.0);
    let r = radius.clamp(1.0, hx.min(hy));
    let f_rgba = fill.to_rgba_f32();
    let b_rgba = border.to_rgba_f32();

    for y in y0..y1 {
        let py = y as f32 + 0.5 - cy;
        let v = ((y as f32 + 0.5 - rect.y) / rect.height.max(1.0)).clamp(0.0, 1.0);
        for x in x0..x1 {
            let px = x as f32 + 0.5 - cx;
            let sd = sd_rounded_box(px, py, hx, hy, r);
            let cov = coverage(sd);
            if cov <= 0.001 {
                continue;
            }
            let d_in = (-sd).max(0.0);
            let border_m = (1.0 - (d_in - 1.15).clamp(0.0, 1.0)).clamp(0.0, 1.0);
            let top_lift = (1.0 - v * 2.2).max(0.0) * 0.08;
            let rgb = [
                lerp((f_rgba[0] + top_lift).clamp(0.0, 1.0), b_rgba[0], border_m * b_rgba[3]),
                lerp((f_rgba[1] + top_lift).clamp(0.0, 1.0), b_rgba[1], border_m * b_rgba[3]),
                lerp((f_rgba[2] + top_lift).clamp(0.0, 1.0), b_rgba[2], border_m * b_rgba[3]),
            ];
            dst.blend_over_px(x, y, [rgb[0], rgb[1], rgb[2], (f_rgba[3] * cov).clamp(0.0, 1.0)]);
        }
    }
}

/// Render inline `RichText` spans in sequence onto `07_typography` with tactile rounded keycap pills
/// drawn behind keycap spans on `06_components_overlay`.
#[allow(clippy::too_many_arguments)]
fn render_rich_text(
    rect: Rect,
    spans: &[TextSpan],
    role: LabelRole,
    align: TextAlign,
    parent_bg: Color,
    style: &StyleDNA,
    fonts: &FontEngine,
    stack: &mut LayerStack,
) {
    if spans.is_empty() || rect.width < 2.0 || rect.height < 2.0 {
        return;
    }

    let base_fs = label_font_size(role, style);
    let use_title = role == LabelRole::Title;
    let (raw_w, _) = measure_rich_text_spans(spans, role, style, fonts);
    let scale = if raw_w > rect.width && raw_w > 1.0 {
        (rect.width / raw_w).clamp(0.5, 1.0)
    } else {
        1.0
    };
    let eff_fs = (base_fs * scale).max(8.0);
    let pill_pad_x = 6.0 * scale;
    let pill_margin_x = 3.0 * scale;

    // Measure individual span widths at effective font size.
    let mut span_widths = Vec::with_capacity(spans.len());
    let mut total_w = 0.0_f32;
    for span in spans {
        let tm = fonts.measure_line_with_role(&span.text, eff_fs, use_title);
        let w = if span.keycap_bg.is_some() {
            tm.width + pill_pad_x * 2.0 + pill_margin_x * 2.0
        } else {
            tm.width
        };
        span_widths.push((tm.width, w));
        total_w += w;
    }

    let mut pen_x = match align {
        TextAlign::Left => rect.x,
        TextAlign::Center => rect.x + ((rect.width - total_w) * 0.5).max(0.0),
        TextAlign::Right => rect.x + (rect.width - total_w).max(0.0),
    };

    let pill_h = (eff_fs * 1.48 + 4.0).min(rect.height).max(eff_fs + 4.0);
    let pill_y = rect.center_y() - pill_h * 0.5;
    let default_fg = match role {
        LabelRole::Caption => style.palette.text_secondary,
        _ => style.palette.text_primary,
    };

    for (span, &(text_w, total_span_w)) in spans.iter().zip(span_widths.iter()) {
        if let Some(kbg) = span.keycap_bg {
            let pill_w = (text_w + pill_pad_x * 2.0).max(eff_fs + 6.0);
            let pill_rect = Rect::new(pen_x + pill_margin_x, pill_y, pill_w, pill_h);
            let pill_border = if style.has_ink_outline() {
                style.effective_ink_outline_color()
            } else if kbg.relative_luminance() > 0.45 {
                kbg.darken(0.28)
            } else {
                kbg.brighten(0.30)
            };
            draw_rounded_keycap(
                pill_rect,
                kbg,
                pill_border,
                (pill_h * 0.28).clamp(3.0, 6.0),
                &mut stack.components_overlay,
            );
            let fg = span
                .color
                .unwrap_or_else(|| best_text_on(kbg.over(parent_bg), style));
            draw_styled_text_role(
                &mut stack.typography,
                fonts,
                &span.text,
                pill_rect.inset(0.5, 2.0, 0.5, 2.0),
                eff_fs,
                fg,
                TextAlign::Center,
                style,
                use_title,
            );
        } else if !span.text.is_empty() {
            let fg = span.color.unwrap_or(default_fg);
            let span_rect = Rect::new(pen_x, rect.y, (text_w + 2.0).max(2.0), rect.height);
            draw_styled_text_role(
                &mut stack.typography,
                fonts,
                &span.text,
                span_rect,
                eff_fs,
                fg,
                TextAlign::Left,
                style,
                use_title,
            );
        }
        pen_x += total_span_w;
    }
}

/// Render a Pro DAW / audio sequencer `TimelineTrack`:
/// optional top `18px` bar-number ruler strip, left studio track header (accent strip + name + `M`/`S` toggles),
/// right beat-grid lane populated with rounded colored clips (`Waveform`, `MidiNotes`, `Percussion`),
/// and optional glowing `2px` vertical playhead line (+ inverted triangle cap when `show_ruler == true`).
#[allow(clippy::too_many_arguments)]
fn render_timeline_track(
    rect: Rect,
    name: &str,
    muted: bool,
    solo: bool,
    accent: Option<Color>,
    beat_divisions: u32,
    clips: &[TrackClip],
    show_ruler: bool,
    playhead: Option<f32>,
    clip_style: TrackClipStyle,
    parent_bg: Color,
    style: &StyleDNA,
    fonts: &FontEngine,
    stack: &mut LayerStack,
) {
    if rect.width < 24.0 || rect.height < 16.0 {
        return;
    }

    let ruler_h = if show_ruler && rect.height >= 34.0 {
        18.0_f32
    } else {
        0.0_f32
    };
    let body_y = rect.y + ruler_h;
    let body_h = (rect.height - ruler_h).max(16.0);

    let header_w = (rect.width * 0.24).clamp(112.0, 178.0).min(rect.width * 0.55);
    let header_rect = Rect::new(rect.x, body_y, header_w, body_h);
    let lane_full_rect = Rect::new(
        header_rect.right(),
        rect.y,
        (rect.width - header_w).max(0.0),
        rect.height,
    );
    let lane_rect = Rect::new(
        header_rect.right(),
        body_y,
        (rect.width - header_w).max(0.0),
        body_h,
    );

    let track_accent = accent.unwrap_or(style.palette.accent_primary);
    let header_bg = effective_timeline_header_bg(parent_bg, style);
    let lane_bg = effective_timeline_lane_bg(parent_bg, style);
    let line_col = style.palette.frame_outer.with_alpha(190).to_rgba_f32();
    let beats = beat_divisions.max(1);

    // 0. Optional sleek top `18px` ruler header strip across header cap + timeline lane
    if ruler_h > 0.5 {
        let ruler_bg = if style.is_light_theme() {
            lane_bg.darken(0.08)
        } else {
            lane_bg.darken(0.22)
        };
        let ruler_hdr_bg = if style.is_light_theme() {
            header_bg.darken(0.06)
        } else {
            header_bg.darken(0.18)
        };
        let r_y0 = (rect.y.floor() as i32).max(0) as u32;
        let r_y1 = (body_y.ceil() as i32).clamp(0, stack.components_overlay.height as i32) as u32;
        let r_hx0 = (rect.x.floor() as i32).max(0) as u32;
        let r_hx1 = (header_rect.right().ceil() as i32).clamp(0, stack.components_overlay.width as i32) as u32;
        let r_lx1 = (lane_full_rect.right().ceil() as i32).clamp(0, stack.components_overlay.width as i32) as u32;
        let rh_px = ruler_hdr_bg.to_rgba_f32();
        let rl_px = ruler_bg.to_rgba_f32();

        for y in r_y0..r_y1 {
            let on_bot = y + 1 == r_y1;
            for x in r_hx0..r_hx1 {
                let on_right = x + 1 == r_hx1;
                let px = if on_bot || on_right { line_col } else { rh_px };
                stack.components_overlay.blend_over_px(x, y, px);
            }
            for x in r_hx1..r_lx1 {
                let px = if on_bot { line_col } else { rl_px };
                stack.components_overlay.blend_over_px(x, y, px);
            }
        }

        // Subtle "BARS" micro-caption inside ruler corner above track header
        let r_fg = best_text_on(ruler_bg, style);
        let r_sub_fg = r_fg.with_alpha(190);
        draw_styled_text(
            &mut stack.typography,
            fonts,
            "BARS",
            Rect::new(rect.x + 8.0, rect.y + 1.0, (header_w - 16.0).max(20.0), ruler_h - 2.0),
            (style.typography.label_size * 0.76).clamp(8.5, 10.0),
            r_sub_fg,
            TextAlign::Left,
            style,
        );

        // Crisp bar numbers (`1`, `2`, `3`, ..., `12`) and major/minor tick marks across timeline lane
        if lane_rect.width >= 40.0 {
            let bar_count = if beats == 12 || beats == 24 || beats == 48 {
                12
            } else if beats >= 32 && beats.is_multiple_of(4) {
                (beats / 4).min(12)
            } else if beats == 16 {
                if lane_rect.width >= 500.0 { 12 } else { 8 }
            } else {
                beats.clamp(4, 12)
            };
            let bar_w = lane_rect.width / bar_count as f32;
            let tick_major_col = r_fg.with_alpha(150).to_rgba_f32();
            let tick_minor_col = r_fg.with_alpha(72).to_rgba_f32();
            let num_fs = (style.typography.label_size * 0.80).clamp(8.5, 10.5);

            for bar in 0..bar_count {
                let bx = lane_rect.x + bar as f32 * bar_w;
                let tx = bx.round() as u32;
                // Major tick spanning lower 11px of ruler
                let maj_y0 = ((body_y - 11.0).floor() as i32).max(r_y0 as i32) as u32;
                if tx >= r_hx1 && tx < r_lx1 {
                    for y in maj_y0..r_y1.saturating_sub(1) {
                        stack.components_overlay.blend_over_px(tx, y, tick_major_col);
                    }
                }
                // Crisp bar number right next to major tick
                let lbl = format!("{}", bar + 1);
                let num_w = (bar_w - 4.0).max(14.0);
                draw_styled_text(
                    &mut stack.typography,
                    fonts,
                    &lbl,
                    Rect::new(bx + 3.5, rect.y + 1.0, num_w, ruler_h - 3.0),
                    num_fs,
                    r_sub_fg,
                    TextAlign::Left,
                    style,
                );
                // 3 minor beat ticks inside each bar
                let min_y0 = ((body_y - 5.0).floor() as i32).max(r_y0 as i32) as u32;
                let half_y0 = ((body_y - 7.5).floor() as i32).max(r_y0 as i32) as u32;
                for sub in 1..4 {
                    let sx = (bx + bar_w * (sub as f32 / 4.0)).round() as u32;
                    if sx > r_hx1 && sx < r_lx1 {
                        let sy0 = if sub == 2 { half_y0 } else { min_y0 };
                        for y in sy0..r_y1.saturating_sub(1) {
                            stack.components_overlay.blend_over_px(sx, y, tick_minor_col);
                        }
                    }
                }
            }
        }
    }

    // 1. Left studio track header background + 4px left accent stripe + right/bottom 1px crisp rules
    let hx0 = (header_rect.x.floor() as i32).max(0) as u32;
    let hy0 = (header_rect.y.floor() as i32).max(0) as u32;
    let hx1 = (header_rect.right().ceil() as i32).clamp(0, stack.components_overlay.width as i32) as u32;
    let hy1 = (header_rect.bottom().ceil() as i32).clamp(0, stack.components_overlay.height as i32) as u32;
    let hbg_px = header_bg.to_rgba_f32();
    let acc_px = track_accent.to_rgba_f32();

    for y in hy0..hy1 {
        let on_bot = y + 1 == hy1;
        for x in hx0..hx1 {
            let on_right = x + 1 == hx1;
            let on_stripe = x < hx0 + 4;
            let px = if on_bot || on_right {
                line_col
            } else if on_stripe {
                acc_px
            } else {
                hbg_px
            };
            stack.components_overlay.blend_over_px(x, y, px);
        }
    }

    // Track M (Mute) and S (Solo) pill badges on right side of header
    let btn_sz = (body_h * 0.42).clamp(16.0, 22.0);
    let btn_gap = 4.0_f32;
    let btn_y = header_rect.center_y() - btn_sz * 0.5;
    let solo_rect = Rect::new(header_rect.right() - btn_sz - 7.0, btn_y, btn_sz, btn_sz);
    let mute_rect = Rect::new(solo_rect.x - btn_sz - btn_gap, btn_y, btn_sz, btn_sz);

    let inactive_pill_bg = if style.is_light_theme() {
        header_bg.darken(0.12)
    } else {
        header_bg.darken(0.28)
    };
    let inactive_border = style.palette.frame_outer.with_alpha(150);

    let mute_bg = if muted { style.palette.danger } else { inactive_pill_bg };
    let mute_fg = if muted {
        best_text_on(mute_bg, style)
    } else {
        style.palette.text_secondary
    };
    draw_rounded_keycap(
        mute_rect,
        mute_bg,
        if muted { mute_bg.brighten(0.25) } else { inactive_border },
        3.5,
        &mut stack.components_overlay,
    );
    draw_styled_text(
        &mut stack.typography,
        fonts,
        "M",
        mute_rect,
        (style.typography.label_size * 0.86).max(9.0),
        mute_fg,
        TextAlign::Center,
        style,
    );

    let solo_active_bg = Color::rgb(226, 178, 44);
    let solo_bg = if solo { solo_active_bg } else { inactive_pill_bg };
    let solo_fg = if solo {
        best_text_on(solo_bg, style)
    } else {
        style.palette.text_secondary
    };
    draw_rounded_keycap(
        solo_rect,
        solo_bg,
        if solo { solo_bg.brighten(0.25) } else { inactive_border },
        3.5,
        &mut stack.components_overlay,
    );
    draw_styled_text(
        &mut stack.typography,
        fonts,
        "S",
        solo_rect,
        (style.typography.label_size * 0.86).max(9.0),
        solo_fg,
        TextAlign::Center,
        style,
    );

    // Track title inside remaining left header space
    let name_x = header_rect.x + 10.0;
    let name_w = (mute_rect.x - name_x - 6.0).max(16.0);
    let name_rect = Rect::new(name_x, header_rect.y + 2.0, name_w, header_rect.height - 4.0);
    let name_fg = best_text_on(header_bg, style);
    draw_styled_text(
        &mut stack.typography,
        fonts,
        name,
        name_rect,
        style.typography.label_size,
        name_fg,
        TextAlign::Left,
        style,
    );

    // 2. Right timeline grid background + beat vertical lines
    if lane_rect.width < 4.0 {
        return;
    }
    let lx0 = (lane_rect.x.floor() as i32).max(0) as u32;
    let ly0 = (lane_rect.y.floor() as i32).max(0) as u32;
    let lx1 = (lane_rect.right().ceil() as i32).clamp(0, stack.components_overlay.width as i32) as u32;
    let ly1 = (lane_rect.bottom().ceil() as i32).clamp(0, stack.components_overlay.height as i32) as u32;
    let lbg_px = lane_bg.to_rgba_f32();
    let alt_bg_px = if style.is_light_theme() {
        lane_bg.darken(0.03).to_rgba_f32()
    } else {
        lane_bg.brighten(0.03).to_rgba_f32()
    };

    let beat_w = lane_rect.width / beats as f32;

    for y in ly0..ly1 {
        let on_bot = y + 1 == ly1;
        for x in lx0..lx1 {
            if on_bot {
                stack.components_overlay.blend_over_px(x, y, line_col);
                continue;
            }
            let rel_x = (x as f32 - lane_rect.x).max(0.0);
            let bar_idx = (rel_x / (beat_w * 4.0).max(1.0)).floor() as u32;
            let base_px = if bar_idx % 2 == 1 { alt_bg_px } else { lbg_px };
            stack.components_overlay.blend_over_px(x, y, base_px);
        }
    }

    // Crisp beat & bar vertical lines
    let grid_rgb = style.palette.frame_outer.to_rgb_f32();
    for b in 1..beats {
        let gx = (lane_rect.x + b as f32 * beat_w).round() as u32;
        if gx <= lx0 || gx >= lx1 {
            continue;
        }
        let is_bar = b % 4 == 0;
        let alpha = if is_bar { 0.42 } else { 0.16 };
        let gpx = [grid_rgb[0], grid_rgb[1], grid_rgb[2], alpha];
        for y in ly0..ly1.saturating_sub(1) {
            stack.components_overlay.blend_over_px(gx, y, gpx);
        }
    }

    // 3. Rounded colored MIDI / audio clip blocks with top header bar + clip_style interior + title
    for (clip_idx, clip) in clips.iter().enumerate() {
        let c_start = clip.start.clamp(0.0, 1.0);
        let c_end = (c_start + clip.duration.max(0.01)).clamp(c_start, 1.0);
        let cw = (c_end - c_start) * lane_rect.width - 2.0;
        if cw < 6.0 {
            continue;
        }
        let clip_rect = Rect::new(
            lane_rect.x + c_start * lane_rect.width + 1.0,
            lane_rect.y + 3.0,
            cw,
            (lane_rect.height - 6.0).max(10.0),
        );

        let (mut clip_bg, mut clip_border, clip_fg) =
            effective_timeline_clip_colors(clip.color, accent, lane_bg, style);
        if muted {
            clip_bg = clip_bg.desaturate(0.65);
            clip_border = clip_border.desaturate(0.65);
        }

        draw_rounded_keycap(
            clip_rect,
            clip_bg,
            clip_border,
            4.0,
            &mut stack.components_overlay,
        );

        // Top 3px bright accent header bar inside clip
        let cx0 = ((clip_rect.x + 1.5).floor() as i32).max(0) as u32;
        let cx1 = ((clip_rect.right() - 1.5).ceil() as i32).clamp(0, stack.components_overlay.width as i32) as u32;
        let cy0 = ((clip_rect.y + 1.0).floor() as i32).max(0) as u32;
        let cy_bar_end = ((clip_rect.y + 4.0).ceil() as i32).clamp(0, stack.components_overlay.height as i32) as u32;
        let top_bar_px = clip_border.with_alpha(215).to_rgba_f32();
        for y in cy0..cy_bar_end {
            for x in cx0..cx1 {
                stack.components_overlay.blend_over_px(x, y, top_bar_px);
            }
        }

        // Deterministic clip seed
        let mut seed_hash: u32 = (clip_idx as u32).wrapping_mul(2_654_435_761) ^ 0x9E37_79B9;
        for b in clip.label.bytes() {
            seed_hash = seed_hash.wrapping_mul(16_777_619) ^ u32::from(b);
        }

        // Render clip interior according to `clip_style`
        let inner_top = clip_rect.y + (clip_rect.height * 0.40).max(14.0);
        let inner_bot = clip_rect.bottom() - 3.0;
        let inner_h = inner_bot - inner_top;

        if inner_h > 3.5 && cx1 > cx0 + 4 {
            match clip_style {
                TrackClipStyle::Waveform => {
                    let wave_top = clip_rect.y + clip_rect.height * 0.48;
                    let wave_bot = inner_bot;
                    let wave_mid = (wave_top + wave_bot) * 0.5;
                    let wave_max_half = ((wave_bot - wave_top) * 0.46).max(1.5);
                    if wave_bot > wave_top + 3.0 {
                        let wave_rgb = clip_fg.to_rgb_f32();
                        let wave_alpha = if muted { 0.16 } else { 0.28 };
                        let bar_step = 4_u32;
                        let mut bx = cx0 + 2;
                        let mut bar_n = 0_u32;
                        while bx + 2 < cx1 {
                            let h = seed_hash
                                .wrapping_add(bar_n.wrapping_mul(73_856_093))
                                .rotate_left((bar_n % 17) + 3)
                                .wrapping_mul(0x045D_9F3B);
                            let norm = ((h & 0xFF) as f32 / 255.0).clamp(0.18, 1.0);
                            let env = 0.55 + 0.45 * ((bar_n as f32 * 0.52).sin().abs());
                            let half_h = (wave_max_half * norm * env).max(1.0);
                            let wy0 = ((wave_mid - half_h).floor() as i32).max(0) as u32;
                            let wy1 = ((wave_mid + half_h).ceil() as i32)
                                .clamp(0, stack.components_overlay.height as i32)
                                as u32;
                            for y in wy0..wy1 {
                                stack.components_overlay.blend_over_px(
                                    bx,
                                    y,
                                    [wave_rgb[0], wave_rgb[1], wave_rgb[2], wave_alpha],
                                );
                                stack.components_overlay.blend_over_px(
                                    bx + 1,
                                    y,
                                    [wave_rgb[0], wave_rgb[1], wave_rgb[2], wave_alpha * 0.72],
                                );
                            }
                            bx += bar_step;
                            bar_n += 1;
                        }
                    }
                }
                TrackClipStyle::MidiNotes => {
                    // Crisp horizontal staggered piano-roll MIDI note rectangles (`5..=8` pitched notes)
                    let rows = 5_usize;
                    let row_step = inner_h / rows as f32;
                    let note_h = (row_step - 1.5).clamp(2.2, 5.2);
                    let note_count = (6 + (seed_hash % 3) as usize).min(8);
                    let usable_w = (cx1.saturating_sub(cx0 + 6)) as f32;
                    let note_rgb = clip_border.brighten(0.32).lerp(Color::WHITE, 0.36).to_rgb_f32();
                    let head_rgb = Color::WHITE.to_rgb_f32();
                    let note_alpha: f32 = if muted { 0.36 } else { 0.86 };

                    // Subtle faint pitch lane rules
                    for r in 1..rows {
                        let ry = (inner_top + r as f32 * row_step).round() as u32;
                        if ry < stack.components_overlay.height {
                            for x in (cx0 + 2)..cx1.saturating_sub(2) {
                                stack
                                    .components_overlay
                                    .blend_over_px(x, ry, [1.0, 1.0, 1.0, 0.06]);
                            }
                        }
                    }

                    let mut prev_row = usize::MAX;
                    let slot_span = 0.94 / note_count as f32;
                    for n in 0..note_count {
                        let h = seed_hash
                            .wrapping_add((n as u32).wrapping_mul(110_351_524))
                            .rotate_left(((n as u32) % 13) + 5)
                            .wrapping_mul(0x27D4_EB2D);
                        let mut row = ((h >> 8) as usize + n * 2) % rows;
                        if row == prev_row {
                            row = (row + 2) % rows;
                        }
                        prev_row = row;
                        let start_f = (0.02 + n as f32 * slot_span).clamp(0.02, 0.88);
                        let len_mul = 0.62 + ((h >> 16) & 0x3F) as f32 / 63.0 * 0.30;
                        let len_f = (slot_span * len_mul).min(0.97 - start_f);
                        let nx0 = (cx0 as f32 + 3.0 + start_f * usable_w).round() as u32;
                        let nx1 = (cx0 as f32 + 3.0 + (start_f + len_f) * usable_w)
                            .round()
                            .max(nx0 as f32 + 4.0)
                            .min((cx1.saturating_sub(2)) as f32) as u32;
                        let ny0 = (inner_top + row as f32 * row_step + 0.6).round() as u32;
                        let ny1 = ((inner_top + row as f32 * row_step + 0.6 + note_h).round() as u32)
                            .min(stack.components_overlay.height);
                        for y in ny0..ny1 {
                            for x in nx0..nx1 {
                                let is_head = x == nx0;
                                let px = if is_head {
                                    [head_rgb[0], head_rgb[1], head_rgb[2], (note_alpha * 0.95).min(1.0)]
                                } else {
                                    [note_rgb[0], note_rgb[1], note_rgb[2], note_alpha]
                                };
                                stack.components_overlay.blend_over_px(x, y, px);
                            }
                        }
                    }
                }
                TrackClipStyle::Percussion => {
                    // Punchy high-contrast transient rhythm spikes aligned to beats!
                    let spike_rgb = clip_border.brighten(0.38).lerp(Color::WHITE, 0.42).to_rgb_f32();
                    let mid_y = (inner_top + inner_bot) * 0.5;
                    let max_half = (inner_h * 0.48).max(2.0);
                    let base_alpha = if muted { 0.30 } else { 0.84 };

                    // Align spikes cleanly to sub-beats across the clip
                    let sub_step = (beat_w * 0.5).clamp(8.0, 22.0);
                    let mut hit_idx = 0_u32;
                    let mut sx = clip_rect.x + 5.0;
                    while sx < clip_rect.right() - 5.0 {
                        let pattern = hit_idx % 8;
                        let amp = match pattern {
                            0 | 4 => 1.00_f32, // Kick downbeat
                            2 | 6 => 0.78_f32, // Snare backbeat
                            _ => {
                                let h = seed_hash.wrapping_add(hit_idx.wrapping_mul(37_476_139));
                                if (h & 3) == 0 { 0.52 } else { 0.34 } // Hi-hat / ghost transient
                            }
                        };
                        let px_x = sx.round() as u32;
                        // Sharp 1px full-height attack transient + rapid 4px exponential decay tail
                        for dt in 0..5_u32 {
                            let tx = px_x + dt;
                            if tx >= cx1.saturating_sub(1) {
                                break;
                            }
                            let decay = (-0.68 * dt as f32).exp();
                            let half_h = (max_half * amp * decay).max(1.0);
                            let alpha = base_alpha * (0.45 + 0.55 * decay);
                            let wy0 = ((mid_y - half_h).floor() as i32).max(0) as u32;
                            let wy1 = ((mid_y + half_h).ceil() as i32)
                                .clamp(0, stack.components_overlay.height as i32)
                                as u32;
                            for y in wy0..wy1 {
                                stack.components_overlay.blend_over_px(
                                    tx,
                                    y,
                                    [spike_rgb[0], spike_rgb[1], spike_rgb[2], alpha],
                                );
                            }
                        }
                        sx += sub_step;
                        hit_idx += 1;
                    }
                }
            }
        }

        // Crisp clip title in upper-left of clip block
        if clip_rect.width >= 26.0 && !clip.label.trim().is_empty() {
            let lbl_rect = Rect::new(
                clip_rect.x + 6.0,
                clip_rect.y + 4.0,
                (clip_rect.width - 10.0).max(8.0),
                (clip_rect.height * 0.44).clamp(12.0, 18.0),
            );
            draw_styled_text(
                &mut stack.typography,
                fonts,
                &clip.label,
                lbl_rect,
                (style.typography.label_size * 0.88).max(9.5),
                clip_fg,
                TextAlign::Left,
                style,
            );
        }
    }

    // 4. Optional glowing `2px` vertical cyan/accent playhead line (+ inverted triangle cap in ruler)
    if let Some(pos) = playhead {
        let ph_x = lane_full_rect.x + pos.clamp(0.0, 1.0) * lane_full_rect.width;
        let ph_col = if style.is_light_theme() {
            style.palette.accent_primary
        } else {
            style
                .palette
                .accent_glow
                .lerp(Color::rgb(56, 236, 255), 0.62)
        };
        let ph_rgb = ph_col.to_rgb_f32();
        let py0 = (lane_full_rect.y.floor() as i32).max(0) as u32;
        let py1 = (lane_full_rect.bottom().ceil() as i32)
            .clamp(0, stack.components_overlay.height as i32) as u32;
        let px_i = ph_x.round() as i32;

        // Soft horizontal glow halo + crisp 2px vertical line across full lane height
        for y in py0..py1 {
            for dx in -3..=4_i32 {
                let x = px_i + dx;
                if x < lx0 as i32 || x >= lx1 as i32 {
                    continue;
                }
                let ux = x as u32;
                if dx == 0 || dx == 1 {
                    stack
                        .components_overlay
                        .blend_over_px(ux, y, [ph_rgb[0], ph_rgb[1], ph_rgb[2], 0.96]);
                } else {
                    let dist = (dx as f32 - 0.5).abs();
                    let halo_a = ((1.0 - dist / 4.2).max(0.0).powi(2) * 0.36).clamp(0.0, 0.36);
                    if halo_a > 0.01 {
                        stack.components_overlay.blend_add_px(ux, y, ph_rgb, halo_a);
                    }
                }
            }
        }

        // Crisp inverted triangle cap at the top when `show_ruler == true`
        if ruler_h > 0.5 {
            let cap_h = 9.0_f32;
            let cap_half_w = 5.5_f32;
            let cap_y0 = py0;
            let cap_y1 = ((lane_full_rect.y + cap_h).ceil() as u32)
                .min(stack.components_overlay.height);
            for y in cap_y0..cap_y1 {
                let dy = (y as f32 + 0.5 - lane_full_rect.y).clamp(0.0, cap_h);
                let t = (dy / cap_h).clamp(0.0, 1.0);
                // Flat 3px crown transitioning cleanly to a sharp inverted triangle tip
                let half = if t < 0.32 {
                    cap_half_w
                } else {
                    cap_half_w * (1.0 - (t - 0.32) / 0.68).max(0.0)
                };
                let cx0 = ((ph_x - half).floor() as i32).max(lx0 as i32);
                let cx1 = ((ph_x + half + 1.0).ceil() as i32).min(lx1 as i32);
                for x in cx0..cx1 {
                    let dist = (x as f32 + 0.5 - (ph_x + 0.5)).abs() - half;
                    let cov = coverage(dist);
                    if cov > 0.02 {
                        stack.components_overlay.blend_over_px(
                            x as u32,
                            y,
                            [ph_rgb[0], ph_rgb[1], ph_rgb[2], cov],
                        );
                    }
                }
            }
        }
    }
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

#[inline]
fn desaturate_rgb(rgb: [f32; 3], amount: f32) -> [f32; 3] {
    let luma = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
    [
        lerp(rgb[0], luma, amount),
        lerp(rgb[1], luma, amount),
        lerp(rgb[2], luma, amount),
    ]
}
