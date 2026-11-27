use std::f32::consts::{PI, TAU};

use craft_matgraph::PbrMaterialSet;
use craft_seamless::ImageF32;
use rayon::prelude::*;

use crate::math3d::{Vec3, smoothstep};
use crate::pbr::{
    StudioLightRig, sample_material_parallax, shade_pbr_with_rig, tonemap_to_srgb,
};
use crate::{PreviewOptions, Result};

/// Per-frame hoisted trigonometric & lighting constants for `render_pbr_sphere`.
#[derive(Debug, Clone, Copy)]
struct SphereFrame {
    sp: f32,
    cp: f32,
    sy: f32,
    cy: f32,
    rig: StudioLightRig,
    shadow_shift_x: f32,
    shadow_shift_z: f32,
}

/// Render a supersampled (2×2 MSAA) 3D Cook-Torrance GGX Lit PBR Sphere on a calibrated studio
/// backdrop with soft drop shadow, tangent-space normal mapping, and parallax micro-relief.
pub fn render_pbr_sphere(
    mat: &PbrMaterialSet,
    width: u32,
    height: u32,
    opts: &PreviewOptions,
) -> Result<ImageF32> {
    let w = width as usize;
    let h = height as usize;
    let aspect = width as f32 / height as f32;

    // Camera framed slightly elevated so sphere + soft pedestal shadow read cleanly
    let cam_pos = Vec3::new(0.0, 0.10, 2.72);
    let cam_target = Vec3::new(0.0, -0.04, 0.0);
    let cam_fwd = (cam_target - cam_pos).normalize();
    let cam_right = cam_fwd.cross(Vec3::new(0.0, 1.0, 0.0)).normalize();
    let cam_up = cam_right.cross(cam_fwd).normalize();
    let tan_half_fov = (23.0f32).to_radians().tan();

    let sphere_center = Vec3::new(0.0, 0.02, 0.0);
    let sphere_r = 1.0f32;
    let floor_y = -0.99f32;

    // Hoist per-frame orbit trig, rotated 3-point light rig, and cast floor shadow vector.
    let (sp, cp) = opts.sphere_pitch_deg.clamp(-65.0, 65.0).to_radians().sin_cos();
    let (sy, cy) = opts.sphere_yaw_deg.to_radians().sin_cos();
    let rig = StudioLightRig::new(opts.light_azimuth_deg, opts.light_elevation_deg);
    let key_dir = rig.key_dir();
    let key_y = key_dir.y.max(0.10);
    let shadow_shift_x = (-key_dir.x / key_y * (sphere_center.y - floor_y)).clamp(-4.0, 4.0);
    let shadow_shift_z = (-key_dir.z / key_y * (sphere_center.y - floor_y)).clamp(-4.0, 4.0);
    let frame = SphereFrame {
        sp,
        cp,
        sy,
        cy,
        rig,
        shadow_shift_x,
        shadow_shift_z,
    };

    let offsets: &[(f32, f32)] = if opts.msaa_2x2 {
        &[(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)]
    } else {
        &[(0.5, 0.5)]
    };
    let inv_samples = 1.0 / offsets.len() as f32;

    let mut pixels = vec![[0.0f32; 4]; w * h];
    pixels.par_chunks_mut(w).enumerate().for_each(|(py, row)| {
        for (px, dst) in row.iter_mut().enumerate() {
            let mut acc_lin = Vec3::splat(0.0);
            for &(ox, oy) in offsets {
                let nx = ((px as f32 + ox) / width as f32) * 2.0 - 1.0;
                let ny = 1.0 - ((py as f32 + oy) / height as f32) * 2.0;

                let ray_dir = (cam_fwd
                    + cam_right * (nx * aspect * tan_half_fov)
                    + cam_up * (ny * tan_half_fov))
                    .normalize();

                let sample_hdr = trace_sphere_scene(
                    mat,
                    cam_pos,
                    ray_dir,
                    sphere_center,
                    sphere_r,
                    floor_y,
                    nx,
                    ny,
                    opts,
                    &frame,
                );
                acc_lin = acc_lin + sample_hdr;
            }
            let srgb = tonemap_to_srgb(acc_lin * inv_samples);
            *dst = [srgb[0], srgb[1], srgb[2], 1.0];
        }
    });

    Ok(ImageF32::from_pixels(width, height, pixels)?)
}

#[allow(clippy::too_many_arguments)]
fn trace_sphere_scene(
    mat: &PbrMaterialSet,
    ro: Vec3,
    rd: Vec3,
    center: Vec3,
    radius: f32,
    floor_y: f32,
    ndc_x: f32,
    ndc_y: f32,
    opts: &PreviewOptions,
    frame: &SphereFrame,
) -> Vec3 {
    // Ray-sphere intersection
    let oc = ro - center;
    let b = oc.dot(rd);
    let c = oc.dot(oc) - radius * radius;
    let disc = b * b - c;

    if disc >= 0.0 {
        let t = -b - disc.sqrt();
        if t > 0.0 {
            let hit = ro + rd * t;
            let n = (hit - center).normalize();
            let view_dir = (-rd).normalize();

            // Spherical UV with hoisted yaw/pitch orbit and 1:1 equatorial aspect ratio
            let n_p = Vec3::new(
                n.x,
                n.y * frame.cp - n.z * frame.sp,
                n.y * frame.sp + n.z * frame.cp,
            );
            let n_loc = Vec3::new(
                n_p.x * frame.cy - n_p.z * frame.sy,
                n_p.y,
                n_p.x * frame.sy + n_p.z * frame.cy,
            )
            .normalize();

            let phi = n_loc.x.atan2(n_loc.z);
            let theta = n_loc.y.clamp(-1.0, 1.0).acos();
            let u = (phi / TAU + 0.5) * (opts.tiling_sphere * 2.0);
            let v = (theta / PI) * opts.tiling_sphere;

            // Analytical tangent frame rotated back into world space
            let t_loc_raw = Vec3::new(n_loc.z, 0.0, -n_loc.x);
            let t_loc = if t_loc_raw.len_sq() > 1e-6 {
                t_loc_raw.normalize()
            } else {
                Vec3::new(1.0, 0.0, 0.0)
            };
            // Inverse rotate t_loc from local -> world (+yaw around Y, then +pitch around X)
            let t_y = Vec3::new(
                t_loc.x * frame.cy + t_loc.z * frame.sy,
                t_loc.y,
                -t_loc.x * frame.sy + t_loc.z * frame.cy,
            );
            let tangent = Vec3::new(
                t_y.x,
                t_y.y * frame.cp + t_y.z * frame.sp,
                -t_y.y * frame.sp + t_y.z * frame.cp,
            )
            .normalize();
            let bitangent = n.cross(tangent).normalize();

            let view_ts = Vec3::new(
                view_dir.dot(tangent),
                view_dir.dot(bitangent),
                view_dir.dot(n),
            );

            let sample = sample_material_parallax(mat, (u, v), view_ts, opts.parallax_depth);
            let world_n = (tangent * sample.normal_ts.x
                + bitangent * sample.normal_ts.y
                + n * sample.normal_ts.z)
                .normalize();

            return shade_pbr_with_rig(&sample, world_n, n, view_dir, opts.exposure, &frame.rig);
        }
    }

    // Calibrated studio cyclorama backdrop + soft floor contact shadow
    let r2 = ndc_x * ndc_x * 0.85 + (ndc_y - 0.05) * (ndc_y - 0.05);
    let bg_center = Vec3::new(0.058, 0.064, 0.078);
    let bg_edge = Vec3::new(0.016, 0.018, 0.023);
    let mut bg = bg_edge.lerp(bg_center, (-r2 * 1.15).exp());

    // Soft studio pedestal floor plane with analytical spherical occlusion + rotated key-light shadow
    if rd.y < -1e-4 {
        let tf = (floor_y - ro.y) / rd.y;
        if tf > 0.0 && tf < 18.0 {
            let fp = ro + rd * tf;
            let fade = smoothstep(7.0, 1.4, (fp.x * fp.x + fp.z * fp.z).sqrt());

            // Ambient contact shadow directly under sphere
            let dx = fp.x - center.x;
            let dz = fp.z - center.z;
            let dist_contact = (dx * dx + dz * dz).sqrt();
            let contact_ao = smoothstep(0.15, 1.15, dist_contact);

            // Soft directional shadow cast by the rotated key light
            let sx = fp.x - (center.x + frame.shadow_shift_x);
            let sz = fp.z - (center.z + frame.shadow_shift_z);
            let dist_key = (sx * sx + sz * sz).sqrt();
            let key_shadow = smoothstep(0.55, 1.45, dist_key);

            let shadow = (0.35 + 0.65 * contact_ao) * (0.50 + 0.50 * key_shadow);
            let floor_base = Vec3::new(0.044, 0.048, 0.058) * shadow;
            bg = bg.lerp(floor_base, fade * 0.82);
        }
    }

    bg * opts.exposure
}

/// Render a supersampled (2×2 MSAA) oblique 3D perspective 2×2 tiled PBR plane under real
/// specular lighting so AI Agents verify 4-way seamlessness across BaseColor, Normal, Roughness,
/// Height, and AO simultaneously.
pub fn render_pbr_tiled_plane(
    mat: &PbrMaterialSet,
    width: u32,
    height: u32,
    opts: &PreviewOptions,
) -> Result<ImageF32> {
    let w = width as usize;
    let h = height as usize;
    let aspect = width as f32 / height as f32;

    // Gentle oblique perspective camera aimed straight at the center (0,0,0) 4-way tile junction:
    // ~24° tilt gives raking directional specular highlights while showing a full 2×2 tile repeat!
    let cam_pos = Vec3::new(0.0, 2.25, 1.05);
    let cam_target = Vec3::new(0.0, 0.0, 0.0);
    let cam_fwd = (cam_target - cam_pos).normalize();
    let cam_right = cam_fwd.cross(Vec3::new(0.0, 1.0, 0.0)).normalize();
    let cam_up = cam_right.cross(cam_fwd).normalize();
    let tan_half_fov = (26.0f32).to_radians().tan();

    // Tangent frame on horizontal plane y = 0:
    // T = +X (+u), B = -Z (-v, upward on screen), N = +Y (up)
    let tangent = Vec3::new(1.0, 0.0, 0.0);
    let bitangent = Vec3::new(0.0, 0.0, -1.0);
    let geom_n = Vec3::new(0.0, 1.0, 0.0);

    // Scale world units so `[0..tiling_plane]` spans nicely across the vertical panel height
    let uv_scale = opts.tiling_plane / 2.25;
    let rig = StudioLightRig::new(opts.light_azimuth_deg, opts.light_elevation_deg);

    let offsets: &[(f32, f32)] = if opts.msaa_2x2 {
        &[(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)]
    } else {
        &[(0.5, 0.5)]
    };
    let inv_samples = 1.0 / offsets.len() as f32;

    let mut pixels = vec![[0.0f32; 4]; w * h];
    pixels.par_chunks_mut(w).enumerate().for_each(|(py, row)| {
        for (px, dst) in row.iter_mut().enumerate() {
            let mut acc_lin = Vec3::splat(0.0);
            for &(ox, oy) in offsets {
                let nx = ((px as f32 + ox) / width as f32) * 2.0 - 1.0;
                let ny = 1.0 - ((py as f32 + oy) / height as f32) * 2.0;

                let ray_dir = (cam_fwd
                    + cam_right * (nx * aspect * tan_half_fov)
                    + cam_up * (ny * tan_half_fov))
                    .normalize();

                // Intersect horizontal plane y = 0
                let sample_hdr = if ray_dir.y < -1e-5 {
                    let t = -cam_pos.y / ray_dir.y;
                    let hit = cam_pos + ray_dir * t;
                    let view_dir = (-ray_dir).normalize();

                    // Center 4-way seam junction (u=1.0, v=1.0) right at world origin (0, 0)!
                    let u = hit.x * uv_scale + 1.0;
                    let v = hit.z * uv_scale + 1.0;

                    let view_ts = Vec3::new(
                        view_dir.dot(tangent),
                        view_dir.dot(bitangent),
                        view_dir.dot(geom_n),
                    );
                    let sample = sample_material_parallax(
                        mat,
                        (u, v),
                        view_ts,
                        opts.parallax_depth * 0.85,
                    );
                    let world_n = (tangent * sample.normal_ts.x
                        + bitangent * sample.normal_ts.y
                        + geom_n * sample.normal_ts.z)
                        .normalize();

                    // Subtle soft studio spotlight falloff only at extreme far edges
                    let dist = (hit.x * hit.x + hit.z * hit.z).sqrt();
                    let vignette = 1.0 - 0.14 * smoothstep(1.8, 3.8, dist);
                    shade_pbr_with_rig(
                        &sample,
                        world_n,
                        geom_n,
                        view_dir,
                        opts.exposure * vignette,
                        &rig,
                    )
                } else {
                    Vec3::new(0.02, 0.022, 0.028) * opts.exposure
                };
                acc_lin = acc_lin + sample_hdr;
            }
            let srgb = tonemap_to_srgb(acc_lin * inv_samples);
            *dst = [srgb[0], srgb[1], srgb[2], 1.0];
        }
    });

    Ok(ImageF32::from_pixels(width, height, pixels)?)
}
