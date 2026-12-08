use tiny_skia::{
    FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Paint, PathBuilder, Pixmap, Point,
    SpreadMode, Stroke, StrokeDash, Transform,
};

use crate::asset_kit::composite_stamp_into_layer;
use crate::baker::{
    LayerBuffer, LayerStack, blend_over, draw_mini_pill, draw_styled_text, draw_styled_text_role,
    draw_styled_text_v2,
};
use crate::color::Color;
use crate::layout::{
    Rect, effective_badge_colors, effective_button_colors, effective_divider_pill_colors,
    effective_eq_curve_colors, effective_hero_stage_bg, effective_hero_stat_colors,
    effective_list_item_bg, effective_mini_radar_footer_colors, effective_slot_badge_colors,
    effective_title_colors, effective_title_style_v2_scaled, panel_title_bar_height,
};
use crate::sdf::{coverage, eval_slot_emblem, sd_rounded_box};
use crate::spec::{ButtonVariant, InteractionState, SlotEmblem, TextAlign};
use crate::style_dna::{HeroCrownStyle, StrokeGrammar, StyleDNA};
use crate::text::FontEngine;

/// Allocate a tight bounding-box `tiny_skia::Pixmap` clamped to `(canvas_w, canvas_h)`
/// so crown & badge rendering never allocates redundant full-canvas RGBA scratch buffers.
fn alloc_bounded_pixmap(
    min_x: f32,
    min_y: f32,
    max_x: f32,
    max_y: f32,
    canvas_w: u32,
    canvas_h: u32,
) -> Option<(Pixmap, i32, i32)> {
    let x0 = (min_x.floor() as i32).clamp(0, canvas_w as i32);
    let y0 = (min_y.floor() as i32).clamp(0, canvas_h as i32);
    let x1 = (max_x.ceil() as i32).clamp(0, canvas_w as i32);
    let y1 = (max_y.ceil() as i32).clamp(0, canvas_h as i32);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let pw = (x1 - x0) as u32;
    let ph = (y1 - y0) as u32;
    let pixmap = Pixmap::new(pw, ph)?;
    Some((pixmap, x0, y0))
}

/// Blit a `tiny_skia::Pixmap` (premultiplied RGBA) onto a straight-alpha `LayerBuffer`.
fn composite_pixmap_over(dst: &mut LayerBuffer, pixmap: &Pixmap, ox: i32, oy: i32) {
    let pw = pixmap.width();
    let ph = pixmap.height();
    let data = pixmap.data();
    for py in 0..ph {
        let dy = oy + py as i32;
        if dy < 0 || dy >= dst.height as i32 {
            continue;
        }
        let d_row = (dy as u32 * dst.width) as usize;
        let s_row = (py * pw) as usize;
        for px in 0..pw {
            let dx = ox + px as i32;
            if dx < 0 || dx >= dst.width as i32 {
                continue;
            }
            let si = (s_row + px as usize) * 4;
            let a_u8 = data[si + 3];
            if a_u8 == 0 {
                continue;
            }
            let a = f32::from(a_u8) / 255.0;
            let inv_a = 1.0 / a.max(1e-5);
            let src = [
                (f32::from(data[si]) / 255.0 * inv_a).clamp(0.0, 1.0),
                (f32::from(data[si + 1]) / 255.0 * inv_a).clamp(0.0, 1.0),
                (f32::from(data[si + 2]) / 255.0 * inv_a).clamp(0.0, 1.0),
                a,
            ];
            let di = d_row + dx as usize;
            dst.pixels[di] = blend_over(src, dst.pixels[di]);
        }
    }
}

fn make_paint(c: Color) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(c.r, c.g, c.b, c.a);
    p.anti_alias = true;
    p
}

fn build_rounded_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let w = w.max(1.0);
    let h = h.max(1.0);
    let r = r.clamp(0.0, (w * 0.5).min(h * 0.5));
    let k = r * 0.552_284_8;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    if r > 0.25 {
        pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    }
    pb.line_to(x + w, y + h - r);
    if r > 0.25 {
        pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    }
    pb.line_to(x + r, y + h);
    if r > 0.25 {
        pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    }
    pb.line_to(x, y + r);
    if r > 0.25 {
        pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    }
    pb.close();
    pb.finish()
}

fn build_star_path(cx: f32, cy: f32, r_outer: f32, r_inner: f32, points: usize) -> Option<tiny_skia::Path> {
    let pts = points.max(3);
    let mut pb = PathBuilder::new();
    for i in 0..(pts * 2) {
        let angle = -std::f32::consts::FRAC_PI_2 + (i as f32) * std::f32::consts::PI / (pts as f32);
        let r = if i % 2 == 0 { r_outer } else { r_inner };
        let px = cx + r * angle.cos();
        let py = cy + r * angle.sin();
        if i == 0 {
            pb.move_to(px, py);
        } else {
            pb.line_to(px, py);
        }
    }
    pb.close();
    pb.finish()
}

fn draw_flower_sprig(pixmap: &mut Pixmap, cx: f32, cy: f32, scale: f32, flip_x: f32, ink: Color) {
    // Soft jade leaf shoots behind the blossom
    let leaf_col = Color::rgb(98, 166, 114);
    for &(ang_deg, dist, len) in &[(150.0_f32, 9.0, 12.0), (215.0, 8.0, 10.0), (35.0, 11.0, 11.0)] {
        let ang = ang_deg.to_radians();
        let lx = cx + flip_x * ang.cos() * dist * scale;
        let ly = cy + ang.sin() * dist * scale;
        let tx = lx + flip_x * ang.cos() * len * scale;
        let ty = ly + ang.sin() * len * scale;
        let nx = -ang.sin() * 4.2 * scale;
        let ny = ang.cos() * 4.2 * scale * flip_x;
        let mut pb = PathBuilder::new();
        pb.move_to(lx, ly);
        pb.quad_to((lx + tx) * 0.5 + nx, (ly + ty) * 0.5 + ny, tx, ty);
        pb.quad_to((lx + tx) * 0.5 - nx, (ly + ty) * 0.5 - ny, lx, ly);
        pb.close();
        if let Some(p) = pb.finish() {
            pixmap.fill_path(&p, &make_paint(leaf_col), FillRule::Winding, Transform::identity(), None);
            let st = Stroke { width: (1.1 * scale).max(0.8), ..Stroke::default() };
            pixmap.stroke_path(&p, &make_paint(ink.with_alpha(190)), &st, Transform::identity(), None);
        }
    }

    // Five-petal peach blossom (桃花)
    let petal_col = Color::rgb(248, 184, 198);
    let petal_hi = Color::rgb(255, 228, 236);
    let r_pet = 5.4 * scale;
    let dist_pet = 5.0 * scale;
    for i in 0..5 {
        let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / 5.0;
        let px = cx + a.cos() * dist_pet;
        let py = cy + a.sin() * dist_pet;
        if let Some(circle) = PathBuilder::from_circle(px, py, r_pet) {
            pixmap.fill_path(&circle, &make_paint(petal_col), FillRule::Winding, Transform::identity(), None);
            let st = Stroke { width: (1.0 * scale).max(0.75), ..Stroke::default() };
            pixmap.stroke_path(&circle, &make_paint(ink.with_alpha(175)), &st, Transform::identity(), None);
        }
        if let Some(inner) = PathBuilder::from_circle(px - 0.6 * scale, py - 0.8 * scale, r_pet * 0.48) {
            pixmap.fill_path(&inner, &make_paint(petal_hi.with_alpha(200)), FillRule::Winding, Transform::identity(), None);
        }
    }
    // Warm golden stamen center
    if let Some(core) = PathBuilder::from_circle(cx, cy, 3.2 * scale) {
        pixmap.fill_path(&core, &make_paint(Color::rgb(248, 206, 78)), FillRule::Winding, Transform::identity(), None);
        let st = Stroke { width: (0.9 * scale).max(0.7), ..Stroke::default() };
        pixmap.stroke_path(&core, &make_paint(ink.with_alpha(180)), &st, Transform::identity(), None);
    }
}

/// Render out-of-bounds architectural `HeroCrown`, `AssetKit` corner/crown stamps,
/// and straddling top-right close badge (`×`) on the root `HeroFrame`.
///
/// Returns `true` if the crown already drew the panel title text (so the default inside-frame
/// banner should be skipped).
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_hero_crown_and_assets(
    panel_rect: Rect,
    title: Option<&str>,
    panel_bg: Color,
    show_close_button: bool,
    style: &StyleDNA,
    fonts: &FontEngine,
    preview_scale: f32,
    stack: &mut LayerStack,
) -> bool {
    let ps = preview_scale.clamp(0.25, 3.0);
    let mut title_handled = false;

    // 1. Composite optional artist/PS-painted AssetKit corner decals first
    for stamp in [
        &style.asset_kit.corner_tl,
        &style.asset_kit.corner_tr,
        &style.asset_kit.corner_bl,
        &style.asset_kit.corner_br,
        &style.asset_kit.footer_crest,
    ]
    .into_iter()
    .flatten()
    {
        composite_stamp_into_layer(&mut stack.ornaments, panel_rect, stamp, ps);
    }

    // 2. Custom AssetKit hero crown overrides procedural crown if configured
    let custom_crown_used = style
        .asset_kit
        .hero_crown
        .as_ref()
        .is_some_and(|st| composite_stamp_into_layer(&mut stack.ornaments, panel_rect, st, ps));

    if !custom_crown_used {
        match style.hierarchy.hero_crown {
            HeroCrownStyle::None => {}
            HeroCrownStyle::XianxiaEave => {
                if let Some(t) = title {
                    render_xianxia_eave_crown(panel_rect, t, panel_bg, style, fonts, ps, stack);
                    title_handled = true;
                }
            }
            HeroCrownStyle::ScrollRibbon => {
                if let Some(t) = title {
                    render_scroll_ribbon_crown(panel_rect, t, panel_bg, style, fonts, ps, stack);
                    title_handled = true;
                }
            }
            HeroCrownStyle::InkBrushFrame => {
                render_ink_brush_outset_corners(panel_rect, style, ps, stack);
                if let Some(t) = title {
                    render_ink_title_plaque(panel_rect, t, panel_bg, style, fonts, ps, stack);
                    title_handled = true;
                }
            }
            HeroCrownStyle::CartoonPlaque => {
                if let Some(t) = title {
                    render_cartoon_plaque_crown(panel_rect, t, panel_bg, style, fonts, ps, stack);
                    title_handled = true;
                }
            }
        }
    }

    // 3. Straddling top-right Close Button (`×`)
    if show_close_button {
        let custom_close = style
            .asset_kit
            .close_badge
            .as_ref()
            .is_some_and(|st| composite_stamp_into_layer(&mut stack.ornaments, panel_rect, st, ps));
        if !custom_close {
            render_straddling_close_badge(panel_rect, style, ps, stack);
        }
    }

    title_handled
}

/// Sculpted Xianxia wooden curved eave arch (`飞檐木框`), centered bamboo-jade title plaque,
/// and twin peach-blossom corner sprigs straddling the upper edge of the root `HeroFrame`.
fn render_xianxia_eave_crown(
    panel_rect: Rect,
    title: &str,
    panel_bg: Color,
    style: &StyleDNA,
    fonts: &FontEngine,
    ps: f32,
    stack: &mut LayerStack,
) {
    let w = stack.ornaments.width;
    let h = stack.ornaments.height;

    let ink = style.effective_ink_outline_color();
    let wood_mid = Color::rgb(168, 114, 68);
    let wood_dark = Color::rgb(122, 78, 46);
    let wood_hi = Color::rgb(228, 178, 116);
    let gold = style.palette.accent_primary;

    let top_y = panel_rect.y;
    let cx = panel_rect.center_x();
    let left_x = panel_rect.x - 10.0 * ps;
    let right_x = panel_rect.right() + 10.0 * ps;
    let arch_lift = (22.0 * ps).min((top_y - 10.0 * ps).max(8.0));
    let beam_h = 15.0 * ps;

    let title_v2 = if style.uses_color_policy_v2() {
        Some(effective_title_style_v2_scaled(panel_bg, style, ps))
    } else {
        None
    };
    let (header_bg, title_fg) = if let Some(ref r) = title_v2 {
        (r.fill_mid, r.text_fg)
    } else {
        effective_title_colors(panel_bg, style)
    };
    let title_w = fonts
        .measure_line_with_role(title, style.typography.title_size, true)
        .width;
    let plaque_w = (title_w + 88.0 * ps)
        .max(panel_rect.width * 0.42)
        .min(panel_rect.width * 0.72);
    let plaque_h = (panel_title_bar_height(style) * 0.86).clamp(36.0 * ps, 52.0 * ps);
    let plaque_x = cx - plaque_w * 0.5;
    let plaque_y = (top_y - plaque_h * 0.38).max(6.0 * ps);
    let plaque_rect = Rect::new(plaque_x, plaque_y, plaque_w, plaque_h);

    let lan_x = left_x + 4.0 * ps;
    let lan_top = top_y + 18.0 * ps;
    let lan_cy = lan_top + 13.0 * ps;

    let min_x = (left_x - 16.0 * ps).min(plaque_x - 36.0 * ps);
    let max_x = (right_x + 16.0 * ps).max(plaque_x + plaque_w + 36.0 * ps);
    let min_y = (top_y - arch_lift - 8.0 * ps).min(plaque_y - 24.0 * ps);
    let max_y = (lan_cy + 26.0 * ps).max(plaque_y + plaque_h + 24.0 * ps);
    let Some((mut pixmap, ox, oy)) = alloc_bounded_pixmap(min_x, min_y, max_x, max_y, w, h) else {
        return;
    };
    let base_tx = Transform::from_translate(-(ox as f32), -(oy as f32));

    // 1. Curved cedar-wood roof eave spanning across the top border with upturned tips (`飞檐`)
    let mut pb = PathBuilder::new();
    pb.move_to(left_x - 8.0 * ps, top_y + 10.0 * ps);
    // Upturned left tip rising into graceful central roof arch
    pb.cubic_to(
        left_x + 14.0 * ps,
        top_y + 18.0 * ps,
        left_x + 42.0 * ps,
        top_y - arch_lift * 0.45,
        cx,
        top_y - arch_lift,
    );
    pb.cubic_to(
        right_x - 42.0 * ps,
        top_y - arch_lift * 0.45,
        right_x - 14.0 * ps,
        top_y + 18.0 * ps,
        right_x + 8.0 * ps,
        top_y + 10.0 * ps,
    );
    // Lower edge of wooden arch beam hugging the panel top edge
    pb.line_to(right_x + 2.0 * ps, top_y + beam_h + 7.0 * ps);
    pb.cubic_to(
        right_x - 36.0 * ps,
        top_y + beam_h * 0.72,
        cx + 120.0 * ps,
        top_y + beam_h * 0.45,
        cx,
        top_y + beam_h * 0.45,
    );
    pb.cubic_to(
        cx - 120.0 * ps,
        top_y + beam_h * 0.45,
        left_x + 36.0 * ps,
        top_y + beam_h * 0.72,
        left_x - 2.0 * ps,
        top_y + beam_h + 7.0 * ps,
    );
    pb.close();

    if let Some(eave_path) = pb.finish() {
        // Soft drop shadow underneath the eave arch
        pixmap.fill_path(
            &eave_path,
            &make_paint(ink.with_alpha(58)),
            FillRule::Winding,
            Transform::from_translate(-(ox as f32), 4.0 * ps - oy as f32),
            None,
        );
        // Main cedar wood fill
        pixmap.fill_path(&eave_path, &make_paint(wood_mid), FillRule::Winding, base_tx, None);
        // Subtle lower wooden bevel shade
        let shade_st = Stroke { width: (2.4 * ps).max(1.2), ..Stroke::default() };
        pixmap.stroke_path(
            &eave_path,
            &make_paint(wood_dark.with_alpha(170)),
            &shade_st,
            Transform::from_translate(-(ox as f32), 1.4 * ps - oy as f32),
            None,
        );
        // Crisp warm chestnut ink outline
        let mut ink_st = Stroke {
            width: (2.2 * ps).max(1.2),
            line_join: LineJoin::Round,
            line_cap: LineCap::Round,
            ..Stroke::default()
        };
        pixmap.stroke_path(&eave_path, &make_paint(ink), &ink_st, base_tx, None);

        // Golden upper ridge trim line
        let mut ridge = PathBuilder::new();
        ridge.move_to(left_x + 2.0 * ps, top_y + 9.0 * ps);
        ridge.cubic_to(
            left_x + 36.0 * ps,
            top_y + 10.0 * ps,
            left_x + 56.0 * ps,
            top_y - arch_lift * 0.35,
            cx,
            top_y - arch_lift + 4.0 * ps,
        );
        ridge.cubic_to(
            right_x - 56.0 * ps,
            top_y - arch_lift * 0.35,
            right_x - 36.0 * ps,
            top_y + 10.0 * ps,
            right_x - 2.0 * ps,
            top_y + 9.0 * ps,
        );
        if let Some(rp) = ridge.finish() {
            ink_st.width = (2.0 * ps).max(1.0);
            pixmap.stroke_path(&rp, &make_paint(wood_hi.with_alpha(215)), &ink_st, base_tx, None);
        }
    }

    // 2. Peach blossom corner sprigs perched beside the title plaque shoulders (`桃花点缀`)
    draw_flower_sprig(
        &mut pixmap,
        plaque_x - 10.0 * ps - ox as f32,
        plaque_y + plaque_h * 0.44 - oy as f32,
        1.16 * ps,
        -1.0,
        ink,
    );
    draw_flower_sprig(
        &mut pixmap,
        plaque_x + plaque_w + 10.0 * ps - ox as f32,
        plaque_y + plaque_h * 0.40 - oy as f32,
        1.16 * ps,
        1.0,
        ink,
    );

    // Mini hanging cinnabar-gold paper lantern dangling gently beneath the left upturned eave (`飞檐宫灯`)
    let mut cord = PathBuilder::new();
    cord.move_to(lan_x, top_y + 11.0 * ps);
    cord.line_to(lan_x, lan_top + 2.0 * ps);
    if let Some(cp) = cord.finish() {
        let st = Stroke {
            width: (1.4 * ps).max(0.8),
            ..Stroke::default()
        };
        pixmap.stroke_path(&cp, &make_paint(ink), &st, base_tx, None);
    }
    // Warm outer lantern glow halo
    if let Some(halo) = PathBuilder::from_circle(lan_x, lan_cy, 15.0 * ps) {
        pixmap.fill_path(
            &halo,
            &make_paint(Color::rgba(255, 206, 102, 54)),
            FillRule::Winding,
            base_tx,
            None,
        );
    }
    // Lantern crimson body + warm amber core + gold caps + tassel
    if let Some(body) = build_rounded_rect_path(lan_x - 8.5 * ps, lan_cy - 10.0 * ps, 17.0 * ps, 20.0 * ps, 7.5 * ps) {
        pixmap.fill_path(&body, &make_paint(Color::rgb(226, 86, 52)), FillRule::Winding, base_tx, None);
        if let Some(core) = build_rounded_rect_path(lan_x - 4.5 * ps, lan_cy - 6.0 * ps, 9.0 * ps, 12.0 * ps, 4.5 * ps) {
            pixmap.fill_path(&core, &make_paint(Color::rgba(255, 224, 118, 210)), FillRule::Winding, base_tx, None);
        }
        let st = Stroke {
            width: (1.5 * ps).max(0.9),
            ..Stroke::default()
        };
        pixmap.stroke_path(&body, &make_paint(ink), &st, base_tx, None);
    }
    for cap_y in [lan_cy - 11.5 * ps, lan_cy + 8.5 * ps] {
        if let Some(cap) = build_rounded_rect_path(lan_x - 5.5 * ps, cap_y, 11.0 * ps, 3.2 * ps, 1.4 * ps) {
            pixmap.fill_path(&cap, &make_paint(gold), FillRule::Winding, base_tx, None);
            let st = Stroke {
                width: (1.0 * ps).max(0.7),
                ..Stroke::default()
            };
            pixmap.stroke_path(&cap, &make_paint(ink), &st, base_tx, None);
        }
    }
    let mut tassel = PathBuilder::new();
    tassel.move_to(lan_x, lan_cy + 11.5 * ps);
    tassel.line_to(lan_x, lan_cy + 20.0 * ps);
    if let Some(tp) = tassel.finish() {
        let st = Stroke {
            width: (2.0 * ps).max(1.1),
            line_cap: LineCap::Round,
            ..Stroke::default()
        };
        pixmap.stroke_path(&tp, &make_paint(Color::rgb(214, 72, 48)), &st, base_tx, None);
    }

    // Golden outer bevel frame around the jade plaque
    if let Some(p_outer) = build_rounded_rect_path(
        plaque_x - 3.5 * ps,
        plaque_y - 3.5 * ps,
        plaque_w + 7.0 * ps,
        plaque_h + 7.0 * ps,
        plaque_h * 0.48,
    ) {
        pixmap.fill_path(
            &p_outer,
            &make_paint(ink.with_alpha(64)),
            FillRule::Winding,
            Transform::from_translate(-(ox as f32), 3.5 * ps - oy as f32),
            None,
        );
        pixmap.fill_path(&p_outer, &make_paint(gold), FillRule::Winding, base_tx, None);
        let st = Stroke { width: (2.1 * ps).max(1.2), ..Stroke::default() };
        pixmap.stroke_path(&p_outer, &make_paint(ink), &st, base_tx, None);
    }
    if let Some(p_inner) = build_rounded_rect_path(
        plaque_x + 1.0 * ps,
        plaque_y + 1.0 * ps,
        plaque_w - 2.0 * ps,
        plaque_h - 2.0 * ps,
        plaque_h * 0.42,
    ) {
        pixmap.fill_path(&p_inner, &make_paint(header_bg), FillRule::Winding, base_tx, None);
        // Subtle top silk highlight strip inside plaque
        if let Some(p_hi) = build_rounded_rect_path(
            plaque_x + 10.0 * ps,
            plaque_y + 3.0 * ps,
            plaque_w - 20.0 * ps,
            plaque_h * 0.28,
            plaque_h * 0.14,
        ) {
            pixmap.fill_path(
                &p_hi,
                &make_paint(Color::rgba(255, 252, 236, 48)),
                FillRule::Winding,
                base_tx,
                None,
            );
        }
        let st = Stroke { width: (1.2 * ps).max(0.8), ..Stroke::default() };
        pixmap.stroke_path(
            &p_inner,
            &make_paint(Color::rgba(255, 248, 220, 140)),
            &st,
            base_tx,
            None,
        );
    }

    // Twin golden end-studs on the jade plaque
    for sx in [plaque_x + 20.0 * ps, plaque_x + plaque_w - 20.0 * ps] {
        if let Some(stud) = PathBuilder::from_circle(sx, plaque_rect.center_y(), 4.2 * ps) {
            pixmap.fill_path(&stud, &make_paint(gold), FillRule::Winding, base_tx, None);
            let st = Stroke { width: (1.1 * ps).max(0.7), ..Stroke::default() };
            pixmap.stroke_path(&stud, &make_paint(ink), &st, base_tx, None);
        }
    }

    composite_pixmap_over(&mut stack.ornaments, &pixmap, ox, oy);

    if let Some(ref res_v2) = title_v2 {
        draw_styled_text_v2(
            &mut stack.typography,
            fonts,
            title,
            plaque_rect.inset(1.0 * ps, 30.0 * ps, 1.0 * ps, 30.0 * ps),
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
            plaque_rect.inset(1.0 * ps, 30.0 * ps, 1.0 * ps, 30.0 * ps),
            style.typography.title_size,
            title_fg,
            TextAlign::Center,
            style,
            true,
        );
    }
}

/// Classic Fantasy / Vintage RPG folded 3D scroll ribbon with swallowtail tails straddling the top border.
fn render_scroll_ribbon_crown(
    panel_rect: Rect,
    title: &str,
    panel_bg: Color,
    style: &StyleDNA,
    fonts: &FontEngine,
    ps: f32,
    stack: &mut LayerStack,
) {
    let w = stack.ornaments.width;
    let h = stack.ornaments.height;

    let title_v2 = if style.uses_color_policy_v2() {
        Some(effective_title_style_v2_scaled(panel_bg, style, ps))
    } else {
        None
    };
    let (header_bg, title_fg) = if let Some(ref r) = title_v2 {
        (r.fill_mid, r.text_fg)
    } else {
        effective_title_colors(panel_bg, style)
    };
    let title_w = fonts
        .measure_line_with_role(title, style.typography.title_size, true)
        .width;
    let plaque_w = (title_w + 96.0 * ps)
        .max(panel_rect.width * 0.44)
        .min(panel_rect.width * 0.72);
    let plaque_h = (panel_title_bar_height(style) * 0.88).clamp(36.0 * ps, 52.0 * ps);
    let cx = panel_rect.center_x();
    let px = cx - plaque_w * 0.5;
    let py = (panel_rect.y - plaque_h * 0.34).max(6.0 * ps);
    let tail_w = 40.0 * ps;
    let tail_drop = 8.0 * ps;

    let Some((mut pixmap, ox, oy)) = alloc_bounded_pixmap(
        px - tail_w - 8.0 * ps,
        py - 8.0 * ps,
        px + plaque_w + tail_w + 8.0 * ps,
        py + tail_drop + plaque_h + 12.0 * ps,
        w,
        h,
    ) else {
        return;
    };
    let base_tx = Transform::from_translate(-(ox as f32), -(oy as f32));

    let ribbon_body = header_bg;
    let ribbon_tail = header_bg.darken(0.24);
    let ribbon_fold = header_bg.darken(0.45);
    let trim = style.palette.frame_inner;
    let border = style.palette.frame_outer;

    // Left and right swallowtail ribbon wings
    for dir in [-1.0_f32, 1.0_f32] {
        let base_x = if dir < 0.0 { px + 8.0 * ps } else { px + plaque_w - 8.0 * ps };
        let tip_x = base_x + dir * tail_w;
        let notch_x = tip_x - dir * (13.0 * ps);
        let y0 = py + tail_drop;
        let y1 = y0 + plaque_h * 0.86;
        let ym = (y0 + y1) * 0.5;

        let mut pb = PathBuilder::new();
        pb.move_to(base_x, y0);
        pb.line_to(tip_x, y0);
        pb.line_to(notch_x, ym);
        pb.line_to(tip_x, y1);
        pb.line_to(base_x, y1);
        pb.close();
        if let Some(tp) = pb.finish() {
            pixmap.fill_path(
                &tp,
                &make_paint(Color::rgba(0, 0, 0, 75)),
                FillRule::Winding,
                Transform::from_translate(-(ox as f32), 3.5 * ps - oy as f32),
                None,
            );
            pixmap.fill_path(&tp, &make_paint(ribbon_tail), FillRule::Winding, base_tx, None);
            let st = Stroke { width: (1.6 * ps).max(1.0), ..Stroke::default() };
            pixmap.stroke_path(&tp, &make_paint(trim), &st, base_tx, None);
        }

        // Fold shadow triangle tucked under the main banner corners
        let mut fold = PathBuilder::new();
        fold.move_to(base_x, py + plaque_h);
        fold.line_to(base_x - dir * 10.0 * ps, py + plaque_h);
        fold.line_to(base_x, y1);
        fold.close();
        if let Some(fp) = fold.finish() {
            pixmap.fill_path(&fp, &make_paint(ribbon_fold), FillRule::Winding, base_tx, None);
        }
    }

    // Center raised banner body with ornate double metallic border
    if let Some(main_p) = build_rounded_rect_path(px, py, plaque_w, plaque_h, 10.0 * ps) {
        pixmap.fill_path(
            &main_p,
            &make_paint(Color::rgba(0, 0, 0, 92)),
            FillRule::Winding,
            Transform::from_translate(-(ox as f32), 4.0 * ps - oy as f32),
            None,
        );
        pixmap.fill_path(&main_p, &make_paint(ribbon_body), FillRule::Winding, base_tx, None);
        let st = Stroke { width: (2.6 * ps).max(1.4), ..Stroke::default() };
        pixmap.stroke_path(&main_p, &make_paint(border), &st, base_tx, None);
    }
    if let Some(inner_p) = build_rounded_rect_path(
        px + 3.5 * ps,
        py + 3.5 * ps,
        plaque_w - 7.0 * ps,
        plaque_h - 7.0 * ps,
        7.0 * ps,
    ) {
        let st = Stroke { width: (1.3 * ps).max(0.8), ..Stroke::default() };
        pixmap.stroke_path(&inner_p, &make_paint(trim), &st, base_tx, None);
    }

    // Flanking brass diamond rivets
    for rx in [px + 18.0 * ps, px + plaque_w - 18.0 * ps] {
        let ry = py + plaque_h * 0.5;
        let mut dp = PathBuilder::new();
        dp.move_to(rx, ry - 4.5 * ps);
        dp.line_to(rx + 4.5 * ps, ry);
        dp.line_to(rx, ry + 4.5 * ps);
        dp.line_to(rx - 4.5 * ps, ry);
        dp.close();
        if let Some(p) = dp.finish() {
            pixmap.fill_path(&p, &make_paint(trim), FillRule::Winding, base_tx, None);
        }
    }

    composite_pixmap_over(&mut stack.ornaments, &pixmap, ox, oy);

    let plaque_rect = Rect::new(px, py, plaque_w, plaque_h);
    if let Some(ref res_v2) = title_v2 {
        draw_styled_text_v2(
            &mut stack.typography,
            fonts,
            title,
            plaque_rect.inset(1.0 * ps, 28.0 * ps, 1.0 * ps, 28.0 * ps),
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
            plaque_rect.inset(1.0 * ps, 28.0 * ps, 1.0 * ps, 28.0 * ps),
            style.typography.title_size,
            title_fg,
            TextAlign::Center,
            style,
            true,
        );
    }
}

/// Chinese Wuxia ink-wash extended intersecting corner strokes (`井`字出头墨线) outside the HeroFrame.
fn render_ink_brush_outset_corners(
    panel_rect: Rect,
    style: &StyleDNA,
    ps: f32,
    stack: &mut LayerStack,
) {
    let w = stack.ornaments.width;
    let h = stack.ornaments.height;

    let ink = style.effective_ink_outline_color();
    let over = 13.0 * ps;
    let x0 = panel_rect.x + 2.0 * ps;
    let y0 = panel_rect.y + 2.0 * ps;
    let x1 = panel_rect.right() - 2.0 * ps;
    let y1 = panel_rect.bottom() - 2.0 * ps;

    let st_w = (3.2 * ps).max(1.8);
    let pad = st_w + 4.0 * ps;

    // Render each of the 4 corners inside its own tight bounding-box pixmap (~60x60px instead of full canvas).
    type CornerSpec = ([(f32, f32, f32, f32); 2], bool);
    let corners: [CornerSpec; 4] = [
        ([(x0 - over, y0, x0 + 36.0 * ps, y0), (x0, y0 - over, x0, y0 + 36.0 * ps)], false),
        ([(x1 + over, y0, x1 - 36.0 * ps, y0), (x1, y0 - over, x1, y0 + 36.0 * ps)], false),
        ([(x0 - over, y1, x0 + 36.0 * ps, y1), (x0, y1 + over, x0, y1 - 36.0 * ps)], true),
        ([(x1 + over, y1, x1 - 36.0 * ps, y1), (x1, y1 + over, x1, y1 - 36.0 * ps)], false),
    ];

    for (segs, has_seal) in corners {
        let min_x = segs[0].0.min(segs[0].2).min(segs[1].0).min(segs[1].2) - pad;
        let max_x = segs[0].0.max(segs[0].2).max(segs[1].0).max(segs[1].2) + pad;
        let min_y = segs[0].1.min(segs[0].3).min(segs[1].1).min(segs[1].3) - pad;
        let max_y = segs[0].1.max(segs[0].3).max(segs[1].1).max(segs[1].3) + pad;
        let Some((mut pixmap, ox, oy)) = alloc_bounded_pixmap(min_x, min_y, max_x, max_y, w, h)
        else {
            continue;
        };
        let base_tx = Transform::from_translate(-(ox as f32), -(oy as f32));
        let mut st = Stroke {
            width: st_w,
            line_cap: LineCap::Round,
            ..Stroke::default()
        };
        for (ax, ay, bx, by) in segs {
            let mut pb = PathBuilder::new();
            pb.move_to(ax, ay);
            pb.line_to(bx, by);
            if let Some(p) = pb.finish() {
                pixmap.stroke_path(&p, &make_paint(ink), &st, base_tx, None);
            }
        }
        if has_seal {
            // Subtle vermilion square wax seal stamp near bottom-left corner of the outer frame
            let seal_sz = 14.0 * ps;
            if let Some(seal) = build_rounded_rect_path(
                x0 - seal_sz * 0.35,
                y1 - seal_sz * 0.65,
                seal_sz,
                seal_sz,
                2.0 * ps,
            ) {
                pixmap.fill_path(&seal, &make_paint(style.palette.danger), FillRule::Winding, base_tx, None);
                st.width = (1.1 * ps).max(0.7);
                pixmap.stroke_path(
                    &seal,
                    &make_paint(Color::rgba(255, 246, 232, 200)),
                    &st,
                    base_tx,
                    None,
                );
            }
        }
        composite_pixmap_over(&mut stack.ornaments, &pixmap, ox, oy);
    }
}

/// Ink-wash calligraphic header bar straddling top-center with vermilion seal mark.
fn render_ink_title_plaque(
    panel_rect: Rect,
    title: &str,
    panel_bg: Color,
    style: &StyleDNA,
    fonts: &FontEngine,
    ps: f32,
    stack: &mut LayerStack,
) {
    let w = stack.ornaments.width;
    let h = stack.ornaments.height;

    let title_v2 = if style.uses_color_policy_v2() {
        Some(effective_title_style_v2_scaled(panel_bg, style, ps))
    } else {
        None
    };
    let (header_bg, title_fg) = if let Some(ref r) = title_v2 {
        (r.fill_mid, r.text_fg)
    } else {
        effective_title_colors(panel_bg, style)
    };
    let title_w = fonts
        .measure_line_with_role(title, style.typography.title_size, true)
        .width;
    let plaque_w = (title_w + 92.0 * ps)
        .max(panel_rect.width * 0.38)
        .min(panel_rect.width * 0.68);
    let plaque_h = (panel_title_bar_height(style) * 0.84).clamp(34.0 * ps, 48.0 * ps);
    let cx = panel_rect.center_x();
    let px = cx - plaque_w * 0.5;
    let py = (panel_rect.y - plaque_h * 0.34).max(6.0 * ps);

    let Some((mut pixmap, ox, oy)) = alloc_bounded_pixmap(
        px - 8.0 * ps,
        py - 8.0 * ps,
        px + plaque_w + 8.0 * ps,
        py + plaque_h + 10.0 * ps,
        w,
        h,
    ) else {
        return;
    };
    let base_tx = Transform::from_translate(-(ox as f32), -(oy as f32));

    // Tapered ink-wash brush banner behind the title
    if let Some(p) = build_rounded_rect_path(px, py, plaque_w, plaque_h, 4.0 * ps) {
        pixmap.fill_path(
            &p,
            &make_paint(Color::rgba(28, 25, 22, 52)),
            FillRule::Winding,
            Transform::from_translate(-(ox as f32), 3.0 * ps - oy as f32),
            None,
        );
        pixmap.fill_path(&p, &make_paint(header_bg), FillRule::Winding, base_tx, None);
        let st = Stroke { width: (2.0 * ps).max(1.1), ..Stroke::default() };
        pixmap.stroke_path(
            &p,
            &make_paint(style.effective_ink_outline_color()),
            &st,
            base_tx,
            None,
        );
    }

    // Vermilion seal diamond on left & right of ink plaque
    for sx in [px + 18.0 * ps, px + plaque_w - 18.0 * ps] {
        let sy = py + plaque_h * 0.5;
        if let Some(dot) = build_rounded_rect_path(sx - 4.0 * ps, sy - 4.0 * ps, 8.0 * ps, 8.0 * ps, 1.5 * ps) {
            pixmap.fill_path(&dot, &make_paint(style.palette.danger), FillRule::Winding, base_tx, None);
        }
    }

    composite_pixmap_over(&mut stack.ornaments, &pixmap, ox, oy);

    let plaque_rect = Rect::new(px, py, plaque_w, plaque_h);
    if let Some(ref res_v2) = title_v2 {
        draw_styled_text_v2(
            &mut stack.typography,
            fonts,
            title,
            plaque_rect.inset(1.0 * ps, 28.0 * ps, 1.0 * ps, 28.0 * ps),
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
            plaque_rect.inset(1.0 * ps, 28.0 * ps, 1.0 * ps, 28.0 * ps),
            style.typography.title_size,
            title_fg,
            TextAlign::Center,
            style,
            true,
        );
    }
}

/// Chunky Q-version casual cartoon plaque straddling top border with 3D extrusion & golden sparkles.
fn render_cartoon_plaque_crown(
    panel_rect: Rect,
    title: &str,
    panel_bg: Color,
    style: &StyleDNA,
    fonts: &FontEngine,
    ps: f32,
    stack: &mut LayerStack,
) {
    let w = stack.ornaments.width;
    let h = stack.ornaments.height;

    let title_v2 = if style.uses_color_policy_v2() {
        Some(effective_title_style_v2_scaled(panel_bg, style, ps))
    } else {
        None
    };
    let (header_bg, title_fg) = if let Some(ref r) = title_v2 {
        (r.fill_mid, r.text_fg)
    } else {
        effective_title_colors(panel_bg, style)
    };
    let ink = style.effective_ink_outline_color();
    let title_w = fonts
        .measure_line_with_role(title, style.typography.title_size, true)
        .width;
    let plaque_w = (title_w + 96.0 * ps)
        .max(panel_rect.width * 0.44)
        .min(panel_rect.width * 0.72);
    let plaque_h = (panel_title_bar_height(style) * 0.90).clamp(38.0 * ps, 54.0 * ps);
    let cx = panel_rect.center_x();
    let px = cx - plaque_w * 0.5;
    let py = (panel_rect.y - plaque_h * 0.40).max(6.0 * ps);
    let radius = plaque_h * 0.46;

    let Some((mut pixmap, ox, oy)) = alloc_bounded_pixmap(
        px - 24.0 * ps,
        py - 12.0 * ps,
        px + plaque_w + 24.0 * ps,
        py + plaque_h + 14.0 * ps,
        w,
        h,
    ) else {
        return;
    };
    let base_tx = Transform::from_translate(-(ox as f32), -(oy as f32));

    // Chunky bottom 3D extrusion lip (signature of `110112.png` & `110817.png`)
    if let Some(extrude) = build_rounded_rect_path(px, py + 5.0 * ps, plaque_w, plaque_h, radius) {
        pixmap.fill_path(&extrude, &make_paint(header_bg.darken(0.36)), FillRule::Winding, base_tx, None);
        let st = Stroke { width: (2.8 * ps).max(1.5), ..Stroke::default() };
        pixmap.stroke_path(&extrude, &make_paint(ink), &st, base_tx, None);
    }
    if let Some(face) = build_rounded_rect_path(px, py, plaque_w, plaque_h, radius) {
        pixmap.fill_path(&face, &make_paint(header_bg), FillRule::Winding, base_tx, None);
        // Glossy top candy highlight band
        if let Some(gloss) = build_rounded_rect_path(
            px + 12.0 * ps,
            py + 4.0 * ps,
            plaque_w - 24.0 * ps,
            plaque_h * 0.30,
            plaque_h * 0.15,
        ) {
            pixmap.fill_path(
                &gloss,
                &make_paint(Color::rgba(255, 255, 255, 76)),
                FillRule::Winding,
                base_tx,
                None,
            );
        }
        let st = Stroke { width: (2.6 * ps).max(1.4), ..Stroke::default() };
        pixmap.stroke_path(&face, &make_paint(ink), &st, base_tx, None);
    }

    // Flanking playful golden 4-point stars (suppressed when visual_budget.ornament <= 0.05)
    if !style.ornaments_suppressed() {
        for &(sx, sy, rad) in &[
            (px - 10.0 * ps, py + plaque_h * 0.36, 9.5 * ps),
            (px + plaque_w + 10.0 * ps, py + plaque_h * 0.36, 9.5 * ps),
        ] {
            if let Some(star) = build_star_path(sx, sy, rad, rad * 0.42, 4) {
                pixmap.fill_path(&star, &make_paint(style.palette.accent_primary), FillRule::Winding, base_tx, None);
                let st = Stroke { width: (1.5 * ps).max(0.9), ..Stroke::default() };
                pixmap.stroke_path(&star, &make_paint(ink), &st, base_tx, None);
            }
        }
    }

    composite_pixmap_over(&mut stack.ornaments, &pixmap, ox, oy);

    let plaque_rect = Rect::new(px, py, plaque_w, plaque_h);
    if let Some(ref res_v2) = title_v2 {
        draw_styled_text_v2(
            &mut stack.typography,
            fonts,
            title,
            plaque_rect.inset(1.0 * ps, 28.0 * ps, 1.0 * ps, 28.0 * ps),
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
            plaque_rect.inset(1.0 * ps, 28.0 * ps, 1.0 * ps, 28.0 * ps),
            style.typography.title_size,
            title_fg,
            TextAlign::Center,
            style,
            true,
        );
    }
}

/// Crisp circular straddling top-right close badge (`×`), directly inspired by `110905.png` / `110112.png` / `110603.png`.
fn render_straddling_close_badge(
    panel_rect: Rect,
    style: &StyleDNA,
    ps: f32,
    stack: &mut LayerStack,
) {
    let w = stack.ornaments.width;
    let h = stack.ornaments.height;

    let r = (18.0 * ps).clamp(10.0, 22.0 * ps.max(1.0));
    let cx = (panel_rect.right() - 4.0 * ps).min(w as f32 - r - 4.0 * ps);
    let cy = (panel_rect.y + 4.0 * ps).max(r + 4.0 * ps);
    let pad = r + 10.0 * ps;
    let Some((mut pixmap, ox, oy)) =
        alloc_bounded_pixmap(cx - pad, cy - pad, cx + pad, cy + pad, w, h)
    else {
        return;
    };
    let base_tx = Transform::from_translate(-(ox as f32), -(oy as f32));

    let ink = style.effective_ink_outline_color();
    let badge_fill = style.palette.danger;
    let ring_col = if style.is_light_theme() {
        Color::rgb(255, 250, 238)
    } else {
        style.palette.frame_inner
    };

    // Soft drop shadow
    if let Some(sh) = PathBuilder::from_circle(cx, cy + 3.0 * ps, r + 2.0 * ps) {
        pixmap.fill_path(&sh, &make_paint(Color::rgba(20, 14, 10, 72)), FillRule::Winding, base_tx, None);
    }
    // Outer ring + ink contour
    if let Some(outer) = PathBuilder::from_circle(cx, cy, r + 2.5 * ps) {
        pixmap.fill_path(&outer, &make_paint(ring_col), FillRule::Winding, base_tx, None);
        if style.has_ink_outline() {
            let st = Stroke { width: (1.8 * ps).max(1.0), ..Stroke::default() };
            pixmap.stroke_path(&outer, &make_paint(ink), &st, base_tx, None);
        }
    }
    // Inner vermilion/coral circle + subtle top sheen
    if let Some(inner) = PathBuilder::from_circle(cx, cy, r - 1.2 * ps) {
        pixmap.fill_path(&inner, &make_paint(badge_fill), FillRule::Winding, base_tx, None);
    }
    if let Some(sheen) = PathBuilder::from_circle(cx, cy - r * 0.28, r * 0.52) {
        pixmap.fill_path(
            &sheen,
            &make_paint(Color::rgba(255, 255, 255, 42)),
            FillRule::Winding,
            base_tx,
            None,
        );
    }

    // Crisp anti-aliased white `×` cross strokes
    let arm = r * 0.36;
    let mut pb = PathBuilder::new();
    pb.move_to(cx - arm, cy - arm);
    pb.line_to(cx + arm, cy + arm);
    pb.move_to(cx + arm, cy - arm);
    pb.line_to(cx - arm, cy + arm);
    if let Some(xp) = pb.finish() {
        let mut st = Stroke {
            width: (3.2 * ps).max(1.8),
            line_cap: LineCap::Round,
            ..Stroke::default()
        };
        pixmap.stroke_path(
            &xp,
            &make_paint(Color::rgba(40, 14, 10, 80)),
            &st,
            Transform::from_translate(-(ox as f32), 1.2 * ps - oy as f32),
            None,
        );
        st.width = (2.8 * ps).max(1.6);
        pixmap.stroke_path(&xp, &make_paint(Color::rgb(255, 253, 248)), &st, base_tx, None);
    }

    composite_pixmap_over(&mut stack.ornaments, &pixmap, ox, oy);
}

/// Delicate inner dashed craft stitch for `SectionCard` (inspired by `110514.png`).
pub(crate) fn render_section_card_stitch(rect: Rect, style: &StyleDNA, dst: &mut LayerBuffer) {
    if style.ornaments_suppressed() || style.hierarchy.visual_budget.boundary <= 0.2 {
        return;
    }
    let inset = 5.0;
    let w = (rect.width - inset * 2.0).max(4.0);
    let h = (rect.height - inset * 2.0).max(4.0);
    let pad = 2;
    let pw = (rect.width.ceil() as u32 + pad * 2).max(4);
    let ph = (rect.height.ceil() as u32 + pad * 2).max(4);
    let Some(mut pixmap) = Pixmap::new(pw, ph) else {
        return;
    };
    let r = (style.geometry.corner_radius * 0.52).clamp(4.0, 12.0);
    if let Some(p) = build_rounded_rect_path(inset + pad as f32, inset + pad as f32, w, h, r) {
        let st = Stroke { width: 1.25, dash: StrokeDash::new(vec![5.0, 4.0], 0.0), ..Stroke::default() };
        let col = if style.is_light_theme() {
            style.palette.frame_inner.with_alpha(135)
        } else {
            style.palette.frame_outer.with_alpha(105)
        };
        pixmap.stroke_path(&p, &make_paint(col), &st, Transform::identity(), None);
        composite_pixmap_over(
            dst,
            &pixmap,
            rect.x.floor() as i32 - pad as i32,
            rect.y.floor() as i32 - pad as i32,
        );
    }
}

/// Render a section divider with optional pill header + dotted leader line (`技能介绍 • • • • • ▸`).
pub(crate) fn render_titled_divider(
    rect: Rect,
    title: &str,
    parent_bg: Color,
    style: &StyleDNA,
    fonts: &FontEngine,
    stack: &mut LayerStack,
) {
    let (pill_bg, pill_border, pill_fg) = effective_divider_pill_colors(parent_bg, style);
    let text_w = fonts.measure_line(title, style.typography.label_size).width;
    let pill_w = (text_w + 22.0).min(rect.width * 0.65).max(54.0);
    let pill_h = (rect.height - 2.0).clamp(20.0, 28.0);
    let pill_rect = Rect::new(rect.x, rect.center_y() - pill_h * 0.5, pill_w, pill_h);

    draw_mini_pill(pill_rect, pill_bg, pill_border, &mut stack.components_overlay);
    draw_styled_text(
        &mut stack.typography,
        fonts,
        title,
        pill_rect.inset(0.5, 6.0, 0.5, 6.0),
        style.typography.label_size,
        pill_fg,
        TextAlign::Center,
        style,
    );

    // Dotted horizontal leader + tiny arrow finial (directly from `110905.png`)
    let start_x = pill_rect.right() + 10.0;
    let end_x = rect.right() - 10.0;
    let cy = rect.center_y();
    if end_x > start_x + 12.0 {
        let dot_col = if style.is_light_theme() {
            style.palette.frame_inner.with_alpha(190).to_rgba_f32()
        } else {
            style.palette.frame_outer.with_alpha(150).to_rgba_f32()
        };
        if style.hierarchy.dotted_section_dividers {
            let mut x = start_x;
            while x < end_x - 6.0 {
                draw_disc(&mut stack.components_overlay, x, cy, 1.7, dot_col);
                x += 8.0;
            }
            // Tiny right-pointing triangle finial (`▸`)
            let tx = end_x;
            for dy_i in -3..=3 {
                let dy = dy_i as f32;
                let span = (3.5 - dy.abs()).max(0.0);
                for dx_i in 0..=(span.ceil() as i32) {
                    let px = (tx - 3.0 + dx_i as f32).round() as u32;
                    let py = (cy + dy).round() as u32;
                    stack.components_overlay.blend_over_px(px, py, dot_col);
                }
            }
        } else {
            let y_u = cy.round() as u32;
            for x in (start_x as u32)..(end_x as u32) {
                stack.components_overlay.blend_over_px(x, y_u, dot_col);
            }
        }
    }
}

/// Render an interactive commercial `ToggleSwitch` row (for Settings screens).
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_toggle_switch(
    rect: Rect,
    label: &str,
    description: Option<&str>,
    checked: bool,
    parent_bg: Color,
    style: &StyleDNA,
    fonts: &FontEngine,
    stack: &mut LayerStack,
) {
    let switch_w = 50.0_f32.min(rect.width * 0.28).max(36.0);
    let switch_h = 26.0_f32.min(rect.height - 8.0).max(20.0);
    let sw_rect = Rect::new(
        rect.right() - switch_w - 4.0,
        rect.center_y() - switch_h * 0.5,
        switch_w,
        switch_h,
    );
    let text_w = (sw_rect.x - rect.x - 14.0).max(40.0);

    // Subtle hairline bottom divider inside settings lists
    let is_flat_none = style.geometry.stroke_grammar == StrokeGrammar::None;
    let rule_y = (rect.bottom() - 1.0).round() as u32;
    let rule_col = if is_flat_none {
        if style.is_light_theme() {
            Color::rgba(148, 163, 184, 58).to_rgba_f32()
        } else {
            Color::rgba(100, 116, 139, 54).to_rgba_f32()
        }
    } else if style.is_light_theme() {
        style.palette.frame_inner.with_alpha(64).to_rgba_f32()
    } else {
        style.palette.frame_outer.with_alpha(48).to_rgba_f32()
    };
    for x in ((rect.x + 4.0).max(0.0) as u32)..((rect.right() - 4.0).max(0.0) as u32) {
        stack.components_overlay.blend_over_px(x, rule_y, rule_col);
    }

    // Label + optional description
    if let Some(desc) = description {
        let title_h = (style.typography.body_size * 1.25).max(18.0);
        let top_y = rect.y + ((rect.height - title_h - style.typography.label_size * 1.2 - 2.0) * 0.5).max(2.0);
        draw_styled_text(
            &mut stack.typography,
            fonts,
            label,
            Rect::new(rect.x + 4.0, top_y, text_w, title_h),
            style.typography.body_size,
            style.palette.text_primary,
            TextAlign::Left,
            style,
        );
        draw_styled_text(
            &mut stack.typography,
            fonts,
            desc,
            Rect::new(rect.x + 4.0, top_y + title_h + 1.0, text_w, style.typography.label_size * 1.3),
            style.typography.label_size,
            style.palette.text_secondary,
            TextAlign::Left,
            style,
        );
    } else {
        draw_styled_text(
            &mut stack.typography,
            fonts,
            label,
            Rect::new(rect.x + 4.0, rect.y + 2.0, text_w, rect.height - 4.0),
            style.typography.body_size,
            style.palette.text_primary,
            TextAlign::Left,
            style,
        );
    }

    let thumb_r = (switch_h * 0.5 - 3.2).max(5.5);
    let thumb_cx = if checked {
        sw_rect.right() - switch_h * 0.5
    } else {
        sw_rect.x + switch_h * 0.5
    };
    let thumb_cy = sw_rect.center_y();

    if is_flat_none {
        // Minimalist flat toggle: cool slate track (#CBD5E1 light / #334155 dark) or flat success,
        // crisp pure-white circular knob, ZERO dark comic outline & ZERO warm beige gradient!
        let track_fill = if checked {
            style.palette.success
        } else if style.is_light_theme() {
            Color::rgb(0xCB, 0xD5, 0xE1)
        } else {
            Color::rgb(0x33, 0x41, 0x55)
        };
        draw_flat_pill(sw_rect, track_fill, &mut stack.components_overlay);
        draw_disc(
            &mut stack.components_overlay,
            thumb_cx,
            thumb_cy + 0.9,
            thumb_r + 0.4,
            [0.06, 0.09, 0.16, 0.16],
        );
        draw_disc(
            &mut stack.components_overlay,
            thumb_cx,
            thumb_cy,
            thumb_r,
            [1.0, 1.0, 1.0, 1.0],
        );
        return;
    }

    // Pill track + crisp circular tactile thumb
    let track_fill = if checked {
        style.palette.success
    } else if style.is_light_theme() {
        Color::rgb(196, 184, 164)
    } else {
        style.palette.bg_secondary.brighten(0.10).over(parent_bg)
    };
    let track_border = if style.has_ink_outline() {
        style.effective_ink_outline_color().with_alpha(190)
    } else {
        track_fill.darken(0.28)
    };
    draw_mini_pill(sw_rect, track_fill, track_border, &mut stack.components_overlay);

    // Subtle thumb drop shadow + crisp ivory/white circle
    draw_disc(
        &mut stack.components_overlay,
        thumb_cx,
        thumb_cy + 1.2,
        thumb_r + 0.6,
        [0.10, 0.08, 0.06, 0.28],
    );
    draw_disc(
        &mut stack.components_overlay,
        thumb_cx,
        thumb_cy,
        thumb_r,
        [0.99, 0.98, 0.95, 1.0],
    );
    if checked {
        // Tiny colored inner dot inside thumb when active
        let dot = style.palette.success.to_rgba_f32();
        draw_disc(&mut stack.components_overlay, thumb_cx, thumb_cy, thumb_r * 0.34, dot);
    }
}

/// Render a tactile horizontal `Slider` row (label + value pill + recessed track + colored fill + circular thumb).
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_slider(
    rect: Rect,
    label: &str,
    value: f32,
    value_text: Option<&str>,
    parent_bg: Color,
    style: &StyleDNA,
    fonts: &FontEngine,
    stack: &mut LayerStack,
) {
    let val = value.clamp(0.0, 1.0);
    let is_flat_none = style.geometry.stroke_grammar == StrokeGrammar::None;
    let top_h = (style.typography.body_size + 8.0).max(22.0);
    let default_txt = format!("{}%", (val * 100.0).round() as u32);
    let val_str = value_text.unwrap_or(&default_txt);
    let pill_w = (fonts.measure_line(val_str, style.typography.label_size).width + 18.0).clamp(46.0, 96.0);
    let pill_rect = Rect::new(rect.right() - pill_w - 2.0, rect.y + 1.0, pill_w, top_h - 2.0);

    // Top row: label on left, numeric badge pill on right
    draw_styled_text(
        &mut stack.typography,
        fonts,
        label,
        Rect::new(rect.x + 4.0, rect.y, (pill_rect.x - rect.x - 10.0).max(40.0), top_h),
        style.typography.body_size,
        style.palette.text_primary,
        TextAlign::Left,
        style,
    );
    let (pill_bg, pill_border, pill_fg) = effective_badge_colors(None, parent_bg, style);
    if is_flat_none {
        draw_flat_pill(pill_rect, pill_bg, &mut stack.components_overlay);
    } else {
        draw_mini_pill(pill_rect, pill_bg, pill_border, &mut stack.components_overlay);
    }
    draw_styled_text(
        &mut stack.typography,
        fonts,
        val_str,
        pill_rect.inset(0.5, 4.0, 0.5, 4.0),
        style.typography.label_size,
        pill_fg,
        TextAlign::Center,
        style,
    );

    if is_flat_none {
        // Minimalist flat slider: sleek 6px flat track (#E2E8F0 light / #334155 dark) + accent_primary fill
        // + crisp circular white knob with 2px accent_primary ring, ZERO heavy 3D bevel!
        let track_h = 6.0_f32;
        let track_y = rect.y + top_h + ((rect.height - top_h - track_h) * 0.5).max(4.0);
        let track_rect = Rect::new(rect.x + 6.0, track_y, (rect.width - 12.0).max(40.0), track_h);
        let trough_col = if style.is_light_theme() {
            Color::rgb(0xE2, 0xE8, 0xF0)
        } else {
            Color::rgb(0x33, 0x41, 0x55)
        };
        draw_flat_pill(track_rect, trough_col, &mut stack.components_overlay);

        let fill_w = (track_rect.width * val).max(track_h);
        let fill_rect = Rect::new(track_rect.x, track_rect.y, fill_w.min(track_rect.width), track_h);
        draw_flat_pill(fill_rect, style.palette.accent_primary, &mut stack.components_overlay);

        let thumb_cx = track_rect.x + track_rect.width * val;
        let thumb_cy = track_rect.center_y();
        let thumb_r = 8.5_f32;
        draw_disc(
            &mut stack.components_overlay,
            thumb_cx,
            thumb_cy + 1.0,
            thumb_r + 0.6,
            [0.06, 0.09, 0.16, 0.16],
        );
        draw_disc(
            &mut stack.components_overlay,
            thumb_cx,
            thumb_cy,
            thumb_r,
            style.palette.accent_primary.to_rgba_f32(),
        );
        draw_disc(
            &mut stack.components_overlay,
            thumb_cx,
            thumb_cy,
            thumb_r - 2.0,
            [1.0, 1.0, 1.0, 1.0],
        );
        return;
    }

    // Bottom row: smooth warm track + colored active fill + double-ring thumb
    let track_h = 10.0_f32;
    let track_y = rect.y + top_h + ((rect.height - top_h - track_h) * 0.5).max(3.0);
    let track_rect = Rect::new(rect.x + 6.0, track_y, (rect.width - 12.0).max(40.0), track_h);
    let trough_col = if style.is_light_theme() {
        Color::rgb(222, 208, 184)
    } else {
        style.palette.bg_secondary.darken(0.26).over(parent_bg)
    };
    let trough_border = if style.is_light_theme() {
        style.palette.frame_inner.with_alpha(140)
    } else {
        style.palette.frame_outer.with_alpha(110)
    };
    draw_mini_pill(track_rect, trough_col, trough_border, &mut stack.components_overlay);

    let fill_w = (track_rect.width * val).max(track_h);
    let fill_rect = Rect::new(track_rect.x, track_rect.y, fill_w.min(track_rect.width), track_h);
    let fill_col = if style.is_light_theme() {
        style.palette.success
    } else {
        style.palette.accent_primary
    };
    draw_mini_pill(fill_rect, fill_col, fill_col.darken(0.22), &mut stack.components_overlay);

    // Tactile circular thumb
    let thumb_cx = track_rect.x + track_rect.width * val;
    let thumb_cy = track_rect.center_y();
    let thumb_r = 9.0_f32;
    draw_disc(
        &mut stack.components_overlay,
        thumb_cx,
        thumb_cy + 1.5,
        thumb_r + 1.0,
        [0.10, 0.08, 0.06, 0.30],
    );
    draw_disc(
        &mut stack.components_overlay,
        thumb_cx,
        thumb_cy,
        thumb_r,
        style.palette.accent_primary.to_rgba_f32(),
    );
    draw_disc(
        &mut stack.components_overlay,
        thumb_cx,
        thumb_cy,
        thumb_r - 2.6,
        [0.99, 0.98, 0.94, 1.0],
    );
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn draw_cozy_pill_capsule(
    rect: Rect,
    style: &StyleDNA,
    shadow_layer: &mut LayerBuffer,
    target: &mut LayerBuffer,
) {
    let radius = rect.height * 0.5;
    let hx = rect.width * 0.5;
    let hy = rect.height * 0.5;
    let cx = rect.center_x();
    let cy = rect.center_y();
    let pad = 8.0_f32;
    let x0 = ((rect.x - pad).floor() as i32).max(0) as u32;
    let y0 = ((rect.y - pad).floor() as i32).max(0) as u32;
    let x1 = ((rect.right() + pad).ceil() as i32).min(target.width as i32) as u32;
    let y1 = ((rect.bottom() + pad).ceil() as i32).min(target.height as i32) as u32;

    let ink_rgb = style.effective_ink_outline_color().to_rgb_f32();
    let c0 = Color::rgb(0xFF, 0xFB, 0xF2).to_rgb_f32();
    let c1 = Color::rgb(0xFE, 0xF1, 0xDD).to_rgb_f32();
    let c2 = Color::rgb(0xFA, 0xE5, 0xC6).to_rgb_f32();
    let c3 = Color::rgb(0xE8, 0xC7, 0x9A).to_rgb_f32();
    let sh_rgb = Color::rgb(0x4E, 0x2B, 0x11).to_rgb_f32();
    let stroke_w = 2.8_f32;

    for y in y0..y1 {
        let py = y as f32 + 0.5;
        let dy = py - cy;
        let v = ((py - rect.y) / rect.height.max(1.0)).clamp(0.0, 1.0);
        for x in x0..x1 {
            let px = x as f32 + 0.5;
            let dx = px - cx;

            // Subtle warm drop shadow
            let sd_sh = sd_rounded_box(dx, dy - 2.2, hx, hy, radius);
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

            let sd = sd_rounded_box(dx, dy, hx, hy, radius);
            let cov = coverage(sd);
            if cov <= 0.002 {
                continue;
            }
            let d_in = (-sd).max(0.0);
            let ink_mask = (1.0 - (d_in - stroke_w).clamp(0.0, 1.0)).clamp(0.0, 1.0);

            let mut rgb = if v < 0.20 {
                let t = v / 0.20;
                [lerp(c0[0], c1[0], t), lerp(c0[1], c1[1], t), lerp(c0[2], c1[2], t)]
            } else if v < 0.78 {
                let t = (v - 0.20) / 0.58;
                [lerp(c1[0], c2[0], t), lerp(c1[1], c2[1], t), lerp(c1[2], c2[2], t)]
            } else {
                let t = (v - 0.78) / 0.22;
                [lerp(c2[0], c3[0], t), lerp(c2[1], c3[1], t), lerp(c2[2], c3[2], t)]
            };

            // Inner sunlit top rim highlight
            if v < 0.28 && ink_mask < 0.99 {
                let rim = (1.0 - ((d_in - (stroke_w + 1.5)).abs() / 1.3).clamp(0.0, 1.0))
                    * (1.0 - v / 0.28)
                    * 0.85;
                if rim > 0.01 {
                    for ch in &mut rgb {
                        *ch = lerp(*ch, 1.0, rim);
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

/// Render a clean commercial `ListItem` row (for QuestLog, Leaderboard, Guild Roster, or cozy pill trackers).
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_list_item(
    rect: Rect,
    _id: &str,
    title: &str,
    subtitle: Option<&str>,
    badge_text: Option<&str>,
    action_label: Option<&str>,
    selected: bool,
    accent: Option<Color>,
    emblem: SlotEmblem,
    stamp_key: Option<&str>,
    pill_style: bool,
    preview_scale: f32,
    parent_bg: Color,
    style: &StyleDNA,
    fonts: &FontEngine,
    stack: &mut LayerStack,
) {
    let pill_cream_bg = Color::rgb(0xFA, 0xE5, 0xC6);
    let row_bg = if pill_style {
        pill_cream_bg
    } else {
        effective_list_item_bg(selected, parent_bg, style)
    };

    if pill_style {
        draw_cozy_pill_capsule(
            rect,
            style,
            &mut stack.drop_shadow,
            &mut stack.components_overlay,
        );
    } else {
        let row_border = if selected {
            accent.unwrap_or(style.palette.accent_primary)
        } else if style.is_light_theme() {
            style.palette.frame_inner.with_alpha(120)
        } else {
            style.palette.frame_outer.with_alpha(78)
        };
        draw_rounded_card_fill(
            rect,
            row_bg,
            row_border,
            if selected { 2.0 } else { 1.1 },
            (style.geometry.corner_radius * 0.55).clamp(6.0, 14.0),
            &mut stack.components_overlay,
        );

        // Subtle vertical accent ribbon on left edge when selected
        if selected {
            let bar_col = accent.unwrap_or(style.palette.accent_primary);
            let bar = Rect::new(rect.x + 3.0, rect.y + 8.0, 4.5, (rect.height - 16.0).max(8.0));
            draw_mini_pill(bar, bar_col, bar_col, &mut stack.components_overlay);
        }
    }

    let custom_stamp = stamp_key
        .and_then(|k| style.asset_kit.icon_stamps.get(k))
        .filter(|st| st.is_configured());

    let mut left_cursor = if pill_style {
        rect.x + (rect.height * 0.34).clamp(14.0, 22.0)
    } else {
        rect.x + 14.0
    };
    let mut has_leading_icon = false;

    // Optional leading custom `.svg`/`.png` stamp OR procedural emblem medallion
    if let Some(stamp) = custom_stamp {
        let icon_sz = if pill_style {
            (rect.height - 10.0).clamp(24.0, 40.0)
        } else {
            (rect.height - 16.0).clamp(24.0, 38.0)
        };
        let icon_rect = Rect::new(left_cursor, rect.center_y() - icon_sz * 0.5, icon_sz, icon_sz);
        if composite_stamp_into_layer(&mut stack.components_overlay, icon_rect, stamp, preview_scale) {
            left_cursor = icon_rect.right() + 8.0;
            has_leading_icon = true;
        }
    } else if emblem != SlotEmblem::None {
        let med_sz = (rect.height - 16.0).clamp(24.0, 38.0);
        let med_rect = Rect::new(left_cursor, rect.center_y() - med_sz * 0.5, med_sz, med_sz);
        let med_bg = if style.is_light_theme() || pill_style {
            style.palette.bg_primary.lerp(style.palette.accent_glow, 0.22)
        } else {
            style.palette.bg_secondary.darken(0.20)
        };
        let med_col = accent.unwrap_or(style.palette.accent_secondary);
        draw_mini_pill(med_rect, med_bg, med_col.with_alpha(180), &mut stack.components_overlay);
        draw_emblem_into_rect(
            &mut stack.components_overlay,
            med_rect.inset(5.0, 5.0, 5.0, 5.0),
            emblem,
            med_col,
            style.palette.accent_primary,
            style,
        );
        left_cursor = med_rect.right() + 10.0;
        has_leading_icon = true;
    }

    // Reserve right-side space for optional action button and/or status badge
    let mut right_cursor = if pill_style {
        rect.right() - (rect.height * 0.34).clamp(14.0, 22.0)
    } else {
        rect.right() - 10.0
    };
    let mut has_right_extra = false;
    if let Some(act) = action_label {
        let aw = (fonts.measure_line(act, style.typography.label_size).width + 24.0).clamp(56.0, 110.0);
        let ah = (rect.height - 18.0).clamp(24.0, 32.0);
        let act_rect = Rect::new(right_cursor - aw, rect.center_y() - ah * 0.5, aw, ah);
        let (abg, afg) = effective_button_colors(
            if selected {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            },
            InteractionState::Normal,
            row_bg,
            style,
        );
        draw_mini_pill(act_rect, abg, abg.darken(0.24), &mut stack.components_overlay);
        draw_styled_text(
            &mut stack.typography,
            fonts,
            act,
            act_rect.inset(0.5, 4.0, 0.5, 4.0),
            style.typography.label_size,
            afg,
            TextAlign::Center,
            style,
        );
        right_cursor = act_rect.x - 8.0;
        has_right_extra = true;
    }

    if let Some(badge) = badge_text {
        let bw = (fonts.measure_line(badge, style.typography.label_size).width + 18.0).clamp(44.0, 96.0);
        let bh = 22.0_f32.min(rect.height - 14.0).max(18.0);
        let b_rect = Rect::new(right_cursor - bw, rect.center_y() - bh * 0.5, bw, bh);
        let (bg, border, fg) = effective_badge_colors(accent, row_bg, style);
        draw_mini_pill(b_rect, bg, border, &mut stack.components_overlay);
        draw_styled_text(
            &mut stack.typography,
            fonts,
            badge,
            b_rect.inset(0.5, 4.0, 0.5, 4.0),
            style.typography.label_size * 0.94,
            fg,
            TextAlign::Center,
            style,
        );
        right_cursor = b_rect.x - 8.0;
        has_right_extra = true;
    }

    let (title_fg, sub_fg) = if pill_style {
        let cocoa = Color::rgb(0x4A, 0x25, 0x11);
        let primary = if crate::color::contrast_ratio(style.palette.text_primary, pill_cream_bg) >= 4.5 {
            style.palette.text_primary
        } else {
            cocoa
        };
        let secondary = if crate::color::contrast_ratio(style.palette.text_secondary, pill_cream_bg) >= 4.5 {
            style.palette.text_secondary
        } else {
            Color::rgb(0x6E, 0x43, 0x22)
        };
        (primary, secondary)
    } else {
        (style.palette.text_primary, style.palette.text_secondary)
    };

    let text_w = (right_cursor - left_cursor).max(36.0);
    if let Some(sub) = subtitle {
        let th = (style.typography.body_size * 1.25).max(18.0);
        let sh = (style.typography.label_size * 1.25).max(14.0);
        let start_y = rect.y + ((rect.height - th - sh - 2.0) * 0.5).max(4.0);
        draw_styled_text(
            &mut stack.typography,
            fonts,
            title,
            Rect::new(left_cursor, start_y, text_w, th),
            style.typography.body_size,
            title_fg,
            TextAlign::Left,
            style,
        );
        draw_styled_text(
            &mut stack.typography,
            fonts,
            sub,
            Rect::new(left_cursor, start_y + th + 2.0, text_w, sh),
            style.typography.label_size,
            sub_fg,
            TextAlign::Left,
            style,
        );
    } else {
        let align = if pill_style && !has_leading_icon && !has_right_extra {
            TextAlign::Center
        } else {
            TextAlign::Left
        };
        draw_styled_text(
            &mut stack.typography,
            fonts,
            title,
            Rect::new(left_cursor, rect.y + 4.0, text_w, rect.height - 8.0),
            style.typography.body_size,
            title_fg,
            align,
            style,
        );
    }
}

/// Render a dedicated Hero Focal Center (`HeroStage` — sunburst halo, ornate circular medallion,
/// star rating strip, level badge, and power pill), directly inspired by `110905.png` & `110742.png`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_hero_stage(
    rect: Rect,
    id: &str,
    title: &str,
    subtitle: Option<&str>,
    level_badge: Option<&str>,
    stars: u8,
    max_stars: u8,
    emblem: SlotEmblem,
    power_text: Option<&str>,
    stamp_key: Option<&str>,
    parent_bg: Color,
    style: &StyleDNA,
    fonts: &FontEngine,
    preview_scale: f32,
    stack: &mut LayerStack,
) {
    let stage_bg = effective_hero_stage_bg(parent_bg, style);
    let corner_r = (style.geometry.corner_radius * 0.72).clamp(8.0, 18.0);
    let border_col = if style.is_light_theme() {
        style.palette.frame_inner.with_alpha(150)
    } else {
        style.palette.frame_outer.with_alpha(130)
    };

    // 1. Soft sunburst stage card with subtle radial halo & 12 delicate light rays
    let x0 = (rect.x.floor() as i32).max(0) as u32;
    let y0 = (rect.y.floor() as i32).max(0) as u32;
    let x1 = (rect.right().ceil() as i32).min(stack.components_overlay.width as i32) as u32;
    let y1 = (rect.bottom().ceil() as i32).min(stack.components_overlay.height as i32) as u32;
    let cx = rect.center_x();
    // Line boxes follow the real font sizes (a fixed 20–26px title box let 30px+ display titles spill
    // into the subtitle and power pill). When the stage is too short for medallion + text, the text
    // block scales down (to 60%) before anything is allowed to overlap.
    let title_fs0 = (style.typography.title_size * 0.82).max(style.typography.body_size + 2.0);
    let label_fs0 = style.typography.label_size;
    let stars_h_est = if max_stars > 0 { 23.0 } else { 0.0 };
    let text_block_h = |k: f32| {
        let title_h = title_fs0 * k * 1.25;
        let sub_h = if subtitle.is_some() { label_fs0 * k * 1.35 + 4.0 } else { 0.0 };
        let pow_h = if power_text.is_some() { label_fs0 * k + 14.0 } else { 0.0 };
        title_h + 1.0 + sub_h + pow_h
    };
    let min_medallion_h = 2.0 * 20.0 + 22.0;
    let text_k = if rect.height >= text_block_h(1.0) + stars_h_est + min_medallion_h {
        1.0
    } else {
        ((rect.height - stars_h_est - min_medallion_h) / text_block_h(1.0)).clamp(0.6, 1.0)
    };
    let reserve_bottom = stars_h_est + text_block_h(text_k);
    let avail_for_med = (rect.height - reserve_bottom - 22.0).max(40.0);
    let med_r = (avail_for_med * 0.48).min(rect.width * 0.34).clamp(20.0, 76.0);
    let total_block_h = med_r * 2.0 + 8.0 + reserve_bottom;
    let block_top = rect.y + ((rect.height - total_block_h) * 0.44).max(8.0);
    let med_cy = block_top + med_r;

    let bg_rgb = stage_bg.to_rgb_f32();
    let glow_rgb = style.palette.accent_glow.to_rgb_f32();
    let b_rgb = border_col.to_rgb_f32();
    let hx = rect.width * 0.5;
    let hy = rect.height * 0.5;
    let rcy = rect.center_y();

    for y in y0..y1 {
        let py = y as f32 + 0.5;
        let dy_box = py - rcy;
        let dy_med = py - med_cy;
        for x in x0..x1 {
            let px = x as f32 + 0.5;
            let dx_box = px - cx;
            let sd = sd_rounded_box(dx_box, dy_box, hx, hy, corner_r);
            let cov = coverage(sd);
            if cov <= 0.002 {
                continue;
            }
            let dx_med = px - cx;
            let dist = dx_med.hypot(dy_med);
            let norm_r = dist / (med_r * 2.4).max(1.0);
            let radial = (-(norm_r * norm_r) * 1.45).exp();
            let angle = dy_med.atan2(dx_med);
            let ray = ((angle * 12.0).sin() * 0.5 + 0.5).powf(2.0) * radial * 0.14;
            let boost = radial * 0.22 + ray;

            let is_border = ((-sd) < 1.5) as u8 as f32;
            let mut rgb = if style.is_light_theme() {
                [
                    (bg_rgb[0] * (1.0 - boost * 0.35) + glow_rgb[0] * boost * 0.62).clamp(0.0, 1.0),
                    (bg_rgb[1] * (1.0 - boost * 0.35) + glow_rgb[1] * boost * 0.55).clamp(0.0, 1.0),
                    (bg_rgb[2] * (1.0 - boost * 0.35) + glow_rgb[2] * boost * 0.36).clamp(0.0, 1.0),
                ]
            } else {
                [
                    (bg_rgb[0] + glow_rgb[0] * boost * 0.55).clamp(0.0, 1.0),
                    (bg_rgb[1] + glow_rgb[1] * boost * 0.55).clamp(0.0, 1.0),
                    (bg_rgb[2] + glow_rgb[2] * boost * 0.55).clamp(0.0, 1.0),
                ]
            };
            if is_border > 0.5 {
                rgb = [
                    rgb[0] * 0.35 + b_rgb[0] * 0.65,
                    rgb[1] * 0.35 + b_rgb[1] * 0.65,
                    rgb[2] * 0.35 + b_rgb[2] * 0.65,
                ];
            }
            stack
                .components_overlay
                .blend_over_px(x, y, [rgb[0], rgb[1], rgb[2], cov]);
        }
    }

    // 2. Ornate circular pedestal medallion with compass ticks & floating sparkle stars (`tiny_skia`)
    let pw = stack.components_overlay.width;
    let ph = stack.components_overlay.height;
    if let Some(mut pixmap) = Pixmap::new(pw, ph) {
        let ring_col = style.palette.accent_primary;
        let med_fill = if style.is_light_theme() {
            Color::rgb(255, 249, 232)
        } else {
            style.palette.bg_secondary.darken(0.18)
        };
        // Outer soft halo ring
        if let Some(halo) = PathBuilder::from_circle(cx, med_cy, med_r + 6.0) {
            let st = Stroke { width: 1.6, ..Stroke::default() };
            pixmap.stroke_path(
                &halo,
                &make_paint(ring_col.with_alpha(125)),
                &st,
                Transform::identity(),
                None,
            );
        }
        // Main circular medallion body + metallic/gold rim
        if let Some(med) = PathBuilder::from_circle(cx, med_cy, med_r) {
            pixmap.fill_path(
                &med,
                &make_paint(Color::rgba(35, 22, 12, 46)),
                FillRule::Winding,
                Transform::from_translate(0.0, 3.0),
                None,
            );
            pixmap.fill_path(&med, &make_paint(med_fill), FillRule::Winding, Transform::identity(), None);
            let st = Stroke { width: 3.2, ..Stroke::default() };
            pixmap.stroke_path(&med, &make_paint(ring_col), &st, Transform::identity(), None);
        }
        // 4 cardinal compass diamond ticks & floating sparkle stars (suppressed when ornament budget <= 0.05)
        if !style.ornaments_suppressed() {
            for &(dx, dy) in &[(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)] {
                let tx = cx + dx * (med_r + 3.5);
                let ty = med_cy + dy * (med_r + 3.5);
                if let Some(d) = build_star_path(tx, ty, 5.2, 2.4, 4) {
                    pixmap.fill_path(&d, &make_paint(ring_col), FillRule::Winding, Transform::identity(), None);
                }
            }
            for &(sx, sy, sr) in &[
                (cx - med_r * 1.18, med_cy - med_r * 0.56, 6.2),
                (cx + med_r * 1.22, med_cy - med_r * 0.42, 5.0),
                (cx + med_r * 1.05, med_cy + med_r * 0.62, 4.2),
            ] {
                if let Some(star) = build_star_path(sx, sy, sr, sr * 0.36, 4) {
                    pixmap.fill_path(
                        &star,
                        &make_paint(style.palette.accent_glow.with_alpha(205)),
                        FillRule::Winding,
                        Transform::identity(),
                        None,
                    );
                }
            }
        }
        composite_pixmap_over(&mut stack.components_overlay, &pixmap, 0, 0);
    }

    // 3. Medallion centerpiece: AssetKit custom portrait/icon stamp OR rich scaled procedural emblem
    let med_inner = Rect::new(
        cx - med_r * 0.78,
        med_cy - med_r * 0.78,
        med_r * 1.56,
        med_r * 1.56,
    );
    let custom_portrait = style
        .asset_kit
        .find_icon_stamp(stamp_key, id)
        .is_some_and(|st| composite_stamp_into_layer(&mut stack.components_overlay, med_inner, st, preview_scale));

    if !custom_portrait {
        let resolved = if emblem == SlotEmblem::Auto {
            if style.is_light_theme() {
                SlotEmblem::JadeSword
            } else {
                SlotEmblem::Sword
            }
        } else {
            emblem
        };
        let (p_col, a_col) = match resolved {
            SlotEmblem::ElixirGourd => (Color::rgb(78, 158, 114), Color::rgb(218, 76, 58)),
            SlotEmblem::JadeSword => (Color::rgb(64, 162, 152), Color::rgb(242, 188, 62)),
            SlotEmblem::Talisman => (Color::rgb(242, 198, 86), Color::rgb(202, 58, 46)),
            SlotEmblem::SpiritLotus => (Color::rgb(236, 132, 138), Color::rgb(252, 214, 84)),
            SlotEmblem::Boot => (Color::rgb(176, 108, 62), Color::rgb(246, 212, 122)),
            SlotEmblem::Staff => (Color::rgb(154, 102, 58), Color::rgb(86, 224, 255)),
            SlotEmblem::Armor => (Color::rgb(138, 162, 192), Color::rgb(242, 196, 82)),
            SlotEmblem::Ring => (Color::rgb(238, 188, 62), Color::rgb(236, 72, 98)),
            SlotEmblem::Scroll => (Color::rgb(242, 222, 174), Color::rgb(204, 68, 56)),
            SlotEmblem::Ore => (Color::rgb(134, 148, 168), Color::rgb(92, 220, 246)),
            SlotEmblem::Bolt => (Color::rgb(255, 206, 62), Color::rgb(255, 252, 226)),
            SlotEmblem::Crosshair => (Color::rgb(204, 222, 240), style.palette.accent_primary),
            SlotEmblem::DashArrow => (Color::rgb(148, 214, 250), Color::rgb(242, 252, 255)),
            _ => (style.palette.accent_secondary, style.palette.accent_primary),
        };
        draw_emblem_into_rect(&mut stack.components_overlay, med_inner, resolved, p_col, a_col, style);
    }

    // 4. Optional top-right level badge pill
    if let Some(lvl) = level_badge {
        let lw = (fonts.measure_line(lvl, style.typography.label_size).width + 18.0).clamp(46.0, 108.0);
        let lrect = Rect::new(rect.right() - lw - 10.0, rect.y + 10.0, lw, 24.0);
        let (bg, border, fg) = effective_badge_colors(Some(style.palette.accent_primary), stage_bg, style);
        draw_mini_pill(lrect, bg, border, &mut stack.components_overlay);
        draw_styled_text(
            &mut stack.typography,
            fonts,
            lvl,
            lrect.inset(0.5, 4.0, 0.5, 4.0),
            style.typography.label_size,
            fg,
            TextAlign::Center,
            style,
        );
    }

    // 5. Lower metadata stack: Star rating bar -> Hero Title -> Subtitle -> Power Pill
    let mut cursor_y = med_cy + med_r + 7.0;
    if max_stars > 0 {
        let total = max_stars.min(8) as usize;
        let lit = (stars as usize).min(total);
        let star_r = 6.2_f32;
        let step = 16.5_f32;
        let pill_w = (total as f32 * step + 22.0).min(rect.width - 24.0);
        let pill_h = 19.0_f32;
        let s_rect = Rect::new(cx - pill_w * 0.5, cursor_y, pill_w, pill_h);
        let s_bg = if style.is_light_theme() {
            Color::rgb(196, 162, 122).with_alpha(190)
        } else {
            style.palette.bg_secondary.darken(0.24)
        };
        draw_mini_pill(s_rect, s_bg, style.palette.frame_inner.with_alpha(160), &mut stack.components_overlay);

        if let Some(mut pixmap) = Pixmap::new(pw, ph) {
            let start_sx = cx - ((total.saturating_sub(1)) as f32 * step) * 0.5;
            let sy = s_rect.center_y();
            for i in 0..total {
                let sx = start_sx + i as f32 * step;
                let col = if i < lit {
                    Color::rgb(255, 212, 68)
                } else if style.is_light_theme() {
                    Color::rgb(138, 108, 82)
                } else {
                    Color::rgb(82, 88, 104)
                };
                if let Some(sp) = build_star_path(sx, sy, star_r, star_r * 0.46, 5) {
                    pixmap.fill_path(&sp, &make_paint(col), FillRule::Winding, Transform::identity(), None);
                }
            }
            composite_pixmap_over(&mut stack.components_overlay, &pixmap, 0, 0);
        }
        cursor_y += pill_h + 4.0;
    }

    let title_fs = title_fs0 * text_k;
    let label_fs = label_fs0 * text_k;
    let title_h = title_fs * 1.25;
    draw_styled_text_role(
        &mut stack.typography,
        fonts,
        title,
        Rect::new(rect.x + 10.0, cursor_y, rect.width - 20.0, title_h),
        title_fs,
        style.palette.text_primary,
        TextAlign::Center,
        style,
        true,
    );
    cursor_y += title_h + 1.0;

    if let Some(sub) = subtitle {
        let sh = label_fs * 1.35;
        draw_styled_text(
            &mut stack.typography,
            fonts,
            sub,
            Rect::new(rect.x + 10.0, cursor_y, rect.width - 20.0, sh),
            label_fs,
            style.palette.text_secondary,
            TextAlign::Center,
            style,
        );
        cursor_y += sh + 4.0;
    }

    if let Some(pow) = power_text {
        let pw_w = (fonts.measure_line(pow, label_fs).width + 24.0)
            .min(rect.width - 20.0)
            .max(76.0);
        let ph_h = label_fs + 10.0;
        let p_rect = Rect::new(cx - pw_w * 0.5, cursor_y, pw_w, ph_h);
        let (p_bg, p_fg) = effective_slot_badge_colors(stage_bg, style);
        draw_mini_pill(p_rect, p_bg, style.palette.accent_primary.with_alpha(180), &mut stack.components_overlay);
        draw_styled_text(
            &mut stack.typography,
            fonts,
            pow,
            p_rect.inset(0.5, 6.0, 0.5, 6.0),
            label_fs,
            p_fg,
            TextAlign::Center,
            style,
        );
    }
}

fn draw_disc(dst: &mut LayerBuffer, cx: f32, cy: f32, radius: f32, rgba: [f32; 4]) {
    let x0 = ((cx - radius - 1.5).floor() as i32).max(0) as u32;
    let y0 = ((cy - radius - 1.5).floor() as i32).max(0) as u32;
    let x1 = ((cx + radius + 1.5).ceil() as i32).min(dst.width as i32) as u32;
    let y1 = ((cy + radius + 1.5).ceil() as i32).min(dst.height as i32) as u32;
    for y in y0..y1 {
        let dy = y as f32 + 0.5 - cy;
        for x in x0..x1 {
            let dx = x as f32 + 0.5 - cx;
            let cov = coverage(dx.hypot(dy) - radius);
            if cov > 0.002 {
                dst.blend_over_px(x, y, [rgba[0], rgba[1], rgba[2], rgba[3] * cov]);
            }
        }
    }
}

fn draw_rounded_card_fill(
    rect: Rect,
    fill: Color,
    border: Color,
    border_w: f32,
    radius: f32,
    dst: &mut LayerBuffer,
) {
    let x0 = (rect.x.floor() as i32).max(0) as u32;
    let y0 = (rect.y.floor() as i32).max(0) as u32;
    let x1 = (rect.right().ceil() as i32).min(dst.width as i32) as u32;
    let y1 = (rect.bottom().ceil() as i32).min(dst.height as i32) as u32;
    let cx = rect.center_x();
    let cy = rect.center_y();
    let hx = rect.width * 0.5;
    let hy = rect.height * 0.5;
    let f = fill.to_rgba_f32();
    let b = border.to_rgba_f32();

    for y in y0..y1 {
        let py = y as f32 + 0.5 - cy;
        for x in x0..x1 {
            let px = x as f32 + 0.5 - cx;
            let sd = sd_rounded_box(px, py, hx, hy, radius);
            let cov = coverage(sd);
            if cov <= 0.002 {
                continue;
            }
            let in_border = ((-sd) < border_w) as u8 as f32;
            let bm = in_border * b[3];
            let rgb = [
                f[0] * (1.0 - bm) + b[0] * bm,
                f[1] * (1.0 - bm) + b[1] * bm,
                f[2] * (1.0 - bm) + b[2] * bm,
            ];
            dst.blend_over_px(x, y, [rgb[0], rgb[1], rgb[2], f[3] * cov]);
        }
    }
}

fn draw_emblem_into_rect(
    dst: &mut LayerBuffer,
    rect: Rect,
    emblem: SlotEmblem,
    primary: Color,
    accent: Color,
    style: &StyleDNA,
) {
    let cx = rect.center_x();
    let cy = rect.center_y();
    let rad = (rect.width.min(rect.height) * 0.5).max(6.0);
    let x0 = (rect.x.floor() as i32).max(0) as u32;
    let y0 = (rect.y.floor() as i32).max(0) as u32;
    let x1 = (rect.right().ceil() as i32).min(dst.width as i32) as u32;
    let y1 = (rect.bottom().ceil() as i32).min(dst.height as i32) as u32;
    let p_rgb = primary.to_rgb_f32();
    let a_rgb = accent.to_rgb_f32();
    let ink_rgb = style.effective_ink_outline_color().to_rgb_f32();

    for y in y0..y1 {
        let ny = (y as f32 + 0.5 - cy) / rad;
        for x in x0..x1 {
            let nx = (x as f32 + 0.5 - cx) / rad;
            let (sh, _) = eval_slot_emblem(nx - 0.06, ny - 0.08, emblem);
            if sh > 0.02 {
                dst.blend_over_px(x, y, [0.10, 0.08, 0.06, sh * 0.25]);
            }
            let (m, a) = eval_slot_emblem(nx, ny, emblem);
            if m > 0.01 {
                let shade = (1.08 - (nx * 0.25 + ny * 0.35)).clamp(0.70, 1.24);
                let rgb = [
                    ((p_rgb[0] * (1.0 - a) + a_rgb[0] * a) * shade).clamp(0.0, 1.0),
                    ((p_rgb[1] * (1.0 - a) + a_rgb[1] * a) * shade).clamp(0.0, 1.0),
                    ((p_rgb[2] * (1.0 - a) + a_rgb[2] * a) * shade).clamp(0.0, 1.0),
                ];
                // Subtle crisp contour if light theme
                let rim = if style.has_ink_outline() && m < 0.72 { 0.45 } else { 0.0 };
                dst.blend_over_px(
                    x,
                    y,
                    [
                        rgb[0] * (1.0 - rim) + ink_rgb[0] * rim,
                        rgb[1] * (1.0 - rim) + ink_rgb[1] * rim,
                        rgb[2] * (1.0 - rim) + ink_rgb[2] * rim,
                        m,
                    ],
                );
            }
        }
    }
}

/// Pure flat anti-aliased pill fill (ZERO border, ZERO bevel, ZERO gradient glint) for minimalist flat controls.
pub(crate) fn draw_flat_pill(rect: Rect, fill: Color, dst: &mut LayerBuffer) {
    let x0 = (rect.x.floor() as i32).max(0) as u32;
    let y0 = (rect.y.floor() as i32).max(0) as u32;
    let x1 = (rect.right().ceil() as i32).min(dst.width as i32) as u32;
    let y1 = (rect.bottom().ceil() as i32).min(dst.height as i32) as u32;
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let cx = rect.center_x();
    let cy = rect.center_y();
    let hx = (rect.width * 0.5).max(0.5);
    let hy = (rect.height * 0.5).max(0.5);
    let r = hx.min(hy);
    let f = fill.to_rgba_f32();
    for y in y0..y1 {
        let py = y as f32 + 0.5 - cy;
        for x in x0..x1 {
            let px = x as f32 + 0.5 - cx;
            let cov = coverage(sd_rounded_box(px, py, hx, hy, r));
            if cov > 0.002 {
                dst.blend_over_px(x, y, [f[0], f[1], f[2], f[3] * cov]);
            }
        }
    }
}

fn build_chamfer_rect_path(x: f32, y: f32, w: f32, h: f32, c: f32) -> Option<tiny_skia::Path> {
    let w = w.max(2.0);
    let h = h.max(2.0);
    let c = c.clamp(0.0, (w * 0.45).min(h * 0.45));
    let mut pb = PathBuilder::new();
    pb.move_to(x + c, y);
    pb.line_to(x + w - c, y);
    pb.line_to(x + w, y + c);
    pb.line_to(x + w, y + h - c);
    pb.line_to(x + w - c, y + h);
    pb.line_to(x + c, y + h);
    pb.line_to(x, y + h - c);
    pb.line_to(x, y + c);
    pb.close();
    pb.finish()
}

/// Render a sleek translucent dark tactical `MiniRadar` (chamfered frame, 1px hairline border +
/// top cyan accent strip, subtle architectural map rooms, 2 concentric range rings, center player
/// cyan dot + directional FOV cone, green ally dots, red diamond enemy blips, and zone/ping footer).
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_mini_radar(
    rect: Rect,
    zone_label: &str,
    ping_text: Option<&str>,
    accent: Option<Color>,
    enemies: &[[f32; 2]],
    allies: &[[f32; 2]],
    style: &StyleDNA,
    fonts: &FontEngine,
    stack: &mut LayerStack,
) {
    if rect.width < 48.0 || rect.height < 48.0 {
        return;
    }

    let pad = 2.0_f32;
    let pw = (rect.width.ceil() as u32 + 4).max(4);
    let ph = (rect.height.ceil() as u32 + 4).max(4);
    let Some(mut pixmap) = Pixmap::new(pw, ph) else {
        return;
    };

    let w = rect.width;
    let h = rect.height;
    let chamfer = (w.min(h) * 0.065).clamp(6.0, 12.0);
    let footer_h = (h * 0.145).clamp(18.0, 24.0);
    let accent_col = accent.unwrap_or_else(|| {
        if style.palette.accent_primary.relative_luminance() > 0.14 {
            style.palette.accent_primary
        } else {
            Color::rgb(56, 218, 255)
        }
    });
    let (footer_bg, zone_fg, ping_fg) = effective_mini_radar_footer_colors(accent, style);

    // 1. Translucent dark tactical outer shell (chamfered)
    if let Some(shell) = build_chamfer_rect_path(pad, pad, w, h, chamfer) {
        pixmap.fill_path(
            &shell,
            &make_paint(Color::rgba(10, 15, 23, 222)),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }

    // 2. Top luminous cyan/accent tactical bar along the top flat span
    if let Some(top_bar) = build_rounded_rect_path(
        pad + chamfer + 1.0,
        pad + 0.5,
        (w - chamfer * 2.0 - 2.0).max(8.0),
        2.6,
        1.0,
    ) {
        pixmap.fill_path(
            &top_bar,
            &make_paint(accent_col),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
    if let Some(top_glow) = build_rounded_rect_path(
        pad + chamfer,
        pad + 2.5,
        (w - chamfer * 2.0).max(8.0),
        5.0,
        1.0,
    ) {
        pixmap.fill_path(
            &top_glow,
            &make_paint(accent_col.with_alpha(38)),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }

    // 3. Map viewport region above footer
    let map_x = pad + 5.0;
    let map_y = pad + 6.0;
    let map_w = (w - 10.0).max(20.0);
    let map_h = (h - footer_h - 8.0).max(20.0);
    let map_cx = map_x + map_w * 0.5;
    let map_cy = map_y + map_h * 0.5;
    let min_dim = map_w.min(map_h);

    // Subtle tactical micro-grid inside map area
    let grid_stroke = Stroke {
        width: 0.75,
        ..Stroke::default()
    };
    let grid_paint = make_paint(Color::rgba(116, 174, 214, 22));
    for i in 1..4 {
        let f = i as f32 / 4.0;
        let mut pb = PathBuilder::new();
        pb.move_to(map_x + map_w * f, map_y + 2.0);
        pb.line_to(map_x + map_w * f, map_y + map_h - 2.0);
        pb.move_to(map_x + 2.0, map_y + map_h * f);
        pb.line_to(map_x + map_w - 2.0, map_y + map_h * f);
        if let Some(p) = pb.finish() {
            pixmap.stroke_path(&p, &grid_paint, &grid_stroke, Transform::identity(), None);
        }
    }

    // Subtle architectural tactical map rooms & cover blocks (normalized inside map area)
    let rooms: [(f32, f32, f32, f32); 7] = [
        (0.08, 0.10, 0.28, 0.24), // Top-left bomb room
        (0.64, 0.10, 0.28, 0.22), // Top-right sniper nest
        (0.41, 0.16, 0.18, 0.12), // Upper mid divider
        (0.10, 0.44, 0.20, 0.34), // West flank corridor wall
        (0.70, 0.42, 0.21, 0.36), // East site structure
        (0.38, 0.68, 0.24, 0.18), // South spawn bastion
        (0.56, 0.46, 0.09, 0.12), // Mid cover pillar
    ];
    let room_fill = make_paint(Color::rgba(30, 46, 66, 138));
    let room_edge = make_paint(Color::rgba(116, 168, 206, 86));
    let room_stroke = Stroke {
        width: 1.0,
        ..Stroke::default()
    };
    for &(rx, ry, rw, rh) in &rooms {
        if let Some(rp) = build_rounded_rect_path(
            map_x + rx * map_w,
            map_y + ry * map_h,
            (rw * map_w).max(3.0),
            (rh * map_h).max(3.0),
            1.5,
        ) {
            pixmap.fill_path(&rp, &room_fill, FillRule::Winding, Transform::identity(), None);
            pixmap.stroke_path(&rp, &room_edge, &room_stroke, Transform::identity(), None);
        }
    }

    // Subtle connecting corridor lane lines
    let mut lanes = PathBuilder::new();
    lanes.move_to(map_x + 0.36 * map_w, map_y + 0.22 * map_h);
    lanes.line_to(map_x + 0.64 * map_w, map_y + 0.22 * map_h);
    lanes.move_to(map_x + 0.30 * map_w, map_y + 0.56 * map_h);
    lanes.line_to(map_x + 0.70 * map_w, map_y + 0.56 * map_h);
    if let Some(lp) = lanes.finish() {
        let st = Stroke {
            width: 0.9,
            dash: StrokeDash::new(vec![3.0, 3.0], 0.0),
            ..Stroke::default()
        };
        pixmap.stroke_path(
            &lp,
            &make_paint(Color::rgba(120, 178, 214, 52)),
            &st,
            Transform::identity(),
            None,
        );
    }

    // 4. Two concentric tactical radar range circles
    let r1 = (min_dim * 0.23).max(8.0);
    let r2 = (min_dim * 0.43).max(16.0);
    if let Some(c1) = PathBuilder::from_circle(map_cx, map_cy, r1) {
        let st = Stroke {
            width: 0.95,
            ..Stroke::default()
        };
        pixmap.stroke_path(
            &c1,
            &make_paint(accent_col.with_alpha(68)),
            &st,
            Transform::identity(),
            None,
        );
    }
    if let Some(c2) = PathBuilder::from_circle(map_cx, map_cy, r2) {
        let st = Stroke {
            width: 1.0,
            dash: StrokeDash::new(vec![4.0, 3.5], 0.0),
            ..Stroke::default()
        };
        pixmap.stroke_path(
            &c2,
            &make_paint(accent_col.with_alpha(58)),
            &st,
            Transform::identity(),
            None,
        );
    }

    // 5. Directional player FOV cone pointing upward (-118 deg .. -62 deg)
    let cone_r = r2 * 1.02;
    let a0 = (-118.0_f32).to_radians();
    let a1 = (-62.0_f32).to_radians();
    let mut cone = PathBuilder::new();
    cone.move_to(map_cx, map_cy);
    let steps = 12usize;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let a = a0 + (a1 - a0) * t;
        cone.line_to(map_cx + a.cos() * cone_r, map_cy + a.sin() * cone_r);
    }
    cone.close();
    if let Some(cp) = cone.finish() {
        pixmap.fill_path(
            &cp,
            &make_paint(accent_col.with_alpha(48)),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
    let mut cone_edges = PathBuilder::new();
    cone_edges.move_to(map_cx, map_cy);
    cone_edges.line_to(map_cx + a0.cos() * cone_r, map_cy + a0.sin() * cone_r);
    cone_edges.move_to(map_cx, map_cy);
    cone_edges.line_to(map_cx + a1.cos() * cone_r, map_cy + a1.sin() * cone_r);
    if let Some(cep) = cone_edges.finish() {
        let st = Stroke {
            width: 1.0,
            ..Stroke::default()
        };
        pixmap.stroke_path(
            &cep,
            &make_paint(accent_col.with_alpha(128)),
            &st,
            Transform::identity(),
            None,
        );
    }

    // Coordinate mapper supporting both normalized [0..1, 0..1] and centered [-1..1, -1..1] coordinates
    let signed_coords = enemies
        .iter()
        .chain(allies.iter())
        .any(|p| p[0] < 0.0 || p[1] < 0.0);
    let map_blip = |pt: [f32; 2]| -> (f32, f32) {
        let (u, v) = if signed_coords {
            ((pt[0] * 0.5 + 0.5).clamp(0.06, 0.94), (pt[1] * 0.5 + 0.5).clamp(0.06, 0.94))
        } else {
            (pt[0].clamp(0.06, 0.94), pt[1].clamp(0.06, 0.94))
        };
        (map_x + u * map_w, map_y + v * map_h)
    };

    // 6. Green ally dots
    let ally_col = Color::rgb(62, 232, 138);
    for &pt in allies {
        let (ax, ay) = map_blip(pt);
        if let Some(halo) = PathBuilder::from_circle(ax, ay, 6.0) {
            pixmap.fill_path(
                &halo,
                &make_paint(ally_col.with_alpha(58)),
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
        if let Some(rim) = PathBuilder::from_circle(ax, ay, 4.3) {
            pixmap.fill_path(
                &rim,
                &make_paint(Color::rgba(8, 16, 14, 220)),
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
        if let Some(dot) = PathBuilder::from_circle(ax, ay, 3.2) {
            pixmap.fill_path(&dot, &make_paint(ally_col), FillRule::Winding, Transform::identity(), None);
        }
    }

    // 7. Red diamond enemy blips
    let enemy_col = Color::rgb(255, 68, 86);
    for &pt in enemies {
        let (ex, ey) = map_blip(pt);
        if let Some(halo) = PathBuilder::from_circle(ex, ey, 7.8) {
            pixmap.fill_path(
                &halo,
                &make_paint(enemy_col.with_alpha(58)),
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
        let d_rad = 4.8_f32;
        let mut dp = PathBuilder::new();
        dp.move_to(ex, ey - d_rad);
        dp.line_to(ex + d_rad, ey);
        dp.line_to(ex, ey + d_rad);
        dp.line_to(ex - d_rad, ey);
        dp.close();
        if let Some(diamond) = dp.finish() {
            pixmap.fill_path(
                &diamond,
                &make_paint(enemy_col),
                FillRule::Winding,
                Transform::identity(),
                None,
            );
            let st = Stroke {
                width: 1.1,
                ..Stroke::default()
            };
            pixmap.stroke_path(
                &diamond,
                &make_paint(Color::rgba(14, 8, 12, 225)),
                &st,
                Transform::identity(),
                None,
            );
        }
        if let Some(core) = PathBuilder::from_circle(ex, ey, 1.3) {
            pixmap.fill_path(
                &core,
                &make_paint(Color::rgb(255, 226, 230)),
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }

    // 8. Center player cyan marker (drawn above map/cone for instant center anchor)
    if let Some(phalo) = PathBuilder::from_circle(map_cx, map_cy, 7.2) {
        pixmap.fill_path(
            &phalo,
            &make_paint(accent_col.with_alpha(66)),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
    if let Some(prim) = PathBuilder::from_circle(map_cx, map_cy, 4.8) {
        pixmap.fill_path(
            &prim,
            &make_paint(Color::rgba(6, 12, 20, 235)),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
    if let Some(pdot) = PathBuilder::from_circle(map_cx, map_cy, 3.6) {
        pixmap.fill_path(&pdot, &make_paint(accent_col), FillRule::Winding, Transform::identity(), None);
    }
    if let Some(pcore) = PathBuilder::from_circle(map_cx, map_cy, 1.45) {
        pixmap.fill_path(&pcore, &make_paint(Color::WHITE), FillRule::Winding, Transform::identity(), None);
    }

    // 9. Bottom footer strip (follows bottom chamfer cleanly)
    let fy = pad + h - footer_h;
    let mut fpb = PathBuilder::new();
    fpb.move_to(pad, fy);
    fpb.line_to(pad + w, fy);
    fpb.line_to(pad + w, pad + h - chamfer);
    fpb.line_to(pad + w - chamfer, pad + h);
    fpb.line_to(pad + chamfer, pad + h);
    fpb.line_to(pad, pad + h - chamfer);
    fpb.close();
    if let Some(fpath) = fpb.finish() {
        pixmap.fill_path(
            &fpath,
            &make_paint(footer_bg.with_alpha(240)),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
    let mut frule = PathBuilder::new();
    frule.move_to(pad + 1.0, fy);
    frule.line_to(pad + w - 1.0, fy);
    if let Some(frp) = frule.finish() {
        let st = Stroke {
            width: 1.0,
            ..Stroke::default()
        };
        pixmap.stroke_path(
            &frp,
            &make_paint(accent_col.with_alpha(96)),
            &st,
            Transform::identity(),
            None,
        );
    }

    // 10. Crisp 1px hairline border around the full chamfered radar frame
    if let Some(shell) = build_chamfer_rect_path(pad + 0.5, pad + 0.5, w - 1.0, h - 1.0, chamfer) {
        let st = Stroke {
            width: 1.0,
            ..Stroke::default()
        };
        pixmap.stroke_path(
            &shell,
            &make_paint(accent_col.with_alpha(152)),
            &st,
            Transform::identity(),
            None,
        );
    }

    composite_pixmap_over(
        &mut stack.components_overlay,
        &pixmap,
        rect.x.floor() as i32 - pad as i32,
        rect.y.floor() as i32 - pad as i32,
    );

    // 11. Footer text (`zone_label` left, optional `ping_text` right)
    let footer_rect = Rect::new(
        rect.x + chamfer.max(7.0),
        rect.bottom() - footer_h + 1.0,
        (rect.width - chamfer.max(7.0) * 2.0).max(16.0),
        (footer_h - 2.0).max(12.0),
    );
    let zone_fs = (style.typography.label_size * 0.86).clamp(9.5, 11.5);
    let ping_w = ping_text
        .map(|p| fonts.measure_line(p, zone_fs).width + 8.0)
        .unwrap_or(0.0);

    if !zone_label.trim().is_empty() {
        let z_rect = Rect::new(
            footer_rect.x,
            footer_rect.y,
            (footer_rect.width - ping_w).max(12.0),
            footer_rect.height,
        );
        draw_styled_text(
            &mut stack.typography,
            fonts,
            zone_label,
            z_rect,
            zone_fs,
            zone_fg,
            TextAlign::Left,
            style,
        );
    }
    if let Some(ping) = ping_text
        && !ping.trim().is_empty()
    {
        draw_styled_text(
            &mut stack.typography,
            fonts,
            ping,
            footer_rect,
            (zone_fs * 0.94).max(9.0),
            ping_fg,
            TextAlign::Right,
            style,
        );
    }
}

/// Render a bold, glanceable large-scale numeric readout (`HeroStat`: `28..38px` bold `value_text`,
/// clean secondary `unit_text` beside it, subtle `caption` below, optional vertical accent bar).
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_hero_stat(
    rect: Rect,
    value_text: &str,
    unit_text: Option<&str>,
    caption: Option<&str>,
    accent: Option<Color>,
    align: TextAlign,
    parent_bg: Color,
    style: &StyleDNA,
    fonts: &FontEngine,
    stack: &mut LayerStack,
) {
    if rect.width < 12.0 || rect.height < 16.0 {
        return;
    }

    let (val_fg, sec_fg) = effective_hero_stat_colors(parent_bg, style);
    let cap_fs = (style.typography.label_size * 0.90).clamp(10.0, 12.5);
    let cap_h = if caption.is_some() {
        (cap_fs * 1.30).max(13.0)
    } else {
        0.0
    };
    let raw_val_fs = (style.typography.title_size * 1.48).clamp(28.0, 38.0);
    let avail_val_h = (rect.height - cap_h - 4.0).max(18.0);
    let val_fs = raw_val_fs.min(avail_val_h / 1.04).max(18.0);
    let unit_fs = (val_fs * 0.44).clamp(11.5, 16.5);

    // Optional thin vertical left/right accent bar (or centered bottom pip)
    let mut left_pad = 4.0_f32;
    let mut right_pad = 4.0_f32;
    if let Some(acc_col) = accent {
        match align {
            TextAlign::Left => {
                let bar_h = (rect.height - 8.0).max(14.0);
                let bar = Rect::new(rect.x + 1.5, rect.center_y() - bar_h * 0.5, 3.5, bar_h);
                draw_flat_pill(bar, acc_col, &mut stack.components_overlay);
                left_pad = 12.0;
            }
            TextAlign::Right => {
                let bar_h = (rect.height - 8.0).max(14.0);
                let bar = Rect::new(rect.right() - 5.0, rect.center_y() - bar_h * 0.5, 3.5, bar_h);
                draw_flat_pill(bar, acc_col, &mut stack.components_overlay);
                right_pad = 12.0;
            }
            TextAlign::Center => {
                let bar_w = (rect.width * 0.34).clamp(20.0, 44.0);
                let bar = Rect::new(rect.center_x() - bar_w * 0.5, rect.bottom() - 3.5, bar_w, 2.5);
                draw_flat_pill(bar, acc_col, &mut stack.components_overlay);
            }
        }
    }

    let inner_x = rect.x + left_pad;
    let inner_w = (rect.width - left_pad - right_pad).max(12.0);

    let val_m = fonts.measure_line_with_role(value_text, val_fs, true);
    let unit_gap = if unit_text.is_some() { 5.0 } else { 0.0 };
    let unit_m = unit_text.map(|u| fonts.measure_line(u, unit_fs));
    let unit_w = unit_m.map_or(0.0, |m| m.width);
    let total_pair_w = (val_m.width + unit_gap + unit_w).min(inner_w);

    let val_h = (val_fs * 1.12).min(avail_val_h);
    let block_h = val_h + if caption.is_some() { cap_h + 2.0 } else { 0.0 };
    let start_y = rect.y + ((rect.height - block_h) * 0.5).max(1.0);

    let pair_x = match align {
        TextAlign::Left => inner_x,
        TextAlign::Center => inner_x + ((inner_w - total_pair_w) * 0.5).max(0.0),
        TextAlign::Right => inner_x + (inner_w - total_pair_w).max(0.0),
    };

    let val_draw_w = val_m.width.min(inner_w).max(8.0);
    draw_styled_text_role(
        &mut stack.typography,
        fonts,
        value_text,
        Rect::new(pair_x, start_y, val_draw_w + 4.0, val_h),
        val_fs,
        val_fg,
        TextAlign::Left,
        style,
        true,
    );

    if let Some(unit) = unit_text
        && !unit.trim().is_empty()
    {
        let u_x = pair_x + val_draw_w + unit_gap;
        let u_avail = (inner_x + inner_w - u_x).max(8.0);
        let u_h = (unit_fs * 1.25).min(val_h);
        // Optically align unit text along the lower baseline of the bold hero number
        let u_y = start_y + (val_h - u_h) * 0.72;
        draw_styled_text(
            &mut stack.typography,
            fonts,
            unit,
            Rect::new(u_x, u_y, u_avail, u_h),
            unit_fs,
            sec_fg,
            TextAlign::Left,
            style,
        );
    }

    if let Some(cap) = caption
        && !cap.trim().is_empty()
    {
        draw_styled_text(
            &mut stack.typography,
            fonts,
            cap,
            Rect::new(inner_x, start_y + val_h + 1.0, inner_w, cap_h),
            cap_fs,
            sec_fg,
            align,
            style,
        );
    }
}

/// Evaluate monotone Fritsch-Carlson cubic Hermite spline through sorted `(x, y)` knots.
fn eval_monotone_cubic(knots: &[(f32, f32)], x: f32) -> f32 {
    let n = knots.len();
    if n == 0 {
        return 0.5;
    }
    if n == 1 || x <= knots[0].0 {
        return knots[0].1;
    }
    if x >= knots[n - 1].0 {
        return knots[n - 1].1;
    }

    let mut seg = 0usize;
    while seg + 1 < n && knots[seg + 1].0 < x {
        seg += 1;
    }
    let (x0, y0) = knots[seg];
    let (x1, y1) = knots[seg + 1];
    let h = (x1 - x0).max(1e-5);
    let t = ((x - x0) / h).clamp(0.0, 1.0);

    // Compute secant slopes
    let secant = |i: usize| -> f32 {
        let dx = (knots[i + 1].0 - knots[i].0).max(1e-5);
        (knots[i + 1].1 - knots[i].1) / dx
    };
    let tangent = |i: usize| -> f32 {
        if i == 0 {
            secant(0)
        } else if i + 1 == n {
            secant(n - 2)
        } else {
            let d_prev = secant(i - 1);
            let d_next = secant(i);
            if d_prev * d_next <= 0.0 {
                0.0
            } else {
                0.5 * (d_prev + d_next)
            }
        }
    };

    let m0 = tangent(seg);
    let m1 = tangent(seg + 1);
    let t2 = t * t;
    let t3 = t2 * t;
    let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
    let h10 = t3 - 2.0 * t2 + t;
    let h01 = -2.0 * t3 + 3.0 * t2;
    let h11 = t3 - t2;
    (h00 * y0 + h10 * h * m0 + h01 * y1 + h11 * h * m1).clamp(0.02, 0.98)
}

/// Render a crisp pro-audio Parametric EQ graph card (`EqCurve`):
/// dark recessed studio grid, vertical log-frequency guides, `0 dB` center line,
/// `20Hz / 1kHz / 20kHz` bottom micro-labels, smooth piecewise-cubic curve with translucent
/// gradient fill, `2px` luminous stroke, and color-coded circular EQ band control nodes.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_eq_curve(
    rect: Rect,
    title: Option<&str>,
    accent: Option<Color>,
    points: &[[f32; 2]],
    style: &StyleDNA,
    fonts: &FontEngine,
    stack: &mut LayerStack,
) {
    if rect.width < 60.0 || rect.height < 44.0 {
        return;
    }

    let pad = 2.0_f32;
    let pw = (rect.width.ceil() as u32 + 4).max(4);
    let ph = (rect.height.ceil() as u32 + 4).max(4);
    let Some(mut pixmap) = Pixmap::new(pw, ph) else {
        return;
    };

    let w = rect.width;
    let h = rect.height;
    let (card_bg, title_fg, axis_fg, curve_accent) = effective_eq_curve_colors(accent, style);
    let header_h = if title.is_some() { 20.0_f32 } else { 0.0 };
    let axis_h = 16.0_f32;

    // 1. Dark recessed studio card + crisp 1px border
    if let Some(card) = build_rounded_rect_path(pad, pad, w, h, 6.0) {
        pixmap.fill_path(&card, &make_paint(card_bg), FillRule::Winding, Transform::identity(), None);
        let st = Stroke {
            width: 1.0,
            ..Stroke::default()
        };
        pixmap.stroke_path(
            &card,
            &make_paint(style.palette.frame_outer.with_alpha(185)),
            &st,
            Transform::identity(),
            None,
        );
    }

    if header_h > 0.0 {
        let mut hrule = PathBuilder::new();
        hrule.move_to(pad + 1.0, pad + header_h);
        hrule.line_to(pad + w - 1.0, pad + header_h);
        if let Some(hr) = hrule.finish() {
            let st = Stroke {
                width: 1.0,
                ..Stroke::default()
            };
            pixmap.stroke_path(
                &hr,
                &make_paint(Color::rgba(74, 94, 124, 76)),
                &st,
                Transform::identity(),
                None,
            );
        }
        // Subtle active studio LED dot on top-right of header
        if let Some(led) = PathBuilder::from_circle(pad + w - 11.0, pad + header_h * 0.5, 3.0) {
            pixmap.fill_path(&led, &make_paint(curve_accent), FillRule::Winding, Transform::identity(), None);
        }
    }

    // 2. Plot area coordinates (inside local pixmap)
    let plot_x = pad + 8.0;
    let plot_y = pad + header_h + 6.0;
    let plot_w = (w - 16.0).max(24.0);
    let plot_h = (h - header_h - axis_h - 10.0).max(20.0);
    let plot_bot = plot_y + plot_h;
    let zero_db_y = plot_y + plot_h * 0.5;

    if let Some(well) = build_rounded_rect_path(plot_x, plot_y, plot_w, plot_h, 3.0) {
        pixmap.fill_path(
            &well,
            &make_paint(Color::rgba(9, 12, 18, 200)),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }

    // 3. Vertical log-frequency guide lines + horizontal dB guides
    let log_guides: [(f32, bool); 9] = [
        (0.08, false),
        (0.18, false),
        (0.28, true),
        (0.39, false),
        (0.50, true), // 1kHz major axis
        (0.61, false),
        (0.72, true),
        (0.83, false),
        (0.92, false),
    ];
    for &(gx_norm, major) in &log_guides {
        let gx = plot_x + gx_norm * plot_w;
        let mut pb = PathBuilder::new();
        pb.move_to(gx, plot_y + 1.0);
        pb.line_to(gx, plot_bot - 1.0);
        if let Some(p) = pb.finish() {
            let st = Stroke {
                width: if major { 1.0 } else { 0.75 },
                ..Stroke::default()
            };
            let alpha = if major { 62 } else { 28 };
            pixmap.stroke_path(
                &p,
                &make_paint(Color::rgba(128, 152, 186, alpha)),
                &st,
                Transform::identity(),
                None,
            );
        }
    }

    // Horizontal +6 dB, 0 dB (crisp center reference), and -6 dB guide lines
    for &(gy_norm, is_zero) in &[(0.25_f32, false), (0.50, true), (0.75, false)] {
        let gy = plot_y + gy_norm * plot_h;
        let mut pb = PathBuilder::new();
        pb.move_to(plot_x + 1.0, gy);
        pb.line_to(plot_x + plot_w - 1.0, gy);
        if let Some(p) = pb.finish() {
            let st = Stroke {
                width: if is_zero { 1.15 } else { 0.75 },
                dash: if is_zero {
                    None
                } else {
                    StrokeDash::new(vec![3.0, 3.0], 0.0)
                },
                ..Stroke::default()
            };
            let col = if is_zero {
                Color::rgba(164, 188, 222, 118)
            } else {
                Color::rgba(116, 140, 174, 48)
            };
            pixmap.stroke_path(&p, &make_paint(col), &st, Transform::identity(), None);
        }
    }

    // 4. Prepare sorted control points (default tasteful mastering curve if empty)
    let default_pts: [[f32; 2]; 5] = [
        [0.08, 0.36],
        [0.26, 0.66],
        [0.50, 0.44],
        [0.74, 0.72],
        [0.92, 0.58],
    ];
    let raw_pts: &[[f32; 2]] = if points.is_empty() {
        &default_pts
    } else {
        points
    };

    let mut user_pts: Vec<(f32, f32)> = raw_pts
        .iter()
        .map(|p| (p[0].clamp(0.0, 1.0), p[1].clamp(0.04, 0.96)))
        .collect();
    user_pts.sort_by(|a, b| a.0.total_cmp(&b.0));

    // Build extended knot array spanning x = 0.0 .. 1.0 cleanly
    let mut knots: Vec<(f32, f32)> = Vec::with_capacity(user_pts.len() + 2);
    if let Some(&(fx, fy)) = user_pts.first()
        && fx > 0.01
    {
        knots.push((0.0, fy * 0.7 + 0.5 * 0.3));
    }
    for &(kx, ky) in &user_pts {
        if let Some(last) = knots.last()
            && (kx - last.0).abs() < 0.005
        {
            continue;
        }
        knots.push((kx, ky));
    }
    if let Some(&(lx, ly)) = user_pts.last()
        && lx < 0.99
    {
        knots.push((1.0, ly * 0.7 + 0.5 * 0.3));
    }

    // Sample smooth piecewise-cubic curve
    let samples = 96usize;
    let mut curve_xy = Vec::with_capacity(samples + 1);
    for i in 0..=samples {
        let u = i as f32 / samples as f32;
        let y_norm = eval_monotone_cubic(&knots, u);
        let sx = plot_x + u * plot_w;
        // Mathematical Y-up: y=1.0 is top (+12 dB), y=0.5 is 0 dB center, y=0.0 is bottom (-12 dB)
        let sy = plot_bot - y_norm * plot_h;
        curve_xy.push((sx, sy));
    }

    // 5. Translucent gradient area fill underneath curve + boost/cut shading toward 0 dB
    if curve_xy.len() >= 2 {
        let mut fill_pb = PathBuilder::new();
        fill_pb.move_to(plot_x, plot_bot);
        for &(sx, sy) in &curve_xy {
            fill_pb.line_to(sx, sy);
        }
        fill_pb.line_to(plot_x + plot_w, plot_bot);
        fill_pb.close();
        if let Some(fp) = fill_pb.finish() {
            let mut grad_paint = Paint {
                anti_alias: true,
                ..Paint::default()
            };
            let c_top = tiny_skia::Color::from_rgba8(
                curve_accent.r,
                curve_accent.g,
                curve_accent.b,
                84,
            );
            let c_bot = tiny_skia::Color::from_rgba8(
                curve_accent.r,
                curve_accent.g,
                curve_accent.b,
                8,
            );
            if let Some(shader) = LinearGradient::new(
                Point::from_xy(plot_x, plot_y),
                Point::from_xy(plot_x, plot_bot),
                vec![GradientStop::new(0.0, c_top), GradientStop::new(1.0, c_bot)],
                SpreadMode::Pad,
                Transform::identity(),
            ) {
                grad_paint.shader = shader;
            } else {
                grad_paint.set_color_rgba8(curve_accent.r, curve_accent.g, curve_accent.b, 48);
            }
            pixmap.fill_path(&fp, &grad_paint, FillRule::Winding, Transform::identity(), None);
        }

        // Subtle Pro-Q shading between curve and 0 dB line
        let mut zero_pb = PathBuilder::new();
        zero_pb.move_to(plot_x, zero_db_y);
        for &(sx, sy) in &curve_xy {
            zero_pb.line_to(sx, sy);
        }
        zero_pb.line_to(plot_x + plot_w, zero_db_y);
        zero_pb.close();
        if let Some(zp) = zero_pb.finish() {
            pixmap.fill_path(
                &zp,
                &make_paint(curve_accent.with_alpha(38)),
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }

        // 6. Outer luminous glow stroke + crisp 2px main curve stroke
        let mut line_pb = PathBuilder::new();
        line_pb.move_to(curve_xy[0].0, curve_xy[0].1);
        for &(sx, sy) in &curve_xy[1..] {
            line_pb.line_to(sx, sy);
        }
        if let Some(lp) = line_pb.finish() {
            let glow_st = Stroke {
                width: 5.0,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Stroke::default()
            };
            pixmap.stroke_path(
                &lp,
                &make_paint(curve_accent.with_alpha(50)),
                &glow_st,
                Transform::identity(),
                None,
            );
            let main_st = Stroke {
                width: 2.0,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Stroke::default()
            };
            pixmap.stroke_path(
                &lp,
                &make_paint(curve_accent.brighten(0.20)),
                &main_st,
                Transform::identity(),
                None,
            );
        }
    }

    // 7. Crisp color-coded circular EQ band control nodes
    let band_colors = [
        Color::rgb(255, 196, 64),  // Band 1: Warm Gold (Low)
        Color::rgb(56, 218, 255),  // Band 2: Electric Cyan (Low-Mid)
        Color::rgb(92, 232, 146),  // Band 3: Mint Emerald (Mid)
        Color::rgb(255, 114, 162), // Band 4: Studio Rose (High-Mid)
        Color::rgb(176, 134, 255), // Band 5: Violet (Presence)
        Color::rgb(255, 148, 72),  // Band 6: Amber Coral (Air)
    ];
    for (idx, &(kx, ky)) in user_pts.iter().enumerate() {
        let nx = plot_x + kx * plot_w;
        let ny = plot_bot - ky * plot_h;
        let bcol = band_colors[idx % band_colors.len()];
        if let Some(halo) = PathBuilder::from_circle(nx, ny, 7.2) {
            pixmap.fill_path(
                &halo,
                &make_paint(bcol.with_alpha(64)),
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
        if let Some(rim) = PathBuilder::from_circle(nx, ny, 4.8) {
            pixmap.fill_path(
                &rim,
                &make_paint(Color::rgba(10, 14, 22, 240)),
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
        if let Some(dot) = PathBuilder::from_circle(nx, ny, 3.7) {
            pixmap.fill_path(&dot, &make_paint(bcol), FillRule::Winding, Transform::identity(), None);
        }
        if let Some(spec) = PathBuilder::from_circle(nx, ny, 1.35) {
            pixmap.fill_path(&spec, &make_paint(Color::WHITE), FillRule::Winding, Transform::identity(), None);
        }
    }

    composite_pixmap_over(
        &mut stack.components_overlay,
        &pixmap,
        rect.x.floor() as i32 - pad as i32,
        rect.y.floor() as i32 - pad as i32,
    );

    // 8. Crisp header title & bottom frequency axis micro-labels (`20Hz / 1kHz / 20kHz`)
    if let Some(t) = title
        && !t.trim().is_empty()
    {
        draw_styled_text(
            &mut stack.typography,
            fonts,
            t,
            Rect::new(rect.x + 9.0, rect.y + 1.0, (rect.width - 28.0).max(20.0), header_h - 1.0),
            (style.typography.label_size * 0.88).clamp(9.5, 11.5),
            title_fg,
            TextAlign::Left,
            style,
        );
    }

    let axis_y = rect.bottom() - axis_h;
    let axis_fs = (style.typography.label_size * 0.78).clamp(8.5, 10.0);
    let axis_rect = Rect::new(rect.x + 8.0, axis_y, (rect.width - 16.0).max(24.0), axis_h - 1.0);
    draw_styled_text(
        &mut stack.typography,
        fonts,
        "20Hz",
        axis_rect,
        axis_fs,
        axis_fg,
        TextAlign::Left,
        style,
    );
    draw_styled_text(
        &mut stack.typography,
        fonts,
        "1kHz",
        axis_rect,
        axis_fs,
        axis_fg,
        TextAlign::Center,
        style,
    );
    draw_styled_text(
        &mut stack.typography,
        fonts,
        "20kHz",
        axis_rect,
        axis_fs,
        axis_fg,
        TextAlign::Right,
        style,
    );
}
