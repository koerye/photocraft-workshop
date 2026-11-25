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

/// Fixes left-right wrap seam (`x=0 <-> x=W-1`) by combining:
/// - `S1`: image shifted by `(W/2, 0)` (continuous across outer borders, seam at `x = W/2`)
/// - `S2`: unshifted image (continuous across center `x = W/2`, seam at outer borders)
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

    let lab1 = to_lab_grid(&s1);
    let lab2 = to_lab_grid(&s2);
    let grad1 = luma_grad_grid(&lab1, w, h);
    let grad2 = luma_grad_grid(&lab2, w, h);

    // Per-pixel mismatch energy combining Lab color difference and gradient difference.
    let mut energy = vec![0.0f32; w * h];
    for i in 0..(w * h) {
        let de = lab_delta_e(lab1[i], lab2[i]);
        let gdx = grad1[i][0] - grad2[i][0];
        let gdy = grad1[i][1] - grad2[i][1];
        let gd = (gdx * gdx + gdy * gdy).sqrt();
        energy[i] = de * de + 0.35 * gd * gd;
    }

    let half_band = ((w as f32 * overlap * 0.5).round() as usize).clamp(3, w / 5);
    let q1 = w / 4;
    let q3 = (3 * w) / 4;

    let left_start = q1.saturating_sub(half_band).max(2);
    let left_end = (q1 + half_band).min(w / 2 - 2).max(left_start + 1);

    let right_start = q3.saturating_sub(half_band).max(w / 2 + 2);
    let right_end = (q3 + half_band).min(w.saturating_sub(3)).max(right_start + 1);

    let cut_l = find_min_cut_vertical(&energy, w, h, left_start, left_end, periodic_y);
    let cut_r = find_min_cut_vertical(&energy, w, h, right_start, right_end, periodic_y);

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
    let strip_w = x_max - x_min + 1;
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
/// averages cross-cut gradients to erase brightness/color steps seamlessly, and uses a subtle
/// Tikhonov fidelity anchor (`lambda`) so global tone stays locked to the original texture.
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

    let mut u = vec![[0.0f32; 4]; n];
    for i in 0..n {
        u[i] = if use_s2[i] {
            s2.pixels[i]
        } else {
            s1.pixels[i]
        };
    }

    // Precompute target divergence: div(G)_p = sum_{q in N4(p)} G_{p -> q}
    // where G_{p -> q} = src(p) - src(q) when p,q share a source, and 0.5*((s1_p-s1_q)+(s2_p-s2_q)) across a cut.
    let mut div = vec![[0.0f32; 4]; n];
    let mut deg = vec![0.0f32; n];

    for y in 0..h {
        for x in 0..w {
            let p = (y as usize) * wu + (x as usize);
            let mut acc = [0.0f32; 4];
            let mut d = 0.0f32;

            let neighbors = [
                neighbor_idx(x as i64 - 1, y as i64, w, h, axis),
                neighbor_idx(x as i64 + 1, y as i64, w, h, axis),
                neighbor_idx(x as i64, y as i64 - 1, w, h, axis),
                neighbor_idx(x as i64, y as i64 + 1, w, h, axis),
            ];

            for q in neighbors.into_iter().flatten() {
                d += 1.0;
                if use_s2[p] == use_s2[q] {
                    let src = if use_s2[p] { &s2.pixels } else { &s1.pixels };
                    for c in 0..4 {
                        acc[c] += src[p][c] - src[q][c];
                    }
                } else {
                    for c in 0..4 {
                        let g1 = s1.pixels[p][c] - s1.pixels[q][c];
                        let g2 = s2.pixels[p][c] - s2.pixels[q][c];
                        acc[c] += 0.5 * (g1 + g2);
                    }
                }
            }
            div[p] = acc;
            deg[p] = d;
        }
    }

    // Weak data fidelity keeps global exposure/hue anchored while letting cuts smooth completely.
    let lambda = 0.0025f32;
    let omega = 1.78f32;
    let u0 = u.clone();

    // Red-Black SOR iterations
    for _ in 0..iters {
        for parity in 0..2 {
            for y in 0..hu {
                let x_start = (y + parity) & 1;
                let mut x = x_start;
                while x < wu {
                    let p = y * wu + x;
                    let mut n_sum = [0.0f32; 4];
                    if let Some(q) = neighbor_idx(x as i64 - 1, y as i64, w, h, axis) {
                        for c in 0..4 {
                            n_sum[c] += u[q][c];
                        }
                    }
                    if let Some(q) = neighbor_idx(x as i64 + 1, y as i64, w, h, axis) {
                        for c in 0..4 {
                            n_sum[c] += u[q][c];
                        }
                    }
                    if let Some(q) = neighbor_idx(x as i64, y as i64 - 1, w, h, axis) {
                        for c in 0..4 {
                            n_sum[c] += u[q][c];
                        }
                    }
                    if let Some(q) = neighbor_idx(x as i64, y as i64 + 1, w, h, axis) {
                        for c in 0..4 {
                            n_sum[c] += u[q][c];
                        }
                    }

                    let denom = deg[p] + lambda;
                    for c in 0..4 {
                        let gs = (n_sum[c] + div[p][c] + lambda * u0[p][c]) / denom;
                        u[p][c] = (u[p][c] + omega * (gs - u[p][c])).clamp(0.0, 1.0);
                    }
                    x += 2;
                }
            }
        }
    }

    ImageF32 {
        width: w,
        height: h,
        pixels: u,
    }
}

/// Dirichlet Poisson solver: locks all pixels where `masked[p] == false` untouched,
/// and smoothly fuses the gradients of `patch_src` inside `masked[p] == true` onto the boundary.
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

    let mut u = base_lin.pixels.clone();
    let mut masked_coords = Vec::new();
    for y in 0..hu {
        for x in 0..wu {
            let p = y * wu + x;
            if masked[p] {
                u[p] = patch_lin.pixels[p];
                masked_coords.push((x, y, p));
            }
        }
    }

    // Target divergence strictly inside masked pixels from `patch_lin`.
    let mut div = vec![[0.0f32; 4]; n];
    let mut deg = vec![0.0f32; n];
    for &(x, y, p) in &masked_coords {
        let mut acc = [0.0f32; 4];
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
            for c in 0..4 {
                acc[c] += patch_lin.pixels[p][c] - patch_lin.pixels[q][c];
            }
        }
        div[p] = acc;
        deg[p] = d;
    }

    let omega = 1.78f32;
    for _ in 0..iters {
        for parity in 0..2 {
            for &(x, y, p) in &masked_coords {
                if ((x + y) & 1) != parity {
                    continue;
                }
                let mut n_sum = [0.0f32; 4];
                for q in [
                    neighbor_idx(x as i64 - 1, y as i64, w, h, axis),
                    neighbor_idx(x as i64 + 1, y as i64, w, h, axis),
                    neighbor_idx(x as i64, y as i64 - 1, w, h, axis),
                    neighbor_idx(x as i64, y as i64 + 1, w, h, axis),
                ]
                .into_iter()
                .flatten()
                {
                    for c in 0..4 {
                        n_sum[c] += u[q][c];
                    }
                }
                let inv_d = 1.0 / deg[p].max(1.0);
                for c in 0..4 {
                    let gs = (n_sum[c] + div[p][c]) * inv_d;
                    u[p][c] = (u[p][c] + omega * (gs - u[p][c])).clamp(0.0, 1.0);
                }
            }
        }
    }

    ImageF32 {
        width: w,
        height: h,
        pixels: u,
    }
}

#[inline]
fn neighbor_idx(x: i64, y: i64, w: u32, h: u32, axis: TileAxis) -> Option<usize> {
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
    Some((ny as usize) * (w as usize) + (nx as usize))
}

fn to_lab_grid(img: &ImageF32) -> Vec<[f32; 3]> {
    img.pixels
        .iter()
        .map(|p| srgb_to_lab([p[0], p[1], p[2]]))
        .collect()
}

fn luma_grad_grid(lab: &[[f32; 3]], w: usize, h: usize) -> Vec<[f32; 2]> {
    let mut grad = vec![[0.0f32; 2]; w * h];
    for y in 0..h {
        let ym = clamp_coord(y as i64 - 1, h as u32) as usize;
        let yp = clamp_coord(y as i64 + 1, h as u32) as usize;
        for x in 0..w {
            let xm = clamp_coord(x as i64 - 1, w as u32) as usize;
            let xp = clamp_coord(x as i64 + 1, w as u32) as usize;
            let gx = 0.5 * (lab[y * w + xp][0] - lab[y * w + xm][0]);
            let gy = 0.5 * (lab[yp * w + x][0] - lab[ym * w + x][0]);
            grad[y * w + x] = [gx, gy];
        }
    }
    grad
}

fn transpose(img: &ImageF32) -> ImageF32 {
    let w = img.width as usize;
    let h = img.height as usize;
    let mut pixels = vec![[0.0f32; 4]; w * h];
    for y in 0..h {
        for x in 0..w {
            pixels[x * h + y] = img.pixels[y * w + x];
        }
    }
    ImageF32 {
        width: img.height,
        height: img.width,
        pixels,
    }
}
