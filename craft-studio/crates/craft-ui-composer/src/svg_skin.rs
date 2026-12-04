use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use image::RgbaImage;
use serde::{Deserialize, Serialize};
use tiny_skia::{Pixmap, Transform};
use usvg::roxmltree;

use crate::baker::{PhotoCraftLayerEntry, PhotoCraftLayerRecipe};
use crate::color::Color;
use crate::color_intel::{
    FunctionalRole, LuminanceKey, MaterialShadowProfile, derive_chromatic_outline,
    resolve_functional_energy, rgb_to_oklch,
};
use crate::error::{Result, UiComposerError};
use crate::style_dna::StyleDNA;
use crate::verify::UiComponentBound;

/// Hard safety limit on parametric SVG template size (16 KiB).
pub const MAX_SVG_TEMPLATE_BYTES: usize = 16_384;

/// Default maximum memory budget for the global SVG rasterization LRU cache (192 MiB for 2K Retina UIs).
pub const DEFAULT_SVG_CACHE_MAX_BYTES: usize = 192 * 1024 * 1024;

/// Allowed W3C XML namespace URIs that are required by standard SVG documents
/// and must not be mistaken for external network URLs.
const ALLOWED_XMLNS_URIS: [&str; 4] = [
    "http://www.w3.org/2000/svg",
    "http://www.w3.org/1999/xlink",
    "http://www.w3.org/xml/1998/namespace",
    "http://www.w3.org/2000/xmlns/",
];

/// Severity level for a CraftSVG safe-subset validation issue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SvgIssueSeverity {
    Error,
    Warning,
}

/// Single diagnostic finding produced by [`validate_svg_safe_subset`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SvgValidationIssue {
    pub severity: SvgIssueSeverity,
    pub code: String,
    pub line: usize,
    pub message: String,
}

/// Structured report returned by [`validate_svg_safe_subset`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SvgValidationReport {
    pub valid: bool,
    pub width: f32,
    pub height: f32,
    pub view_box: [f32; 4],
    pub top_level_groups: Vec<String>,
    pub issues: Vec<SvgValidationIssue>,
    pub warnings: Vec<String>,
}

/// Single top-level group layer entry emitted by [`split_svg_layers`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SvgLayerEntry {
    pub index: usize,
    pub id: String,
    pub safe_name: String,
    pub layer_png: PathBuf,
    pub part_svg: PathBuf,
    pub bbox: [u32; 4],
}

/// Complete manifest emitted by [`split_svg_layers`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SvgSplitManifest {
    pub canvas_width: u32,
    pub canvas_height: u32,
    pub composite_png: PathBuf,
    pub ui_bounds_json: PathBuf,
    pub photocraft_recipe_json: PathBuf,
    pub layers: Vec<SvgLayerEntry>,
}

struct FontDbBundle {
    db: Arc<fontdb::Database>,
    default_family: String,
}

static SHARED_FONTDB: OnceLock<FontDbBundle> = OnceLock::new();

fn init_fontdb_bundle() -> FontDbBundle {
    let mut db = fontdb::Database::new();
    db.load_system_fonts();

    // Choose the best installed CJK-capable sans-serif fallback on this system so
    // Chinese, Japanese, Korean, and Latin UI labels render without tofu boxes.
    let preferred = [
        "Noto Sans SC",
        "Microsoft YaHei",
        "Microsoft YaHei UI",
        "STYuanti",
        "PingFang SC",
        "Hiragino Sans GB",
        "SimHei",
        "Segoe UI",
        "Arial",
    ];
    let mut chosen = "sans-serif".to_owned();
    'outer: for candidate in preferred {
        for face in db.faces() {
            if face
                .families
                .iter()
                .any(|(name, _)| name.eq_ignore_ascii_case(candidate))
            {
                chosen = candidate.to_owned();
                break 'outer;
            }
        }
    }
    if chosen != "sans-serif" {
        db.set_sans_serif_family(chosen.clone());
    }
    FontDbBundle {
        db: Arc::new(db),
        default_family: chosen,
    }
}

/// Return the process-wide shared `fontdb::Database` preloaded with system fonts.
pub fn shared_fontdb() -> Arc<fontdb::Database> {
    Arc::clone(&SHARED_FONTDB.get_or_init(init_fontdb_bundle).db)
}

fn default_usvg_options() -> usvg::Options<'static> {
    let bundle = SHARED_FONTDB.get_or_init(init_fontdb_bundle);
    usvg::Options {
        fontdb: Arc::clone(&bundle.db),
        font_family: bundle.default_family.clone(),
        languages: vec!["zh-CN".to_owned(), "zh".to_owned(), "en".to_owned()],
        ..usvg::Options::default()
    }
}

/// Deterministic 64-bit FNV-1a hash used to key [`SvgRasterCache`].
#[inline]
pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let mut hash = OFFSET_BASIS;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(PRIME);
    }
    hash
}

/// Byte-bounded LRU cache for rasterized SVG RGBA images keyed by `(fnv1a_64(svg), w, h)`.
#[derive(Debug)]
pub struct SvgRasterCache {
    max_bytes: usize,
    current_bytes: usize,
    tick: u64,
    entries: HashMap<(u64, u32, u32), CacheEntry>,
}

#[derive(Debug)]
struct CacheEntry {
    image: Arc<RgbaImage>,
    bytes: usize,
    last_used: u64,
}

impl SvgRasterCache {
    /// Construct a new LRU cache with the specified maximum byte budget.
    pub fn new(max_bytes: usize) -> Self {
        Self {
            max_bytes,
            current_bytes: 0,
            tick: 0,
            entries: HashMap::new(),
        }
    }

    /// Look up a cached rasterization and bump its LRU timestamp.
    pub fn get(&mut self, key: (u64, u32, u32)) -> Option<Arc<RgbaImage>> {
        self.tick = self.tick.wrapping_add(1);
        let tick = self.tick;
        let entry = self.entries.get_mut(&key)?;
        entry.last_used = tick;
        Some(Arc::clone(&entry.image))
    }

    /// Insert a rasterized image into the cache, evicting least-recently-used entries
    /// until `current_bytes <= max_bytes`. Images larger than `max_bytes` are not cached.
    pub fn insert(&mut self, key: (u64, u32, u32), image: Arc<RgbaImage>) {
        let bytes = (image.width() as usize)
            .saturating_mul(image.height() as usize)
            .saturating_mul(4);
        if bytes > self.max_bytes || self.max_bytes == 0 {
            return;
        }
        if let Some(old) = self.entries.remove(&key) {
            self.current_bytes = self.current_bytes.saturating_sub(old.bytes);
        }
        while self.current_bytes.saturating_add(bytes) > self.max_bytes {
            let oldest_key = self
                .entries
                .iter()
                .min_by_key(|(_, e)| e.last_used)
                .map(|(&k, _)| k);
            let Some(evict_k) = oldest_key else {
                break;
            };
            if let Some(removed) = self.entries.remove(&evict_k) {
                self.current_bytes = self.current_bytes.saturating_sub(removed.bytes);
            }
        }
        self.tick = self.tick.wrapping_add(1);
        self.current_bytes = self.current_bytes.saturating_add(bytes);
        self.entries.insert(
            key,
            CacheEntry {
                image,
                bytes,
                last_used: self.tick,
            },
        );
    }

    /// Number of currently cached raster entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` when the cache holds zero entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Current cached pixel buffer size in bytes.
    pub fn current_bytes(&self) -> usize {
        self.current_bytes
    }

    /// Maximum configured byte budget.
    pub fn max_bytes(&self) -> usize {
        self.max_bytes
    }
}

static GLOBAL_SVG_CACHE: OnceLock<Mutex<SvgRasterCache>> = OnceLock::new();

fn global_cache() -> &'static Mutex<SvgRasterCache> {
    GLOBAL_SVG_CACHE.get_or_init(|| Mutex::new(SvgRasterCache::new(DEFAULT_SVG_CACHE_MAX_BYTES)))
}

/// Inspect `(entry_count, current_bytes)` of the process-wide 192 MiB SVG raster LRU cache.
pub fn svg_raster_cache_stats() -> (usize, usize) {
    if let Ok(guard) = global_cache().lock() {
        (guard.len(), guard.current_bytes())
    } else {
        (0, 0)
    }
}

/// Optional preprocessing pass before feeding SVG markup into `usvg 0.48`.
/// `usvg 0.48` natively converts `<feDropShadow>` to blur+offset+merge; this helper
/// stays in place as a single normalization choke point if edge-case SVG rewrites are needed.
fn preprocess_svg_for_resvg(svg: &str) -> Cow<'_, str> {
    Cow::Borrowed(svg)
}

/// Check whether a `http://` or `https://` match at `pos` inside `lower_line` is an
/// allowed standard W3C SVG/XLink XML namespace URI inside an `xmlns` declaration.
fn is_allowed_xmlns_url(lower_line: &str, pos: usize) -> bool {
    let rest = &lower_line[pos..];
    let allowed_uri = ALLOWED_XMLNS_URIS.iter().find(|uri| {
        if !rest.starts_with(*uri) {
            return false;
        }
        let after = &rest[uri.len()..];
        after.is_empty() || after.starts_with('"') || after.starts_with('\'')
    });
    if allowed_uri.is_none() {
        return false;
    }
    let before = lower_line[..pos].trim_end();
    let Some(before_quote) = before.strip_suffix('"').or_else(|| before.strip_suffix('\'')) else {
        return false;
    };
    let before_eq = before_quote.trim_end();
    let Some(before_attr) = before_eq.strip_suffix('=') else {
        return false;
    };
    let attr = before_attr.trim_end();
    attr.ends_with("xmlns")
        || attr
            .rsplit(|c: char| c.is_whitespace() || c == '<')
            .next()
            .is_some_and(|tok| tok == "xmlns" || tok.starts_with("xmlns:"))
}

/// Parse an SVG `viewBox="min_x min_y width height"` attribute string.
fn parse_view_box_attr(raw: &str) -> Option<[f32; 4]> {
    let nums: Vec<f32> = raw
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<f32>().ok())
        .collect();
    if nums.len() == 4 && nums.iter().all(|v| v.is_finite()) && nums[2] > 0.0 && nums[3] > 0.0 {
        Some([nums[0], nums[1], nums[2], nums[3]])
    } else {
        None
    }
}

/// Parse the `viewBox` (falling back to `[0, 0, tree_w, tree_h]`) of an SVG document.
pub fn parse_svg_viewbox(svg_str: &str) -> Result<[f32; 4]> {
    let xml_opt = roxmltree::ParsingOptions {
        allow_dtd: false,
        ..Default::default()
    };
    let doc = roxmltree::Document::parse_with_options(svg_str, xml_opt)
        .map_err(|e| UiComposerError::Svg(format!("XML parse error: {e}")))?;
    let root = doc.root_element();
    if let Some(vb_raw) = root.attribute("viewBox")
        && let Some(vb) = parse_view_box_attr(vb_raw)
    {
        return Ok(vb);
    }
    let processed = preprocess_svg_for_resvg(svg_str);
    let tree = usvg::Tree::from_str(&processed, &default_usvg_options())
        .map_err(|e| UiComposerError::Svg(format!("usvg parse error: {e}")))?;
    let sz = tree.size();
    Ok([0.0, 0.0, sz.width(), sz.height()])
}

/// Parse the natural rendered `(width, height)` of an SVG document via `usvg`.
pub fn parse_svg_natural_size(svg_str: &str) -> Result<(f32, f32)> {
    let processed = preprocess_svg_for_resvg(svg_str);
    let tree = usvg::Tree::from_str(&processed, &default_usvg_options())
        .map_err(|e| UiComposerError::Svg(format!("usvg parse error: {e}")))?;
    let sz = tree.size();
    Ok((sz.width(), sz.height()))
}

fn push_svg_issue_dedup(
    issues: &mut Vec<SvgValidationIssue>,
    severity: SvgIssueSeverity,
    code: &str,
    line: usize,
    message: String,
) {
    if !issues
        .iter()
        .any(|i| i.severity == severity && i.code == code && i.line == line)
    {
        issues.push(SvgValidationIssue {
            severity,
            code: code.to_owned(),
            line,
            message,
        });
    }
}

/// Validate an SVG string against the CraftSVG Safe Subset rules and verify XML + `usvg` parsing.
///
/// Hard-rejects DTD declarations (`<!DOCTYPE`), `<foreignObject>`, `<script>` (including namespaced
/// variants like `<svg:script>`), `on*` event handler attributes, `calc()`, `javascript:`, `file://`,
/// `ftp://`, protocol-relative `//`, external `http://` / `https://` URLs (while permitting standard
/// W3C SVG/XLink `xmlns` declarations), and non-local `<image href>` values (except `data:image/`
/// which emits a warning).
pub fn validate_svg_safe_subset(svg: &str) -> SvgValidationReport {
    let mut issues = Vec::new();
    let mut warnings = Vec::new();

    for (idx, raw_line) in svg.lines().enumerate() {
        let line_no = idx + 1;
        let lower = raw_line.to_ascii_lowercase();

        if lower.contains("<foreignobject") {
            push_svg_issue_dedup(
                &mut issues,
                SvgIssueSeverity::Error,
                "FORBIDDEN_FOREIGN_OBJECT",
                line_no,
                "<foreignObject> is forbidden in CraftSVG safe subset".to_owned(),
            );
        }
        if lower.contains("<script") {
            push_svg_issue_dedup(
                &mut issues,
                SvgIssueSeverity::Error,
                "FORBIDDEN_SCRIPT",
                line_no,
                "<script> is forbidden in CraftSVG safe subset".to_owned(),
            );
        }
        if lower.contains("calc(") {
            push_svg_issue_dedup(
                &mut issues,
                SvgIssueSeverity::Error,
                "FORBIDDEN_CSS_CALC",
                line_no,
                "CSS calc() is unsupported by resvg and forbidden in CraftSVG safe subset"
                    .to_owned(),
            );
        }
        if lower.contains("javascript:") {
            push_svg_issue_dedup(
                &mut issues,
                SvgIssueSeverity::Error,
                "FORBIDDEN_JAVASCRIPT_URI",
                line_no,
                "javascript: URI is forbidden in CraftSVG safe subset".to_owned(),
            );
        }

        // Scan for external http://, https://, file://, or ftp:// URLs while allowing standard W3C xmlns URIs.
        for scheme in ["http://", "https://", "file://", "ftp://"] {
            let mut search_from = 0usize;
            while let Some(rel) = lower[search_from..].find(scheme) {
                let abs_pos = search_from + rel;
                let allowed_ns = (scheme == "http://" || scheme == "https://")
                    && is_allowed_xmlns_url(&lower, abs_pos);
                if !allowed_ns {
                    push_svg_issue_dedup(
                        &mut issues,
                        SvgIssueSeverity::Error,
                        "FORBIDDEN_EXTERNAL_URL",
                        line_no,
                        format!(
                            "external URL ({scheme}...) is forbidden in CraftSVG safe subset"
                        ),
                    );
                    break;
                }
                search_from = abs_pos + scheme.len();
            }
        }

        if lower.contains("data:image") {
            let msg = format!(
                "line {line_no}: embedded data:image URI detected (prefer pure vector paths or AssetKit stamps)"
            );
            warnings.push(msg.clone());
            push_svg_issue_dedup(
                &mut issues,
                SvgIssueSeverity::Warning,
                "EMBEDDED_DATA_IMAGE",
                line_no,
                msg,
            );
        }
    }

    let mut view_box = [0.0_f32; 4];
    let mut top_level_groups = Vec::new();
    let mut has_view_box = false;

    let xml_opt = roxmltree::ParsingOptions {
        allow_dtd: false,
        ..Default::default()
    };
    match roxmltree::Document::parse_with_options(svg, xml_opt) {
        Ok(doc) => {
            let root = doc.root_element();
            if root.tag_name().name() != "svg" {
                push_svg_issue_dedup(
                    &mut issues,
                    SvgIssueSeverity::Error,
                    "ROOT_NOT_SVG",
                    doc.text_pos_at(root.range().start).row as usize,
                    format!(
                        "root XML element must be <svg>, found <{}>",
                        root.tag_name().name()
                    ),
                );
            } else {
                if let Some(vb_raw) = root.attribute("viewBox")
                    && let Some(vb) = parse_view_box_attr(vb_raw)
                {
                    view_box = vb;
                    has_view_box = true;
                }
                for child in root.children().filter(|n| n.is_element()) {
                    if child.tag_name().name() == "g"
                        && let Some(gid) = child.attribute("id")
                        && !gid.trim().is_empty()
                    {
                        top_level_groups.push(gid.to_owned());
                    }
                }
            }

            // Full AST security walk: catches namespaced elements (<svg:script>, <x:foreignObject>),
            // XML-entity-decoded URIs (&#x6a;avascript:), event handlers (on*), protocol-relative //,
            // and unsafe <image href="..."> references.
            for node in doc.descendants().filter(|n| n.is_element()) {
                let elem_line = doc.text_pos_at(node.range().start).row as usize;
                let local_name = node.tag_name().name();

                if local_name.eq_ignore_ascii_case("script") {
                    push_svg_issue_dedup(
                        &mut issues,
                        SvgIssueSeverity::Error,
                        "FORBIDDEN_SCRIPT",
                        elem_line,
                        "<script> is forbidden in CraftSVG safe subset".to_owned(),
                    );
                }
                if local_name.eq_ignore_ascii_case("foreignobject") {
                    push_svg_issue_dedup(
                        &mut issues,
                        SvgIssueSeverity::Error,
                        "FORBIDDEN_FOREIGN_OBJECT",
                        elem_line,
                        "<foreignObject> is forbidden in CraftSVG safe subset".to_owned(),
                    );
                }

                for ns in node.namespaces() {
                    let uri_lower = ns.uri().trim().to_ascii_lowercase();
                    if !uri_lower.is_empty() && !ALLOWED_XMLNS_URIS.contains(&uri_lower.as_str()) {
                        if uri_lower.contains("javascript:") {
                            push_svg_issue_dedup(
                                &mut issues,
                                SvgIssueSeverity::Error,
                                "FORBIDDEN_JAVASCRIPT_URI",
                                elem_line,
                                "javascript: URI in XML namespace is forbidden in CraftSVG safe subset"
                                    .to_owned(),
                            );
                        } else if uri_lower.contains("http://")
                            || uri_lower.contains("https://")
                            || uri_lower.contains("file://")
                            || uri_lower.contains("ftp://")
                            || uri_lower.contains("//")
                        {
                            push_svg_issue_dedup(
                                &mut issues,
                                SvgIssueSeverity::Error,
                                "FORBIDDEN_EXTERNAL_URL",
                                elem_line,
                                format!(
                                    "non-standard external namespace URI `{}` is forbidden in CraftSVG safe subset",
                                    ns.uri()
                                ),
                            );
                        }
                    }
                }

                for attr in node.attributes() {
                    let attr_name = attr.name();
                    let attr_line = doc.text_pos_at(attr.range().start).row as usize;
                    let val_trimmed = attr.value().trim();
                    let val_lower = val_trimmed.to_ascii_lowercase();

                    // Reject any DOM event handler attribute (onclick, onload, onerror, etc.)
                    if attr_name.len() > 2 && attr_name[..2].eq_ignore_ascii_case("on") {
                        push_svg_issue_dedup(
                            &mut issues,
                            SvgIssueSeverity::Error,
                            "FORBIDDEN_EVENT_HANDLER",
                            attr_line,
                            format!(
                                "event handler attribute `{attr_name}` is forbidden in CraftSVG safe subset"
                            ),
                        );
                    }

                    if val_lower.contains("calc(") {
                        push_svg_issue_dedup(
                            &mut issues,
                            SvgIssueSeverity::Error,
                            "FORBIDDEN_CSS_CALC",
                            attr_line,
                            "CSS calc() is unsupported by resvg and forbidden in CraftSVG safe subset"
                                .to_owned(),
                        );
                    }

                    let compact: String = val_lower
                        .chars()
                        .filter(|c| !c.is_ascii_whitespace() && !c.is_ascii_control())
                        .collect();
                    if compact.contains("javascript:") {
                        push_svg_issue_dedup(
                            &mut issues,
                            SvgIssueSeverity::Error,
                            "FORBIDDEN_JAVASCRIPT_URI",
                            attr_line,
                            format!(
                                "javascript: URI in attribute `{attr_name}` is forbidden in CraftSVG safe subset"
                            ),
                        );
                    }

                    let is_allowed_ns_attr = attr_name.eq_ignore_ascii_case("xmlns")
                        && ALLOWED_XMLNS_URIS.contains(&val_lower.as_str());
                    if !is_allowed_ns_attr {
                        if val_lower.contains("file://")
                            || val_lower.contains("ftp://")
                            || val_lower.contains("http://")
                            || val_lower.contains("https://")
                        {
                            push_svg_issue_dedup(
                                &mut issues,
                                SvgIssueSeverity::Error,
                                "FORBIDDEN_EXTERNAL_URL",
                                attr_line,
                                format!(
                                    "external URL in attribute `{attr_name}` is forbidden in CraftSVG safe subset"
                                ),
                            );
                        } else if !val_lower.starts_with("data:image/") && val_lower.contains("//")
                        {
                            push_svg_issue_dedup(
                                &mut issues,
                                SvgIssueSeverity::Error,
                                "FORBIDDEN_EXTERNAL_URL",
                                attr_line,
                                format!(
                                    "protocol-relative URL (//...) in attribute `{attr_name}` is forbidden in CraftSVG safe subset"
                                ),
                            );
                        }
                    }

                    if local_name.eq_ignore_ascii_case("image")
                        && attr_name.eq_ignore_ascii_case("href")
                        && !val_trimmed.is_empty()
                    {
                        if val_lower.starts_with("data:image/") {
                            let msg = format!(
                                "line {attr_line}: embedded data:image URI detected (prefer pure vector paths or AssetKit stamps)"
                            );
                            if !issues
                                .iter()
                                .any(|i| i.code == "EMBEDDED_DATA_IMAGE" && i.line == attr_line)
                            {
                                warnings.push(msg.clone());
                                push_svg_issue_dedup(
                                    &mut issues,
                                    SvgIssueSeverity::Warning,
                                    "EMBEDDED_DATA_IMAGE",
                                    attr_line,
                                    msg,
                                );
                            }
                        } else if !val_trimmed.starts_with('#') {
                            push_svg_issue_dedup(
                                &mut issues,
                                SvgIssueSeverity::Error,
                                "FORBIDDEN_IMAGE_HREF",
                                attr_line,
                                format!(
                                    "<image> href `{val_trimmed}` is forbidden (only local # references or data:image/ URIs are allowed)"
                                ),
                            );
                        }
                    }
                }

                if local_name.eq_ignore_ascii_case("style")
                    && let Some(css_text) = node.text()
                {
                    let css_lower = css_text.to_ascii_lowercase();
                    if css_lower.contains("javascript:") {
                        push_svg_issue_dedup(
                            &mut issues,
                            SvgIssueSeverity::Error,
                            "FORBIDDEN_JAVASCRIPT_URI",
                            elem_line,
                            "javascript: URI inside <style> is forbidden in CraftSVG safe subset"
                                .to_owned(),
                        );
                    }
                    if css_lower.contains("url(//")
                        || css_lower.contains("url(\"//")
                        || css_lower.contains("url('//")
                    {
                        push_svg_issue_dedup(
                            &mut issues,
                            SvgIssueSeverity::Error,
                            "FORBIDDEN_EXTERNAL_URL",
                            elem_line,
                            "protocol-relative URL inside <style> is forbidden in CraftSVG safe subset"
                                .to_owned(),
                        );
                    }
                }
            }
        }
        Err(err) => {
            push_svg_issue_dedup(
                &mut issues,
                SvgIssueSeverity::Error,
                "XML_PARSE_ERROR",
                err.pos().row as usize,
                format!("invalid SVG XML: {err}"),
            );
        }
    }

    let mut width = 0.0_f32;
    let mut height = 0.0_f32;
    let processed = preprocess_svg_for_resvg(svg);
    match usvg::Tree::from_str(&processed, &default_usvg_options()) {
        Ok(tree) => {
            let sz = tree.size();
            width = sz.width();
            height = sz.height();
            if !has_view_box {
                view_box = [0.0, 0.0, width, height];
            }
        }
        Err(err) => {
            issues.push(SvgValidationIssue {
                severity: SvgIssueSeverity::Error,
                code: "USVG_PARSE_ERROR".to_owned(),
                line: 1,
                message: format!("usvg failed to parse SVG: {err}"),
            });
        }
    }

    let valid = !issues.iter().any(|i| i.severity == SvgIssueSeverity::Error);
    SvgValidationReport {
        valid,
        width,
        height,
        view_box,
        top_level_groups,
        issues,
        warnings,
    }
}

/// Geometry descriptor for a dark/high-contrast stroked vector shell extracted from an evaluated SVG.
#[derive(Debug, Clone)]
struct StrokedShellGeom {
    line: usize,
    parent_id: usize,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    stroke_width: f32,
}

fn parse_svg_hex_luma(raw: &str) -> Option<f32> {
    let s = raw.trim();
    if s.eq_ignore_ascii_case("none") || s.eq_ignore_ascii_case("transparent") || s.starts_with("url(") {
        return None;
    }
    if s.eq_ignore_ascii_case("black") {
        return Some(0.0);
    }
    if s.eq_ignore_ascii_case("white") {
        return Some(1.0);
    }
    let hex = s.strip_prefix('#')?;
    let (r, g, b) = match hex.len() {
        3 => {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
            (r, g, b)
        }
        6 | 8 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            (r, g, b)
        }
        _ => return None,
    };
    Some((0.2126 * f32::from(r) + 0.7152 * f32::from(g) + 0.0722 * f32::from(b)) / 255.0)
}

fn parse_translate_xy(transform: Option<&str>) -> (f32, f32) {
    let Some(t) = transform else {
        return (0.0, 0.0);
    };
    let Some(pos) = t.find("translate(") else {
        return (0.0, 0.0);
    };
    let rest = &t[pos + 10..];
    let Some(end) = rest.find(')') else {
        return (0.0, 0.0);
    };
    let nums: Vec<f32> = rest[..end]
        .split(|c: char| c == ',' || c.is_ascii_whitespace())
        .filter_map(|p| p.trim().parse::<f32>().ok())
        .collect();
    match nums.as_slice() {
        [dx] => (*dx, 0.0),
        [dx, dy, ..] => (*dx, *dy),
        _ => (0.0, 0.0),
    }
}

fn approximate_path_bbox(d: &str) -> Option<(f32, f32, f32, f32)> {
    let mut xs = Vec::new();
    let mut ys = Vec::new();
    let bytes = d.as_bytes();
    let mut i = 0usize;
    let mut cmd = b' ';
    let mut cur_x = 0.0_f32;
    let mut cur_y = 0.0_f32;

    let parse_next_num = |idx: &mut usize| -> Option<f32> {
        while *idx < bytes.len()
            && (bytes[*idx].is_ascii_whitespace() || bytes[*idx] == b',')
        {
            *idx += 1;
        }
        if *idx >= bytes.len() {
            return None;
        }
        let start = *idx;
        if bytes[*idx] == b'+' || bytes[*idx] == b'-' {
            *idx += 1;
        }
        let mut saw_digit = false;
        while *idx < bytes.len() && (bytes[*idx].is_ascii_digit() || bytes[*idx] == b'.') {
            if bytes[*idx].is_ascii_digit() {
                saw_digit = true;
            }
            *idx += 1;
        }
        if !saw_digit {
            *idx = start;
            return None;
        }
        d[start..*idx].parse::<f32>().ok()
    };

    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b',') {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        if bytes[i].is_ascii_alphabetic() {
            cmd = bytes[i];
            i += 1;
        }
        match cmd {
            b'M' | b'L' | b'T' => {
                if let (Some(x), Some(y)) = (parse_next_num(&mut i), parse_next_num(&mut i)) {
                    cur_x = x;
                    cur_y = y;
                    xs.push(cur_x);
                    ys.push(cur_y);
                } else {
                    break;
                }
            }
            b'm' | b'l' | b't' => {
                if let (Some(dx), Some(dy)) = (parse_next_num(&mut i), parse_next_num(&mut i)) {
                    cur_x += dx;
                    cur_y += dy;
                    xs.push(cur_x);
                    ys.push(cur_y);
                } else {
                    break;
                }
            }
            b'H' => {
                if let Some(x) = parse_next_num(&mut i) {
                    cur_x = x;
                    xs.push(cur_x);
                    ys.push(cur_y);
                } else {
                    break;
                }
            }
            b'h' => {
                if let Some(dx) = parse_next_num(&mut i) {
                    cur_x += dx;
                    xs.push(cur_x);
                    ys.push(cur_y);
                } else {
                    break;
                }
            }
            b'V' => {
                if let Some(y) = parse_next_num(&mut i) {
                    cur_y = y;
                    xs.push(cur_x);
                    ys.push(cur_y);
                } else {
                    break;
                }
            }
            b'v' => {
                if let Some(dy) = parse_next_num(&mut i) {
                    cur_y += dy;
                    xs.push(cur_x);
                    ys.push(cur_y);
                } else {
                    break;
                }
            }
            b'Q' | b'S' => {
                if let (Some(_), Some(_), Some(x), Some(y)) = (
                    parse_next_num(&mut i),
                    parse_next_num(&mut i),
                    parse_next_num(&mut i),
                    parse_next_num(&mut i),
                ) {
                    cur_x = x;
                    cur_y = y;
                    xs.push(cur_x);
                    ys.push(cur_y);
                } else {
                    break;
                }
            }
            b'C' => {
                if let (Some(_), Some(_), Some(_), Some(_), Some(x), Some(y)) = (
                    parse_next_num(&mut i),
                    parse_next_num(&mut i),
                    parse_next_num(&mut i),
                    parse_next_num(&mut i),
                    parse_next_num(&mut i),
                    parse_next_num(&mut i),
                ) {
                    cur_x = x;
                    cur_y = y;
                    xs.push(cur_x);
                    ys.push(cur_y);
                } else {
                    break;
                }
            }
            b'A' => {
                if let (Some(_), Some(_), Some(_), Some(_), Some(_), Some(x), Some(y)) = (
                    parse_next_num(&mut i),
                    parse_next_num(&mut i),
                    parse_next_num(&mut i),
                    parse_next_num(&mut i),
                    parse_next_num(&mut i),
                    parse_next_num(&mut i),
                    parse_next_num(&mut i),
                ) {
                    cur_x = x;
                    cur_y = y;
                    xs.push(cur_x);
                    ys.push(cur_y);
                } else {
                    break;
                }
            }
            b'Z' | b'z' => {}
            _ => {
                if parse_next_num(&mut i).is_none() {
                    i += 1;
                }
            }
        }
    }
    if xs.len() < 2 || ys.len() < 2 {
        return None;
    }
    let min_x = xs.iter().copied().fold(f32::INFINITY, f32::min);
    let max_x = xs.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let min_y = ys.iter().copied().fold(f32::INFINITY, f32::min);
    let max_y = ys.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    Some((min_x, min_y, max_x, max_y))
}

fn collect_dark_stroked_shells(svg: &str) -> Vec<StrokedShellGeom> {
    let mut shells = Vec::new();
    let opt = roxmltree::ParsingOptions {
        allow_dtd: false,
        ..Default::default()
    };
    let Ok(doc) = roxmltree::Document::parse_with_options(svg, opt) else {
        return shells;
    };
    for node in doc.descendants().filter(|n| n.is_element()) {
        // Ignore shapes inside <defs>, <clipPath>, or <mask>.
        if node.ancestors().any(|a| {
            matches!(
                a.tag_name().name(),
                "defs" | "clipPath" | "mask" | "pattern" | "marker"
            )
        }) {
            continue;
        }
        let tag = node.tag_name().name();
        if !matches!(tag, "rect" | "path" | "circle" | "ellipse") {
            continue;
        }
        let Some(stroke_raw) = node.attribute("stroke") else {
            continue;
        };
        let Some(luma) = parse_svg_hex_luma(stroke_raw) else {
            continue;
        };
        // Only dark / high-contrast outline strokes can form a double-stroke collapse defect.
        if luma > 0.48 {
            continue;
        }
        let sw = node
            .attribute("stroke-width")
            .and_then(|v| v.trim().trim_end_matches("px").parse::<f32>().ok())
            .unwrap_or(1.0);
        if sw < 0.9 {
            continue;
        }
        let opacity = node
            .attribute("opacity")
            .and_then(|v| v.trim().parse::<f32>().ok())
            .unwrap_or(1.0);
        if opacity < 0.45 {
            continue;
        }
        let (tx, ty) = parse_translate_xy(node.attribute("transform"));
        let bbox = match tag {
            "rect" => {
                let x = node.attribute("x").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
                let y = node.attribute("y").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
                let w = node.attribute("width").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
                let h = node.attribute("height").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
                if w > 8.0 && h > 8.0 {
                    Some((x + tx, y + ty, x + w + tx, y + h + ty))
                } else {
                    None
                }
            }
            "circle" => {
                let cx = node.attribute("cx").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
                let cy = node.attribute("cy").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
                let r = node.attribute("r").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
                if r > 6.0 {
                    Some((cx - r + tx, cy - r + ty, cx + r + tx, cy + r + ty))
                } else {
                    None
                }
            }
            "ellipse" => {
                let cx = node.attribute("cx").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
                let cy = node.attribute("cy").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
                let rx = node.attribute("rx").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
                let ry = node.attribute("ry").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
                if rx > 6.0 && ry > 6.0 {
                    Some((cx - rx + tx, cy - ry + ty, cx + rx + tx, cy + ry + ty))
                } else {
                    None
                }
            }
            "path" => node
                .attribute("d")
                .and_then(approximate_path_bbox)
                .filter(|(x0, y0, x1, y1)| (x1 - x0) > 12.0 && (y1 - y0) > 12.0)
                .map(|(x0, y0, x1, y1)| (x0 + tx, y0 + ty, x1 + tx, y1 + ty)),
            _ => None,
        };
        if let Some((x0, y0, x1, y1)) = bbox {
            let parent_id = node.parent().map(|p| p.id().get() as usize).unwrap_or(0);
            let line = doc.text_pos_at(node.range().start).row as usize;
            shells.push(StrokedShellGeom {
                line,
                parent_id,
                x0,
                y0,
                x1,
                y1,
                stroke_width: sw,
            });
        }
    }
    shells
}

fn check_double_stroke_collapse_on_evaluated(
    eval_svg: &str,
    probe_label: &str,
    issues: &mut Vec<SvgValidationIssue>,
) {
    let shells = collect_dark_stroked_shells(eval_svg);
    for i in 0..shells.len() {
        for j in (i + 1)..shells.len() {
            let a = &shells[i];
            let b = &shells[j];
            if a.parent_id != b.parent_id {
                continue;
            }
            let wa = (a.x1 - a.x0).max(1.0);
            let wb = (b.x1 - b.x0).max(1.0);
            let ha = (a.y1 - a.y0).max(1.0);
            let hb = (b.y1 - b.y0).max(1.0);
            let overlap_x = (a.x1.min(b.x1) - a.x0.max(b.x0)).max(0.0);
            let overlap_y = (a.y1.min(b.y1) - a.y0.max(b.y0)).max(0.0);
            if overlap_x / wa.min(wb) < 0.80 || overlap_y / ha.min(hb) < 0.65 {
                continue;
            }
            // Geometrically similar stacked shells (aligned horizontally/vertically, not symmetric decorative frame inset)
            let dx_left = (a.x0 - b.x0).abs();
            let dx_right = (a.x1 - b.x1).abs();
            let dy_top = (a.y0 - b.y0).abs();
            let dy_bot = (a.y1 - b.y1).abs();
            let max_sw = a.stroke_width.max(b.stroke_width);

            // Detect shifted stacked bottom/right double-stroked lips:
            // side alignment is nearly identical while bottom edge is shifted by `0 < dy <= 2.2 * sw`.
            let side_aligned = dx_left <= max_sw * 1.1 && dx_right <= max_sw * 1.1;
            let vert_aligned = dy_top <= max_sw * 1.1 && dy_bot <= max_sw * 1.1;

            if side_aligned && dy_bot > 0.25 && dy_bot <= 2.2 * max_sw {
                let eff_clearance = dy_bot - 0.5 * a.stroke_width - 0.5 * b.stroke_width;
                if eff_clearance < max_sw * 1.25 {
                    push_svg_issue_dedup(
                        issues,
                        SvgIssueSeverity::Error,
                        "DOUBLE_STROKE_COLLAPSE",
                        b.line,
                        format!(
                            "stacked double-stroked shell detected ({probe_label}, lines {} & {}): bottom normal gap dy={dy_bot:.2}px <= 2.2x stroke ({max_sw:.2}px), effective clearance={eff_clearance:.2}px; use a single outer contour with unstroked clipped bevel band instead",
                            a.line, b.line
                        ),
                    );
                }
            } else if vert_aligned && dx_right > 0.25 && dx_right <= 2.2 * max_sw {
                let eff_clearance = dx_right - 0.5 * a.stroke_width - 0.5 * b.stroke_width;
                if eff_clearance < max_sw * 1.25 {
                    push_svg_issue_dedup(
                        issues,
                        SvgIssueSeverity::Error,
                        "DOUBLE_STROKE_COLLAPSE",
                        b.line,
                        format!(
                            "stacked double-stroked shell detected ({probe_label}, lines {} & {}): horizontal normal gap dx={dx_right:.2}px <= 2.2x stroke ({max_sw:.2}px), effective clearance={eff_clearance:.2}px; use a single outer contour with unstroked clipped bevel band instead",
                            a.line, b.line
                        ),
                    );
                }
            }
        }
    }
}

/// Estimate the minimum sensible probe `(w, h)` for a parametric CraftSVG template by scanning
/// `{{w-N}}` / `{{h-N}}` literal subtractions so wide plaques (e.g. `{{w-114}}`) aren't folded
/// inside-out at a 120×28 badge probe size.
fn min_sensible_template_probe(svg: &str) -> (f32, f32) {
    let mut max_w_sub = 0.0_f32;
    let mut max_h_sub = 0.0_f32;
    let mut rest = svg;
    while let Some(s) = rest.find("{{") {
        rest = &rest[s + 2..];
        let Some(e) = rest.find("}}") else { break };
        let expr = rest[..e].trim();
        if let Some(rhs) = expr.strip_prefix("w-")
            && let Ok(n) = rhs.trim().parse::<f32>()
        {
            max_w_sub = max_w_sub.max(n);
        }
        if let Some(rhs) = expr.strip_prefix("h-")
            && let Ok(n) = rhs.trim().parse::<f32>()
        {
            max_h_sub = max_h_sub.max(n);
        }
        rest = &rest[e + 2..];
    }
    ((max_w_sub * 2.4).max(120.0), (max_h_sub * 2.0).max(28.0))
}

/// Full CraftSVG authoring & delivery validation gate:
/// runs [`validate_svg_safe_subset`] security/XML checks AND evaluates parametric placeholders
/// (`{{w}}`, `{{h}}`, etc.) to catch geometric defects such as [`DOUBLE_STROKE_COLLAPSE`]
/// (stacked dual-stroked shells whose lip clearance collapses into a smeared double border).
pub fn validate_svg_with_geometry_gate(svg: &str) -> SvgValidationReport {
    let mut report = validate_svg_safe_subset(svg);
    let is_template = svg.contains("{{");
    if is_template {
        let empty_tokens = BTreeMap::new();
        let (min_w, min_h) = min_sensible_template_probe(svg);
        let probes = [
            (min_w.max(240.0), min_h.max(64.0), "240x64"),
            (min_w, min_h, "compact"),
        ];
        for (pw, ph, lbl) in probes {
            if let Ok(eval_svg) = eval_svg_template(svg, pw, ph, &empty_tokens) {
                check_double_stroke_collapse_on_evaluated(&eval_svg, lbl, &mut report.issues);
            }
        }
    } else {
        check_double_stroke_collapse_on_evaluated(svg, "concrete", &mut report.issues);
    }
    report.valid = !report
        .issues
        .iter()
        .any(|i| i.severity == SvgIssueSeverity::Error);
    report
}

/// Audit a CraftSVG skin against Function-First Visual Semantics (`SKILL.md` v5.1):
///
/// 1. `SEMANTIC_SUNBURST_MISUSE` (Error): rejects radial sunburst rays (`>= 3` `<polygon>` rays)
///    or bright celebration radial glows inside roles where `allow_sunburst_rays == false`
///    (`GridSelectionCursor`, `DetailInspectShowcase`, `SettingsFormSection`, `StandardCard`, `RecededCompleted`).
/// 2. `UNIFORM_DARK_OUTLINE_COZY` (Warning): flags muddy/achromatic dark-brown/black strokes
///    (`L < 0.30 && C < 0.055`) on `HighKeySunlit` saturated chromatic cards/buttons (`fill C >= 0.11`)
///    and recommends the exact OKLCH self-tinted chromatic outline hex via [`derive_chromatic_outline`].
/// 3. `SINGLE_EDGE_TOP_BAR_ONLY` (Warning): flags flat web-like wireframe cards where a stroked outer
///    `<rect>` wraps a pale interior `<rect>` with narrow inset (`<= 3.5 px`) instead of a 4-sided thick bezel.
pub fn audit_svg_functional_semantics(
    svg: &str,
    role: FunctionalRole,
    luminance_key: LuminanceKey,
) -> SvgValidationReport {
    let mut report = validate_svg_with_geometry_gate(svg);
    let budget = resolve_functional_energy(role, luminance_key);

    let eval_owned: Option<String> = if svg.contains("{{") {
        let empty = BTreeMap::new();
        eval_svg_template(svg, 200.0, 200.0, &empty).ok()
    } else {
        None
    };
    let doc_src = eval_owned.as_deref().unwrap_or(svg);
    let Ok(doc) = roxmltree::Document::parse(doc_src) else {
        return report;
    };

    // 1. Detect sunburst polygons & bright celebration radial gradients
    if !budget.allow_sunburst_rays {
        let mut polygon_rays = 0usize;
        let mut bright_radial_glow = false;
        let mut first_poly_line = 1usize;

        for node in doc.descendants().filter(|n| n.is_element()) {
            let tag = node.tag_name().name();
            if tag == "polygon" {
                // Count translucent or bright wedge polygons (sunburst rays)
                let fill_hex = node.attribute("fill").unwrap_or_default();
                let is_bright_or_translucent = node.attribute("opacity").is_some()
                    || Color::from_hex(fill_hex)
                        .map(|c| rgb_to_oklch(c).l >= 0.80)
                        .unwrap_or(false);
                if is_bright_or_translucent {
                    if polygon_rays == 0 {
                        first_poly_line = doc.text_pos_at(node.range().start).row as usize;
                    }
                    polygon_rays += 1;
                }
            } else if tag == "radialGradient" {
                let mut has_bright_core = false;
                for stop in node.children().filter(|c| c.is_element() && c.tag_name().name() == "stop") {
                    let stop_col = stop.attribute("stop-color").unwrap_or_default();
                    let stop_op: f32 = stop
                        .attribute("stop-opacity")
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(1.0);
                    if let Ok(c) = Color::from_hex(stop_col) {
                        let lch = rgb_to_oklch(c);
                        if lch.l >= 0.82 && lch.c >= 0.08 && stop_op >= 0.65 {
                            has_bright_core = true;
                        }
                    }
                }
                if has_bright_core {
                    bright_radial_glow = true;
                }
            }
        }

        if polygon_rays >= 3 || bright_radial_glow {
            let msg = format!(
                "Role `{}` forbids celebration sunburst rays/bright radial glow ({polygon_rays} rays, bright_radial={bright_radial_glow}). {}",
                role.slug(),
                budget.rationale_zh
            );
            report.issues.push(SvgValidationIssue {
                severity: SvgIssueSeverity::Error,
                code: "SEMANTIC_SUNBURST_MISUSE".to_owned(),
                line: first_poly_line,
                message: msg.clone(),
            });
            report.warnings.push(msg);
        }
    }

    // 2. Detect muddy dark-brown/black uniform strokes on HighKeySunlit saturated cards
    if budget.use_chromatic_outline {
        let mut most_chromatic_fill: Option<(Color, f32)> = None;
        let mut muddy_strokes: Vec<(usize, Color)> = Vec::new();

        for node in doc.descendants().filter(|n| n.is_element()) {
            let tag = node.tag_name().name();
            let line = doc.text_pos_at(node.range().start).row as usize;
            // Collect chromatic surface fills from shapes and gradient stops
            for attr in ["fill", "stop-color"] {
                if let Some(raw) = node.attribute(attr)
                    && let Ok(c) = Color::from_hex(raw)
                {
                    let lch = rgb_to_oklch(c);
                    if lch.l > 0.45
                        && lch.c >= 0.11
                        && most_chromatic_fill.is_none_or(|(_, best_c)| lch.c > best_c)
                    {
                        most_chromatic_fill = Some((c, lch.c));
                    }
                }
            }
            if matches!(tag, "rect" | "path" | "circle" | "ellipse")
                && let Some(raw_st) = node.attribute("stroke")
                && let Ok(st_col) = Color::from_hex(raw_st)
            {
                let sw: f32 = node
                    .attribute("stroke-width")
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(1.0);
                let lch = rgb_to_oklch(st_col);
                if sw >= 2.0 && lch.l < 0.34 && lch.c < 0.055 {
                    muddy_strokes.push((line, st_col));
                }
            }
        }

        if let (Some((dom_fill, _)), Some((line, bad_stroke))) =
            (most_chromatic_fill, muddy_strokes.first().copied())
        {
            let rec = derive_chromatic_outline(dom_fill, MaterialShadowProfile::CandyEnamel, true);
            let msg = format!(
                "HighKeySunlit `{}` card uses dark muddy stroke `{}` around vivid fill `{}`; prefer chromatic self-tinted outline `{}` (contrast {:.2}:1).",
                role.slug(),
                bad_stroke.to_hex(),
                dom_fill.to_hex(),
                rec.outline_hex,
                rec.outline_contrast_vs_fill
            );
            report.issues.push(SvgValidationIssue {
                severity: SvgIssueSeverity::Warning,
                code: "UNIFORM_DARK_OUTLINE_COZY".to_owned(),
                line,
                message: msg.clone(),
            });
            report.warnings.push(msg);
        }
    }

    // 3. Detect thin wireframe card (outer stroked rect + near-white inner rect with inset <= 3.5px)
    if budget.bezel_thickness_px >= 5.5 {
        let mut outer_rect: Option<(f32, f32, f32, f32)> = None;
        for node in doc.descendants().filter(|n| n.is_element() && n.tag_name().name() == "rect") {
            let x: f32 = node.attribute("x").and_then(|s| s.parse().ok()).unwrap_or(0.0);
            let y: f32 = node.attribute("y").and_then(|s| s.parse().ok()).unwrap_or(0.0);
            let w: f32 = node.attribute("width").and_then(|s| s.parse().ok()).unwrap_or(0.0);
            let h: f32 = node.attribute("height").and_then(|s| s.parse().ok()).unwrap_or(0.0);
            if w < 100.0 || h < 100.0 {
                continue;
            }
            let has_stroke = node
                .attribute("stroke")
                .is_some_and(|s| !s.eq_ignore_ascii_case("none"));
            if has_stroke && outer_rect.is_none() {
                outer_rect = Some((x, y, w, h));
            } else if let Some((ox, oy, ow, oh)) = outer_rect {
                let inset_l = x - ox;
                let inset_r = (ox + ow) - (x + w);
                let inset_b = (oy + oh) - (y + h);
                let is_pale_fill = node
                    .attribute("fill")
                    .and_then(|f| Color::from_hex(f).ok())
                    .is_some_and(|c| rgb_to_oklch(c).l >= 0.92);
                if is_pale_fill
                    && (0.5..=3.5).contains(&inset_l)
                    && inset_r <= 3.5
                    && inset_b <= 4.5
                {
                    let line = doc.text_pos_at(node.range().start).row as usize;
                    let msg = format!(
                        "Card `{}` uses thin single-line side inset ({inset_l:.1}px <= 3.5px); upgrade to 4-sided thick chromatic bezel (>= {:.1}px) for tactile depth.",
                        role.slug(),
                        budget.bezel_thickness_px
                    );
                    report.issues.push(SvgValidationIssue {
                        severity: SvgIssueSeverity::Warning,
                        code: "SINGLE_EDGE_TOP_BAR_ONLY".to_owned(),
                        line,
                        message: msg.clone(),
                    });
                    report.warnings.push(msg);
                    break;
                }
            }
        }
    }

    report.valid = !report
        .issues
        .iter()
        .any(|i| i.severity == SvgIssueSeverity::Error);
    report
}

/// Format a numeric SVG template value cleanly to at most 2 decimal places with no trailing zeros.
fn format_svg_num(v: f32) -> String {
    let rounded = (v * 100.0).round() / 100.0;
    let clean = if rounded.abs() < 1e-6 { 0.0 } else { rounded };
    let s = format!("{clean:.2}");
    let trimmed = s.trim_end_matches('0').trim_end_matches('.');
    if trimmed.is_empty() || trimmed == "-0" {
        "0".to_owned()
    } else {
        trimmed.to_owned()
    }
}

/// Resolve a single numeric atom (`w`, `h`, `r`, numeric token, or float literal).
fn resolve_num_atom(
    atom: &str,
    w: f32,
    h: f32,
    r: f32,
    tokens: &BTreeMap<String, String>,
) -> Option<f32> {
    let a = atom.trim();
    if a.is_empty() {
        return None;
    }
    match a {
        "w" => Some(w),
        "h" => Some(h),
        "r" => Some(r),
        _ => {
            if let Some(val) = tokens.get(a)
                && let Ok(parsed) = val.trim().parse::<f32>()
                && parsed.is_finite()
            {
                return Some(parsed);
            }
            a.parse::<f32>().ok().filter(|v| v.is_finite())
        }
    }
}

/// Split a simple binary arithmetic expression `<lhs> <op> <rhs>` without supporting unary chains or loops.
fn find_binary_op(expr: &str) -> Option<(usize, char)> {
    let bytes = expr.as_bytes();
    // Skip leading sign on lhs (index 0) so negative literals don't split at index 0.
    for (i, &b) in bytes.iter().enumerate().skip(1) {
        if matches!(b, b'+' | b'-' | b'*' | b'/') {
            return Some((i, char::from(b)));
        }
    }
    None
}

/// Zero-dependency parametric SVG template evaluator.
///
/// Safety guarantees:
/// - Rejects templates larger than [`MAX_SVG_TEMPLATE_BYTES`] (`16_384` bytes).
/// - Zero loops, zero conditionals, zero code execution.
/// - Supports `{{key}}` string color tokens (e.g. `bg`, `bg2`, `ink`, `accent`, `accent2`,
///   `bevel`, `shadow`, `surface`, `highlight`), numeric variables `w`, `h`, `r` (default
///   `min(w, h) * 0.5`), and simple binary arithmetic (`{{w-6}}`, `{{h-6}}`, `{{w+4}}`,
///   `{{w/2}}`, `{{h/2}}`, `{{w*0.5}}`, `{{h-3.5}}`).
pub fn eval_svg_template(
    template: &str,
    w: f32,
    h: f32,
    tokens: &BTreeMap<String, String>,
) -> Result<String> {
    if template.len() > MAX_SVG_TEMPLATE_BYTES {
        return Err(UiComposerError::Svg(format!(
            "SVG template length {} exceeds hard safety limit of {MAX_SVG_TEMPLATE_BYTES} bytes",
            template.len()
        )));
    }
    if !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0 {
        return Err(UiComposerError::InvalidDimensions {
            width: w.max(0.0).round() as u32,
            height: h.max(0.0).round() as u32,
            reason: "SVG template dimensions w and h must be finite and > 0".to_owned(),
        });
    }

    let r = tokens
        .get("r")
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or_else(|| w.min(h) * 0.5);

    const MAX_SVG_EVAL_OUTPUT_BYTES: usize = MAX_SVG_TEMPLATE_BYTES * 2;
    let mut out = String::with_capacity(template.len() + 64);
    let mut cursor = 0usize;

    while let Some(rel_open) = template[cursor..].find("{{") {
        let open = cursor + rel_open;
        out.push_str(&template[cursor..open]);
        let expr_start = open + 2;
        let Some(rel_close) = template[expr_start..].find("}}") else {
            return Err(UiComposerError::Svg(
                "unclosed `{{` placeholder in SVG template".to_owned(),
            ));
        };
        let close = expr_start + rel_close;
        let expr = template[expr_start..close].trim();
        if expr.is_empty() {
            return Err(UiComposerError::Svg(
                "empty `{{}}` placeholder in SVG template".to_owned(),
            ));
        }

        if let Some(str_val) = tokens.get(expr) {
            // Escape XML special characters so arbitrary string tokens can never inject attributes or tags.
            let escaped = escape_xml_attr(str_val);
            out.push_str(&escaped);
        } else if let Some(num) = resolve_num_atom(expr, w, h, r, tokens) {
            out.push_str(&format_svg_num(num));
        } else if let Some((op_idx, op)) = find_binary_op(expr) {
            let lhs_str = &expr[..op_idx];
            let rhs_str = &expr[op_idx + 1..];
            let lhs = resolve_num_atom(lhs_str, w, h, r, tokens).ok_or_else(|| {
                UiComposerError::Svg(format!(
                    "invalid left operand `{}` in SVG template placeholder `{{{{{expr}}}}}`",
                    lhs_str.trim()
                ))
            })?;
            let rhs = resolve_num_atom(rhs_str, w, h, r, tokens).ok_or_else(|| {
                UiComposerError::Svg(format!(
                    "invalid right operand `{}` in SVG template placeholder `{{{{{expr}}}}}`",
                    rhs_str.trim()
                ))
            })?;
            let val = match op {
                '+' => lhs + rhs,
                '-' => lhs - rhs,
                '*' => lhs * rhs,
                '/' => {
                    if rhs.abs() < 1e-6 {
                        return Err(UiComposerError::Svg(format!(
                            "division by zero in SVG template placeholder `{{{{{expr}}}}}`"
                        )));
                    }
                    lhs / rhs
                }
                _ => {
                    return Err(UiComposerError::Svg(format!(
                        "unsupported operator `{op}` in SVG template placeholder `{{{{{expr}}}}}`"
                    )));
                }
            };
            if !val.is_finite() {
                return Err(UiComposerError::Svg(format!(
                    "non-finite result evaluating SVG template placeholder `{{{{{expr}}}}}`"
                )));
            }
            out.push_str(&format_svg_num(val));
        } else {
            return Err(UiComposerError::Svg(format!(
                "unknown SVG template placeholder `{{{{{expr}}}}}`"
            )));
        }

        if out.len() > MAX_SVG_EVAL_OUTPUT_BYTES {
            return Err(UiComposerError::Svg(format!(
                "expanded SVG template exceeds hard output safety limit of {MAX_SVG_EVAL_OUTPUT_BYTES} bytes"
            )));
        }

        cursor = close + 2;
    }

    out.push_str(&template[cursor..]);
    if out.len() > MAX_SVG_EVAL_OUTPUT_BYTES {
        return Err(UiComposerError::Svg(format!(
            "expanded SVG template length {} exceeds hard output safety limit of {MAX_SVG_EVAL_OUTPUT_BYTES} bytes",
            out.len()
        )));
    }
    Ok(out)
}

/// Build the standard palette color token map from a [`StyleDNA`] for [`eval_svg_template`].
pub fn palette_svg_tokens(style: &StyleDNA) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    map.insert("bg".to_owned(), style.palette.bg_primary.to_hex());
    map.insert("bg2".to_owned(), style.palette.bg_secondary.to_hex());
    map.insert(
        "ink".to_owned(),
        style.effective_ink_outline_color().to_hex(),
    );
    map.insert("accent".to_owned(), style.palette.accent_primary.to_hex());
    map.insert("accent2".to_owned(), style.palette.accent_secondary.to_hex());
    map.insert("bevel".to_owned(), style.palette.frame_outer.to_hex());
    map.insert("shadow".to_owned(), style.palette.shadow_color.to_hex());
    map.insert(
        "surface".to_owned(),
        style.palette.surface_elevated.to_hex(),
    );
    map.insert(
        "highlight".to_owned(),
        style.palette.frame_highlight.to_hex(),
    );
    map.insert("frame_inner".to_owned(), style.palette.frame_inner.to_hex());
    map.insert("glow".to_owned(), style.palette.accent_glow.to_hex());
    map.insert("text".to_owned(), style.palette.text_primary.to_hex());
    map.insert("text2".to_owned(), style.palette.text_secondary.to_hex());
    map.insert("danger".to_owned(), style.palette.danger.to_hex());
    map.insert("success".to_owned(), style.palette.success.to_hex());
    map
}

/// Convert a `tiny_skia::Pixmap` (premultiplied RGBA8) cleanly back to a straight-alpha
/// `image::RgbaImage` with zero dark fringe on translucent shadows or anti-aliased edges.
fn unpremultiply_pixmap(pixmap: &Pixmap) -> Result<RgbaImage> {
    let w = pixmap.width();
    let h = pixmap.height();
    let src = pixmap.data();
    let mut dst = vec![0u8; src.len()];
    for (s, d) in src.as_chunks::<4>().0.iter().zip(dst.as_chunks_mut::<4>().0.iter_mut()) {
        let a = s[3];
        if a == 0 {
            d[0] = 0;
            d[1] = 0;
            d[2] = 0;
            d[3] = 0;
        } else if a == 255 {
            d[0] = s[0];
            d[1] = s[1];
            d[2] = s[2];
            d[3] = 255;
        } else {
            let inv = 255.0_f32 / f32::from(a);
            d[0] = (f32::from(s[0]) * inv).round().clamp(0.0, 255.0) as u8;
            d[1] = (f32::from(s[1]) * inv).round().clamp(0.0, 255.0) as u8;
            d[2] = (f32::from(s[2]) * inv).round().clamp(0.0, 255.0) as u8;
            d[3] = a;
        }
    }
    RgbaImage::from_raw(w, h, dst).ok_or_else(|| {
        UiComposerError::Svg(format!("failed to construct {w}x{h} RgbaImage from pixmap"))
    })
}

/// Rasterize an SVG document to a straight-alpha RGBA image at `(target_w, target_h)` using
/// `usvg 0.48` + `resvg 0.48` + shared system `fontdb`, backed by the 192 MiB LRU cache.
pub fn render_svg_to_rgba(svg_str: &str, target_w: u32, target_h: u32) -> Result<Arc<RgbaImage>> {
    if target_w == 0 || target_h == 0 || target_w > 4096 || target_h > 4096 {
        return Err(UiComposerError::InvalidDimensions {
            width: target_w,
            height: target_h,
            reason: "SVG raster target dimensions must be within 1..=4096".to_owned(),
        });
    }

    let key = (fnv1a_64(svg_str.as_bytes()), target_w, target_h);
    if let Ok(mut guard) = global_cache().lock()
        && let Some(hit) = guard.get(key)
    {
        return Ok(hit);
    }

    let processed = preprocess_svg_for_resvg(svg_str);
    let tree = usvg::Tree::from_str(&processed, &default_usvg_options())
        .map_err(|e| UiComposerError::Svg(format!("failed to parse SVG with usvg: {e}")))?;

    let mut pixmap = Pixmap::new(target_w, target_h).ok_or_else(|| {
        UiComposerError::InvalidDimensions {
            width: target_w,
            height: target_h,
            reason: "tiny-skia failed to allocate Pixmap".to_owned(),
        }
    })?;

    let src_size = tree.size();
    let sx = target_w as f32 / src_size.width().max(1e-4);
    let sy = target_h as f32 / src_size.height().max(1e-4);
    let transform = Transform::from_scale(sx, sy);

    resvg::render(&tree, transform, &mut pixmap.as_mut());

    let rgba = Arc::new(unpremultiply_pixmap(&pixmap)?);
    if let Ok(mut guard) = global_cache().lock() {
        guard.insert(key, Arc::clone(&rgba));
    }
    Ok(rgba)
}

fn sanitize_layer_name(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('_');
    if trimmed.is_empty() {
        "layer".to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn escape_xml_attr(val: &str) -> String {
    let mut out = String::with_capacity(val.len());
    for ch in val.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}

pub(crate) fn build_svg_open_tag(
    root: roxmltree::Node<'_, '_>,
    override_view_box: Option<[f32; 4]>,
    override_size: Option<(u32, u32)>,
) -> String {
    let mut tag = String::from("<svg");
    let mut has_xmlns = false;
    for attr in root.attributes() {
        let name = attr.name();
        if override_view_box.is_some() && name == "viewBox" {
            continue;
        }
        if override_size.is_some() && (name == "width" || name == "height") {
            continue;
        }
        if name == "xmlns" {
            has_xmlns = true;
        }
        tag.push(' ');
        if let Some(ns) = attr.namespace()
            && ns == "http://www.w3.org/1999/xlink"
        {
            tag.push_str("xlink:");
        }
        tag.push_str(name);
        tag.push_str("=\"");
        tag.push_str(&escape_xml_attr(attr.value()));
        tag.push('"');
    }
    for ns in root.namespaces() {
        if let Some(prefix) = ns.name() {
            tag.push_str(" xmlns:");
            tag.push_str(prefix);
            tag.push_str("=\"");
            tag.push_str(&escape_xml_attr(ns.uri()));
            tag.push('"');
        } else if !has_xmlns {
            has_xmlns = true;
            tag.push_str(" xmlns=\"");
            tag.push_str(&escape_xml_attr(ns.uri()));
            tag.push('"');
        }
    }
    if !has_xmlns {
        tag.push_str(" xmlns=\"http://www.w3.org/2000/svg\"");
    }
    if let Some([vx, vy, vw, vh]) = override_view_box {
        tag.push_str(&format!(
            " viewBox=\"{} {} {} {}\"",
            format_svg_num(vx),
            format_svg_num(vy),
            format_svg_num(vw),
            format_svg_num(vh)
        ));
    }
    if let Some((w, h)) = override_size {
        tag.push_str(&format!(" width=\"{w}\" height=\"{h}\""));
    }
    tag.push('>');
    tag
}

/// Compute tight non-transparent pixel bounding box `[x, y, w, h]` of an RGBA image.
pub(crate) fn compute_non_transparent_bbox(img: &RgbaImage) -> [u32; 4] {
    let (w, h) = img.dimensions();
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let mut found = false;

    for y in 0..h {
        for x in 0..w {
            if img.get_pixel(x, y).0[3] > 0 {
                found = true;
                if x < min_x {
                    min_x = x;
                }
                if y < min_y {
                    min_y = y;
                }
                if x > max_x {
                    max_x = x;
                }
                if y > max_y {
                    max_y = y;
                }
            }
        }
    }

    if !found {
        [0, 0, 0, 0]
    } else {
        [min_x, min_y, max_x - min_x + 1, max_y - min_y + 1]
    }
}

/// Split an SVG document by its top-level `<g id="...">` groups into:
/// - `composite.png` (full composite at natural SVG dimensions)
/// - `layers/{idx:02}_{safe_name}.png` (full-canvas transparent RGBA layer per group)
/// - `parts/{safe_name}.svg` (standalone cropped group SVG preserving `<defs>` and `<style>`)
/// - `ui_bounds.json` (tight pixel bounding boxes using `craft-ui-composer`'s schema)
/// - `photocraft_recipe.json` (PhotoCraft PSD assembly recipe using `PhotoCraftLayerRecipe`)
pub fn split_svg_layers(svg_str: &str, out_dir: &Path) -> Result<SvgSplitManifest> {
    let report = validate_svg_safe_subset(svg_str);
    if !report.valid {
        let first_err = report
            .issues
            .iter()
            .find(|i| i.severity == SvgIssueSeverity::Error)
            .map_or_else(
                || "SVG failed CraftSVG safe subset validation".to_owned(),
                |i| format!("line {} [{}]: {}", i.line, i.code, i.message),
            );
        return Err(UiComposerError::Svg(first_err));
    }

    let xml_opt = roxmltree::ParsingOptions {
        allow_dtd: false,
        ..Default::default()
    };
    let doc = roxmltree::Document::parse_with_options(svg_str, xml_opt)
        .map_err(|e| UiComposerError::Svg(format!("XML parse error: {e}")))?;
    let root = doc.root_element();

    let canvas_w = report.width.round().clamp(1.0, 4096.0) as u32;
    let canvas_h = report.height.round().clamp(1.0, 4096.0) as u32;

    std::fs::create_dir_all(out_dir)?;
    let layers_dir = out_dir.join("layers");
    let parts_dir = out_dir.join("parts");
    std::fs::create_dir_all(&layers_dir)?;
    std::fs::create_dir_all(&parts_dir)?;

    // 1. Render full composite.png
    let composite = render_svg_to_rgba(svg_str, canvas_w, canvas_h)?;
    let composite_png = out_dir.join("composite.png");
    composite.save(&composite_png)?;

    // Collect top-level <defs> and <style> blocks verbatim so gradients, filters, clips, and typography stay intact.
    let mut shared_preamble = String::new();
    let mut top_groups: Vec<(String, &str)> = Vec::new();
    for child in root.children().filter(|n| n.is_element()) {
        let name = child.tag_name().name();
        let slice = &svg_str[child.range()];
        if name == "defs" || name == "style" {
            shared_preamble.push('\n');
            shared_preamble.push_str(slice);
        } else if name == "g"
            && let Some(gid) = child.attribute("id")
            && !gid.trim().is_empty()
        {
            top_groups.push((gid.to_owned(), slice));
        }
    }

    let full_open_tag = build_svg_open_tag(root, None, None);
    let [vb_x, vb_y, vb_w, vb_h] = report.view_box;
    let scale_x = vb_w / (canvas_w as f32).max(1.0);
    let scale_y = vb_h / (canvas_h as f32).max(1.0);

    let mut layer_entries = Vec::with_capacity(top_groups.len());
    let mut recipe_layers = Vec::with_capacity(top_groups.len());
    let mut bounds_components = Vec::with_capacity(top_groups.len());

    for (idx_zero, (gid, group_xml)) in top_groups.into_iter().enumerate() {
        let idx = idx_zero + 1;
        let safe_name = sanitize_layer_name(&gid);

        // Build full-canvas filtered SVG containing <defs> + <style> + ONLY this <g>
        let mut filtered_svg =
            String::with_capacity(full_open_tag.len() + shared_preamble.len() + group_xml.len() + 16);
        filtered_svg.push_str(&full_open_tag);
        filtered_svg.push_str(&shared_preamble);
        filtered_svg.push('\n');
        filtered_svg.push_str(group_xml);
        filtered_svg.push_str("\n</svg>\n");

        let layer_img = render_svg_to_rgba(&filtered_svg, canvas_w, canvas_h)?;
        let layer_filename = format!("{idx:02}_{safe_name}.png");
        let layer_png = layers_dir.join(&layer_filename);
        layer_img.save(&layer_png)?;

        let bbox = compute_non_transparent_bbox(&layer_img);

        // Save standalone cropped/group SVG into parts/<safe_name>.svg
        let part_open_tag = if bbox[2] > 0 && bbox[3] > 0 {
            let pvb = [
                vb_x + bbox[0] as f32 * scale_x,
                vb_y + bbox[1] as f32 * scale_y,
                bbox[2] as f32 * scale_x,
                bbox[3] as f32 * scale_y,
            ];
            build_svg_open_tag(root, Some(pvb), Some((bbox[2], bbox[3])))
        } else {
            full_open_tag.clone()
        };
        let mut part_svg_str =
            String::with_capacity(part_open_tag.len() + shared_preamble.len() + group_xml.len() + 16);
        part_svg_str.push_str(&part_open_tag);
        part_svg_str.push_str(&shared_preamble);
        part_svg_str.push('\n');
        part_svg_str.push_str(group_xml);
        part_svg_str.push_str("\n</svg>\n");

        let part_svg = parts_dir.join(format!("{safe_name}.svg"));
        std::fs::write(&part_svg, &part_svg_str)?;

        recipe_layers.push(PhotoCraftLayerEntry {
            index: idx,
            name: format!("{idx:02}_{safe_name}"),
            filename: format!("layers/{layer_filename}"),
            blend_mode: "normal".to_owned(),
            opacity: 1.0,
            visible: true,
            role: format!("Top-level SVG group #{gid}"),
        });

        bounds_components.push(UiComponentBound {
            id: gid.clone(),
            kind: "svg_group".to_owned(),
            x: bbox[0] as f32,
            y: bbox[1] as f32,
            width: bbox[2] as f32,
            height: bbox[3] as f32,
            interactive: false,
            semantic_id: Some(gid.clone()),
            data_binding: None,
        });

        layer_entries.push(SvgLayerEntry {
            index: idx,
            id: gid,
            safe_name,
            layer_png,
            part_svg,
            bbox,
        });
    }

    // 3. Write ui_bounds.json
    #[derive(Serialize)]
    struct SvgUiBoundsPayload {
        canvas_width: u32,
        canvas_height: u32,
        components: Vec<UiComponentBound>,
    }
    let ui_bounds_json = out_dir.join("ui_bounds.json");
    let bounds_payload = SvgUiBoundsPayload {
        canvas_width: canvas_w,
        canvas_height: canvas_h,
        components: bounds_components,
    };
    std::fs::write(
        &ui_bounds_json,
        serde_json::to_string_pretty(&bounds_payload)?,
    )?;

    // 4. Write photocraft_recipe.json (exact PhotoCraftLayerRecipe schema)
    let photocraft_recipe_json = out_dir.join("photocraft_recipe.json");
    let recipe = PhotoCraftLayerRecipe {
        schema_version: 1,
        document_name: "svg_split_document".to_owned(),
        style_name: "svg_skin".to_owned(),
        width: canvas_w,
        height: canvas_h,
        layers: recipe_layers,
    };
    std::fs::write(
        &photocraft_recipe_json,
        serde_json::to_string_pretty(&recipe)?,
    )?;

    Ok(SvgSplitManifest {
        canvas_width: canvas_w,
        canvas_height: canvas_h,
        composite_png,
        ui_bounds_json,
        photocraft_recipe_json,
        layers: layer_entries,
    })
}

#[cfg(test)]
mod geometry_gate_tests {
    use super::*;

    #[test]
    fn double_stroke_collapse_blocks_stacked_dual_stroked_cta_and_badge() {
        let bad_cta = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <rect x="3" y="7" width="{{w-6}}" height="{{h-9}}" rx="22" fill="#479600" stroke="#4E2A1A" stroke-width="3.2"/>
  <rect x="3" y="2.5" width="{{w-6}}" height="{{h-10}}" rx="21" fill="#8BCE2C" stroke="#4E2A1A" stroke-width="3.2"/>
</svg>"##;
        let rep = validate_svg_with_geometry_gate(bad_cta);
        assert!(!rep.valid, "stacked dual-stroked CTA must fail geometry gate");
        assert!(
            rep.issues.iter().any(|i| i.code == "DOUBLE_STROKE_COLLAPSE"),
            "expected DOUBLE_STROKE_COLLAPSE issue, got: {:?}",
            rep.issues
        );

        let bad_badge = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <rect x="2" y="4" width="{{w-4}}" height="{{h-5.5}}" rx="10" fill="#479600" stroke="#4E2A1A" stroke-width="2.2"/>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-6}}" rx="10" fill="#A6E64E" stroke="#4E2A1A" stroke-width="2.2"/>
</svg>"##;
        let rep_b = validate_svg_with_geometry_gate(bad_badge);
        assert!(!rep_b.valid, "stacked dual-stroked badge must fail geometry gate");
        assert!(rep_b.issues.iter().any(|i| i.code == "DOUBLE_STROKE_COLLAPSE"));
    }

    #[test]
    fn single_contour_clip_path_bevel_passes_geometry_gate_cleanly() {
        let good_cta = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {{w}} {{h}}" width="{{w}}" height="{{h}}">
  <defs>
    <clipPath id="env"><rect x="3" y="3" width="{{w-6}}" height="{{h-8}}" rx="20"/></clipPath>
  </defs>
  <g clip-path="url(#env)">
    <rect x="3" y="3" width="{{w-6}}" height="{{h-8}}" rx="20" fill="#479600"/>
    <rect x="3" y="3" width="{{w-6}}" height="{{h-17}}" rx="18" fill="#8BCE2C"/>
  </g>
  <rect x="3" y="3" width="{{w-6}}" height="{{h-8}}" rx="20" fill="none" stroke="#4E2A1A" stroke-width="3.2"/>
</svg>"##;
        let rep = validate_svg_with_geometry_gate(good_cta);
        assert!(
            rep.valid && rep.issues.is_empty(),
            "single-contour clipPath bevel must pass with 0 issues, got: {:?}",
            rep.issues
        );
    }

    #[test]
    fn functional_audit_rejects_sunburst_inside_grid_selection_cursor() {
        let noisy_selection = r##"<svg xmlns="http://www.w3.org/2000/svg" width="{{w}}" height="{{h}}" viewBox="0 0 {{w}} {{h}}">
  <defs>
    <radialGradient id="sg" cx="50%" cy="50%" r="55%">
      <stop offset="0%" stop-color="#FFE680" stop-opacity="0.9"/>
      <stop offset="100%" stop-color="#3E2510" stop-opacity="1"/>
    </radialGradient>
  </defs>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-4}}" rx="10" fill="#F5BE38" stroke="#1A110B" stroke-width="3"/>
  <rect x="6" y="6" width="{{w-12}}" height="{{h-12}}" rx="7" fill="url(#sg)"/>
  <polygon points="{{w*0.5}},{{h*0.5}} 40,0 120,0" fill="#FFF7C2" opacity="0.45"/>
  <polygon points="{{w*0.5}},{{h*0.5}} {{w}},40 {{w}},120" fill="#FFF7C2" opacity="0.45"/>
  <polygon points="{{w*0.5}},{{h*0.5}} 40,{{h}} 120,{{h}}" fill="#FFF7C2" opacity="0.45"/>
</svg>"##;
        let rep = audit_svg_functional_semantics(
            noisy_selection,
            FunctionalRole::GridSelectionCursor,
            LuminanceKey::SplitChiaroscuro,
        );
        assert!(!rep.valid, "sunburst inside GridSelectionCursor must fail");
        assert!(
            rep.issues.iter().any(|i| i.code == "SEMANTIC_SUNBURST_MISUSE"),
            "expected SEMANTIC_SUNBURST_MISUSE, got {:?}",
            rep.issues
        );

        // Same sunburst IS valid on an UrgentRewardClaim card!
        let claim_rep = audit_svg_functional_semantics(
            noisy_selection,
            FunctionalRole::UrgentRewardClaim,
            LuminanceKey::SplitChiaroscuro,
        );
        assert!(
            claim_rep.valid,
            "sunburst must be permitted on UrgentRewardClaim, got {:?}",
            claim_rep.issues
        );
    }

    #[test]
    fn functional_audit_accepts_clean_selection_rim_and_flags_cozy_black_wireframe() {
        let clean_sel = r##"<svg xmlns="http://www.w3.org/2000/svg" width="{{w}}" height="{{h}}" viewBox="0 0 {{w}} {{h}}">
  <defs>
    <radialGradient id="selWell" cx="50%" cy="48%" r="58%">
      <stop offset="0%" stop-color="#4A321C"/>
      <stop offset="100%" stop-color="#22160E"/>
    </radialGradient>
  </defs>
  <rect x="2" y="2" width="{{w-4}}" height="{{h-4}}" rx="10" fill="#F0BD42" stroke="#140C08" stroke-width="3"/>
  <rect x="6" y="6" width="{{w-12}}" height="{{h-12}}" rx="7" fill="url(#selWell)"/>
</svg>"##;
        let sel_rep = audit_svg_functional_semantics(
            clean_sel,
            FunctionalRole::GridSelectionCursor,
            LuminanceKey::SplitChiaroscuro,
        );
        assert!(
            sel_rep.valid && sel_rep.issues.is_empty(),
            "clean golden selection rim must pass with 0 issues, got {:?}",
            sel_rep.issues
        );

        let v1_cozy_wireframe = r##"<svg xmlns="http://www.w3.org/2000/svg" width="{{w}}" height="{{h}}" viewBox="0 0 {{w}} {{h}}">
  <rect x="3" y="10" width="{{w-6}}" height="{{h-12}}" rx="18" fill="#84D830" stroke="#4A2C1B" stroke-width="3"/>
  <rect x="6" y="12" width="{{w-12}}" height="{{h-16}}" rx="15" fill="#F6FBE6"/>
</svg>"##;
        let cozy_rep = audit_svg_functional_semantics(
            v1_cozy_wireframe,
            FunctionalRole::StandardCard,
            LuminanceKey::HighKeySunlit,
        );
        assert!(
            cozy_rep.issues.iter().any(|i| i.code == "UNIFORM_DARK_OUTLINE_COZY"),
            "expected UNIFORM_DARK_OUTLINE_COZY warning, got {:?}",
            cozy_rep.issues
        );
        assert!(
            cozy_rep.issues.iter().any(|i| i.code == "SINGLE_EDGE_TOP_BAR_ONLY"),
            "expected SINGLE_EDGE_TOP_BAR_ONLY warning, got {:?}",
            cozy_rep.issues
        );
    }
}
