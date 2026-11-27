use rayon::prelude::*;

use crate::image_buf::{ImageF32, TileAxis, clamp_coord, lab_delta_e, srgb_to_lab, wrap_coord};
use crate::pyramid::{from_linear, to_linear};

/// Structured seamless synthesis via Periodic Minimum-Error Boundary Cut (Efros-Freeman)
/// followed by Gradient-Domain Torus Poisson blending.
///
/// Ideal for bricks, cobblestones, wood planks, scales, tiles, and crisp structural patterns
/// where multi-band blending would ghost overlapping elements.
pub fn make_seamless_quilt(
    img: &ImageF32,
    axis: TileAxis,
    overlap_fraction: f32,
    poisson_iters: usize,
) -> ImageF32 {
    let overlap = overlap_fraction.clamp(0.10, 0.36);
    let iters = poisson_iters.clamp(20, 400);
    let mut current = img.clone();

    if axis.wraps_x() {
        // On the horizontal pass, vertical periodicity is not required yet if Y also wraps later;
        // if ONLY horizontal wraps, vertical is clamped anyway.
        current = quilt_horizontal_pass(&current, overlap, iters, false);
    }
    if axis.wraps_y() {
        // Transpose -> horizontal pass with periodic loop along the perpendicular axis (which is X!) -> transpose back.
        let transposed = transpose(&current);
        let fixed_t = quilt_horizontal_pass(&transposed, overlap, iters, axis.wraps_x());
        current = transpose(&fixed_t);
    }

    current.clamp_unit();
    current
}

/// Compute safe `[left_start, left_end]` and `[right_start, right_end]` cut search bands
/// anchored strictly outside `s1`'s original wrap seam at `x_seam = w - best_split`.
fn compute_cut_bounds(w: usize, best_split: usize, overlap: f32) -> (usize, usize, usize, usize) {
    let x_seam = w - best_split;
    let half_band = ((w as f32 * overlap * 0.5).round() as usize).clamp(3, w / 5);
    let q1 = x_seam / 2;
    let q3 = x_seam + (w - x_seam) / 2;

    let left_hi = x_seam.saturating_sub(2).max(1);
    let left_lo = 2.min(left_hi);
    let left_start = q1.saturating_sub(half_band).clamp(left_lo, left_hi);
    let left_end = (q1 + half_band).clamp(left_start, left_hi);

    let right_lo = (x_seam + 2).min(w.saturating_sub(2));
    let right_hi = w.saturating_sub(3).max(right_lo);
    let right_start = q3.saturating_sub(half_band).clamp(right_lo, right_hi);
    let right_end = (q3 + half_band).clamp(right_start, right_hi);

    (left_start, left_end, right_start, right_end)
}

/// Fixes left-right wrap seam (`x=0 <-> x=W-1`) by combining:
/// - `S1`: image shifted by `(W - best_split, 0)` (continuous across outer borders, seam at `x = W - best_split`)
/// - `S2`: unshifted image (continuous across interior `x = W - best_split`, seam at outer borders)
///
/// Uses two minimum-error vertical cuts `c_left(y)` and `c_right(y)`, then Poisson gradient fusion.
fn quilt_horizontal_pass(
    img: &ImageF32,
    overlap: f32,
    poisson_iters: usize,
    periodic_y: bool,
) -> ImageF32 {
    let w = img.width as usize;
    let h = img.height as usize;

    // Choose the quietest interior column near W/2 so S1's outer wrap edge avoids
    // landing straight along a high-contrast vertical mortar joint or sharp object edge.
    let raw_lab = to_lab_grid(img);
    let split_lo = ((w as f32 * 0.42).round() as usize).clamp(2, w / 2);
    let split_hi = ((w as f32 * 0.58).round() as usize).clamp(split_lo, w.saturating_sub(2));
    let mut best_split = w / 2;
    let mut best_col_diff = f64::INFINITY;
    for col in split_lo..=split_hi {
        let mut diff = 0.0f64;
        for y in 0..h {
            diff += lab_delta_e(raw_lab[y * w + col - 1], raw_lab[y * w + col]) as f64;
        }
        if diff < best_col_diff {
            best_col_diff = diff;
            best_split = col;
        }
    }
    let shift_x = (w - best_split) as i64;

    let s1 = img.offset_wrap(shift_x, 0, TileAxis::Horizontal);
    let s2 = img.clone();

    let (lab1, lab2) = rayon::join(|| to_lab_grid(&s1), || to_lab_grid(&s2));
    let (grad1, grad2) = rayon::join(
        || luma_grad_grid(&lab1, w, h),
        || luma_grad_grid(&lab2, w, h),
    );

    // Per-pixel mismatch energy combining Lab color difference and gradient difference.
    let energy: Vec<f32> = (0..(w * h))
        .into_par_iter()
        .map(|i| {
            let de = lab_delta_e(lab1[i], lab2[i]);
            let gdx = grad1[i][0] - grad2[i][0];
            let gdy = grad1[i][1] - grad2[i][1];
            let gd2 = gdx * gdx + gdy * gdy;
            de * de + 0.35 * gd2
        })
        .collect();

    let (left_start, left_end, right_start, right_end) = compute_cut_bounds(w, best_split, overlap);

    let (cut_l, cut_r) = rayon::join(
        || find_min_cut_vertical(&energy, w, h, left_start, left_end, periodic_y),
        || find_min_cut_vertical(&energy, w, h, right_start, right_end, periodic_y),
    );

    // Build binary ownership mask: `true` = take S2 (center), `false` = take S1 (outer wrap).
    let mut use_s2 = vec![false; w * h];
    for y in 0..h {
        let cl = cut_l[y];
        let cr = cut_r[y];
        let row = y * w;
        for x in cl..cr {
            use_s2[row + x] = true;
        }
    }

    let s1_lin = to_linear(&s1);
    let s2_lin = to_linear(&s2);
    let pass_axis = if periodic_y {
        TileAxis::Both
    } else {
        TileAxis::Horizontal
    };
    let fused_lin = poisson_blend_two_sources(&s1_lin, &s2_lin, &use_s2, pass_axis, poisson_iters);
    from_linear(&fused_lin)
}

/// Finds a minimum-energy vertical seam `cut[y] in [x_min, x_max]` using dynamic programming.
/// When `periodic_y` is true, enforces `|cut[0] - cut[h-1]| <= 1` by running exact closed-loop
/// constrained DP from evenly distributed candidate start anchors and picking the global minimum.
fn find_min_cut_vertical(
    energy: &[f32],
    w: usize,
    h: usize,
    x_min: usize,
    x_max: usize,
    periodic_y: bool,
) -> Vec<usize> {
    let strip_w = x_max.saturating_sub(x_min) + 1;
    if strip_w <= 1 {
        return vec![x_min; h];
    }

    if !periodic_y {
        return dp_min_path(energy, w, h, x_min, strip_w, None).0;
    }

    // Sample up to 12 anchors spanning the strip (including lowest-energy row-0 positions).
    let mut anchors: Vec<usize> = (0..strip_w).collect();
    anchors.sort_by(|&a, &b| energy[x_min + a].total_cmp(&energy[x_min + b]));
    anchors.truncate(8);
    let step = (strip_w / 4).max(1);
    let mut k = 0;
    while k < strip_w {
        if !anchors.contains(&k) {
            anchors.push(k);
        }
        k += step;
    }

    let mut best_path = vec![x_min + strip_w / 2; h];
    let mut best_cost = f32::INFINITY;
    for anchor in anchors {
        let (path, cost) = dp_min_path(energy, w, h, x_min, strip_w, Some(anchor));
        if cost < best_cost {
            best_cost = cost;
            best_path = path;
        }
    }
    best_path
}

fn dp_min_path(
    energy: &[f32],
    w: usize,
    h: usize,
    x_min: usize,
    strip_w: usize,
    periodic_anchor: Option<usize>,
) -> (Vec<usize>, f32) {
    const INF: f32 = 1e30;
    let mut dp = vec![INF; h * strip_w];
    let mut parent = vec![0usize; h * strip_w];

    if let Some(anchor) = periodic_anchor {
        dp[anchor] = energy[x_min + anchor];
    } else {
        dp[..strip_w].copy_from_slice(&energy[x_min..x_min + strip_w]);
    }

    for y in 1..h {
        let prev_row = (y - 1) * strip_w;
        let cur_row = y * strip_w;
        let img_row = y * w;
        for c in 0..strip_w {
            let mut best_prev = c;
            let mut best_val = dp[prev_row + c];
            if c > 0 && dp[prev_row + c - 1] < best_val {
                best_val = dp[prev_row + c - 1];
                best_prev = c - 1;
            }
            if c + 1 < strip_w && dp[prev_row + c + 1] < best_val {
                best_val = dp[prev_row + c + 1];
                best_prev = c + 1;
            }
            dp[cur_row + c] = best_val + energy[img_row + x_min + c];
            parent[cur_row + c] = best_prev;
        }
    }

    let last_row = (h - 1) * strip_w;
    let end_c = if let Some(anchor) = periodic_anchor {
        let lo = anchor.saturating_sub(1);
        let hi = (anchor + 1).min(strip_w - 1);
        let mut best_c = anchor;
        let mut best_v = INF;
        for c in lo..=hi {
            if dp[last_row + c] < best_v {
                best_v = dp[last_row + c];
                best_c = c;
            }
        }
        best_c
    } else {
        let mut best_c = 0;
        let mut best_v = INF;
        for c in 0..strip_w {
            if dp[last_row + c] < best_v {
                best_v = dp[last_row + c];
                best_c = c;
            }
        }
        best_c
    };

    let total_cost = dp[last_row + end_c];
    let mut path = vec![0usize; h];
    let mut cur = end_c;
    for y in (0..h).rev() {
        path[y] = x_min + cur;
        cur = parent[y * strip_w + cur];
    }
    (path, total_cost)
}

/// Gradient-domain Poisson solver on the Torus (Linear RGB).
///
/// Preserves exact internal gradients of `s1` and `s2` on their respective sides of the cut,
/// averages cross-cut gradients to erase brightness/color steps seamlessly, and uses a
/// resolution-independent Tikhonov screening anchor (`lambda = 64 / min_dim^2`, screening length
/// `0.125 * min_dim`). Alpha is preserved directly from the owning source without Poisson ringing,
/// and RGB values are clamped only after SOR convergence.
pub(crate) fn poisson_blend_two_sources(
    s1: &ImageF32,
    s2: &ImageF32,
    use_s2: &[bool],
    axis: TileAxis,
    iters: usize,
) -> ImageF32 {
    let w = s1.width;
    let h = s1.height;
    let wu = w as usize;
    let hu = h as usize;
    let n = wu * hu;

    let mut u0 = vec![[0.0f32; 3]; n];
    let mut alpha = vec![1.0f32; n];
    for i in 0..n {
        let src = if use_s2[i] { s2.pixels[i] } else { s1.pixels[i] };
        u0[i] = [src[0], src[1], src[2]];
        alpha[i] = src[3].clamp(0.0, 1.0);
    }

    // Precompute target RGB divergence in parallel:
    // div(G)_p = sum_{q in N4(p)} G_{p -> q}
    let mut div = vec![[0.0f32; 3]; n];
    let mut deg = vec![0.0f32; n];
    div.par_chunks_mut(wu)
        .zip(deg.par_chunks_mut(wu))
        .enumerate()
        .for_each(|(y, (div_row, deg_row))| {
            let yi = y as i64;
            for x in 0..wu {
                let xi = x as i64;
                let p = y * wu + x;
                let mut acc = [0.0f32; 3];
                let mut d = 0.0f32;
                let neighbors = [
                    neighbor_idx(xi - 1, yi, w, h, axis),
                    neighbor_idx(xi + 1, yi, w, h, axis),
                    neighbor_idx(xi, yi - 1, w, h, axis),
                    neighbor_idx(xi, yi + 1, w, h, axis),
                ];
                for q in neighbors.into_iter().flatten() {
                    d += 1.0;
                    if use_s2[p] == use_s2[q] {
                        let src = if use_s2[p] { &s2.pixels } else { &s1.pixels };
                        for c in 0..3 {
                            acc[c] += src[p][c] - src[q][c];
                        }
                    } else {
                        for c in 0..3 {
                            let g1 = s1.pixels[p][c] - s1.pixels[q][c];
                            let g2 = s2.pixels[p][c] - s2.pixels[q][c];
                            acc[c] += 0.5 * (g1 + g2);
                        }
                    }
                }
                div_row[x] = acc;
                deg_row[x] = d;
            }
        });

    // Resolution-independent screening length (~12.5% of min dimension: L = 1 / sqrt(lambda)).
    // Matches lambda = 0.0025 at 160px while scaling cleanly through 4096px.
    let min_dim = w.min(h).max(4) as f32;
    let lambda = 64.0f32 / (min_dim * min_dim);
    let omega = 1.78f32;

    let mut u_rgb = vec![[0.0f32; 3]; n];
    let bipartite_fast = wu.is_multiple_of(2) && (!axis.wraps_y() || hu.is_multiple_of(2));

    if bipartite_fast {
        // Exact parallel Red-Black SOR with zero extra copies and zero unsafe code:
        // pixel (x, y) maps bijectively to parity = (x + y) & 1, slot = y * (wu/2) + (x >> 1).
        let half_w = wu / 2;
        let mut u_par = [vec![[0.0f32; 3]; hu * half_w], vec![[0.0f32; 3]; hu * half_w]];
        for y in 0..hu {
            let row = y * wu;
            let prow = y * half_w;
            for x in 0..wu {
                u_par[(x + y) & 1][prow + (x >> 1)] = u0[row + x];
            }
        }

        for _ in 0..iters {
            for parity in 0..2 {
                let (even_slice, odd_slice) = u_par.split_at_mut(1);
                let (cur, other): (&mut [[f32; 3]], &[[f32; 3]]) = if parity == 0 {
                    (&mut even_slice[0], &odd_slice[0])
                } else {
                    (&mut odd_slice[0], &even_slice[0])
                };

                cur.par_chunks_mut(half_w).enumerate().for_each(|(y, row)| {
                    let yi = y as i64;
                    let x_off = (y + parity) & 1;
                    for (sx, dst) in row.iter_mut().enumerate() {
                        let x = (sx << 1) + x_off;
                        let xi = x as i64;
                        let p = y * wu + x;
                        let mut n_sum = [0.0f32; 3];

                        for (nx, ny) in [
                            neighbor_xy(xi - 1, yi, w, h, axis),
                            neighbor_xy(xi + 1, yi, w, h, axis),
                            neighbor_xy(xi, yi - 1, w, h, axis),
                            neighbor_xy(xi, yi + 1, w, h, axis),
                        ]
                        .into_iter()
                        .flatten()
                        {
                            let q = other[ny * half_w + (nx >> 1)];
                            n_sum[0] += q[0];
                            n_sum[1] += q[1];
                            n_sum[2] += q[2];
                        }

                        let inv_denom = 1.0 / (deg[p] + lambda);
                        let d_p = div[p];
                        let u0_p = u0[p];
                        for c in 0..3 {
                            let gs = (n_sum[c] + d_p[c] + lambda * u0_p[c]) * inv_denom;
                            dst[c] += omega * (gs - dst[c]);
                        }
                    }
                });
            }
        }

        for y in 0..hu {
            let row = y * wu;
            let prow = y * half_w;
            for x in 0..wu {
                u_rgb[row + x] = u_par[(x + y) & 1][prow + (x >> 1)];
            }
        }
    } else {
        u_rgb.copy_from_slice(&u0);
        for _ in 0..iters {
            for parity in 0..2 {
                for y in 0..hu {
                    let mut x = (y + parity) & 1;
                    while x < wu {
                        let p = y * wu + x;
                        let mut n_sum = [0.0f32; 3];
                        for q in [
                            neighbor_idx(x as i64 - 1, y as i64, w, h, axis),
                            neighbor_idx(x as i64 + 1, y as i64, w, h, axis),
                            neighbor_idx(x as i64, y as i64 - 1, w, h, axis),
                            neighbor_idx(x as i64, y as i64 + 1, w, h, axis),
                        ]
                        .into_iter()
                        .flatten()
                        {
                            for c in 0..3 {
                                n_sum[c] += u_rgb[q][c];
                            }
                        }
                        let inv_denom = 1.0 / (deg[p] + lambda);
                        for c in 0..3 {
                            let gs = (n_sum[c] + div[p][c] + lambda * u0[p][c]) * inv_denom;
                            u_rgb[p][c] += omega * (gs - u_rgb[p][c]);
                        }
                        x += 2;
                    }
                }
            }
        }
    }

    // Clamp RGB strictly AFTER SOR convergence; alpha remains untouched.
    let pixels: Vec<[f32; 4]> = u_rgb
        .into_par_iter()
        .zip(alpha.into_par_iter())
        .map(|(rgb, a)| {
            [
                rgb[0].clamp(0.0, 1.0),
                rgb[1].clamp(0.0, 1.0),
                rgb[2].clamp(0.0, 1.0),
                a,
            ]
        })
        .collect();

    ImageF32 {
        width: w,
        height: h,
        pixels,
    }
}

/// Dirichlet Poisson solver: locks all pixels where `masked[p] == false` untouched,
/// and smoothly fuses the RGB gradients of `patch_lin` inside `masked[p] == true` onto the boundary.
/// Alpha is preserved without SOR ringing, and RGB is clamped only after convergence.
pub(crate) fn poisson_dirichlet_masked(
    base_lin: &ImageF32,
    patch_lin: &ImageF32,
    masked: &[bool],
    axis: TileAxis,
    iters: usize,
) -> ImageF32 {
    let w = base_lin.width;
    let h = base_lin.height;
    let wu = w as usize;
    let hu = h as usize;
    let n = wu * hu;

    let mut u_rgb: Vec<[f32; 3]> = base_lin
        .pixels
        .iter()
        .map(|p| [p[0], p[1], p[2]])
        .collect();
    let mut alpha: Vec<f32> = base_lin.pixels.iter().map(|p| p[3].clamp(0.0, 1.0)).collect();

    let mut red_coords = Vec::new();
    let mut black_coords = Vec::new();
    for y in 0..hu {
        for x in 0..wu {
            let p = y * wu + x;
            if masked[p] {
                let px = patch_lin.pixels[p];
                u_rgb[p] = [px[0], px[1], px[2]];
                alpha[p] = px[3].clamp(0.0, 1.0);
                if ((x + y) & 1) == 0 {
                    red_coords.push((x, y, p));
                } else {
                    black_coords.push((x, y, p));
                }
            }
        }
    }

    // Target RGB divergence strictly inside masked pixels from `patch_lin`.
    let mut div = vec![[0.0f32; 3]; n];
    let mut inv_deg = vec![1.0f32; n];
    for &(x, y, p) in red_coords.iter().chain(black_coords.iter()) {
        let mut acc = [0.0f32; 3];
        let mut d = 0.0f32;
        for q in [
            neighbor_idx(x as i64 - 1, y as i64, w, h, axis),
            neighbor_idx(x as i64 + 1, y as i64, w, h, axis),
            neighbor_idx(x as i64, y as i64 - 1, w, h, axis),
            neighbor_idx(x as i64, y as i64 + 1, w, h, axis),
        ]
        .into_iter()
        .flatten()
        {
            d += 1.0;
            for c in 0..3 {
                acc[c] += patch_lin.pixels[p][c] - patch_lin.pixels[q][c];
            }
        }
        div[p] = acc;
        inv_deg[p] = 1.0 / d.max(1.0);
    }

    let omega = 1.78f32;
    let mut red_next = vec![[0.0f32; 3]; red_coords.len()];
    let mut black_next = vec![[0.0f32; 3]; black_coords.len()];

    for _ in 0..iters {
        // Parallel red sweep
        red_next
            .par_iter_mut()
            .zip(red_coords.par_iter())
            .for_each(|(dst, &(x, y, p))| {
                let mut n_sum = [0.0f32; 3];
                for q in [
                    neighbor_idx(x as i64 - 1, y as i64, w, h, axis),
                    neighbor_idx(x as i64 + 1, y as i64, w, h, axis),
                    neighbor_idx(x as i64, y as i64 - 1, w, h, axis),
                    neighbor_idx(x as i64, y as i64 + 1, w, h, axis),
                ]
                .into_iter()
                .flatten()
                {
                    let uq = u_rgb[q];
                    n_sum[0] += uq[0];
                    n_sum[1] += uq[1];
                    n_sum[2] += uq[2];
                }
                let inv_d = inv_deg[p];
                let up = u_rgb[p];
                let dp = div[p];
                *dst = [
                    up[0] + omega * ((n_sum[0] + dp[0]) * inv_d - up[0]),
                    up[1] + omega * ((n_sum[1] + dp[1]) * inv_d - up[1]),
                    up[2] + omega * ((n_sum[2] + dp[2]) * inv_d - up[2]),
                ];
            });
        for (&(_, _, p), &val) in red_coords.iter().zip(red_next.iter()) {
            u_rgb[p] = val;
        }

        // Parallel black sweep
        black_next
            .par_iter_mut()
            .zip(black_coords.par_iter())
            .for_each(|(dst, &(x, y, p))| {
                let mut n_sum = [0.0f32; 3];
                for q in [
                    neighbor_idx(x as i64 - 1, y as i64, w, h, axis),
                    neighbor_idx(x as i64 + 1, y as i64, w, h, axis),
                    neighbor_idx(x as i64, y as i64 - 1, w, h, axis),
                    neighbor_idx(x as i64, y as i64 + 1, w, h, axis),
                ]
                .into_iter()
                .flatten()
                {
                    let uq = u_rgb[q];
                    n_sum[0] += uq[0];
                    n_sum[1] += uq[1];
                    n_sum[2] += uq[2];
                }
                let inv_d = inv_deg[p];
                let up = u_rgb[p];
                let dp = div[p];
                *dst = [
                    up[0] + omega * ((n_sum[0] + dp[0]) * inv_d - up[0]),
                    up[1] + omega * ((n_sum[1] + dp[1]) * inv_d - up[1]),
                    up[2] + omega * ((n_sum[2] + dp[2]) * inv_d - up[2]),
                ];
            });
        for (&(_, _, p), &val) in black_coords.iter().zip(black_next.iter()) {
            u_rgb[p] = val;
        }
    }

    let pixels: Vec<[f32; 4]> = u_rgb
        .into_par_iter()
        .zip(alpha.into_par_iter())
        .map(|(rgb, a)| {
            [
                rgb[0].clamp(0.0, 1.0),
                rgb[1].clamp(0.0, 1.0),
                rgb[2].clamp(0.0, 1.0),
                a,
            ]
        })
        .collect();

    ImageF32 {
        width: w,
        height: h,
        pixels,
    }
}

#[inline]
fn neighbor_xy(x: i64, y: i64, w: u32, h: u32, axis: TileAxis) -> Option<(usize, usize)> {
    let nx = if x < 0 || x >= w as i64 {
        if axis.wraps_x() {
            wrap_coord(x, w)
        } else {
            return None;
        }
    } else {
        x as u32
    };
    let ny = if y < 0 || y >= h as i64 {
        if axis.wraps_y() {
            wrap_coord(y, h)
        } else {
            return None;
        }
    } else {
        y as u32
    };
    Some((nx as usize, ny as usize))
}

#[inline]
fn neighbor_idx(x: i64, y: i64, w: u32, h: u32, axis: TileAxis) -> Option<usize> {
    neighbor_xy(x, y, w, h, axis).map(|(nx, ny)| ny * (w as usize) + nx)
}

fn to_lab_grid(img: &ImageF32) -> Vec<[f32; 3]> {
    img.pixels
        .par_iter()
        .map(|p| srgb_to_lab([p[0], p[1], p[2]]))
        .collect()
}

fn luma_grad_grid(lab: &[[f32; 3]], w: usize, h: usize) -> Vec<[f32; 2]> {
    let mut grad = vec![[0.0f32; 2]; w * h];
    grad.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        let ym = clamp_coord(y as i64 - 1, h as u32) as usize;
        let yp = clamp_coord(y as i64 + 1, h as u32) as usize;
        for (x, dst) in row.iter_mut().enumerate() {
            let xm = clamp_coord(x as i64 - 1, w as u32) as usize;
            let xp = clamp_coord(x as i64 + 1, w as u32) as usize;
            let gx = 0.5 * (lab[y * w + xp][0] - lab[y * w + xm][0]);
            let gy = 0.5 * (lab[yp * w + x][0] - lab[ym * w + x][0]);
            *dst = [gx, gy];
        }
    });
    grad
}

fn transpose(img: &ImageF32) -> ImageF32 {
    let w = img.width as usize;
    let h = img.height as usize;
    let mut pixels = vec![[0.0f32; 4]; w * h];
    pixels.par_chunks_mut(h).enumerate().for_each(|(x, row)| {
        for (y, dst) in row.iter_mut().enumerate() {
            *dst = img.pixels[y * w + x];
        }
    });
    ImageF32 {
        width: img.height,
        height: img.width,
        pixels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quilt_cut_bounds_never_cross_s1_original_seam() {
        for w in [64usize, 128, 160, 512, 1024] {
            let split_lo = ((w as f32 * 0.42).round() as usize).clamp(2, w / 2);
            let split_hi = ((w as f32 * 0.58).round() as usize).clamp(split_lo, w - 2);
            for best_split in [split_lo, w / 2, split_hi] {
                let x_seam = w - best_split;
                for overlap in [0.10f32, 0.24, 0.36] {
                    let (ls, le, rs, re) = compute_cut_bounds(w, best_split, overlap);
                    assert!(ls <= le, "w={w} ls={ls} > le={le}");
                    assert!(rs <= re, "w={w} rs={rs} > re={re}");
                    assert!(
                        le <= x_seam - 2,
                        "left cut crossed s1 seam: w={w} best_split={best_split} x_seam={x_seam} le={le}"
                    );
                    assert!(
                        rs >= x_seam + 2,
                        "right cut crossed s1 seam: w={w} best_split={best_split} x_seam={x_seam} rs={rs}"
                    );
                }
            }
        }
    }

    #[test]
    fn poisson_blend_preserves_alpha_channel_untouched() {
        let w = 32u32;
        let h = 32u32;
        let s1 = ImageF32::new(w, h, [0.2, 0.3, 0.4, 0.75]).unwrap_or_else(|_| unreachable!());
        let s2 = ImageF32::new(w, h, [0.8, 0.7, 0.6, 0.75]).unwrap_or_else(|_| unreachable!());
        let mut use_s2 = vec![false; (w * h) as usize];
        for y in 0..h as usize {
            for x in 8..24 {
                use_s2[y * w as usize + x] = true;
            }
        }
        let out = poisson_blend_two_sources(&s1, &s2, &use_s2, TileAxis::Both, 60);
        for p in &out.pixels {
            assert!(
                (p[3] - 0.75).abs() < 1e-6,
                "alpha should remain untouched at 0.75, got {}",
                p[3]
            );
        }
    }
}
