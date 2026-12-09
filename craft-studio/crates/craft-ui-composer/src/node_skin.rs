use image::RgbaImage;
use serde::{Deserialize, Serialize};

use crate::asset_kit::{AssetAnchor, SpriteStampSpec, composite_stamp_into_layer};
use crate::baker::{LayerBuffer, blend_over};
use crate::color::Color;
use crate::craft_primitives::{ContourPolicy, SandwichDockSkin, SurfaceEdgeSpec, SurfaceRole};
use crate::layout::Rect;
use crate::spec::InteractionState;
use crate::style_dna::StyleDNA;
use crate::svg_skin;

/// How a sculpted/painterly PNG `ImageSkinSpec` maps into its target widget rectangle.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImageFitMode {
    /// Preserve natural aspect ratio and center inside the widget rect (ideal for irregular
    /// hand-inked shields, totems, feathered buttons, and stone medallions).
    #[default]
    Contain,
    /// Stretch to fill the exact widget rect.
    Stretch,
    /// Aspect-fill the widget rect, cropping overflow symmetrically.
    Cover,
    /// 9-slice border preservation in source image pixels (`left`, `top`, `right`, `bottom`).
    NineSlice {
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
    },
}

const fn default_image_opacity() -> f32 {
    1.0
}

/// Sculpted painterly transparent PNG skin usable directly on `Panel`, `Button`, and `IconSlot`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImageSkinSpec {
    /// Disk path to a transparent RGBA PNG skin (e.g., NanoBanana3 + W3C decontaminated asset).
    pub path: String,
    #[serde(default)]
    pub fit: ImageFitMode,
    /// Optional safe interior padding `[top, right, bottom, left]` in logical pixels for button text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_insets: Option<[f32; 4]>,
    #[serde(default = "default_image_opacity")]
    pub opacity: f32,
}

impl ImageSkinSpec {
    pub fn is_configured(&self) -> bool {
        !self.path.trim().is_empty()
    }
}

/// Per-node visual skin allowing parametric SVG skins, sculpted PNG image skins, 3-slice endcap bars,
/// 9-slice image backgrounds, per-node ornament stamps, flat surface/border overrides, and the 4 Craft
/// Primitives (`ContourPolicy`, `SurfaceEdgeSpec`, `SandwichDockSkin`) without altering layout geometry.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NodeSkin {
    #[serde(default)]
    pub left_cap: Option<SpriteStampSpec>,
    #[serde(default)]
    pub center_tile: Option<SpriteStampSpec>,
    #[serde(default)]
    pub right_cap: Option<SpriteStampSpec>,
    #[serde(default)]
    pub nine_slice_bg: Option<SpriteStampSpec>,
    /// Optional sculpted/painterly transparent PNG skin (`Contain` / `Stretch` / `Cover` / `NineSlice`)
    /// supported natively on `Panel` (onto `02_base_surface`), `Button`, and `IconSlot`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_skin: Option<ImageSkinSpec>,
    #[serde(default)]
    pub ornaments: Vec<SpriteStampSpec>,
    #[serde(default)]
    pub bg_override: Option<Color>,
    #[serde(default)]
    pub border_override: Option<Color>,
    /// Optional inline parametric CraftSVG template evaluated against `(rect.width, rect.height)`
    /// and `StyleDNA.palette` tokens and rasterized via `resvg` onto `02_base_surface`.
    #[serde(default)]
    pub svg_template: Option<String>,
    /// Optional path to a parametric CraftSVG template file on disk.
    #[serde(default)]
    pub svg_template_path: Option<String>,
    /// Primitive 1: Optional contour geometry policy (`FixedRounded`, `FixedCircle`, `CustomPath`, `ConstrainedDieCut`).
    #[serde(default)]
    pub contour: Option<ContourPolicy>,
    /// Primitive 2: Optional directional 2.5D thick extrusion lip, inner rim, contact AO, and paper grain.
    #[serde(default)]
    pub surface_edge: Option<SurfaceEdgeSpec>,
    /// Primitive 3: Optional `Back / Content / Front` sandwich dock skin with 3-slice stem-aligned rail
    /// and first/last child-slot anchored end ornaments.
    #[serde(default)]
    pub sandwich_dock: Option<SandwichDockSkin>,
    /// Optional semantic surface role (`StaticContainer`, `RecessedWell`, `FloatingPlaque`,
    /// `SecondaryButton`, `PrimaryCta`, `FlatBadge`, `InteractiveEntry`) guiding depth defaults and lint checks.
    #[serde(default)]
    pub surface_role: Option<SurfaceRole>,
    /// Reference provenance of the SVG or sculpted image skin (see [`crate::asset_kit::TraceProvenance`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<crate::asset_kit::TraceProvenance>,
}

impl NodeSkin {
    /// Returns `true` if a parametric SVG skin template (inline or disk path) is configured.
    pub fn has_svg_skin(&self) -> bool {
        self.svg_template
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
            || self
                .svg_template_path
                .as_deref()
                .is_some_and(|p| !p.trim().is_empty())
    }

    /// Returns `true` if a sculpted PNG `image_skin` is configured.
    pub fn has_image_skin(&self) -> bool {
        self.image_skin
            .as_ref()
            .is_some_and(ImageSkinSpec::is_configured)
    }

    /// Returns `true` if either a parametric SVG skin or a sculpted PNG image skin is configured.
    pub fn has_custom_skin(&self) -> bool {
        self.has_svg_skin() || self.has_image_skin()
    }

    /// Resolve raw SVG template source (inline `svg_template` takes priority over `svg_template_path`).
    pub fn resolve_svg_template(&self) -> Option<String> {
        if let Some(tpl) = self.svg_template.as_deref()
            && !tpl.trim().is_empty()
        {
            return Some(tpl.to_owned());
        }
        let path = self.svg_template_path.as_deref()?.trim();
        if path.is_empty() {
            return None;
        }
        std::fs::read_to_string(path).ok()
    }

    /// Returns `true` if a 9-slice background stamp is configured.
    pub fn has_nine_slice_bg(&self) -> bool {
        self.nine_slice_bg
            .as_ref()
            .is_some_and(SpriteStampSpec::is_configured)
    }

    /// Returns `true` if any 3-slice cap or center tile stamp is configured.
    pub fn has_caps(&self) -> bool {
        self.left_cap.as_ref().is_some_and(SpriteStampSpec::is_configured)
            || self.center_tile.as_ref().is_some_and(SpriteStampSpec::is_configured)
            || self.right_cap.as_ref().is_some_and(SpriteStampSpec::is_configured)
    }

    /// Returns `true` if any per-node ornament stamp is configured.
    pub fn has_ornaments(&self) -> bool {
        self.ornaments.iter().any(SpriteStampSpec::is_configured)
    }

    /// Returns `true` if a [`ContourPolicy`] is configured on this skin.
    pub fn has_contour_policy(&self) -> bool {
        self.contour.is_some()
    }

    /// Returns `true` if an active [`SurfaceEdgeSpec`] is configured on this skin.
    pub fn has_surface_edge(&self) -> bool {
        self.surface_edge
            .as_ref()
            .is_some_and(SurfaceEdgeSpec::is_active)
    }

    /// Returns `true` if a [`SandwichDockSkin`] is configured on this skin.
    pub fn has_sandwich_dock(&self) -> bool {
        self.sandwich_dock
            .as_ref()
            .is_some_and(SandwichDockSkin::is_configured)
    }
}

/// Bilinear RGBA sample in `[0.0, 1.0]` straight-alpha space from `img` at pixel coords `(sx, sy)`.
#[inline]
fn sample_bilinear(img: &RgbaImage, sx: f32, sy: f32) -> [f32; 4] {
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

/// Blit an image proportionally into destination rect `dst` clipped to `clip`.
fn blit_stretched_clipped(
    target: &mut LayerBuffer,
    img: &RgbaImage,
    dst: Rect,
    clip: Rect,
    opacity: f32,
) {
    let sw = img.width();
    let sh = img.height();
    if sw == 0 || sh == 0 || dst.width < 0.5 || dst.height < 0.5 || opacity <= 1e-4 {
        return;
    }

    let x0 = (dst.x.max(clip.x).floor() as i32).max(0) as u32;
    let y0 = (dst.y.max(clip.y).floor() as i32).max(0) as u32;
    let x1 = (dst.right().min(clip.right()).ceil() as i32).clamp(0, target.width as i32) as u32;
    let y1 = (dst.bottom().min(clip.bottom()).ceil() as i32).clamp(0, target.height as i32) as u32;

    for py in y0..y1 {
        let v = ((py as f32 + 0.5 - dst.y) / dst.height).clamp(0.0, 1.0);
        let sy = v * (sh.saturating_sub(1)) as f32;
        let dst_row = (py * target.width) as usize;
        for px in x0..x1 {
            let u = ((px as f32 + 0.5 - dst.x) / dst.width).clamp(0.0, 1.0);
            let sx = u * (sw.saturating_sub(1)) as f32;
            let mut sample = sample_bilinear(img, sx, sy);
            sample[3] *= opacity;
            if sample[3] > 1e-4 {
                let idx = dst_row + px as usize;
                target.pixels[idx] = blend_over(sample, target.pixels[idx]);
            }
        }
    }
}

/// Tile `img` horizontally across `span_rect` at natural aspect ratio matching `span_rect.height`.
fn blit_tiled_horizontal(
    target: &mut LayerBuffer,
    img: &RgbaImage,
    span: Rect,
    opacity: f32,
) {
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
            let mut sample = sample_bilinear(img, sx, sy);
            sample[3] *= opacity;
            if sample[3] > 1e-4 {
                let idx = dst_row + px as usize;
                target.pixels[idx] = blend_over(sample, target.pixels[idx]);
            }
        }
    }
}

/// Composite a 9-slice background sprite into `rect`, preserving 4 corners proportionally without warp.
fn blit_nine_slice_stamp(
    target: &mut LayerBuffer,
    rect: Rect,
    stamp: &SpriteStampSpec,
    preview_scale: f32,
) -> bool {
    let Some(img) = stamp.resolve_image() else {
        return false;
    };
    let sw = img.width();
    let sh = img.height();
    let opacity = stamp.opacity.clamp(0.0, 1.0);
    if sw < 3 || sh < 3 || rect.width < 2.0 || rect.height < 2.0 || opacity <= 1e-4 {
        return false;
    }

    let ps = preview_scale.clamp(0.25, 3.0);
    let s = stamp.scale.clamp(0.1, 4.0);
    // Reserve symmetric 1/3 corner slices from the source image, scaled cleanly into destination pixels.
    let src_cx = (sw as f32 / 3.0).max(1.0);
    let src_cy = (sh as f32 / 3.0).max(1.0);
    let dst_cx = (src_cx * ps * s).min(rect.width * 0.45);
    let dst_cy = (src_cy * ps * s).min(rect.height * 0.45);

    let ox = rect.x + stamp.offset[0] * ps;
    let oy = rect.y + stamp.offset[1] * ps;
    let x0 = (ox.floor() as i32).max(0) as u32;
    let y0 = (oy.floor() as i32).max(0) as u32;
    let x1 = ((ox + rect.width).ceil() as i32).clamp(0, target.width as i32) as u32;
    let y1 = ((oy + rect.height).ceil() as i32).clamp(0, target.height as i32) as u32;

    let map_axis = |pos: f32, dst_len: f32, d_corner: f32, src_len: f32, s_corner: f32| -> f32 {
        if pos < d_corner {
            (pos / d_corner.max(1e-4)) * s_corner
        } else if pos > dst_len - d_corner {
            let tail = (pos - (dst_len - d_corner)) / d_corner.max(1e-4);
            (src_len - s_corner) + tail * s_corner
        } else {
            let mid_dst = (dst_len - d_corner * 2.0).max(1e-4);
            let mid_src = (src_len - s_corner * 2.0).max(1e-4);
            s_corner + ((pos - d_corner) / mid_dst) * mid_src
        }
    };

    for py in y0..y1 {
        let local_y = (py as f32 + 0.5 - oy).clamp(0.0, rect.height);
        let sy = map_axis(local_y, rect.height, dst_cy, (sh - 1) as f32, src_cy);
        let dst_row = (py * target.width) as usize;
        for px in x0..x1 {
            let local_x = (px as f32 + 0.5 - ox).clamp(0.0, rect.width);
            let sx = map_axis(local_x, rect.width, dst_cx, (sw - 1) as f32, src_cx);
            let mut sample = sample_bilinear(&img, sx, sy);
            sample[3] *= opacity;
            if sample[3] > 1e-4 {
                let idx = dst_row + px as usize;
                target.pixels[idx] = blend_over(sample, target.pixels[idx]);
            }
        }
    }
    true
}

/// Evaluate a `NodeSkin`'s parametric SVG template against `(rect.width, rect.height)` and
/// `style.palette` tokens, rasterize via `resvg`, and composite cleanly onto `target` (`02_base_surface`).
/// Supports optional outset bleed when the resolved template `viewBox` uses a negative origin.
/// Returns `true` if the SVG skin was evaluated and composited.
pub fn composite_node_svg_skin(
    target: &mut LayerBuffer,
    rect: Rect,
    skin: &NodeSkin,
    style: &StyleDNA,
) -> bool {
    composite_node_svg_skin_scaled(target, rect, skin, style, 1.0)
}

/// HiDPI-aware parametric SVG skin compositor: evaluates `{{w}}/{{h}}` at logical dimensions
/// (`rect / preview_scale`) so stroke widths, bevels, and corner radii scale proportionally,
/// while rasterizing at full physical `(rect.width, rect.height)` pixels via `resvg`.
pub fn composite_node_svg_skin_scaled(
    target: &mut LayerBuffer,
    rect: Rect,
    skin: &NodeSkin,
    style: &StyleDNA,
    preview_scale: f32,
) -> bool {
    if rect.width < 2.0 || rect.height < 2.0 {
        return false;
    }
    let Some(template) = skin.resolve_svg_template() else {
        return false;
    };
    let ps = preview_scale.clamp(0.25, 3.0);
    let logical_w = (rect.width / ps).max(1.0);
    let logical_h = (rect.height / ps).max(1.0);
    let mut tokens = svg_skin::palette_svg_tokens(style);
    if let Some(bg) = skin.bg_override {
        tokens.insert("bg".to_owned(), bg.to_hex());
    }
    if let Some(bc) = skin.border_override {
        let hex = bc.to_hex();
        tokens.insert("ink".to_owned(), hex.clone());
        tokens.insert("bevel".to_owned(), hex);
    }
    let Ok(resolved_svg) = svg_skin::eval_svg_template(&template, logical_w, logical_h, &tokens)
    else {
        return false;
    };
    if !svg_skin::validate_svg_safe_subset(&resolved_svg).valid {
        return false;
    }

    let vb = svg_skin::parse_svg_viewbox(&resolved_svg)
        .unwrap_or([0.0, 0.0, logical_w, logical_h]);
    // A parametric template draws in logical pixels, so a viewBox beyond the rect is deliberate
    // bleed. Fixed artwork (a traced CraftSVG without `{{w}}`/`{{h}}`) has its own units and is
    // fitted into the rect instead.
    let parametric = template.contains("{{");
    let has_bleed = parametric
        && (vb[0] < -0.01
        || vb[1] < -0.01
        || vb[2] > logical_w + 0.5
        || vb[3] > logical_h + 0.5);

    let (raster_w, raster_h, dst_rect) = if has_bleed {
        let bw = vb[2] * ps;
        let bh = vb[3] * ps;
        let rw = (bw.round() as u32).clamp(1, 4096);
        let rh = (bh.round() as u32).clamp(1, 4096);
        (
            rw,
            rh,
            Rect::new(rect.x + vb[0] * ps, rect.y + vb[1] * ps, bw, bh),
        )
    } else {
        let rw = (rect.width.round() as u32).clamp(1, 4096);
        let rh = (rect.height.round() as u32).clamp(1, 4096);
        (rw, rh, rect)
    };

    let Ok(img) = svg_skin::render_svg_to_rgba(&resolved_svg, raster_w, raster_h) else {
        return false;
    };
    let clip = Rect::new(0.0, 0.0, target.width as f32, target.height as f32);
    blit_stretched_clipped(target, &img, dst_rect, clip, 1.0);
    true
}

/// Composite ONLY `NodeSkin` 3-slice endcaps (`left_cap` / `center_tile` / `right_cap`), skipping `nine_slice_bg`.
pub fn composite_node_caps_only(
    target: &mut LayerBuffer,
    rect: Rect,
    skin: &NodeSkin,
    preview_scale: f32,
) -> bool {
    composite_node_skin_caps_inner(target, rect, skin, preview_scale, false)
}

/// Composite `NodeSkin` 9-slice background and/or 3-slice endcaps (`left_cap` / `center_tile` / `right_cap`)
/// onto `target` inside `rect`.
///
/// Endcaps preserve their exact natural aspect ratio without stretching; when a narrow rect cannot fit
/// both caps at full height, both caps scale down proportionally together so neither distorts nor overlaps.
/// Returns `true` if any image layer was composited.
pub fn composite_node_skin_caps(
    target: &mut LayerBuffer,
    rect: Rect,
    skin: &NodeSkin,
    preview_scale: f32,
) -> bool {
    composite_node_skin_caps_inner(target, rect, skin, preview_scale, true)
}

fn composite_node_skin_caps_inner(
    target: &mut LayerBuffer,
    rect: Rect,
    skin: &NodeSkin,
    preview_scale: f32,
    include_nine_slice_bg: bool,
) -> bool {
    if rect.width < 2.0 || rect.height < 2.0 {
        return false;
    }

    let mut rendered = false;

    if include_nine_slice_bg
        && let Some(ref bg_stamp) = skin.nine_slice_bg
        && blit_nine_slice_stamp(target, rect, bg_stamp, preview_scale)
    {
        rendered = true;
    }

    let left_resolved = skin
        .left_cap
        .as_ref()
        .and_then(|st| st.resolve_image().map(|img| (st, img)));
    let right_resolved = skin
        .right_cap
        .as_ref()
        .and_then(|st| st.resolve_image().map(|img| (st, img)));
    let center_resolved = skin
        .center_tile
        .as_ref()
        .and_then(|st| st.resolve_image().map(|img| (st, img)));

    let ps = preview_scale.clamp(0.25, 3.0);

    // Compute natural aspect-ratio dimensions for left & right endcaps at rect height.
    let mut left_dims = left_resolved.as_ref().map(|(st, img)| {
        let s = st.scale.clamp(0.1, 4.0);
        let h = rect.height * s;
        let aspect = img.width().max(1) as f32 / img.height().max(1) as f32;
        (h * aspect, h)
    });
    let mut right_dims = right_resolved.as_ref().map(|(st, img)| {
        let s = st.scale.clamp(0.1, 4.0);
        let h = rect.height * s;
        let aspect = img.width().max(1) as f32 / img.height().max(1) as f32;
        (h * aspect, h)
    });

    // Prevent left and right caps from colliding on narrow rects while preserving exact aspect ratios.
    let combined_w = left_dims.map_or(0.0, |(w, _)| w) + right_dims.map_or(0.0, |(w, _)| w);
    if combined_w > rect.width && combined_w > 1e-4 {
        let shrink = rect.width / combined_w;
        if let Some((w, h)) = left_dims.as_mut() {
            *w *= shrink;
            *h *= shrink;
        }
        if let Some((w, h)) = right_dims.as_mut() {
            *w *= shrink;
            *h *= shrink;
        }
    }

    let left_reserved_w = left_dims.map_or(0.0, |(w, _)| w);
    let right_reserved_w = right_dims.map_or(0.0, |(w, _)| w);

    // 1. Center tile fills strictly between the left and right cap boundaries without distorting.
    if let Some((st, img)) = center_resolved {
        let mid_x = rect.x + left_reserved_w;
        let mid_w = (rect.width - left_reserved_w - right_reserved_w).max(0.0);
        if mid_w >= 0.5 {
            let span = Rect::new(
                mid_x + st.offset[0] * ps,
                rect.y + st.offset[1] * ps,
                mid_w,
                rect.height,
            );
            blit_tiled_horizontal(target, &img, span, st.opacity.clamp(0.0, 1.0));
            rendered = true;
        }
    }

    // 2. Left cap rendered at natural aspect ratio aligned to left edge.
    if let (Some((st, img)), Some((cw, ch))) = (left_resolved, left_dims) {
        let dst = Rect::new(
            rect.x + st.offset[0] * ps,
            rect.center_y() - ch * 0.5 + st.offset[1] * ps,
            cw,
            ch,
        );
        let clip = Rect::new(0.0, 0.0, target.width as f32, target.height as f32);
        blit_stretched_clipped(target, &img, dst, clip, st.opacity.clamp(0.0, 1.0));
        rendered = true;
    }

    // 3. Right cap rendered at natural aspect ratio aligned to right edge.
    if let (Some((st, img)), Some((cw, ch))) = (right_resolved, right_dims) {
        let dst = Rect::new(
            rect.right() - cw + st.offset[0] * ps,
            rect.center_y() - ch * 0.5 + st.offset[1] * ps,
            cw,
            ch,
        );
        let clip = Rect::new(0.0, 0.0, target.width as f32, target.height as f32);
        blit_stretched_clipped(target, &img, dst, clip, st.opacity.clamp(0.0, 1.0));
        rendered = true;
    }

    rendered
}

/// Composite all per-node `skin.ornaments` onto `05_ornaments` relative to `rect`
/// without affecting widget hitboxes, auto-layout bounds, or typography.
/// Returns the number of ornament stamps composited.
pub fn composite_node_ornaments(
    target: &mut LayerBuffer,
    rect: Rect,
    skin: &NodeSkin,
    preview_scale: f32,
) -> usize {
    let mut count = 0usize;
    for stamp in &skin.ornaments {
        if composite_stamp_into_layer(target, rect, stamp, preview_scale) {
            count += 1;
        }
    }
    count
}

#[inline]
fn apply_interaction_tone(mut px: [f32; 4], state: InteractionState, opacity: f32) -> [f32; 4] {
    px[3] = (px[3] * opacity).clamp(0.0, 1.0);
    match state {
        InteractionState::Normal => px,
        InteractionState::Hover => [
            (px[0] * 1.08 + 0.03).clamp(0.0, 1.0),
            (px[1] * 1.08 + 0.03).clamp(0.0, 1.0),
            (px[2] * 1.08 + 0.03).clamp(0.0, 1.0),
            px[3],
        ],
        InteractionState::Pressed => [
            (px[0] * 0.90).clamp(0.0, 1.0),
            (px[1] * 0.90).clamp(0.0, 1.0),
            (px[2] * 0.90).clamp(0.0, 1.0),
            px[3],
        ],
        InteractionState::Disabled => {
            let luma = 0.299 * px[0] + 0.587 * px[1] + 0.114 * px[2];
            [
                px[0] * 0.45 + luma * 0.55,
                px[1] * 0.45 + luma * 0.55,
                px[2] * 0.45 + luma * 0.55,
                px[3] * 0.65,
            ]
        }
    }
}

fn sample_rgba_bilinear_toned(
    src: &RgbaImage,
    sx: f32,
    sy: f32,
    state: InteractionState,
    opacity: f32,
) -> [f32; 4] {
    let sw = src.width().max(1) as f32;
    let sh = src.height().max(1) as f32;
    let cx = sx.clamp(0.0, (sw - 1.0).max(0.0));
    let cy = sy.clamp(0.0, (sh - 1.0).max(0.0));
    let x0 = cx.floor() as u32;
    let y0 = cy.floor() as u32;
    let x1 = (x0 + 1).min(src.width() - 1);
    let y1 = (y0 + 1).min(src.height() - 1);
    let fx = cx - x0 as f32;
    let fy = cy - y0 as f32;
    let p00 = src.get_pixel(x0, y0).0;
    let p10 = src.get_pixel(x1, y0).0;
    let p01 = src.get_pixel(x0, y1).0;
    let p11 = src.get_pixel(x1, y1).0;
    let w00 = (1.0 - fx) * (1.0 - fy);
    let w10 = fx * (1.0 - fy);
    let w01 = (1.0 - fx) * fy;
    let w11 = fx * fy;
    // Premultiplied-alpha bilinear interpolation avoids dark/white fringe halos on hand-inked edges.
    let a00 = f32::from(p00[3]) / 255.0;
    let a10 = f32::from(p10[3]) / 255.0;
    let a01 = f32::from(p01[3]) / 255.0;
    let a11 = f32::from(p11[3]) / 255.0;
    let a = a00 * w00 + a10 * w10 + a01 * w01 + a11 * w11;
    if a <= 1e-5 {
        return [0.0, 0.0, 0.0, 0.0];
    }
    let mut rgb = [0.0f32; 3];
    for c in 0..3 {
        let pm = (f32::from(p00[c]) / 255.0) * a00 * w00
            + (f32::from(p10[c]) / 255.0) * a10 * w10
            + (f32::from(p01[c]) / 255.0) * a01 * w01
            + (f32::from(p11[c]) / 255.0) * a11 * w11;
        rgb[c] = (pm / a).clamp(0.0, 1.0);
    }
    apply_interaction_tone([rgb[0], rgb[1], rgb[2], a.clamp(0.0, 1.0)], state, opacity)
}

#[allow(clippy::too_many_arguments)]
fn blit_subrect_toned(
    target: &mut LayerBuffer,
    src: &RgbaImage,
    src_rect: Rect,
    dst_rect: Rect,
    clip: Rect,
    state: InteractionState,
    opacity: f32,
) {
    if src_rect.width < 0.5 || src_rect.height < 0.5 || dst_rect.width < 0.5 || dst_rect.height < 0.5
    {
        return;
    }
    let x_min = dst_rect.x.max(clip.x).max(0.0).floor() as i32;
    let y_min = dst_rect.y.max(clip.y).max(0.0).floor() as i32;
    let x_max = dst_rect
        .right()
        .min(clip.right())
        .min(target.width as f32)
        .ceil() as i32;
    let y_max = dst_rect
        .bottom()
        .min(clip.bottom())
        .min(target.height as f32)
        .ceil() as i32;
    if x_min >= x_max || y_min >= y_max {
        return;
    }
    let inv_dw = 1.0 / dst_rect.width.max(1.0);
    let inv_dh = 1.0 / dst_rect.height.max(1.0);
    for y in y_min..y_max {
        let v = ((y as f32 + 0.5) - dst_rect.y) * inv_dh;
        let sy = src_rect.y + v.clamp(0.0, 1.0) * (src_rect.height - 1.0).max(0.0);
        let row_off = (y as u32) as usize * target.width as usize;
        for x in x_min..x_max {
            let u = ((x as f32 + 0.5) - dst_rect.x) * inv_dw;
            let sx = src_rect.x + u.clamp(0.0, 1.0) * (src_rect.width - 1.0).max(0.0);
            let px = sample_rgba_bilinear_toned(src, sx, sy, state, opacity);
            if px[3] > 1e-4 {
                let idx = row_off + x as usize;
                target.pixels[idx] = blend_over(px, target.pixels[idx]);
            }
        }
    }
}

/// Composite a sculpted/painterly PNG `NodeSkin::image_skin` (`Contain` | `Stretch` | `Cover` |
/// `NineSlice`) onto `target` inside `rect` with interaction-state toning (no per-state recrop).
pub fn composite_node_image_skin_scaled(
    target: &mut LayerBuffer,
    rect: Rect,
    skin: &NodeSkin,
    state: InteractionState,
    preview_scale: f32,
) -> bool {
    let Some(img_skin) = skin.image_skin.as_ref().filter(|s| s.is_configured()) else {
        return false;
    };
    if rect.width < 2.0 || rect.height < 2.0 {
        return false;
    }
    let stamp = SpriteStampSpec::from_path(&img_skin.path, AssetAnchor::CenterFill);
    let Some(img) = stamp.resolve_image() else {
        return false;
    };
    let sw = img.width() as f32;
    let sh = img.height() as f32;
    if sw < 1.0 || sh < 1.0 {
        return false;
    }
    let ps = preview_scale.clamp(0.25, 3.0);
    let opacity = img_skin.opacity.clamp(0.0, 1.0);
    let canvas_clip = Rect::new(0.0, 0.0, target.width as f32, target.height as f32);
    let full_src = Rect::new(0.0, 0.0, sw, sh);

    match img_skin.fit {
        ImageFitMode::Stretch => {
            blit_subrect_toned(target, &img, full_src, rect, canvas_clip, state, opacity);
        }
        ImageFitMode::Contain => {
            let sc = (rect.width / sw).min(rect.height / sh);
            let dw = (sw * sc).max(1.0);
            let dh = (sh * sc).max(1.0);
            let dst = Rect::new(
                rect.x + (rect.width - dw) * 0.5,
                rect.y + (rect.height - dh) * 0.5,
                dw,
                dh,
            );
            blit_subrect_toned(target, &img, full_src, dst, canvas_clip, state, opacity);
        }
        ImageFitMode::Cover => {
            let sc = (rect.width / sw).max(rect.height / sh);
            let dw = (sw * sc).max(1.0);
            let dh = (sh * sc).max(1.0);
            let dst = Rect::new(
                rect.x + (rect.width - dw) * 0.5,
                rect.y + (rect.height - dh) * 0.5,
                dw,
                dh,
            );
            let clip = Rect::new(
                rect.x.max(0.0),
                rect.y.max(0.0),
                rect.width.min(target.width as f32 - rect.x.max(0.0)).max(0.0),
                rect.height.min(target.height as f32 - rect.y.max(0.0)).max(0.0),
            );
            blit_subrect_toned(target, &img, full_src, dst, clip, state, opacity);
        }
        ImageFitMode::NineSlice {
            left,
            top,
            right,
            bottom,
        } => {
            let sl = left.clamp(0.0, sw * 0.48);
            let sr = right.clamp(0.0, sw * 0.48);
            let st = top.clamp(0.0, sh * 0.48);
            let sb = bottom.clamp(0.0, sh * 0.48);
            let dl_raw = sl * ps;
            let dr_raw = sr * ps;
            let dt_raw = st * ps;
            let db_raw = sb * ps;
            let sx_shrink = if dl_raw + dr_raw > rect.width && dl_raw + dr_raw > 0.0 {
                rect.width / (dl_raw + dr_raw)
            } else {
                1.0
            };
            let sy_shrink = if dt_raw + db_raw > rect.height && dt_raw + db_raw > 0.0 {
                rect.height / (dt_raw + db_raw)
            } else {
                1.0
            };
            let dl = dl_raw * sx_shrink;
            let dr = dr_raw * sx_shrink;
            let dt = dt_raw * sy_shrink;
            let db = db_raw * sy_shrink;
            let sx_cuts = [0.0, sl, (sw - sr).max(sl), sw];
            let sy_cuts = [0.0, st, (sh - sb).max(st), sh];
            let dx_cuts = [rect.x, rect.x + dl, (rect.right() - dr).max(rect.x + dl), rect.right()];
            let dy_cuts = [rect.y, rect.y + dt, (rect.bottom() - db).max(rect.y + dt), rect.bottom()];
            for r in 0..3 {
                for c in 0..3 {
                    let s_r = Rect::new(
                        sx_cuts[c],
                        sy_cuts[r],
                        (sx_cuts[c + 1] - sx_cuts[c]).max(0.0),
                        (sy_cuts[r + 1] - sy_cuts[r]).max(0.0),
                    );
                    let d_r = Rect::new(
                        dx_cuts[c],
                        dy_cuts[r],
                        (dx_cuts[c + 1] - dx_cuts[c]).max(0.0),
                        (dy_cuts[r + 1] - dy_cuts[r]).max(0.0),
                    );
                    blit_subrect_toned(target, &img, s_r, d_r, canvas_clip, state, opacity);
                }
            }
        }
    }
    true
}
