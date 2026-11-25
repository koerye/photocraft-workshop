use crate::style_dna::{SurfaceKind, SurfaceMaterial};

/// Sampled micro-surface properties at a pixel coordinate.
#[derive(Debug, Clone, Copy, Default)]
pub struct SurfaceSample {
    /// Signed luminance modulation in roughly `[-0.25, +0.25]`.
    pub albedo_delta: f32,
    /// Signed heightfield micro-bump for normal perturbation.
    pub height_bump: f32,
    /// Signed roughness shift.
    pub roughness_delta: f32,
    /// Optional subtle sheen boost (e.g. frosted glass diagonal reflection, carbon twill glint).
    pub sheen_boost: f32,
}

/// Evaluate deterministic procedural micro-surface texture at `(x, y)` in pixel space
/// and normalized local coordinates `(u, v)` in `[0, 1]`.
pub fn sample_surface(
    mat: &SurfaceMaterial,
    x: f32,
    y: f32,
    u: f32,
    v: f32,
) -> SurfaceSample {
    let strength = mat.grain_strength.clamp(0.0, 1.5);
    if strength <= 1e-4 && mat.kind == SurfaceKind::Smooth {
        return SurfaceSample::default();
    }
    let scale = mat.grain_scale.clamp(0.1, 16.0);
    let sx = x / (24.0 * scale);
    let sy = y / (24.0 * scale);
    let seed = mat.seed;

    match mat.kind {
        SurfaceKind::Smooth => {
            let n = (value_noise(sx * 3.0, sy * 3.0, seed) - 0.5) * 0.04 * strength;
            SurfaceSample {
                albedo_delta: n,
                height_bump: n * 0.15,
                roughness_delta: 0.0,
                sheen_boost: 0.0,
            }
        }
        SurfaceKind::BrushedMetal => {
            // Anisotropic horizontal fine brushed streaks + subtle vertical sheen variation.
            let streak_hi = fbm2(sx * 0.65, sy * 18.0, seed, 3) - 0.5;
            let streak_fine = value_noise(sx * 1.4, sy * 42.0, seed.wrapping_add(17)) - 0.5;
            let macro_band = (value_noise(sx * 0.25, sy * 0.8, seed.wrapping_add(73)) - 0.5) * 0.5;
            let combined = streak_hi * 0.55 + streak_fine * 0.35 + macro_band * 0.25;
            SurfaceSample {
                albedo_delta: combined * 0.19 * strength,
                height_bump: (streak_hi * 0.6 + streak_fine * 0.4) * 0.28 * strength,
                roughness_delta: -streak_fine * 0.08 * strength,
                sheen_boost: (streak_hi.max(0.0)) * 0.12 * strength,
            }
        }
        SurfaceKind::HammeredMetal => {
            let (d1, d2, cell_h) = worley2(sx * 2.8, sy * 2.8, seed);
            let dimple = (d1 * d1).clamp(0.0, 1.0);
            let ridge = ((d2 - d1) * 2.4).clamp(0.0, 1.0);
            let fine = value_noise(sx * 16.0, sy * 16.0, seed.wrapping_add(31)) - 0.5;
            SurfaceSample {
                albedo_delta: ((cell_h - 0.5) * 0.12 + (dimple - 0.35) * 0.16 + fine * 0.05)
                    * strength,
                height_bump: ((dimple - 0.4) * 0.85 + (1.0 - ridge) * 0.25) * strength,
                roughness_delta: (0.25 - dimple) * 0.14 * strength,
                sheen_boost: (1.0 - ridge) * 0.14 * strength,
            }
        }
        SurfaceKind::CarvedStone => {
            let macro_grain = fbm2(sx * 1.8, sy * 1.8, seed, 4) - 0.5;
            let micro_grain = fbm2(sx * 9.0, sy * 9.0, seed.wrapping_add(101), 3) - 0.5;
            let (d1, d2, _) = worley2(sx * 3.5, sy * 3.5, seed.wrapping_add(211));
            // Subtle hairline mineral vein / chisel pitting
            let crack = (1.0 - ((d2 - d1) * 14.0).clamp(0.0, 1.0)).powf(2.2);
            let mineral_fleck = if value_noise(sx * 22.0, sy * 22.0, seed.wrapping_add(409)) > 0.86
            {
                0.16
            } else {
                0.0
            };
            let delta = (macro_grain * 0.22 + micro_grain * 0.16 - crack * 0.14 + mineral_fleck)
                * strength;
            let bump = (macro_grain * 0.45 + micro_grain * 0.55 - crack * 0.85) * strength;
            SurfaceSample {
                albedo_delta: delta,
                height_bump: bump,
                roughness_delta: (crack * 0.18 + micro_grain.abs() * 0.1) * strength,
                sheen_boost: mineral_fleck * 0.4 * strength,
            }
        }
        SurfaceKind::Parchment => {
            let clouds = fbm2(sx * 1.3, sy * 1.3, seed, 4) - 0.5;
            let fibers_h = value_noise(sx * 3.0, sy * 24.0, seed.wrapping_add(55)) - 0.5;
            let fibers_v = value_noise(sx * 24.0, sy * 3.0, seed.wrapping_add(99)) - 0.5;
            let edge_dist = u.min(1.0 - u).min(v).min(1.0 - v);
            let edge_age = (1.0 - (edge_dist * 5.0).clamp(0.0, 1.0)) * 0.12;
            SurfaceSample {
                albedo_delta: (clouds * 0.22 + (fibers_h + fibers_v) * 0.08 - edge_age) * strength,
                height_bump: (clouds * 0.25 + (fibers_h + fibers_v) * 0.22) * strength,
                roughness_delta: 0.06 * strength,
                sheen_boost: 0.0,
            }
        }
        SurfaceKind::FrostedGlass => {
            // Subtle high-frequency frost sparkle + crisp diagonal specular glass sheen bands.
            let frost = (hash_f32(x.floor() as i32, y.floor() as i32, seed) - 0.5) * 0.5
                + (value_noise(x * 0.45, y * 0.45, seed.wrapping_add(13)) - 0.5) * 0.5;
            let diag = u * 0.85 + v * 0.55;
            let band1 = (-(diag - 0.36).powi(2) / 0.008).exp() * 0.22;
            let band2 = (-(diag - 0.52).powi(2) / 0.0022).exp() * 0.15;
            let top_glaze = (1.0 - (v * 3.2).clamp(0.0, 1.0)).powf(1.8) * 0.18;
            let sheen = band1 + band2 + top_glaze;
            SurfaceSample {
                albedo_delta: frost * 0.08 * strength + sheen * 0.42,
                height_bump: frost * 0.14 * strength,
                roughness_delta: frost * 0.06 * strength,
                sheen_boost: sheen * 0.85,
            }
        }
        SurfaceKind::CarbonWeave => {
            // Crisp 2x2 diagonal twill carbon-fiber weave.
            let cell = (4.5 * scale).max(2.5);
            let cx = x / cell;
            let cy = y / cell;
            let ix = cx.floor() as i32;
            let iy = cy.floor() as i32;
            let fx = cx - cx.floor();
            let fy = cy - cy.floor();
            let phase = (ix + iy).rem_euclid(4);
            let is_warp = phase < 2;
            let arch = if is_warp {
                (fx * std::f32::consts::PI).sin() * (0.65 + 0.35 * (fy * std::f32::consts::PI).sin())
            } else {
                (fy * std::f32::consts::PI).sin() * (0.65 + 0.35 * (fx * std::f32::consts::PI).sin())
            };
            let weave_dir = if is_warp { 0.11 } else { -0.09 };
            let delta = ((arch - 0.52) * 0.24 + weave_dir) * strength;
            SurfaceSample {
                albedo_delta: delta,
                height_bump: (arch - 0.5) * 0.55 * strength,
                roughness_delta: if is_warp { -0.08 } else { 0.08 } * strength,
                sheen_boost: if is_warp {
                    arch * 0.22 * strength
                } else {
                    arch * 0.08 * strength
                },
            }
        }
        SurfaceKind::Leather => {
            let (d1, d2, cell_h) = worley2(sx * 7.5, sy * 7.5, seed);
            let pebble = (1.0 - d1.clamp(0.0, 1.0)).powf(1.4);
            let crease = (1.0 - ((d2 - d1) * 6.0).clamp(0.0, 1.0)).powf(2.0);
            let macro_v = fbm2(sx * 1.5, sy * 1.5, seed.wrapping_add(77), 3) - 0.5;
            SurfaceSample {
                albedo_delta: ((pebble - 0.45) * 0.14 - crease * 0.12 + macro_v * 0.12
                    + (cell_h - 0.5) * 0.06)
                    * strength,
                height_bump: ((pebble - 0.5) * 0.65 - crease * 0.55) * strength,
                roughness_delta: crease * 0.15 * strength,
                sheen_boost: pebble * 0.08 * strength,
            }
        }
        SurfaceKind::RicePaper => {
            // Handmade Chinese Xuan rice paper: serene soft watercolor cloud wash + ultra-fine mulberry fibers.
            let wash = fbm2(sx * 0.72, sy * 0.72, seed, 3) - 0.5;
            let pulp = (value_noise(sx * 11.5, sy * 11.5, seed.wrapping_add(29)) - 0.5) * 0.42;
            let fiber_h = (value_noise(sx * 2.1, sy * 26.0, seed.wrapping_add(61)) - 0.5) * 0.55;
            let fiber_v = (value_noise(sx * 26.0, sy * 2.1, seed.wrapping_add(113)) - 0.5) * 0.40;
            let fiber_diag =
                (value_noise((sx + sy) * 13.0, (sx - sy) * 2.0, seed.wrapping_add(179)) - 0.5) * 0.35;
            let edge_dist = u.min(1.0 - u).min(v).min(1.0 - v);
            let soft_deckle = (1.0 - (edge_dist * 6.0).clamp(0.0, 1.0)) * 0.032;
            SurfaceSample {
                albedo_delta: (wash * 0.068
                    + (fiber_h + fiber_v + fiber_diag) * 0.030
                    + pulp * 0.024
                    - soft_deckle)
                    * strength,
                height_bump: ((fiber_h + fiber_v) * 0.14 + pulp * 0.08) * strength,
                roughness_delta: 0.08 * strength,
                sheen_boost: 0.0,
            }
        }
    }
}

#[inline]
fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

#[inline]
pub fn hash_f32(ix: i32, iy: i32, seed: u64) -> f32 {
    let key = ((ix as u32 as u64) << 32) ^ (iy as u32 as u64) ^ seed.wrapping_mul(0x517C_C1B7);
    let h = splitmix64(key);
    ((h >> 40) as f32) * (1.0 / 16_777_216.0)
}

#[inline]
fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn value_noise(x: f32, y: f32, seed: u64) -> f32 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let fx = smoothstep(x - ix as f32);
    let fy = smoothstep(y - iy as f32);
    let a = hash_f32(ix, iy, seed);
    let b = hash_f32(ix + 1, iy, seed);
    let c = hash_f32(ix, iy + 1, seed);
    let d = hash_f32(ix + 1, iy + 1, seed);
    let ab = a + (b - a) * fx;
    let cd = c + (d - c) * fx;
    ab + (cd - ab) * fy
}

fn fbm2(mut x: f32, mut y: f32, seed: u64, octaves: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut norm = 0.0;
    for oct in 0..octaves {
        sum += value_noise(x, y, seed.wrapping_add(u64::from(oct) * 911)) * amp;
        norm += amp;
        x = x * 2.03 + 11.7;
        y = y * 2.01 + 5.3;
        amp *= 0.5;
    }
    if norm > 0.0 { sum / norm } else { 0.5 }
}

/// 2D Worley / cellular noise returning `(nearest_dist, second_nearest_dist, nearest_cell_hash)`.
fn worley2(x: f32, y: f32, seed: u64) -> (f32, f32, f32) {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let mut d1 = 1e6_f32;
    let mut d2 = 1e6_f32;
    let mut best_h = 0.5_f32;

    for dy in -1..=1 {
        for dx in -1..=1 {
            let cx = ix + dx;
            let cy = iy + dy;
            let px = cx as f32 + 0.15 + 0.70 * hash_f32(cx, cy, seed);
            let py = cy as f32 + 0.15 + 0.70 * hash_f32(cx, cy, seed.wrapping_add(37));
            let dist = ((px - x).powi(2) + (py - y).powi(2)).sqrt();
            if dist < d1 {
                d2 = d1;
                d1 = dist;
                best_h = hash_f32(cx, cy, seed.wrapping_add(131));
            } else if dist < d2 {
                d2 = dist;
            }
        }
    }
    (d1, d2, best_h)
}
