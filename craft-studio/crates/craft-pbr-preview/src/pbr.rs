use std::f32::consts::PI;

use craft_matgraph::{NormalFormat, PbrMaterialSet};

use crate::math3d::{Vec3, aces_tonemap, linear_to_srgb, smoothstep, srgb_to_linear};

/// Sampled linear-space PBR material properties at a surface point.
#[derive(Debug, Clone, Copy)]
pub struct MaterialSample {
    pub albedo_lin: Vec3,
    pub normal_ts: Vec3,
    pub roughness: f32,
    pub metallic: f32,
    pub ao: f32,
    pub emissive_lin: Vec3,
}

/// Sample `PbrMaterialSet` with Steep Parallax Occlusion Mapping (8-step raymarch + linear
/// intersection refinement) driven by the `height` map.
///
/// Convention: `T` along `+u`, `B` along `-v` (OpenGL `+G = up`), `N` outward.
pub fn sample_material_parallax(
    mat: &PbrMaterialSet,
    uv: (f32, f32),
    view_ts: Vec3,
    parallax_depth: f32,
) -> MaterialSample {
    let (mut u, mut v) = uv;

    if parallax_depth > 1e-4 && view_ts.z > 0.05 {
        let steps = 8usize;
        let denom = view_ts.z.max(0.32);
        // Moving into surface (-V): u shifts by -vx/vz, v shifts by +vy/vz (since B points -v)
        let max_du = (-view_ts.x / denom) * parallax_depth;
        let max_dv = (view_ts.y / denom) * parallax_depth;
        let step_du = max_du / steps as f32;
        let step_dv = max_dv / steps as f32;
        let layer_step = 1.0 / steps as f32;

        let mut cur_layer = 0.0f32;
        let mut cur_u = u;
        let mut cur_v = v;
        let mut cur_depth = 1.0 - mat.height.sample_uv(cur_u, cur_v).clamp(0.0, 1.0);

        let mut prev_u = cur_u;
        let mut prev_v = cur_v;
        let mut prev_depth = cur_depth;
        let mut prev_layer = cur_layer;

        for _ in 0..steps {
            if cur_layer >= cur_depth {
                break;
            }
            prev_u = cur_u;
            prev_v = cur_v;
            prev_depth = cur_depth;
            prev_layer = cur_layer;

            cur_u += step_du;
            cur_v += step_dv;
            cur_layer += layer_step;
            cur_depth = 1.0 - mat.height.sample_uv(cur_u, cur_v).clamp(0.0, 1.0);
        }

        // Linear interpolation between crossing samples for artifact-free relief
        let after = cur_depth - cur_layer;
        let before = prev_depth - prev_layer;
        let denom_w = before - after;
        let weight = if denom_w.abs() > 1e-5 {
            (before / denom_w).clamp(0.0, 1.0)
        } else {
            0.0
        };
        u = prev_u + (cur_u - prev_u) * weight;
        v = prev_v + (cur_v - prev_v) * weight;
    }

    let bc = mat.base_color.sample_uv(u, v);
    let albedo_lin = Vec3::new(
        srgb_to_linear(bc[0]),
        srgb_to_linear(bc[1]),
        srgb_to_linear(bc[2]),
    );

    let nm = mat.normal.sample_uv(u, v);
    let ny_raw = nm[1] * 2.0 - 1.0;
    let ny = match mat.normal_format {
        NormalFormat::Opengl => ny_raw,
        NormalFormat::Directx => -ny_raw,
    };
    let normal_ts = Vec3::new(nm[0] * 2.0 - 1.0, ny, (nm[2] * 2.0 - 1.0).max(0.05)).normalize();

    let roughness = mat.roughness.sample_uv(u, v).clamp(0.045, 1.0);
    let metallic = mat.metallic.sample_uv(u, v).clamp(0.0, 1.0);
    let ao = mat.ao.sample_uv(u, v).clamp(0.0, 1.0);

    let emissive_lin = match &mat.emissive {
        Some(em) => {
            let e = em.sample_uv(u, v);
            Vec3::new(
                srgb_to_linear(e[0]),
                srgb_to_linear(e[1]),
                srgb_to_linear(e[2]),
            )
        }
        None => Vec3::splat(0.0),
    };

    MaterialSample {
        albedo_lin,
        normal_ts,
        roughness,
        metallic,
        ao,
        emissive_lin,
    }
}

/// Precomputed per-frame 3-point calibrated studio lighting rig + IBL azimuth rotation.
/// Hoisted outside the per-subpixel shading loop so trig and light normalization happen once per frame.
#[derive(Debug, Clone, Copy)]
pub struct StudioLightRig {
    pub rotate_rig: bool,
    pub sin_l: f32,
    pub cos_l: f32,
    /// `(direction, linear_radiance)` for Key, Fill, and Rim studio lights.
    pub lights: [(Vec3, Vec3); 3],
}

impl StudioLightRig {
    pub fn new(light_azimuth_deg: f32, light_elevation_deg: Option<f32>) -> Self {
        let rotate_rig = light_azimuth_deg.abs() > 1e-4;
        let (sin_l, cos_l) = if rotate_rig {
            light_azimuth_deg.to_radians().sin_cos()
        } else {
            (0.0, 1.0)
        };
        let rot = |dir: Vec3| -> Vec3 {
            if rotate_rig {
                rotate_y(dir, sin_l, cos_l)
            } else {
                dir
            }
        };

        let base_key = if let Some(elev_deg) = light_elevation_deg {
            let elev = elev_deg.clamp(6.0, 82.0).to_radians();
            let (se, ce) = elev.sin_cos();
            // Keep exact horizontal direction (-0.58, 0.48) normalized, replace vertical elevation
            let horiz = Vec3::new(-0.58, 0.0, 0.48).normalize();
            Vec3::new(horiz.x * ce, se, horiz.z * ce).normalize()
        } else {
            Vec3::new(-0.58, 0.66, 0.48).normalize()
        };

        // 3-point calibrated studio lighting rig:
        // 1) Warm key light (front-upper-left, or raking grazing when elevation overridden)
        // 2) Cool soft fill light (front-right)
        // 3) Crisp studio rim light (upper-back-right)
        let lights: [(Vec3, Vec3); 3] = [
            (rot(base_key), Vec3::new(2.75, 2.58, 2.34)),
            (
                rot(Vec3::new(0.72, 0.28, 0.64).normalize()),
                Vec3::new(0.62, 0.74, 0.94),
            ),
            (
                rot(Vec3::new(0.54, 0.64, -0.55).normalize()),
                Vec3::new(1.55, 1.72, 2.00),
            ),
        ];

        Self {
            rotate_rig,
            sin_l,
            cos_l,
            lights,
        }
    }

    /// World-space normalized direction toward the rotated key light.
    #[inline]
    pub const fn key_dir(&self) -> Vec3 {
        self.lights[0].0
    }
}

/// Evaluate Cook-Torrance GGX PBR shading with calibrated 3-point studio lighting + analytic
/// softbox gradient IBL environment. Returns linear HDR radiance.
pub fn shade_pbr_linear(
    sample: &MaterialSample,
    world_n: Vec3,
    geom_n: Vec3,
    view_dir: Vec3,
    exposure: f32,
) -> Vec3 {
    let rig = StudioLightRig::new(0.0, None);
    shade_pbr_with_rig(sample, world_n, geom_n, view_dir, exposure, &rig)
}

#[inline]
fn rotate_y(v: Vec3, sin_a: f32, cos_a: f32) -> Vec3 {
    Vec3::new(v.x * cos_a + v.z * sin_a, v.y, -v.x * sin_a + v.z * cos_a)
}

/// Evaluate Cook-Torrance GGX PBR shading with studio lighting rig optionally rotated around `+Y`
/// by `light_azimuth_deg` degrees and optional key-light elevation override in degrees.
pub fn shade_pbr_linear_rotated(
    sample: &MaterialSample,
    world_n: Vec3,
    geom_n: Vec3,
    view_dir: Vec3,
    exposure: f32,
    light_azimuth_deg: f32,
    light_elevation_deg: Option<f32>,
) -> Vec3 {
    let rig = StudioLightRig::new(light_azimuth_deg, light_elevation_deg);
    shade_pbr_with_rig(sample, world_n, geom_n, view_dir, exposure, &rig)
}

/// Karis / Lazarov split-sum environment specular reflectance (`F0 * scale + bias`).
#[inline]
pub fn env_brdf_reflectance(f0: Vec3, roughness: f32, n_dot_v: f32) -> Vec3 {
    let (env_scale, env_bias) = env_brdf_approx(roughness, n_dot_v);
    f0 * env_scale + Vec3::splat(env_bias)
}

/// Evaluate Cook-Torrance GGX PBR shading using a precomputed per-frame [`StudioLightRig`].
pub fn shade_pbr_with_rig(
    sample: &MaterialSample,
    world_n: Vec3,
    geom_n: Vec3,
    view_dir: Vec3,
    exposure: f32,
    rig: &StudioLightRig,
) -> Vec3 {
    let n = world_n.normalize();
    let v = view_dir.normalize();
    let n_dot_v = n.dot(v).max(1e-4);

    let f0 = Vec3::splat(0.04).lerp(sample.albedo_lin, sample.metallic);
    let diffuse_albedo = sample.albedo_lin * (1.0 - sample.metallic);
    let r = sample.roughness.clamp(0.045, 1.0);
    let alpha = r * r;
    let alpha2 = alpha * alpha;

    let mut radiance = Vec3::splat(0.0);

    for &(l_dir, l_col) in &rig.lights {
        let n_dot_l = n.dot(l_dir).max(0.0);
        if n_dot_l <= 0.0 {
            continue;
        }
        // Soft geometric self-shadow terminator so normal-mapped back-hemisphere doesn't leak light
        let geom_horizon = smoothstep(-0.12, 0.14, geom_n.dot(l_dir));
        if geom_horizon <= 0.0 {
            continue;
        }

        let h = (v + l_dir).normalize();
        let n_dot_h = n.dot(h).max(0.0);
        let v_dot_h = v.dot(h).max(0.0);

        let d = distribution_ggx(n_dot_h, alpha2);
        let g = geometry_smith(n_dot_v, n_dot_l, r);
        let f = fresnel_schlick(v_dot_h, f0);

        let spec_num = f * (d * g);
        let spec_den = (4.0 * n_dot_v * n_dot_l).max(1e-4);
        let specular = spec_num * (1.0 / spec_den);

        let kd = Vec3::splat(1.0) - f;
        let diffuse = kd.mul_elem(diffuse_albedo) * (1.0 / PI);

        // Micro-cavity AO attenuates direct diffuse slightly, preserves direct specular glint on rims
        let direct_ao = 0.55 + 0.45 * sample.ao;
        let brdf = diffuse * direct_ao + specular;
        radiance = radiance + brdf.mul_elem(l_col) * (n_dot_l * geom_horizon);
    }

    // Analytic Studio Softbox IBL Environment (diffuse irradiance + prefiltered reflection)
    let refl = (-v).reflect(n).normalize();
    let f_ibl = fresnel_schlick_roughness(n_dot_v, f0, r);
    let kd_ibl = Vec3::splat(1.0) - f_ibl;

    let irradiance = sample_studio_irradiance(if rig.rotate_rig {
        rotate_y(n, -rig.sin_l, rig.cos_l)
    } else {
        n
    });
    let prefiltered_env = sample_studio_ibl(
        if rig.rotate_rig {
            rotate_y(refl, -rig.sin_l, rig.cos_l)
        } else {
            refl
        },
        r,
    );

    // Environment BRDF scale-and-bias split-sum identity (Karis / Lazarov):
    // `scale` and `bias` already integrate the Schlick Fresnel term, so multiply `f0` (not `f_ibl`)!
    let spec_brdf = env_brdf_reflectance(f0, r, n_dot_v);
    let spec_ao = compute_specular_ao(n_dot_v, sample.ao, r);

    let ambient_diffuse = kd_ibl.mul_elem(diffuse_albedo).mul_elem(irradiance) * sample.ao;
    let ambient_specular = prefiltered_env.mul_elem(spec_brdf) * spec_ao;

    radiance = radiance + ambient_diffuse + ambient_specular;

    // Emissive contribution (boosted cleanly for HDR bloom feel under ACES)
    radiance = radiance + sample.emissive_lin * 2.6;

    radiance * exposure
}

/// Convert final linear HDR radiance into tone-mapped sRGB `[0..1]`.
pub fn tonemap_to_srgb(hdr_linear: Vec3) -> [f32; 3] {
    let tm = aces_tonemap(hdr_linear);
    [
        linear_to_srgb(tm.x),
        linear_to_srgb(tm.y),
        linear_to_srgb(tm.z),
    ]
}

#[inline]
fn distribution_ggx(n_dot_h: f32, alpha2: f32) -> f32 {
    let denom = n_dot_h * n_dot_h * (alpha2 - 1.0) + 1.0;
    alpha2 / (PI * denom * denom).max(1e-6)
}

#[inline]
fn geometry_schlick_ggx(n_dot_x: f32, roughness: f32) -> f32 {
    let r1 = roughness + 1.0;
    let k = (r1 * r1) * 0.125;
    n_dot_x / (n_dot_x * (1.0 - k) + k).max(1e-5)
}

#[inline]
fn geometry_smith(n_dot_v: f32, n_dot_l: f32, roughness: f32) -> f32 {
    geometry_schlick_ggx(n_dot_v, roughness) * geometry_schlick_ggx(n_dot_l, roughness)
}

#[inline]
fn fresnel_schlick(cos_theta: f32, f0: Vec3) -> Vec3 {
    let x = (1.0 - cos_theta).clamp(0.0, 1.0);
    let x5 = x * x * x * x * x;
    f0 + (Vec3::splat(1.0) - f0) * x5
}

#[inline]
fn fresnel_schlick_roughness(cos_theta: f32, f0: Vec3, roughness: f32) -> Vec3 {
    let x = (1.0 - cos_theta).clamp(0.0, 1.0);
    let x5 = x * x * x * x * x;
    let max_f = Vec3::splat(1.0 - roughness).max_elem(f0);
    f0 + (max_f - f0) * x5
}

/// Karis / Lazarov analytic split-sum BRDF LUT approximation.
#[inline]
fn env_brdf_approx(roughness: f32, n_dot_v: f32) -> (f32, f32) {
    let c0 = [-1.0f32, -0.0275, -0.572, 0.022];
    let c1 = [1.0f32, 0.0425, 1.04, -0.04];
    let r0 = roughness * c0[0] + c1[0];
    let r1 = roughness * c0[1] + c1[1];
    let r2 = roughness * c0[2] + c1[2];
    let r3 = roughness * c0[3] + c1[3];
    let a004 = (r0 * r0).min((-9.28 * n_dot_v).exp2()) * r0 + r1;
    let scale = -1.04 * a004 + r2;
    let bias = 1.04 * a004 + r3;
    (scale.clamp(0.0, 1.0), bias.clamp(0.0, 1.0))
}

/// Lagarde specular occlusion from cavity AO + roughness.
#[inline]
fn compute_specular_ao(n_dot_v: f32, ao: f32, roughness: f32) -> f32 {
    let exp = (-16.0 * roughness - 1.0).exp2();
    ((n_dot_v + ao).powf(exp) - 1.0 + ao).clamp(0.0, 1.0)
}

/// Smooth studio hemisphere diffuse irradiance.
fn sample_studio_irradiance(n: Vec3) -> Vec3 {
    let up = (n.y * 0.5 + 0.5).clamp(0.0, 1.0);
    let warm_side = ((-n.x) * 0.5 + 0.5).clamp(0.0, 1.0);
    let ground = Vec3::new(0.13, 0.14, 0.16);
    let sky = Vec3::new(0.35, 0.37, 0.42);
    let warm_tint = Vec3::new(0.10, 0.08, 0.05) * warm_side;
    ground.lerp(sky, up) + warm_tint
}

/// Analytic studio softbox IBL reflection dome (sharp studio strips at low roughness, soft studio fill at high roughness).
fn sample_studio_ibl(dir: Vec3, roughness: f32) -> Vec3 {
    let y = dir.y;
    let blur = roughness * roughness;

    // Base studio cyclorama gradient (calibrated studio floor bounce -> neutral horizon -> soft top dome)
    let floor_col = Vec3::new(0.10, 0.11, 0.13);
    let horiz_col = Vec3::new(0.24, 0.26, 0.31);
    let zenith_col = Vec3::new(0.34, 0.37, 0.44);

    let base = if y >= 0.0 {
        horiz_col.lerp(zenith_col, y.powf(0.65))
    } else {
        horiz_col.lerp(floor_col, (-y).powf(0.55))
    };

    // Overhead warm studio softbox panel
    let top_dir = Vec3::new(-0.35, 0.86, 0.36).normalize();
    let top_align = dir.dot(top_dir).max(0.0);
    let top_exp = 2.0 + 36.0 * (1.0 - blur).powi(2);
    let top_box = Vec3::new(1.85, 1.72, 1.54) * top_align.powf(top_exp) * (1.0 - 0.55 * blur);

    // Right cool vertical strip light (classic automotive/metal studio reflection!)
    let strip_dir = Vec3::new(0.84, 0.25, 0.48).normalize();
    let strip_align = dir.dot(strip_dir).max(0.0);
    let strip_exp = 2.5 + 48.0 * (1.0 - blur).powi(2);
    let side_strip = Vec3::new(0.95, 1.15, 1.48) * strip_align.powf(strip_exp) * (1.0 - 0.55 * blur);

    // Subtle lower-left studio bounce card so metallic undersides keep rich form readability
    let bounce_dir = Vec3::new(-0.55, -0.45, 0.70).normalize();
    let bounce_align = dir.dot(bounce_dir).max(0.0);
    let bounce_card = Vec3::new(0.32, 0.35, 0.42) * bounce_align.powf(3.0) * (1.0 - 0.35 * blur);

    // Subtle crisp horizon studio reflector rim
    let band = (-(y - 0.06).powi(2) / (0.015 + 0.22 * blur)).exp();
    let horiz_band = Vec3::new(0.24, 0.26, 0.30) * band * (1.0 - 0.5 * blur);

    base + top_box + side_strip + bounce_card + horiz_band
}
