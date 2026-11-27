use std::f32::consts::TAU;

use rayon::prelude::*;

/// Deterministic 64-bit SplitMix64 mixing function (platform & thread independent).
#[inline]
pub const fn hash_u64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// Deterministic 2D integer lattice hash with seed.
#[inline]
pub const fn hash2(ix: i32, iy: i32, seed: u64) -> u64 {
    let a = (ix as u32 as u64).wrapping_mul(0x9E37_79B1_85EB_CA87);
    let b = (iy as u32 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    hash_u64(a ^ b.rotate_left(29) ^ seed)
}

/// Deterministic 3D integer lattice hash with seed.
#[inline]
pub const fn hash3(ix: i32, iy: i32, iz: i32, seed: u64) -> u64 {
    let a = (ix as u32 as u64).wrapping_mul(0x9E37_79B1_85EB_CA87);
    let b = (iy as u32 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    let c = (iz as u32 as u64).wrapping_mul(0x1656_67B1_9E37_79F9);
    hash_u64(a ^ b.rotate_left(21) ^ c.rotate_left(43) ^ seed)
}

/// Map a 64-bit hash uniformly into `[0.0, 1.0)`.
#[inline]
pub fn hash_to_f32(h: u64) -> f32 {
    // Top 24 bits give exact IEEE-754 uniform float in [0, 1).
    ((h >> 40) as f32) * (1.0 / 16_777_216.0)
}

#[inline]
pub fn hash2_f32(ix: i32, iy: i32, seed: u64) -> f32 {
    hash_to_f32(hash2(ix, iy, seed))
}

#[inline]
pub fn hash3_f32(ix: i32, iy: i32, iz: i32, seed: u64) -> f32 {
    hash_to_f32(hash3(ix, iy, iz, seed))
}

/// Stable 64-bit FNV-1a hash for deterministic cross-run content caching.
#[derive(Debug, Clone, Copy)]
pub struct FnvHasher64(u64);

impl Default for FnvHasher64 {
    fn default() -> Self {
        Self(0xCBF2_9CE4_8422_2325)
    }
}

impl FnvHasher64 {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn write_bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 ^= u64::from(b);
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01B3);
        }
    }

    pub fn write_u64(&mut self, v: u64) {
        self.write_bytes(&v.to_le_bytes());
    }

    pub fn write_u32(&mut self, v: u32) {
        self.write_bytes(&v.to_le_bytes());
    }

    pub fn write_str(&mut self, s: &str) {
        self.write_u64(s.len() as u64);
        self.write_bytes(s.as_bytes());
    }

    pub const fn finish(self) -> u64 {
        self.0
    }
}

#[inline]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let denom = edge1 - edge0;
    if denom.abs() < 1e-8 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / denom).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
pub fn quintic(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

#[inline]
pub fn wrap_i32(v: i32, size: u32) -> u32 {
    v.rem_euclid(size as i32) as u32
}

#[inline]
pub fn wrap_unit(v: f32) -> f32 {
    v.rem_euclid(1.0)
}

/// Shortest signed delta on unit torus `[-0.5, 0.5]`.
#[inline]
pub fn torus_delta(a: f32, b: f32) -> f32 {
    let mut d = (a - b).rem_euclid(1.0);
    if d > 0.5 {
        d -= 1.0;
    }
    d
}

/// Exact 2D periodic Perlin gradient noise on integer lattice `(period_x, period_y)`.
/// Returns values approximately in `[-0.707, 0.707]`.
#[inline]
pub fn periodic_perlin_2d(u: f32, v: f32, period_x: i32, period_y: i32, seed: u64) -> f32 {
    let px = period_x.max(1);
    let py = period_y.max(1);
    let x = wrap_unit(u) * (px as f32);
    let y = wrap_unit(v) * (py as f32);

    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;

    let gx0 = x0.rem_euclid(px);
    let gy0 = y0.rem_euclid(py);
    let gx1 = (x0 + 1).rem_euclid(px);
    let gy1 = (y0 + 1).rem_euclid(py);

    let grad = |ix: i32, iy: i32, dx: f32, dy: f32| -> f32 {
        let angle = hash2_f32(ix, iy, seed) * TAU;
        angle.cos() * dx + angle.sin() * dy
    };

    let n00 = grad(gx0, gy0, fx, fy);
    let n10 = grad(gx1, gy0, fx - 1.0, fy);
    let n01 = grad(gx0, gy1, fx, fy - 1.0);
    let n11 = grad(gx1, gy1, fx - 1.0, fy - 1.0);

    let sx = quintic(fx);
    let sy = quintic(fy);

    let nx0 = lerp(n00, n10, sx);
    let nx1 = lerp(n01, n11, sx);
    lerp(nx0, nx1, sy)
}

/// Exact periodic Torus FBM / Ridged Multifractal Perlin noise normalized to `[0.0, 1.0]`.
#[allow(clippy::too_many_arguments)]
pub fn periodic_fbm(
    u: f32,
    v: f32,
    scale_x: f32,
    scale_y: f32,
    octaves: u32,
    persistence: f32,
    lacunarity: f32,
    seed: u64,
    ridged: bool,
) -> f32 {
    let octs = octaves.clamp(1, 12);
    let lac = lacunarity.clamp(1.0, 4.0);
    let pers = persistence.clamp(0.05, 0.95);

    let mut sum = 0.0f32;
    let mut amp = 1.0f32;
    let mut amp_sum = 0.0f32;
    let mut freq_x = scale_x.max(1.0);
    let mut freq_y = scale_y.max(1.0);
    let mut prev_ridge = 1.0f32;

    for oct in 0..octs {
        let px = (freq_x.round() as i32).max(1);
        let py = (freq_y.round() as i32).max(1);
        let oct_seed = hash_u64(seed ^ ((oct as u64).wrapping_mul(0x517C_C1B7_2722_0A95)));
        let raw = periodic_perlin_2d(u, v, px, py, oct_seed);
        if ridged {
            let mut r = 1.0 - (raw * std::f32::consts::SQRT_2).abs().clamp(0.0, 1.0);
            r = r * r * (0.45 + 0.55 * prev_ridge);
            prev_ridge = r;
            sum += r * amp;
        } else {
            sum += raw * amp;
        }
        amp_sum += amp;
        amp *= pers;
        freq_x *= lac;
        freq_y *= lac;
    }

    if amp_sum <= 1e-8 {
        return 0.5;
    }
    if ridged {
        (sum / amp_sum).clamp(0.0, 1.0)
    } else {
        // Scale Perlin gradient range (~[-0.65, 0.65]) cleanly into [0, 1]
        (0.5 + (sum / amp_sum) * 0.85).clamp(0.0, 1.0)
    }
}

#[inline]
pub fn srgb_to_linear(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
pub fn linear_to_srgb(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Convert sRGB `[0..1]` to HSL (`h` in `[0, 360)`, `s` in `[0, 1]`, `l` in `[0, 1]`).
pub fn rgb_to_hsl(rgb: [f32; 3]) -> [f32; 3] {
    let r = rgb[0].clamp(0.0, 1.0);
    let g = rgb[1].clamp(0.0, 1.0);
    let b = rgb[2].clamp(0.0, 1.0);
    let max_c = r.max(g).max(b);
    let min_c = r.min(g).min(b);
    let l = 0.5 * (max_c + min_c);
    let d = max_c - min_c;
    if d < 1e-6 {
        return [0.0, 0.0, l];
    }
    let s = if l > 0.5 {
        d / (2.0 - max_c - min_c).max(1e-6)
    } else {
        d / (max_c + min_c).max(1e-6)
    };
    let mut h = if (max_c - r).abs() < 1e-6 {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if (max_c - g).abs() < 1e-6 {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    h *= 60.0;
    [h.rem_euclid(360.0), s.clamp(0.0, 1.0), l.clamp(0.0, 1.0)]
}

/// Convert HSL (`h` in degrees, `s`, `l` in `[0, 1]`) back to sRGB `[0..1]`.
pub fn hsl_to_rgb(hsl: [f32; 3]) -> [f32; 3] {
    let h = hsl[0].rem_euclid(360.0) / 360.0;
    let s = hsl[1].clamp(0.0, 1.0);
    let l = hsl[2].clamp(0.0, 1.0);
    if s < 1e-6 {
        return [l, l, l];
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let hue2rgb = |mut t: f32| -> f32 {
        t = t.rem_euclid(1.0);
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    [
        hue2rgb(h + 1.0 / 3.0).clamp(0.0, 1.0),
        hue2rgb(h).clamp(0.0, 1.0),
        hue2rgb(h - 1.0 / 3.0).clamp(0.0, 1.0),
    ]
}

/// Exact O(N) 1D periodic squared Euclidean distance transform via Felzenszwalb-Huttenlocher
/// parabolic lower envelope in `f64` on a 3× periodically extended ring (avoids `f32` ULP loss).
fn periodic_edt_1d_f64_scratch(
    f: &[f64],
    out: &mut [f64],
    v: &mut Vec<usize>,
    z: &mut Vec<f64>,
) {
    let n = f.len();
    if n == 0 {
        return;
    }
    let ext = n * 3;
    v.clear();
    v.resize(ext, 0);
    z.clear();
    z.resize(ext + 1, 0.0);

    let mut k = 0usize;
    v[0] = 0;
    z[0] = f64::NEG_INFINITY;
    z[1] = f64::INFINITY;

    for q in 1..ext {
        let fq = f[q % n];
        if !fq.is_finite() {
            continue;
        }
        if k == 0 && !f[v[0] % n].is_finite() {
            v[0] = q;
            z[0] = f64::NEG_INFINITY;
            z[1] = f64::INFINITY;
            continue;
        }
        let qf = q as f64;
        loop {
            let vk = v[k];
            let fvk = f[vk % n];
            let vkf = vk as f64;
            let s = ((fq + qf * qf) - (fvk + vkf * vkf)) / (2.0 * (qf - vkf));
            if s <= z[k] {
                if k == 0 {
                    v[0] = q;
                    z[0] = f64::NEG_INFINITY;
                    z[1] = f64::INFINITY;
                    break;
                }
                k -= 1;
            } else {
                k += 1;
                v[k] = q;
                z[k] = s;
                z[k + 1] = f64::INFINITY;
                break;
            }
        }
    }

    if !f[v[0] % n].is_finite() {
        for dst in out.iter_mut().take(n) {
            *dst = f64::INFINITY;
        }
        return;
    }

    let mut idx = 0usize;
    for (i, dst) in out.iter_mut().enumerate().take(n) {
        let q = (i + n) as f64;
        while z[idx + 1] < q {
            idx += 1;
        }
        let d = q - v[idx] as f64;
        *dst = d * d + f[v[idx] % n];
    }
}

/// Exact O(N) 1D periodic squared Euclidean distance transform via Felzenszwalb-Huttenlocher
/// parabolic lower envelope on a 3× periodically extended ring (internally computed in `f64`).
pub fn periodic_edt_1d(f: &[f32], out: &mut [f32]) {
    let n = f.len();
    if n == 0 {
        return;
    }
    let f64_in: Vec<f64> = f
        .iter()
        .map(|&val| {
            if !val.is_finite() || val >= 1e30 {
                f64::INFINITY
            } else {
                f64::from(val)
            }
        })
        .collect();
    let mut f64_out = vec![0.0f64; n];
    let mut v = Vec::with_capacity(n * 3);
    let mut z = Vec::with_capacity(n * 3 + 1);
    periodic_edt_1d_f64_scratch(&f64_in, &mut f64_out, &mut v, &mut z);
    for (dst, &val) in out.iter_mut().take(n).zip(f64_out.iter()) {
        *dst = if val.is_finite() {
            val as f32
        } else {
            f32::INFINITY
        };
    }
}

/// Exact 2D periodic Torus Euclidean Distance Transform (returns distance in pixels from `mask == false` pixels).
///
/// Uses `f64` parabola intersections (zero large-image ULP precision loss), guards all-inside /
/// all-outside masks cleanly, and runs rows and columns in parallel via `rayon` with per-thread scratch buffers.
pub fn periodic_edt_2d_pixels(width: u32, height: u32, inside_mask: &[bool]) -> Vec<f32> {
    let w = width as usize;
    let h = height as usize;
    let total = w * h;
    if total == 0 {
        return Vec::new();
    }

    let max_dim_f = width.max(height) as f32;
    let has_outside = inside_mask.iter().any(|&inside| !inside);
    if !has_outside {
        return vec![max_dim_f; total];
    }
    let has_inside = inside_mask.iter().any(|&inside| inside);
    if !has_inside {
        return vec![0.0f32; total];
    }

    // Pass 1: parallel horizontal 1D squared EDT per row with per-thread scratch buffers
    let mut temp = vec![0.0f64; total];
    temp.par_chunks_mut(w).enumerate().for_each_init(
        || {
            (
                vec![0.0f64; w],
                Vec::<usize>::with_capacity(w * 3),
                Vec::<f64>::with_capacity(w * 3 + 1),
            )
        },
        |(row_in, v, z), (y, row_out)| {
            let off = y * w;
            for x in 0..w {
                row_in[x] = if inside_mask[off + x] {
                    f64::INFINITY
                } else {
                    0.0
                };
            }
            periodic_edt_1d_f64_scratch(row_in, row_out, v, z);
        },
    );

    // Pass 2: parallel vertical 1D squared EDT per column into transposed buffer, then parallel scatter
    let mut dist_t = vec![0.0f32; total];
    dist_t.par_chunks_mut(h).enumerate().for_each_init(
        || {
            (
                vec![0.0f64; h],
                vec![0.0f64; h],
                Vec::<usize>::with_capacity(h * 3),
                Vec::<f64>::with_capacity(h * 3 + 1),
            )
        },
        |(col_in, col_out, v, z), (x, dst_col)| {
            for y in 0..h {
                col_in[y] = temp[y * w + x];
            }
            periodic_edt_1d_f64_scratch(col_in, col_out, v, z);
            for y in 0..h {
                let val = col_out[y];
                dst_col[y] = if val.is_finite() {
                    val.max(0.0).sqrt() as f32
                } else {
                    max_dim_f
                };
            }
        },
    );
    drop(temp);

    let mut dist = vec![0.0f32; total];
    dist.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        for (x, dst) in row.iter_mut().enumerate() {
            *dst = dist_t[x * h + y];
        }
    });
    dist
}
