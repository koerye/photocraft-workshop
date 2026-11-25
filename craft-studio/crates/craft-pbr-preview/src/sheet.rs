use std::path::Path;

use craft_matgraph::PbrMaterialSet;
use craft_seamless::{ImageF32, TileAxis};

use crate::{PreviewOptions, Result};
use crate::font::draw_text;
use crate::scene::{render_pbr_sphere, render_pbr_tiled_plane};

/// Render the comprehensive 3D PBR Material Verification Contact Sheet:
/// - **Large Left Panel**: High-res supersampled 3D Lit PBR Sphere (Cook-Torrance GGX + Studio IBL + Parallax)
/// - **Top-Right Panel**: 2×2 Tiled Lit PBR Plane under oblique specular lighting (verifies 4-way seamlessness!)
/// - **Bottom-Right Strip**: 6 crisp labeled channel thumbnails (`BaseColor | Normal | Roughness | Metallic | AO | Height`)
pub fn render_pbr_sheet(mat: &PbrMaterialSet, opts: &PreviewOptions) -> Result<ImageF32> {
    let sphere_sz = opts.sphere_size.clamp(256, 1024);
    let pad = 16u32;
    let header_h = 38u32;
    let label_h = 20u32;

    // 6 crisp square channel thumbnails along the bottom-right strip
    let thumb_gap = 12u32;
    let thumb_sz = ((sphere_sz as f32 * 0.178).round() as u32).clamp(64, 160);
    let right_w = thumb_sz * 6 + thumb_gap * 5;
    let strip_total_h = label_h + thumb_sz;
    let plane_h = sphere_sz.saturating_sub(strip_total_h + pad).max(180);

    let total_w = pad * 3 + sphere_sz + right_w;
    let total_h = header_h + label_h + sphere_sz + pad;

    let bg = [0.082, 0.088, 0.106, 1.0];
    let header_bg = [0.115, 0.124, 0.148, 1.0];
    let border = [0.24, 0.27, 0.33, 1.0];
    let label_col = [0.76, 0.80, 0.86, 1.0];
    let title_col = [0.95, 0.96, 0.98, 1.0];
    let accent_col = [0.22, 0.82, 0.98, 1.0];
    let seam_tick_col = [0.95, 0.42, 0.25, 1.0];

    let mut sheet = ImageF32::new(total_w, total_h, bg)?;
    fill_rect(&mut sheet, 0, 0, total_w, header_h, header_bg);
    fill_rect(&mut sheet, 0, header_h - 1, total_w, 1, border);

    // Header title & metadata
    let display_name = opts
        .material_name
        .as_deref()
        .unwrap_or(mat.name.as_str());
    let header_str = format!(
        "PBR MATERIAL: {}  |  {}X{}  |  SEED {}",
        display_name, mat.resolution, mat.resolution, mat.seed
    );
    draw_text(&mut sheet, pad, 12, &header_str, 2, title_col);
    if mat.emissive.is_some() {
        let badge_x = total_w.saturating_sub(pad + 112);
        draw_text(&mut sheet, badge_x, 12, "+EMISSIVE", 2, accent_col);
    }

    // 1. Render Large Left 3D PBR Sphere
    let sphere_x = pad;
    let sphere_y = header_h + label_h;
    draw_text(
        &mut sheet,
        sphere_x,
        header_h + 6,
        "3D PBR SPHERE (GGX + IBL + PARALLAX)",
        1,
        label_col,
    );
    let sphere_img = render_pbr_sphere(mat, sphere_sz, sphere_sz, opts)?;
    blit(&mut sheet, &sphere_img, sphere_x, sphere_y);
    draw_border(&mut sheet, sphere_x, sphere_y, sphere_sz, sphere_sz, border);

    // 2. Render Top-Right 2×2 Tiled Lit PBR Plane
    let right_x = pad * 2 + sphere_sz;
    let plane_y = sphere_y;
    draw_text(
        &mut sheet,
        right_x,
        header_h + 6,
        "2X2 TILED PBR PLANE (OBLIQUE SPECULAR LIGHT - CENTER SEAM CROSS)",
        1,
        label_col,
    );
    let plane_img = render_pbr_tiled_plane(mat, right_w, plane_h, opts)?;
    blit(&mut sheet, &plane_img, right_x, plane_y);
    draw_border(&mut sheet, right_x, plane_y, right_w, plane_h, border);

    // Subtle margin ticks outside the tiled plane pointing to the center 2×2 seam lines
    let mid_px = right_x + right_w / 2;
    let mid_py = plane_y + plane_h / 2;
    fill_rect(&mut sheet, mid_px.saturating_sub(1), plane_y.saturating_sub(4), 3, 4, seam_tick_col);
    fill_rect(&mut sheet, mid_px.saturating_sub(1), plane_y + plane_h, 3, 4, seam_tick_col);
    fill_rect(&mut sheet, right_x.saturating_sub(4), mid_py.saturating_sub(1), 4, 3, seam_tick_col);
    fill_rect(&mut sheet, right_x + right_w, mid_py.saturating_sub(1), 4, 3, seam_tick_col);

    // 3. Render Bottom-Right 6 PBR Channel Thumbnails
    let strip_label_y = plane_y + plane_h + pad;
    let thumb_y = strip_label_y + label_h;

    let bc_img = mat.base_color.to_image_f32()?;
    let nm_img = mat.normal.to_image_f32()?;
    let rg_img = mat.roughness.to_image_f32()?;
    let mt_img = mat.metallic.to_image_f32()?;
    let ao_img = mat.ao.to_image_f32()?;
    let ht_img = mat.height.to_image_f32()?;

    let channels: [(&str, &ImageF32); 6] = [
        ("BASE COLOR", &bc_img),
        ("NORMAL", &nm_img),
        ("ROUGHNESS", &rg_img),
        ("METALLIC", &mt_img),
        ("AO", &ao_img),
        ("HEIGHT", &ht_img),
    ];

    for (i, (label, img)) in channels.iter().enumerate() {
        let tx = right_x + (i as u32) * (thumb_sz + thumb_gap);
        draw_text(&mut sheet, tx, strip_label_y + 6, label, 1, label_col);
        let resized = img.resize_bilinear(thumb_sz, thumb_sz, TileAxis::Both)?;
        blit(&mut sheet, &resized, tx, thumb_y);
        draw_border(&mut sheet, tx, thumb_y, thumb_sz, thumb_sz, border);
    }

    Ok(sheet)
}

/// Convenience helper: render the 3D PBR verification contact sheet and save directly as PNG.
pub fn save_pbr_sheet(
    mat: &PbrMaterialSet,
    opts: &PreviewOptions,
    path: impl AsRef<Path>,
) -> Result<()> {
    let sheet = render_pbr_sheet(mat, opts)?;
    if let Some(parent) = path.as_ref().parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    save_image_f32_png(&sheet, path)
}

/// Save an `ImageF32` as an 8-bit sRGB PNG using `image`.
pub fn save_image_f32_png(img: &ImageF32, path: impl AsRef<Path>) -> Result<()> {
    let mut out = image::RgbaImage::new(img.width, img.height);
    for (i, p) in img.pixels.iter().enumerate() {
        let x = (i % img.width as usize) as u32;
        let y = (i / img.width as usize) as u32;
        out.put_pixel(
            x,
            y,
            image::Rgba([
                (p[0].clamp(0.0, 1.0) * 255.0).round() as u8,
                (p[1].clamp(0.0, 1.0) * 255.0).round() as u8,
                (p[2].clamp(0.0, 1.0) * 255.0).round() as u8,
                (p[3].clamp(0.0, 1.0) * 255.0).round() as u8,
            ]),
        );
    }
    out.save(path)?;
    Ok(())
}

fn fill_rect(dst: &mut ImageF32, x0: u32, y0: u32, w: u32, h: u32, col: [f32; 4]) {
    let x_end = (x0 + w).min(dst.width);
    let y_end = (y0 + h).min(dst.height);
    for y in y0..y_end {
        for x in x0..x_end {
            dst.set(x, y, col);
        }
    }
}

fn blit(dst: &mut ImageF32, src: &ImageF32, ox: u32, oy: u32) {
    for y in 0..src.height {
        let dy = oy + y;
        if dy >= dst.height {
            break;
        }
        for x in 0..src.width {
            let dx = ox + x;
            if dx >= dst.width {
                break;
            }
            dst.set(dx, dy, src.get(x, y));
        }
    }
}

fn draw_border(dst: &mut ImageF32, x0: u32, y0: u32, w: u32, h: u32, col: [f32; 4]) {
    if w == 0 || h == 0 {
        return;
    }
    let x1 = (x0 + w - 1).min(dst.width - 1);
    let y1 = (y0 + h - 1).min(dst.height - 1);
    for x in x0..=x1 {
        dst.set(x, y0, col);
        dst.set(x, y1, col);
    }
    for y in y0..=y1 {
        dst.set(x0, y, col);
        dst.set(x1, y, col);
    }
}
