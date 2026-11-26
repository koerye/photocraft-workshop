use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use image::RgbaImage;
use serde::{Deserialize, Serialize};
use tiny_skia::{Pixmap, Transform};
use usvg::roxmltree;

use crate::baker::{PhotoCraftLayerEntry, PhotoCraftLayerRecipe};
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

/// Inspect `(entry_count, current_bytes)` of the process-wide 64 MiB SVG raster LRU cache.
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
        allow_dtd: true,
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

/// Validate an SVG string against the CraftSVG Safe Subset rules and verify XML + `usvg` parsing.
///
/// Hard-rejects `<foreignObject`, `<script`, `calc(`, and external `http://` / `https://` URLs
/// (while permitting standard W3C SVG/XLink `xmlns` declarations). Flags `data:image` as a warning.
pub fn validate_svg_safe_subset(svg: &str) -> SvgValidationReport {
    let mut issues = Vec::new();
    let mut warnings = Vec::new();

    for (idx, raw_line) in svg.lines().enumerate() {
        let line_no = idx + 1;
        let lower = raw_line.to_ascii_lowercase();

        if lower.contains("<foreignobject") {
            issues.push(SvgValidationIssue {
                severity: SvgIssueSeverity::Error,
                code: "FORBIDDEN_FOREIGN_OBJECT".to_owned(),
                line: line_no,
                message: "<foreignObject> is forbidden in CraftSVG safe subset".to_owned(),
            });
        }
        if lower.contains("<script") {
            issues.push(SvgValidationIssue {
                severity: SvgIssueSeverity::Error,
                code: "FORBIDDEN_SCRIPT".to_owned(),
                line: line_no,
                message: "<script> is forbidden in CraftSVG safe subset".to_owned(),
            });
        }
        if lower.contains("calc(") {
            issues.push(SvgValidationIssue {
                severity: SvgIssueSeverity::Error,
                code: "FORBIDDEN_CSS_CALC".to_owned(),
                line: line_no,
                message: "CSS calc() is unsupported by resvg and forbidden in CraftSVG safe subset"
                    .to_owned(),
            });
        }

        // Scan for external http:// or https:// URLs while allowing standard W3C xmlns URIs.
        for scheme in ["http://", "https://"] {
            let mut search_from = 0usize;
            while let Some(rel) = lower[search_from..].find(scheme) {
                let abs_pos = search_from + rel;
                if !is_allowed_xmlns_url(&lower, abs_pos) {
                    issues.push(SvgValidationIssue {
                        severity: SvgIssueSeverity::Error,
                        code: "FORBIDDEN_EXTERNAL_URL".to_owned(),
                        line: line_no,
                        message: format!(
                            "external URL ({scheme}...) is forbidden in CraftSVG safe subset"
                        ),
                    });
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
            issues.push(SvgValidationIssue {
                severity: SvgIssueSeverity::Warning,
                code: "EMBEDDED_DATA_IMAGE".to_owned(),
                line: line_no,
                message: msg,
            });
        }
    }

    let mut view_box = [0.0_f32; 4];
    let mut top_level_groups = Vec::new();
    let mut has_view_box = false;

    let xml_opt = roxmltree::ParsingOptions {
        allow_dtd: true,
        ..Default::default()
    };
    match roxmltree::Document::parse_with_options(svg, xml_opt) {
        Ok(doc) => {
            let root = doc.root_element();
            if root.tag_name().name() != "svg" {
                issues.push(SvgValidationIssue {
                    severity: SvgIssueSeverity::Error,
                    code: "ROOT_NOT_SVG".to_owned(),
                    line: doc.text_pos_at(root.range().start).row as usize,
                    message: format!("root XML element must be <svg>, found <{}>", root.tag_name().name()),
                });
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
        }
        Err(err) => {
            issues.push(SvgValidationIssue {
                severity: SvgIssueSeverity::Error,
                code: "XML_PARSE_ERROR".to_owned(),
                line: err.pos().row as usize,
                message: format!("invalid SVG XML: {err}"),
            });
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
            out.push_str(str_val);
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

        cursor = close + 2;
    }

    out.push_str(&template[cursor..]);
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
/// `usvg 0.48` + `resvg 0.48` + shared system `fontdb`, backed by the 64 MiB LRU cache.
pub fn render_svg_to_rgba(svg_str: &str, target_w: u32, target_h: u32) -> Result<Arc<RgbaImage>> {
    if target_w == 0 || target_h == 0 || target_w > 8192 || target_h > 8192 {
        return Err(UiComposerError::InvalidDimensions {
            width: target_w,
            height: target_h,
            reason: "SVG raster target dimensions must be within 1..=8192".to_owned(),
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
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}

fn build_svg_open_tag(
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
fn compute_non_transparent_bbox(img: &RgbaImage) -> [u32; 4] {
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
        allow_dtd: true,
        ..Default::default()
    };
    let doc = roxmltree::Document::parse_with_options(svg_str, xml_opt)
        .map_err(|e| UiComposerError::Svg(format!("XML parse error: {e}")))?;
    let root = doc.root_element();

    let canvas_w = report.width.round().clamp(1.0, 8192.0) as u32;
    let canvas_h = report.height.round().clamp(1.0, 8192.0) as u32;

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
