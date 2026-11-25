use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Errors produced by `craft-seamless`.
#[derive(Debug, Error)]
pub enum SeamlessError {
    #[error("invalid image dimensions {width}x{height} (must be at least 4x4)")]
    InvalidDimensions { width: u32, height: u32 },
    #[error("pixel buffer length {actual} does not match expected {expected}")]
    BufferLengthMismatch { expected: usize, actual: usize },
    #[error("invalid parameter `{name}`: {reason}")]
    InvalidParameter { name: &'static str, reason: String },
    #[cfg(feature = "io")]
    #[error("image I/O error: {0}")]
    Io(#[from] image::ImageError),
}

pub type Result<T> = std::result::Result<T, SeamlessError>;

/// Which axes are required to tile seamlessly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TileAxis {
    /// Four-way seamless (horizontal + vertical, torus topology).
    #[default]
    Both,
    /// Seamless left-to-right only (e.g. horizontal bars, wall trims, roads).
    Horizontal,
    /// Seamless top-to-bottom only (e.g. vertical trims, waterfalls).
    Vertical,
}

impl TileAxis {
    #[inline]
    pub const fn wraps_x(self) -> bool {
        matches!(self, Self::Both | Self::Horizontal)
    }

    #[inline]
    pub const fn wraps_y(self) -> bool {
        matches!(self, Self::Both | Self::Vertical)
    }
}

/// Normalized sRGB `[0.0, 1.0]` RGBA floating-point image buffer.
#[derive(Debug, Clone)]
pub struct ImageF32 {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<[f32; 4]>,
}

impl ImageF32 {
    pub fn new(width: u32, height: u32, fill: [f32; 4]) -> Result<Self> {
        if width < 4 || height < 4 {
            return Err(SeamlessError::InvalidDimensions { width, height });
        }
        let len = (width as usize)
            .checked_mul(height as usize)
            .ok_or(SeamlessError::InvalidDimensions { width, height })?;
        Ok(Self {
            width,
            height,
            pixels: vec![fill; len],
        })
    }

    pub fn from_pixels(width: u32, height: u32, pixels: Vec<[f32; 4]>) -> Result<Self> {
        if width < 4 || height < 4 {
            return Err(SeamlessError::InvalidDimensions { width, height });
        }
        let expected = (width as usize)
            .checked_mul(height as usize)
            .ok_or(SeamlessError::InvalidDimensions { width, height })?;
        if pixels.len() != expected {
            return Err(SeamlessError::BufferLengthMismatch {
                expected,
                actual: pixels.len(),
            });
        }
        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    /// Construct from interleaved `f32` RGBA slice (`width * height * 4`).
    pub fn from_rgba_f32_slice(width: u32, height: u32, data: &[f32]) -> Result<Self> {
        if width < 4 || height < 4 {
            return Err(SeamlessError::InvalidDimensions { width, height });
        }
        let expected_px = (width as usize)
            .checked_mul(height as usize)
            .ok_or(SeamlessError::InvalidDimensions { width, height })?;
        let expected = expected_px
            .checked_mul(4)
            .ok_or(SeamlessError::InvalidDimensions { width, height })?;
        if data.len() != expected {
            return Err(SeamlessError::BufferLengthMismatch {
                expected,
                actual: data.len(),
            });
        }
        let mut pixels = Vec::with_capacity(expected_px);
        let (chunks, _) = data.as_chunks::<4>();
        for &chunk in chunks {
            pixels.push(chunk);
        }
        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    /// Export to interleaved `f32` RGBA buffer (`width * height * 4`).
    pub fn to_rgba_f32_vec(&self) -> Vec<f32> {
        let mut out = Vec::with_capacity(self.pixels.len() * 4);
        for p in &self.pixels {
            out.extend_from_slice(p);
        }
        out
    }

    #[inline]
    pub fn idx(&self, x: u32, y: u32) -> usize {
        (y as usize) * (self.width as usize) + (x as usize)
    }

    #[inline]
    pub fn get(&self, x: u32, y: u32) -> [f32; 4] {
        let cx = x.min(self.width - 1);
        let cy = y.min(self.height - 1);
        self.pixels[self.idx(cx, cy)]
    }

    #[inline]
    pub fn set(&mut self, x: u32, y: u32, rgba: [f32; 4]) {
        if x < self.width && y < self.height {
            let i = self.idx(x, y);
            self.pixels[i] = rgba;
        }
    }

    #[inline]
    pub fn get_axis(&self, x: i64, y: i64, axis: TileAxis) -> [f32; 4] {
        let sx = if axis.wraps_x() {
            wrap_coord(x, self.width)
        } else {
            clamp_coord(x, self.width)
        };
        let sy = if axis.wraps_y() {
            wrap_coord(y, self.height)
        } else {
            clamp_coord(y, self.height)
        };
        self.pixels[self.idx(sx, sy)]
    }

    /// Shift the image with periodic wrapping on active axes (or both axes if `wrap_all = true`).
    pub fn offset_wrap(&self, dx: i64, dy: i64, axis: TileAxis) -> Self {
        let w = self.width;
        let h = self.height;
        let eff_dx = if axis.wraps_x() { dx } else { 0 };
        let eff_dy = if axis.wraps_y() { dy } else { 0 };
        let mut out = vec![[0.0; 4]; self.pixels.len()];
        for y in 0..h {
            let sy = wrap_coord(y as i64 - eff_dy, h);
            let row_dst = (y as usize) * (w as usize);
            let row_src = (sy as usize) * (w as usize);
            for x in 0..w {
                let sx = wrap_coord(x as i64 - eff_dx, w);
                out[row_dst + x as usize] = self.pixels[row_src + sx as usize];
            }
        }
        Self {
            width: w,
            height: h,
            pixels: out,
        }
    }

    /// Clamp all channels cleanly to `[0.0, 1.0]`.
    pub fn clamp_unit(&mut self) {
        for p in &mut self.pixels {
            for c in p.iter_mut() {
                if c.is_nan() {
                    *c = 0.0;
                } else {
                    *c = c.clamp(0.0, 1.0);
                }
            }
        }
    }

    /// Bilinear resize (used for thumbnail/diagnostic sheets and multi-scale analysis).
    pub fn resize_bilinear(&self, dst_w: u32, dst_h: u32, axis: TileAxis) -> Result<Self> {
        let mut out = Self::new(dst_w, dst_h, [0.0; 4])?;
        let sx_scale = self.width as f32 / dst_w as f32;
        let sy_scale = self.height as f32 / dst_h as f32;
        for y in 0..dst_h {
            let fy = (y as f32 + 0.5) * sy_scale - 0.5;
            let y0 = fy.floor() as i64;
            let ty = fy - y0 as f32;
            for x in 0..dst_w {
                let fx = (x as f32 + 0.5) * sx_scale - 0.5;
                let x0 = fx.floor() as i64;
                let tx = fx - x0 as f32;

                let p00 = self.get_axis(x0, y0, axis);
                let p10 = self.get_axis(x0 + 1, y0, axis);
                let p01 = self.get_axis(x0, y0 + 1, axis);
                let p11 = self.get_axis(x0 + 1, y0 + 1, axis);

                let mut px = [0.0f32; 4];
                for c in 0..4 {
                    let top = p00[c] + (p10[c] - p00[c]) * tx;
                    let bot = p01[c] + (p11[c] - p01[c]) * tx;
                    px[c] = (top + (bot - top) * ty).clamp(0.0, 1.0);
                }
                out.set(x, y, px);
            }
        }
        Ok(out)
    }

    #[cfg(feature = "io")]
    pub fn load_path(path: impl AsRef<std::path::Path>) -> Result<Self> {
        let dyn_img = image::open(path)?;
        let rgba = dyn_img.to_rgba8();
        let (width, height) = rgba.dimensions();
        let mut pixels = Vec::with_capacity((width as usize) * (height as usize));
        for p in rgba.pixels() {
            pixels.push([
                p.0[0] as f32 / 255.0,
                p.0[1] as f32 / 255.0,
                p.0[2] as f32 / 255.0,
                p.0[3] as f32 / 255.0,
            ]);
        }
        Self::from_pixels(width, height, pixels)
    }

    #[cfg(feature = "io")]
    pub fn save_path(&self, path: impl AsRef<std::path::Path>) -> Result<()> {
        let mut buf = image::RgbaImage::new(self.width, self.height);
        for (i, p) in self.pixels.iter().enumerate() {
            let x = (i % self.width as usize) as u32;
            let y = (i / self.width as usize) as u32;
            let r = (p[0].clamp(0.0, 1.0) * 255.0).round() as u8;
            let g = (p[1].clamp(0.0, 1.0) * 255.0).round() as u8;
            let b = (p[2].clamp(0.0, 1.0) * 255.0).round() as u8;
            let a = (p[3].clamp(0.0, 1.0) * 255.0).round() as u8;
            buf.put_pixel(x, y, image::Rgba([r, g, b, a]));
        }
        buf.save(path)?;
        Ok(())
    }
}

#[inline]
pub fn wrap_coord(v: i64, size: u32) -> u32 {
    v.rem_euclid(size as i64) as u32
}

#[inline]
pub fn clamp_coord(v: i64, size: u32) -> u32 {
    v.clamp(0, size.saturating_sub(1) as i64) as u32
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
    if c <= 0.0031308 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Convert sRGB `[0..1]` to perceptual CIE Lab (`L*` in `[0,100]`, `a*, b*` roughly `[-128,127]`).
#[inline]
pub fn srgb_to_lab(rgb: [f32; 3]) -> [f32; 3] {
    let r = srgb_to_linear(rgb[0]);
    let g = srgb_to_linear(rgb[1]);
    let b = srgb_to_linear(rgb[2]);

    // D65 reference white
    let x = (0.412_456_4 * r + 0.357_576_1 * g + 0.180_437_5 * b) / 0.950_47;
    let y = 0.212_672_9 * r + 0.715_152_2 * g + 0.072_175 * b;
    let z = (0.019_333_9 * r + 0.119_192 * g + 0.950_304_1 * b) / 1.088_83;

    let f = |t: f32| -> f32 {
        if t > 0.008856 {
            t.cbrt()
        } else {
            7.787 * t + 16.0 / 116.0
        }
    };

    let fx = f(x);
    let fy = f(y);
    let fz = f(z);

    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

/// Convert CIE Lab back to sRGB `[0..1]`.
#[inline]
pub fn lab_to_srgb(lab: [f32; 3]) -> [f32; 3] {
    let fy = (lab[0] + 16.0) / 116.0;
    let fx = lab[1] / 500.0 + fy;
    let fz = fy - lab[2] / 200.0;

    let finv = |t: f32| -> f32 {
        let t3 = t * t * t;
        if t3 > 0.008856 {
            t3
        } else {
            (t - 16.0 / 116.0) / 7.787
        }
    };

    let x = finv(fx) * 0.95047;
    let y = finv(fy);
    let z = finv(fz) * 1.08883;

    let r = 3.240_454_2 * x - 1.537_138_5 * y - 0.498_531_4 * z;
    let g = -0.969_266 * x + 1.876_010_8 * y + 0.041_556 * z;
    let b = 0.055_643_4 * x - 0.204_025_9 * y + 1.057_225_2 * z;

    [linear_to_srgb(r), linear_to_srgb(g), linear_to_srgb(b)]
}

#[inline]
pub fn lab_delta_e(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dl = a[0] - b[0];
    let da = a[1] - b[1];
    let db = a[2] - b[2];
    (dl * dl + da * da + db * db).sqrt()
}

#[inline]
pub fn luma(rgba: [f32; 4]) -> f32 {
    0.2126 * rgba[0] + 0.7152 * rgba[1] + 0.0722 * rgba[2]
}
