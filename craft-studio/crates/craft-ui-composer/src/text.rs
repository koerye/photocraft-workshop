use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use tiny_skia::{FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform};
use ttf_parser::{Face, GlyphId, OutlineBuilder};

use crate::color::Color;
use crate::spec::TextAlign;
use crate::style_dna::TypographyStyle;

/// Measured bounding metrics for a single line of text.
#[derive(Debug, Clone, Copy, Default)]
pub struct TextMetrics {
    pub width: f32,
    pub height: f32,
    pub ascent: f32,
    pub descent: f32,
}

/// Draw parameters for crisp anti-aliased game UI typography.
#[derive(Debug, Clone, Copy)]
pub struct TextDrawParams {
    pub size: f32,
    pub color: Color,
    pub align: TextAlign,
    pub shadow_offset: [f32; 2],
    pub shadow_color: Color,
    pub outline_width: f32,
    pub outline_color: Color,
}

/// Process-wide font byte cache so multi-megabyte CJK `.ttc` files are read from disk at most once.
static FONT_BYTES_CACHE: OnceLock<Mutex<HashMap<PathBuf, Arc<Vec<u8>>>>> = OnceLock::new();

fn load_font_bytes_cached(path: &Path) -> Option<Arc<Vec<u8>>> {
    let cache = FONT_BYTES_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock()
        && let Some(bytes) = guard.get(path)
    {
        return Some(Arc::clone(bytes));
    }
    let data = std::fs::read(path).ok()?;
    // Verify ttf-parser can parse face index 0 before caching.
    Face::parse(&data, 0).ok()?;
    let arc = Arc::new(data);
    if let Ok(mut guard) = cache.lock() {
        guard.insert(path.to_path_buf(), Arc::clone(&arc));
    }
    Some(arc)
}

/// Loaded TrueType/OpenType font engine supporting primary Latin/styled font,
/// optional display/calligraphy title font, and CJK fallback.
#[derive(Debug, Clone)]
pub struct FontEngine {
    primary: Option<Arc<Vec<u8>>>,
    title_font: Option<Arc<Vec<u8>>>,
    fallback_cjk: Option<Arc<Vec<u8>>>,
    pub primary_path: Option<String>,
    pub title_path: Option<String>,
}

impl FontEngine {
    /// Discover and load the best system fonts matching `style` (plus Windows CJK fallback).
    pub fn from_typography(typo: &TypographyStyle, style_name: &str) -> Self {
        let mut primary: Option<Arc<Vec<u8>>> = None;
        let mut primary_path: Option<String> = None;

        if let Some(ref custom) = typo.font_path {
            let p = Path::new(custom);
            if let Some(bytes) = load_font_bytes_cached(p) {
                primary = Some(bytes);
                primary_path = Some(custom.clone());
            }
        }

        if primary.is_none() {
            let candidates = style_font_candidates(style_name);
            for path in candidates {
                let p = Path::new(path);
                if let Some(bytes) = load_font_bytes_cached(p) {
                    primary = Some(bytes);
                    primary_path = Some((*path).to_owned());
                    break;
                }
            }
        }

        let mut title_font: Option<Arc<Vec<u8>>> = None;
        let mut title_path: Option<String> = None;
        if let Some(ref custom_title) = typo.title_font_path {
            let p = Path::new(custom_title);
            if let Some(bytes) = load_font_bytes_cached(p) {
                title_font = Some(bytes);
                title_path = Some(custom_title.clone());
            }
        }
        if title_font.is_none() {
            for path in title_font_candidates(style_name) {
                let p = Path::new(path);
                if let Some(bytes) = load_font_bytes_cached(p) {
                    title_font = Some(bytes);
                    title_path = Some((*path).to_owned());
                    break;
                }
            }
        }

        let fallback_cjk = cjk_font_candidates()
            .iter()
            .find_map(|path| load_font_bytes_cached(Path::new(path)));

        Self {
            primary,
            title_font,
            fallback_cjk,
            primary_path,
            title_path,
        }
    }

    /// Check whether every non-whitespace character in `text` resolves to a real non-zero glyph.
    pub fn all_glyphs_present(&self, text: &str, use_title_font: bool) -> bool {
        let primary_bytes = if use_title_font {
            self.title_font.as_deref().or(self.primary.as_deref())
        } else {
            self.primary.as_deref()
        };
        let primary_face = primary_bytes.and_then(|b| Face::parse(b, 0).ok());
        let cjk_face = self
            .fallback_cjk
            .as_deref()
            .and_then(|b| Face::parse(b, 0).ok());
        for ch in text.chars() {
            if ch.is_whitespace() {
                continue;
            }
            let (_, _, gid) = resolve_glyph(ch, primary_face.as_ref(), cjk_face.as_ref());
            if !matches!(gid, Some(g) if g.0 != 0) {
                return false;
            }
        }
        true
    }

    /// Measure a single line of text in logical pixels using the primary body font.
    pub fn measure_line(&self, text: &str, size: f32) -> TextMetrics {
        self.measure_line_with_role(text, size, false)
    }

    /// Measure a single line of text in logical pixels, optionally using the display/calligraphy title font.
    pub fn measure_line_with_role(&self, text: &str, size: f32, use_title_font: bool) -> TextMetrics {
        let size = size.max(6.0);
        let primary_bytes = if use_title_font {
            self.title_font.as_deref().or(self.primary.as_deref())
        } else {
            self.primary.as_deref()
        };
        let primary_face = primary_bytes.and_then(|b| Face::parse(b, 0).ok());
        let cjk_face = self
            .fallback_cjk
            .as_deref()
            .and_then(|b| Face::parse(b, 0).ok());

        let Some(main_face) = primary_face.as_ref().or(cjk_face.as_ref()) else {
            return TextMetrics {
                width: text.chars().count() as f32 * size * 0.58,
                height: size * 1.25,
                ascent: size * 0.85,
                descent: size * 0.22,
            };
        };

        let main_scale = size / f32::from(main_face.units_per_em().max(1));
        let ascent = f32::from(main_face.ascender()) * main_scale;
        let descent = (-f32::from(main_face.descender())).max(0.0) * main_scale;
        let height = (ascent + descent).max(size * 1.12);

        let mut pen_x = 0.0_f32;
        let mut prev_glyph: Option<(bool, GlyphId)> = None;

        for ch in text.chars() {
            let (used_primary, face_ref, gid) =
                resolve_glyph(ch, primary_face.as_ref(), cjk_face.as_ref());
            if let (Some(face), Some(gid)) = (face_ref, gid) {
                let scale = size / f32::from(face.units_per_em().max(1));
                if let Some((prev_is_primary, prev_id)) = prev_glyph
                    && prev_is_primary == used_primary
                {
                    pen_x += kerning_px(face, prev_id, gid, scale);
                }
                let adv = face
                    .glyph_hor_advance(gid)
                    .map_or(size * 0.52, |a| f32::from(a) * scale);
                pen_x += adv;
                prev_glyph = Some((used_primary, gid));
            } else {
                pen_x += size * 0.5;
                prev_glyph = None;
            }
        }

        TextMetrics {
            width: pen_x,
            height,
            ascent,
            descent,
        }
    }

    /// Rasterize a single line of text cleanly inside rectangle `(x, y, max_width, box_height)`
    /// onto a straight-RGBA floating-point canvas buffer (`width * height`).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_line_into(
        &self,
        dst: &mut [[f32; 4]],
        canvas_w: u32,
        canvas_h: u32,
        text: &str,
        box_x: f32,
        box_y: f32,
        box_w: f32,
        box_h: f32,
        params: TextDrawParams,
    ) {
        self.draw_line_into_with_role(dst, canvas_w, canvas_h, text, box_x, box_y, box_w, box_h, params, false);
    }

    /// Rasterize a single line of text, optionally using the display/calligraphy title font.
    /// Returns the drawn line's tight glyph box `[x0, y0, x1, y1]` in canvas pixels.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_line_into_with_role(
        &self,
        dst: &mut [[f32; 4]],
        canvas_w: u32,
        canvas_h: u32,
        text: &str,
        box_x: f32,
        box_y: f32,
        box_w: f32,
        box_h: f32,
        params: TextDrawParams,
        use_title_font: bool,
    ) -> Option<[f32; 4]> {
        if text.is_empty() || canvas_w == 0 || canvas_h == 0 || box_w <= 1.0 || box_h <= 1.0 {
            return None;
        }
        let metrics = self.measure_line_with_role(text, params.size, use_title_font);
        let pad = (params.outline_width + params.shadow_offset[0].abs().max(params.shadow_offset[1].abs()) + 6.0).ceil();

        // Scale down gracefully if text exceeds available box width so text NEVER clips ugly mid-letter.
        let eff_size = if metrics.width > box_w && metrics.width > 1.0 {
            (params.size * (box_w / metrics.width)).max(8.0)
        } else {
            params.size
        };
        let eff_metrics = if (eff_size - params.size).abs() > 0.25 {
            self.measure_line_with_role(text, eff_size, use_title_font)
        } else {
            metrics
        };

        let start_x = match params.align {
            TextAlign::Left => box_x,
            TextAlign::Center => box_x + (box_w - eff_metrics.width) * 0.5,
            TextAlign::Right => box_x + (box_w - eff_metrics.width),
        };
        // Vertically center the cap/x-height visual mass inside box_h.
        let visual_h = eff_metrics.ascent * 0.78;
        let baseline_y = box_y + (box_h + visual_h) * 0.5;

        let local_x0 = (start_x - pad).floor() as i32;
        let local_y0 = (baseline_y - eff_metrics.ascent - pad).floor() as i32;
        let local_x1 = (start_x + eff_metrics.width + pad).ceil() as i32;
        let local_y1 = (baseline_y + eff_metrics.descent + pad).ceil() as i32;

        let pm_w = (local_x1 - local_x0).clamp(1, canvas_w as i32 + 64) as u32;
        let pm_h = (local_y1 - local_y0).clamp(1, canvas_h as i32 + 64) as u32;
        let mut pixmap = Pixmap::new(pm_w, pm_h)?;

        let path = self.build_line_path(
            text,
            eff_size,
            start_x - local_x0 as f32,
            baseline_y - local_y0 as f32,
            use_title_font,
        );

        let path = path?;

        // 1. Soft multi-offset drop shadow for high legibility over textured metal/glass.
        if params.shadow_color.a > 0
            && (params.shadow_offset[0].abs() > 0.05 || params.shadow_offset[1].abs() > 0.05)
        {
            let sx = params.shadow_offset[0];
            let sy = params.shadow_offset[1];
            let s_alpha = f32::from(params.shadow_color.a) / 255.0;
            // Outer soft spread + crisp core shadow
            let taps = [
                (sx, sy, s_alpha * 0.78),
                (sx + 0.8, sy + 0.8, s_alpha * 0.35),
                (sx - 0.6, sy + 0.8, s_alpha * 0.30),
            ];
            for (ox, oy, a) in taps {
                let mut paint = Paint {
                    anti_alias: true,
                    ..Paint::default()
                };
                paint.set_color_rgba8(
                    params.shadow_color.r,
                    params.shadow_color.g,
                    params.shadow_color.b,
                    (a.clamp(0.0, 1.0) * 255.0).round() as u8,
                );
                let tf = Transform::from_translate(ox, oy);
                pixmap.fill_path(&path, &paint, FillRule::Winding, tf, None);
            }
        }

        // 2. Crisp dark outline backing (drawn underneath fill so letter interior stays razor sharp).
        if params.outline_width > 0.15 && params.outline_color.a > 0 {
            let mut paint = Paint {
                anti_alias: true,
                ..Paint::default()
            };
            paint.set_color_rgba8(
                params.outline_color.r,
                params.outline_color.g,
                params.outline_color.b,
                params.outline_color.a,
            );
            let stroke = Stroke {
                width: params.outline_width * 2.0,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Stroke::default()
            };
            pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }

        // 3. Main foreground glyph fill.
        let mut fill_paint = Paint {
            anti_alias: true,
            ..Paint::default()
        };
        fill_paint.set_color_rgba8(
            params.color.r,
            params.color.g,
            params.color.b,
            params.color.a,
        );
        pixmap.fill_path(
            &path,
            &fill_paint,
            FillRule::Winding,
            Transform::identity(),
            None,
        );

        // Blit premultiplied tiny-skia pixmap onto straight-alpha f32 canvas buffer.
        let data = pixmap.data();
        for py in 0..pm_h {
            let cy = local_y0 + py as i32;
            if cy < 0 || cy >= canvas_h as i32 {
                continue;
            }
            let row_off = (cy as u32 * canvas_w) as usize;
            let src_row = (py * pm_w) as usize;
            for px in 0..pm_w {
                let cx = local_x0 + px as i32;
                if cx < 0 || cx >= canvas_w as i32 {
                    continue;
                }
                let s_idx = (src_row + px as usize) * 4;
                let pa = data[s_idx + 3];
                if pa == 0 {
                    continue;
                }
                let sa = f32::from(pa) / 255.0;
                let inv_a = 1.0 / sa;
                let sr = (f32::from(data[s_idx]) / 255.0 * inv_a).clamp(0.0, 1.0);
                let sg = (f32::from(data[s_idx + 1]) / 255.0 * inv_a).clamp(0.0, 1.0);
                let sb = (f32::from(data[s_idx + 2]) / 255.0 * inv_a).clamp(0.0, 1.0);

                let d_idx = row_off + cx as usize;
                let d = dst[d_idx];
                let out_a = sa + d[3] * (1.0 - sa);
                if out_a > 1e-6 {
                    let inv_out = 1.0 / out_a;
                    dst[d_idx] = [
                        (sr * sa + d[0] * d[3] * (1.0 - sa)) * inv_out,
                        (sg * sa + d[1] * d[3] * (1.0 - sa)) * inv_out,
                        (sb * sa + d[2] * d[3] * (1.0 - sa)) * inv_out,
                        out_a,
                    ];
                }
            }
        }
        Some([
            start_x,
            baseline_y - eff_metrics.ascent,
            start_x + eff_metrics.width,
            baseline_y + eff_metrics.descent.abs(),
        ])
    }

    fn build_line_path(
        &self,
        text: &str,
        size: f32,
        start_x: f32,
        baseline_y: f32,
        use_title_font: bool,
    ) -> Option<tiny_skia::Path> {
        let primary_bytes = if use_title_font {
            self.title_font.as_deref().or(self.primary.as_deref())
        } else {
            self.primary.as_deref()
        };
        let primary_face = primary_bytes.and_then(|b| Face::parse(b, 0).ok());
        let cjk_face = self
            .fallback_cjk
            .as_deref()
            .and_then(|b| Face::parse(b, 0).ok());

        let mut pb = PathBuilder::new();
        let mut pen_x = start_x;
        let mut prev_glyph: Option<(bool, GlyphId)> = None;

        for ch in text.chars() {
            let (used_primary, face_ref, gid) =
                resolve_glyph(ch, primary_face.as_ref(), cjk_face.as_ref());
            if let (Some(face), Some(gid)) = (face_ref, gid) {
                let scale = size / f32::from(face.units_per_em().max(1));
                if let Some((prev_is_primary, prev_id)) = prev_glyph
                    && prev_is_primary == used_primary
                {
                    pen_x += kerning_px(face, prev_id, gid, scale);
                }
                let mut adapter = SkiaOutlineAdapter {
                    pb: &mut pb,
                    scale,
                    ox: pen_x,
                    oy: baseline_y,
                };
                let _ = face.outline_glyph(gid, &mut adapter);
                let adv = face
                    .glyph_hor_advance(gid)
                    .map_or(size * 0.52, |a| f32::from(a) * scale);
                pen_x += adv;
                prev_glyph = Some((used_primary, gid));
            } else {
                pen_x += size * 0.5;
                prev_glyph = None;
            }
        }

        pb.finish()
    }
}

struct SkiaOutlineAdapter<'a> {
    pb: &'a mut PathBuilder,
    scale: f32,
    ox: f32,
    oy: f32,
}

impl OutlineBuilder for SkiaOutlineAdapter<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.pb
            .move_to(self.ox + x * self.scale, self.oy - y * self.scale);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.pb
            .line_to(self.ox + x * self.scale, self.oy - y * self.scale);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.pb.quad_to(
            self.ox + x1 * self.scale,
            self.oy - y1 * self.scale,
            self.ox + x * self.scale,
            self.oy - y * self.scale,
        );
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.pb.cubic_to(
            self.ox + x1 * self.scale,
            self.oy - y1 * self.scale,
            self.ox + x2 * self.scale,
            self.oy - y2 * self.scale,
            self.ox + x * self.scale,
            self.oy - y * self.scale,
        );
    }

    fn close(&mut self) {
        self.pb.close();
    }
}

fn resolve_glyph<'a>(
    ch: char,
    primary: Option<&'a Face<'a>>,
    fallback: Option<&'a Face<'a>>,
) -> (bool, Option<&'a Face<'a>>, Option<GlyphId>) {
    if let Some(p) = primary
        && let Some(gid) = p.glyph_index(ch)
        && gid.0 != 0
    {
        return (true, Some(p), Some(gid));
    }
    if let Some(f) = fallback
        && let Some(gid) = f.glyph_index(ch)
        && gid.0 != 0
    {
        return (false, Some(f), Some(gid));
    }
    if let Some(p) = primary {
        return (true, Some(p), p.glyph_index(ch));
    }
    (false, fallback, fallback.and_then(|f| f.glyph_index(ch)))
}

fn kerning_px(face: &Face<'_>, left: GlyphId, right: GlyphId, scale: f32) -> f32 {
    let Some(kern) = face.tables().kern else {
        return 0.0;
    };
    let mut total = 0_i32;
    for sub in kern.subtables {
        if sub.horizontal
            && !sub.variable
            && let Some(k) = sub.glyphs_kerning(left, right)
        {
            total += i32::from(k);
        }
    }
    total as f32 * scale
}

fn style_font_candidates(style_name: &str) -> &'static [&'static str] {
    let lower = style_name.to_ascii_lowercase();
    if lower.contains("xianxia")
        || lower.contains("chibi")
        || lower.contains("guofeng")
        || lower.contains("wuxia")
        || lower.contains("ink")
    {
        &[
            r"C:\Windows\Fonts\msyhbd.ttc",
            r"C:\Windows\Fonts\Noto Sans SC Bold (TrueType).otf",
            r"C:\Windows\Fonts\SIMYOU.TTF",
            r"C:\Windows\Fonts\simhei.ttf",
            r"C:\Windows\Fonts\STKAITI.TTF",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc",
        ]
    } else if lower.contains("fantasy")
        || lower.contains("gothic")
        || lower.contains("medieval")
        || lower.contains("emerald")
        || lower.contains("vintage")
    {
        &[
            r"C:\Windows\Fonts\georgiab.ttf",
            r"C:\Windows\Fonts\cambriab.ttf",
            r"C:\Windows\Fonts\georgia.ttf",
            r"C:\Windows\Fonts\segoeuib.ttf",
            r"C:\Windows\Fonts\msyhbd.ttc",
            r"C:\Windows\Fonts\arialbd.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSerif-Bold.ttf",
        ]
    } else if lower.contains("scifi") || lower.contains("mecha") || lower.contains("cyber") {
        &[
            r"C:\Windows\Fonts\bahnschrift.ttf",
            r"C:\Windows\Fonts\segoeuib.ttf",
            r"C:\Windows\Fonts\seguisb.ttf",
            r"C:\Windows\Fonts\consolab.ttf",
            r"C:\Windows\Fonts\arialbd.ttf",
            r"C:\Windows\Fonts\msyhbd.ttc",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        ]
    } else {
        &[
            r"C:\Windows\Fonts\segoeuib.ttf",
            r"C:\Windows\Fonts\seguisb.ttf",
            r"C:\Windows\Fonts\calibrib.ttf",
            r"C:\Windows\Fonts\segoeui.ttf",
            r"C:\Windows\Fonts\msyhbd.ttc",
            r"C:\Windows\Fonts\arialbd.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        ]
    }
}

fn title_font_candidates(style_name: &str) -> &'static [&'static str] {
    let lower = style_name.to_ascii_lowercase();
    if lower.contains("xianxia")
        || lower.contains("guofeng")
        || lower.contains("wuxia")
        || lower.contains("ink")
    {
        &[
            r"C:\Windows\Fonts\STXINWEI.TTF",
            r"C:\Windows\Fonts\SIMLI.TTF",
            r"C:\Windows\Fonts\STKAITI.TTF",
            r"C:\Windows\Fonts\msyhbd.ttc",
        ]
    } else {
        &[]
    }
}

fn cjk_font_candidates() -> &'static [&'static str] {
    &[
        r"C:\Windows\Fonts\msyhbd.ttc",
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\simhei.ttf",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc",
    ]
}
