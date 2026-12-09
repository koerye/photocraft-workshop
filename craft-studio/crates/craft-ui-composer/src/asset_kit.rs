use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use image::RgbaImage;
use serde::{Deserialize, Serialize};

use crate::baker::{LayerBuffer, blend_over};
use crate::layout::Rect;
use crate::svg_skin;

/// Placement anchor for a hybrid sprite/PS-painted stamp relative to a target widget or panel rect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AssetAnchor {
    /// Centered horizontally along the top border, straddling outside/inside the upper edge
    /// (ideal for architectural eaves, scroll ribbons, and mascot crowns).
    #[default]
    TopStraddle,
    /// Straddling the top-left corner outward (blossoms, filigree, hanging lantern).
    TopLeftOutset,
    /// Straddling the top-right corner outward (close badge, blossom sprig, wax seal).
    TopRightOutset,
    /// Straddling the bottom-left corner outward.
    BottomLeftOutset,
    /// Straddling the bottom-right corner outward (vermilion stamp, seal).
    BottomRightOutset,
    /// Centered horizontally along the bottom edge (floating action bar / crest).
    BottomStraddle,
    /// Fitted proportionally inside the target rectangle (item icons, hero portraits).
    CenterFill,
}

/// A single artist-painted, PS-exported transparent PNG, or vector SVG stamp that composites cleanly
/// onto `05_ornaments` or `06_components_overlay` without disturbing 9-slice borders.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpriteStampSpec {
    /// Optional PNG or SVG file path (absolute or relative to the current working directory).
    #[serde(default)]
    pub path: Option<String>,
    /// Optional inline SVG markup rasterized crisply at exact target pixel dimensions via `resvg`.
    #[serde(default)]
    pub svg_inline: Option<String>,
    /// Semantic anchor relative to the target box.
    #[serde(default)]
    pub anchor: AssetAnchor,
    /// Pixel offset `(dx, dy)` applied after anchor placement.
    #[serde(default)]
    pub offset: [f32; 2],
    /// Uniform scale multiplier (`1.0` = natural size or anchor-relative default).
    #[serde(default = "default_scale")]
    pub scale: f32,
    /// Opacity multiplier in `[0.0, 1.0]`.
    #[serde(default = "default_opacity")]
    pub opacity: f32,
    /// Runtime-only in-memory RGBA buffer injected directly from PhotoCraft's live PS canvas.
    #[serde(skip)]
    pub inline_rgba: Option<Arc<RgbaImage>>,
    /// Where this artwork came from when a reference image drives the style (see [`TraceProvenance`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<TraceProvenance>,
}

/// Source workflow that produced an ornament or skin artwork.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProvenanceKind {
    /// Vectorized from a reference region via `Unlimited-SVG` / CraftSVG safe subset.
    #[default]
    VectorTrace,
    /// Reference-conditioned sculpted/painterly raster PNG (e.g., NanoBanana3 + W3C decontamination).
    GeneratedRaster,
}

/// Record that an ornament or skin was vectorized from a reference image region (or generated as a
/// reference-conditioned sculpted raster asset), with verifiable evidence. With `StyleDNA.reference_images`
/// set, the linter requires it on every ornament and skin: hand-drawn stand-ins (`UNTRACED_ORNAMENT`) and
/// incomplete traces (`TRACE_INCOMPLETE`) are penalized.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TraceProvenance {
    /// Production track (`vector_trace` default for backward compatibility, or `generated_raster`).
    #[serde(default)]
    pub kind: ProvenanceKind,
    /// Reference image the region was traced or conditioned from.
    #[serde(default)]
    pub source: String,
    /// Normalized crop `[x0, y0, x1, y1]` in the reference.
    #[serde(default)]
    pub crop: [f32; 4],
    #[serde(default)]
    pub silhouette_iou: f32,
    #[serde(default)]
    pub mean_delta_e: f32,
    /// Sides of the crop the traced artwork was cut by (`top` / `right` / `bottom` / `left`).
    #[serde(default)]
    pub cut_edges: Vec<String>,
    /// The agent completed the cut / occluded parts (mirror, extend, merge, strip background).
    #[serde(default)]
    pub completed: bool,
    /// Completion or extension steps applied, in order (audit trail).
    #[serde(default)]
    pub operations: Vec<String>,
    /// Set for variants derived from another traced artwork (recolor, state, resize).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub derived_from: Option<String>,
    /// Generator model identifier when `kind == GeneratedRaster` (e.g., `"nanobanana3"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Lowercase hex SHA-256 of the decontaminated raster PNG when `kind == GeneratedRaster`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
}

impl TraceProvenance {
    /// Complete when a vector trace has no uncompleted cuts, or when a generated raster records
    /// its reference source and SHA-256 digest honestly (without faking SVG IoU).
    pub fn is_complete(&self) -> bool {
        match self.kind {
            ProvenanceKind::VectorTrace => self.cut_edges.is_empty() || self.completed,
            ProvenanceKind::GeneratedRaster => {
                !self.source.trim().is_empty()
                    && self.sha256.as_deref().is_some_and(|h| h.trim().len() >= 16)
            }
        }
    }
}

const fn default_scale() -> f32 {
    1.0
}

const fn default_opacity() -> f32 {
    1.0
}

impl Default for SpriteStampSpec {
    fn default() -> Self {
        Self { provenance: None,
            path: None,
            svg_inline: None,
            anchor: AssetAnchor::TopStraddle,
            offset: [0.0, 0.0],
            scale: 1.0,
            opacity: 1.0,
            inline_rgba: None,
        }
    }
}

impl SpriteStampSpec {
    /// Create an in-memory stamp directly from an RGBA image (e.g. PhotoCraft live PS bridge).
    pub fn from_rgba(image: Arc<RgbaImage>, anchor: AssetAnchor) -> Self {
        Self { provenance: None,
            path: None,
            svg_inline: None,
            anchor,
            offset: [0.0, 0.0],
            scale: 1.0,
            opacity: 1.0,
            inline_rgba: Some(image),
        }
    }

    /// Create an in-memory stamp from straight RGBA8 raw bytes (avoids requiring callers to depend on `image`).
    pub fn from_rgba_raw(width: u32, height: u32, raw: Vec<u8>, anchor: AssetAnchor) -> Option<Self> {
        let img = RgbaImage::from_raw(width, height, raw)?;
        Some(Self::from_rgba(Arc::new(img), anchor))
    }

    /// Create a file-backed PNG or SVG stamp.
    pub fn from_path(path: impl Into<String>, anchor: AssetAnchor) -> Self {
        Self { provenance: None,
            path: Some(path.into()),
            svg_inline: None,
            anchor,
            offset: [0.0, 0.0],
            scale: 1.0,
            opacity: 1.0,
            inline_rgba: None,
        }
    }

    /// Create an inline vector SVG stamp rasterized cleanly via `resvg`.
    pub fn from_svg_inline(svg: impl Into<String>, anchor: AssetAnchor) -> Self {
        Self { provenance: None,
            path: None,
            svg_inline: Some(svg.into()),
            anchor,
            offset: [0.0, 0.0],
            scale: 1.0,
            opacity: 1.0,
            inline_rgba: None,
        }
    }

    /// Returns `true` if this stamp references an in-memory buffer, inline SVG, or a disk path.
    pub fn is_configured(&self) -> bool {
        self.inline_rgba.is_some()
            || self
                .svg_inline
                .as_deref()
                .is_some_and(|s| !s.trim().is_empty())
            || self
                .path
                .as_deref()
                .is_some_and(|p| !p.trim().is_empty())
    }

    /// Load SVG markup when this stamp is backed by `svg_inline` or a `.svg` file path.
    pub fn load_svg_source(&self) -> Option<String> {
        if let Some(svg) = self.svg_inline.as_deref()
            && !svg.trim().is_empty()
        {
            return Some(svg.to_owned());
        }
        let path = self.path.as_deref()?.trim();
        if path.is_empty() {
            return None;
        }
        let is_svg_ext = Path::new(path)
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"));
        if is_svg_ext {
            std::fs::read_to_string(path).ok()
        } else {
            None
        }
    }

    /// Resolve the backing RGBA image (checking live in-memory buffer first, then SVG rasterization,
    /// then cached PNG disk load).
    pub fn resolve_image(&self) -> Option<Arc<RgbaImage>> {
        if let Some(ref img) = self.inline_rgba {
            return Some(Arc::clone(img));
        }
        if let Some(svg) = self.load_svg_source() {
            if !svg_skin::validate_svg_safe_subset(&svg).valid {
                return None;
            }
            let (nw, nh) = svg_skin::parse_svg_natural_size(&svg).ok()?;
            let s = self.scale.clamp(0.05, 8.0);
            let (tw, th) = clamp_svg_raster_dims(nw * s, nh * s);
            return svg_skin::render_svg_to_rgba(&svg, tw, th).ok();
        }
        let path = self.path.as_deref()?.trim();
        if path.is_empty() {
            return None;
        }
        load_png_cached(Path::new(path))
    }
}

fn clamp_svg_raster_dims(w: f32, h: f32) -> (u32, u32) {
    let mut rw = w.max(1.0);
    let mut rh = h.max(1.0);
    let max_d = rw.max(rh);
    if max_d > 4096.0 {
        let s = 4096.0 / max_d;
        rw *= s;
        rh *= s;
    }
    let min_d = rw.min(rh);
    if min_d < 16.0 {
        let s = (16.0 / min_d).min(4096.0 / rw.max(rh).max(1.0));
        rw *= s;
        rh *= s;
    }
    (
        (rw.round() as u32).clamp(16, 4096),
        (rh.round() as u32).clamp(16, 4096),
    )
}

const MAX_PNG_CACHE_ENTRIES: usize = 128;

#[derive(Debug)]
struct BoundedLruCache<K, V> {
    max_entries: usize,
    tick: u64,
    entries: HashMap<K, (V, u64)>,
}

impl<K: Eq + std::hash::Hash + Clone, V: Clone> BoundedLruCache<K, V> {
    fn new(max_entries: usize) -> Self {
        Self {
            max_entries,
            tick: 0,
            entries: HashMap::new(),
        }
    }

    fn get(&mut self, key: &K) -> Option<V> {
        self.tick = self.tick.wrapping_add(1);
        let tick = self.tick;
        let entry = self.entries.get_mut(key)?;
        entry.1 = tick;
        Some(entry.0.clone())
    }

    fn insert(&mut self, key: K, val: V) {
        if self.max_entries == 0 {
            return;
        }
        if !self.entries.contains_key(&key) && self.entries.len() >= self.max_entries {
            let oldest = self
                .entries
                .iter()
                .min_by_key(|(_, (_, last_used))| *last_used)
                .map(|(k, _)| k.clone());
            if let Some(evict_k) = oldest {
                self.entries.remove(&evict_k);
            }
        }
        self.tick = self.tick.wrapping_add(1);
        self.entries.insert(key, (val, self.tick));
    }
}

/// Extract `(mtime_ns, file_len)` so disk modifications cleanly invalidate PNG caches.
fn file_mtime_and_len(path: &Path) -> Option<(u64, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    let len = meta.len();
    let mtime_ns = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0u64, |d| {
            d.as_secs()
                .wrapping_mul(1_000_000_000)
                .wrapping_add(u64::from(d.subsec_nanos()))
        });
    Some((mtime_ns, len))
}

type ResizedPngKey = (PathBuf, u64, u64, u32, u32);
type ResizedPngCacheMap = BoundedLruCache<ResizedPngKey, Arc<RgbaImage>>;

fn resized_png_cache() -> &'static Mutex<ResizedPngCacheMap> {
    static CACHE: OnceLock<Mutex<ResizedPngCacheMap>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(BoundedLruCache::new(MAX_PNG_CACHE_ENTRIES)))
}

fn lanczos_downscale_cached(
    key_path: Option<&str>,
    src: &RgbaImage,
    rw: u32,
    rh: u32,
) -> Arc<RgbaImage> {
    let key = key_path.and_then(|p| {
        let path = Path::new(p);
        let (mtime_ns, len) = file_mtime_and_len(path)?;
        Some((path.to_path_buf(), mtime_ns, len, rw, rh))
    });
    if let Some(ref k) = key
        && let Ok(mut guard) = resized_png_cache().lock()
        && let Some(hit) = guard.get(k)
    {
        return hit;
    }
    let resized = Arc::new(image::imageops::resize(
        src,
        rw,
        rh,
        image::imageops::FilterType::Lanczos3,
    ));
    if let Some(k) = key
        && let Ok(mut guard) = resized_png_cache().lock()
    {
        guard.insert(k, Arc::clone(&resized));
    }
    resized
}

/// Reusable hybrid sprite/PS-painted AssetKit attached to a `StyleDNA`.
///
/// Allows AI Agents and artists to combine deterministic SDF 9-slice frames with hand-painted
/// architectural crowns, corner sprigs, wax seals, close badges, and custom item/hero icons.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AssetKit {
    /// Optional human-readable kit identifier (e.g. `"xianxia_palace_kit"`).
    #[serde(default)]
    pub name: String,
    /// Optional out-of-bounds top crown / roof eave / ribbon stamp straddling the root HeroFrame.
    #[serde(default)]
    pub hero_crown: Option<SpriteStampSpec>,
    /// Optional four corner decal overlays (blossoms, brass filigree, chains, ink washes).
    #[serde(default)]
    pub corner_tl: Option<SpriteStampSpec>,
    #[serde(default)]
    pub corner_tr: Option<SpriteStampSpec>,
    #[serde(default)]
    pub corner_bl: Option<SpriteStampSpec>,
    #[serde(default)]
    pub corner_br: Option<SpriteStampSpec>,
    /// Optional custom close badge sprite replacing the procedural straddling `×` button.
    #[serde(default)]
    pub close_badge: Option<SpriteStampSpec>,
    /// Optional custom bottom straddling crest or footer ribbon.
    #[serde(default)]
    pub footer_crest: Option<SpriteStampSpec>,
    /// Named icon/portrait stamps keyed by `IconSlot.stamp_key` or `HeroStage.stamp_key` (or node `id`).
    #[serde(default)]
    pub icon_stamps: BTreeMap<String, SpriteStampSpec>,
}

impl AssetKit {
    /// Returns `true` if any stamp slot in this kit is active.
    pub fn is_empty(&self) -> bool {
        self.hero_crown.as_ref().is_none_or(|s| !s.is_configured())
            && self.corner_tl.as_ref().is_none_or(|s| !s.is_configured())
            && self.corner_tr.as_ref().is_none_or(|s| !s.is_configured())
            && self.corner_bl.as_ref().is_none_or(|s| !s.is_configured())
            && self.corner_br.as_ref().is_none_or(|s| !s.is_configured())
            && self.close_badge.as_ref().is_none_or(|s| !s.is_configured())
            && self.footer_crest.as_ref().is_none_or(|s| !s.is_configured())
            && self.icon_stamps.values().all(|s| !s.is_configured())
    }

    /// Look up an icon/portrait stamp by explicit `stamp_key` or fallback node `id`.
    pub fn find_icon_stamp(&self, stamp_key: Option<&str>, node_id: &str) -> Option<&SpriteStampSpec> {
        if let Some(key) = stamp_key
            && let Some(spec) = self.icon_stamps.get(key)
            && spec.is_configured()
        {
            return Some(spec);
        }
        if !node_id.is_empty()
            && let Some(spec) = self.icon_stamps.get(node_id)
            && spec.is_configured()
        {
            return Some(spec);
        }
        None
    }

    /// Count how many active configured stamps exist in this kit.
    pub fn configured_stamp_count(&self) -> usize {
        let mut n = 0usize;
        for opt in [
            &self.hero_crown,
            &self.corner_tl,
            &self.corner_tr,
            &self.corner_bl,
            &self.corner_br,
            &self.close_badge,
            &self.footer_crest,
        ] {
            if opt.as_ref().is_some_and(SpriteStampSpec::is_configured) {
                n += 1;
            }
        }
        n + self
            .icon_stamps
            .values()
            .filter(|s| s.is_configured())
            .count()
    }
}

type StampPngKey = (PathBuf, u64, u64);
static STAMP_PNG_CACHE: OnceLock<Mutex<BoundedLruCache<StampPngKey, Arc<RgbaImage>>>> =
    OnceLock::new();

fn load_png_cached(path: &Path) -> Option<Arc<RgbaImage>> {
    let (mtime_ns, len) = file_mtime_and_len(path)?;
    let key = (path.to_path_buf(), mtime_ns, len);
    let cache =
        STAMP_PNG_CACHE.get_or_init(|| Mutex::new(BoundedLruCache::new(MAX_PNG_CACHE_ENTRIES)));
    if let Ok(mut guard) = cache.lock()
        && let Some(img) = guard.get(&key)
    {
        return Some(img);
    }
    let dyn_img = image::open(path).ok()?;
    let rgba = Arc::new(dyn_img.to_rgba8());
    if let Ok(mut guard) = cache.lock() {
        guard.insert(key, Arc::clone(&rgba));
    }
    Some(rgba)
}

fn compute_stamp_placement(
    host_rect: Rect,
    stamp: &SpriteStampSpec,
    natural_w: f32,
    natural_h: f32,
    preview_scale: f32,
) -> (f32, f32, f32, f32) {
    let s = stamp.scale.clamp(0.05, 8.0);
    let ps = preview_scale.clamp(0.25, 3.0);
    let aspect = (natural_w / natural_h.max(1e-4)).max(1e-4);

    match stamp.anchor {
        AssetAnchor::CenterFill => {
            let max_w = (host_rect.width * 0.86 * s).max(4.0);
            let max_h = (host_rect.height * 0.86 * s).max(4.0);
            let (dw, dh) = if max_w / max_h > aspect {
                (max_h * aspect, max_h)
            } else {
                (max_w, max_w / aspect)
            };
            (
                dw,
                dh,
                host_rect.center_x() - dw * 0.5 + stamp.offset[0] * ps,
                host_rect.center_y() - dh * 0.5 + stamp.offset[1] * ps,
            )
        }
        AssetAnchor::TopStraddle => {
            // Fit proportionally to panel width unless the sprite is naturally smaller.
            let target_w = (natural_w * ps * s).min(host_rect.width * 1.12 * s).max(24.0);
            let target_h = (target_w / aspect).max(12.0);
            (
                target_w,
                target_h,
                host_rect.center_x() - target_w * 0.5 + stamp.offset[0] * ps,
                host_rect.y - target_h * 0.52 + stamp.offset[1] * ps,
            )
        }
        AssetAnchor::BottomStraddle => {
            let target_w = (natural_w * ps * s).min(host_rect.width * 0.9 * s).max(24.0);
            let target_h = (target_w / aspect).max(12.0);
            (
                target_w,
                target_h,
                host_rect.center_x() - target_w * 0.5 + stamp.offset[0] * ps,
                host_rect.bottom() - target_h * 0.48 + stamp.offset[1] * ps,
            )
        }
        AssetAnchor::TopLeftOutset => {
            let dw = (natural_w * ps * s).min(host_rect.width * 0.35 * s).max(16.0);
            let dh = (dw / aspect).max(16.0);
            (
                dw,
                dh,
                host_rect.x - dw * 0.34 + stamp.offset[0] * ps,
                host_rect.y - dh * 0.34 + stamp.offset[1] * ps,
            )
        }
        AssetAnchor::TopRightOutset => {
            let dw = (natural_w * ps * s).min(host_rect.width * 0.35 * s).max(16.0);
            let dh = (dw / aspect).max(16.0);
            (
                dw,
                dh,
                host_rect.right() - dw * 0.66 + stamp.offset[0] * ps,
                host_rect.y - dh * 0.34 + stamp.offset[1] * ps,
            )
        }
        AssetAnchor::BottomLeftOutset => {
            let dw = (natural_w * ps * s).min(host_rect.width * 0.35 * s).max(16.0);
            let dh = (dw / aspect).max(16.0);
            (
                dw,
                dh,
                host_rect.x - dw * 0.34 + stamp.offset[0] * ps,
                host_rect.bottom() - dh * 0.66 + stamp.offset[1] * ps,
            )
        }
        AssetAnchor::BottomRightOutset => {
            let dw = (natural_w * ps * s).min(host_rect.width * 0.35 * s).max(16.0);
            let dh = (dw / aspect).max(16.0);
            (
                dw,
                dh,
                host_rect.right() - dw * 0.66 + stamp.offset[0] * ps,
                host_rect.bottom() - dh * 0.66 + stamp.offset[1] * ps,
            )
        }
    }
}

/// Composite a `SpriteStampSpec` onto `target` relative to `host_rect` using smooth bilinear sampling.
/// Vector `.svg` / `svg_inline` stamps are rasterized directly at their exact target rendered pixel size
/// via `resvg` (cached in the 192 MiB LRU cache) for razor-sharp vector scaling on all anchors.
/// Returns `true` if the stamp was resolved and rendered.
pub fn composite_stamp_into_layer(
    target: &mut LayerBuffer,
    host_rect: Rect,
    stamp: &SpriteStampSpec,
    preview_scale: f32,
) -> bool {
    if stamp.opacity <= 1e-4 {
        return false;
    }

    let (img, dst_w, dst_h, dst_x, dst_y) = if stamp.inline_rgba.is_none()
        && let Some(svg) = stamp.load_svg_source()
    {
        if !svg_skin::validate_svg_safe_subset(&svg).valid {
            return false;
        }
        let Ok((nw, nh)) = svg_skin::parse_svg_natural_size(&svg) else {
            return false;
        };
        if nw <= 0.0 || nh <= 0.0 {
            return false;
        }
        let (dw, dh, dx, dy) = compute_stamp_placement(host_rect, stamp, nw, nh, preview_scale);
        let (rw, rh) = clamp_svg_raster_dims(dw, dh);
        let Ok(raster) = svg_skin::render_svg_to_rgba(&svg, rw, rh) else {
            return false;
        };
        (raster, dw, dh, dx, dy)
    } else {
        let Some(img) = stamp.resolve_image() else {
            return false;
        };
        let sw = img.width();
        let sh = img.height();
        if sw == 0 || sh == 0 {
            return false;
        }
        let (dw, dh, dx, dy) =
            compute_stamp_placement(host_rect, stamp, sw as f32, sh as f32, preview_scale);
        // High-quality Lanczos3 downsampling when shrinking painted PNG sprites (> 1.12x shrink)
        // prevents 4-tap point-bilinear pixel skipping and outline muddiness.
        let rw = (dw.round() as u32).clamp(1, 4096);
        let rh = (dh.round() as u32).clamp(1, 4096);
        let img = if (sw as f32 > dw * 1.12 || sh as f32 > dh * 1.12) && rw < sw && rh < sh {
            lanczos_downscale_cached(stamp.path.as_deref(), &img, rw, rh)
        } else {
            img
        };
        (img, dw, dh, dx, dy)
    };

    let sw = img.width();
    let sh = img.height();
    if sw == 0 || sh == 0 {
        return false;
    }

    let opacity = stamp.opacity.clamp(0.0, 1.0);

    // Exact 1:1 integer-snapped pixel blit for freshly rasterized SVGs and Lanczos3-matched PNGs:
    // eliminates subpixel bilinear double-resampling blur on crisp vector ink strokes & glyphs!
    if (dst_w - sw as f32).abs() <= 1.0 && (dst_h - sh as f32).abs() <= 1.0 {
        let ox = dst_x.round() as i32;
        let oy = dst_y.round() as i32;
        let tw = target.width as i32;
        let th = target.height as i32;
        let x0 = ox.max(0);
        let y0 = oy.max(0);
        let x1 = (ox + sw as i32).min(tw);
        let y1 = (oy + sh as i32).min(th);
        for py in y0..y1 {
            let sy = (py - oy) as u32;
            let dst_row = (py as u32 * target.width) as usize;
            for px in x0..x1 {
                let sx = (px - ox) as u32;
                let p = img.get_pixel(sx, sy).0;
                let a = (f32::from(p[3]) / 255.0) * opacity;
                if a > 1e-4 {
                    let sample = [
                        f32::from(p[0]) / 255.0,
                        f32::from(p[1]) / 255.0,
                        f32::from(p[2]) / 255.0,
                        a,
                    ];
                    let idx = dst_row + px as usize;
                    target.pixels[idx] = blend_over(sample, target.pixels[idx]);
                }
            }
        }
        return true;
    }

    let x0 = (dst_x.floor() as i32).max(0) as u32;
    let y0 = (dst_y.floor() as i32).max(0) as u32;
    let x1 = ((dst_x + dst_w).ceil() as i32).clamp(0, target.width as i32) as u32;
    let y1 = ((dst_y + dst_h).ceil() as i32).clamp(0, target.height as i32) as u32;

    for py in y0..y1 {
        let v = ((py as f32 + 0.5 - dst_y) / dst_h.max(1e-4)).clamp(0.0, 1.0);
        let sy = v * (sh.saturating_sub(1)) as f32;
        let iy0 = (sy.floor() as u32).min(sh - 1);
        let iy1 = (iy0 + 1).min(sh - 1);
        let fy = sy - iy0 as f32;

        let dst_row = (py * target.width) as usize;
        for px in x0..x1 {
            let u = ((px as f32 + 0.5 - dst_x) / dst_w.max(1e-4)).clamp(0.0, 1.0);
            let sx = u * (sw.saturating_sub(1)) as f32;
            let ix0 = (sx.floor() as u32).min(sw - 1);
            let ix1 = (ix0 + 1).min(sw - 1);
            let fx = sx - ix0 as f32;

            let p00 = img.get_pixel(ix0, iy0).0;
            let p10 = img.get_pixel(ix1, iy0).0;
            let p01 = img.get_pixel(ix0, iy1).0;
            let p11 = img.get_pixel(ix1, iy1).0;

            // Premultiplied-alpha bilinear interpolation prevents dark fringe halos on translucent edges.
            let w00 = (1.0 - fx) * (1.0 - fy);
            let w10 = fx * (1.0 - fy);
            let w01 = (1.0 - fx) * fy;
            let w11 = fx * fy;

            let a00 = f32::from(p00[3]) / 255.0;
            let a10 = f32::from(p10[3]) / 255.0;
            let a01 = f32::from(p01[3]) / 255.0;
            let a11 = f32::from(p11[3]) / 255.0;

            let out_a = (a00 * w00 + a10 * w10 + a01 * w01 + a11 * w11).clamp(0.0, 1.0);
            let eff_a = (out_a * opacity).clamp(0.0, 1.0);
            if eff_a > 1e-4 && out_a > 1e-5 {
                let inv_a = 1.0 / out_a;
                let mut sample = [0.0_f32; 4];
                for c in 0..3 {
                    let premul = (f32::from(p00[c]) * a00 * w00
                        + f32::from(p10[c]) * a10 * w10
                        + f32::from(p01[c]) * a01 * w01
                        + f32::from(p11[c]) * a11 * w11)
                        / 255.0;
                    sample[c] = (premul * inv_a).clamp(0.0, 1.0);
                }
                sample[3] = eff_a;
                let idx = dst_row + px as usize;
                target.pixels[idx] = blend_over(sample, target.pixels[idx]);
            }
        }
    }
    true
}
