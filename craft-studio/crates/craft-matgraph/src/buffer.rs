use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use craft_seamless::ImageF32;
use image::{GrayImage, ImageBuffer, Luma, RgbaImage};
use rayon::prelude::*;

use crate::error::{MatGraphError, Result};
use crate::math::{hash_u64, hash_to_f32, lerp, linear_to_srgb, srgb_to_linear, wrap_i32};

/// Single-channel 32-bit floating-point periodic Torus image buffer.
#[derive(Debug, Clone)]
pub struct GrayBuf {
    pub width: u32,
    pub height: u32,
    pub data: Vec<f32>,
}

impl GrayBuf {
    pub fn new(width: u32, height: u32, fill: f32) -> Self {
        Self {
            width,
            height,
            data: vec![fill; (width as usize) * (height as usize)],
        }
    }

    pub fn from_fn<F>(width: u32, height: u32, f: F) -> Self
    where
        F: Fn(u32, u32, f32, f32) -> f32 + Sync,
    {
        let inv_w = 1.0 / width as f32;
        let inv_h = 1.0 / height as f32;
        let w = width as usize;
        let mut data = vec![0.0f32; w * (height as usize)];
        data.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
            let v = (y as f32 + 0.5) * inv_h;
            for (x, dst) in row.iter_mut().enumerate() {
                let u = (x as f32 + 0.5) * inv_w;
                *dst = f(x as u32, y as u32, u, v);
            }
        });
        Self {
            width,
            height,
            data,
        }
    }

    #[inline]
    pub fn idx(&self, x: u32, y: u32) -> usize {
        (y as usize) * (self.width as usize) + (x as usize)
    }

    #[inline]
    pub fn get_wrap(&self, x: i32, y: i32) -> f32 {
        let wx = wrap_i32(x, self.width);
        let wy = wrap_i32(y, self.height);
        self.data[self.idx(wx, wy)]
    }

    /// Exact periodic Torus bilinear sampling at normalized UV `(u, v)`.
    #[inline]
    pub fn sample_uv(&self, u: f32, v: f32) -> f32 {
        let fx = u.rem_euclid(1.0) * (self.width as f32) - 0.5;
        let fy = v.rem_euclid(1.0) * (self.height as f32) - 0.5;
        let x0 = fx.floor() as i32;
        let y0 = fy.floor() as i32;
        let tx = fx - x0 as f32;
        let ty = fy - y0 as f32;

        let p00 = self.get_wrap(x0, y0);
        let p10 = self.get_wrap(x0 + 1, y0);
        let p01 = self.get_wrap(x0, y0 + 1);
        let p11 = self.get_wrap(x0 + 1, y0 + 1);

        let top = lerp(p00, p10, tx);
        let bot = lerp(p01, p11, tx);
        lerp(top, bot, ty)
    }

    pub fn to_color(&self) -> ColorBuf {
        let data = self
            .data
            .par_iter()
            .map(|&v| [v, v, v, 1.0])
            .collect::<Vec<_>>();
        ColorBuf {
            width: self.width,
            height: self.height,
            data,
        }
    }

    pub fn to_image_f32(&self) -> Result<ImageF32> {
        let pixels = self.data.iter().map(|&v| {
            let c = v.clamp(0.0, 1.0);
            [c, c, c, 1.0]
        });
        Ok(ImageF32::from_pixels(
            self.width,
            self.height,
            pixels.collect(),
        )?)
    }

    pub fn byte_size(&self) -> usize {
        self.data.len() * std::mem::size_of::<f32>()
    }

    pub fn save_png(&self, path: impl AsRef<Path>) -> Result<()> {
        let mut raw = Vec::with_capacity(self.data.len());
        for &v in &self.data {
            raw.push((v.clamp(0.0, 1.0) * 255.0).round() as u8);
        }
        let img = GrayImage::from_raw(self.width, self.height, raw).ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "GrayBuf data length does not match dimensions",
            )
        })?;
        img.save(path)?;
        Ok(())
    }

    /// Save as lossless 16-bit grayscale PNG (`L16`) to preserve micro-relief without 8-bit terracing.
    pub fn save_png_16(&self, path: impl AsRef<Path>) -> Result<()> {
        let mut raw: Vec<u16> = Vec::with_capacity(self.data.len());
        for &v in &self.data {
            raw.push((v.clamp(0.0, 1.0) * 65535.0).round() as u16);
        }
        let img: ImageBuffer<Luma<u16>, Vec<u16>> =
            ImageBuffer::from_raw(self.width, self.height, raw).ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "GrayBuf data length does not match dimensions",
                )
            })?;
        img.save(path)?;
        Ok(())
    }
}

/// 4-channel RGBA 32-bit floating-point periodic Torus image buffer (sRGB `[0..1]` for color,
/// or encoded `[0..1]` tangent-space vectors for normal maps).
#[derive(Debug, Clone)]
pub struct ColorBuf {
    pub width: u32,
    pub height: u32,
    pub data: Vec<[f32; 4]>,
}

impl ColorBuf {
    pub fn new(width: u32, height: u32, fill: [f32; 4]) -> Self {
        Self {
            width,
            height,
            data: vec![fill; (width as usize) * (height as usize)],
        }
    }

    pub fn from_fn<F>(width: u32, height: u32, f: F) -> Self
    where
        F: Fn(u32, u32, f32, f32) -> [f32; 4] + Sync,
    {
        let inv_w = 1.0 / width as f32;
        let inv_h = 1.0 / height as f32;
        let w = width as usize;
        let mut data = vec![[0.0f32; 4]; w * (height as usize)];
        data.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
            let v = (y as f32 + 0.5) * inv_h;
            for (x, dst) in row.iter_mut().enumerate() {
                let u = (x as f32 + 0.5) * inv_w;
                *dst = f(x as u32, y as u32, u, v);
            }
        });
        Self {
            width,
            height,
            data,
        }
    }

    #[inline]
    pub fn idx(&self, x: u32, y: u32) -> usize {
        (y as usize) * (self.width as usize) + (x as usize)
    }

    #[inline]
    pub fn get_wrap(&self, x: i32, y: i32) -> [f32; 4] {
        let wx = wrap_i32(x, self.width);
        let wy = wrap_i32(y, self.height);
        self.data[self.idx(wx, wy)]
    }

    /// Exact periodic Torus bilinear sampling at normalized UV `(u, v)`.
    #[inline]
    pub fn sample_uv(&self, u: f32, v: f32) -> [f32; 4] {
        let fx = u.rem_euclid(1.0) * (self.width as f32) - 0.5;
        let fy = v.rem_euclid(1.0) * (self.height as f32) - 0.5;
        let x0 = fx.floor() as i32;
        let y0 = fy.floor() as i32;
        let tx = fx - x0 as f32;
        let ty = fy - y0 as f32;

        let p00 = self.get_wrap(x0, y0);
        let p10 = self.get_wrap(x0 + 1, y0);
        let p01 = self.get_wrap(x0, y0 + 1);
        let p11 = self.get_wrap(x0 + 1, y0 + 1);

        let mut out = [0.0f32; 4];
        for c in 0..4 {
            let top = lerp(p00[c], p10[c], tx);
            let bot = lerp(p01[c], p11[c], tx);
            out[c] = lerp(top, bot, ty);
        }
        out
    }

    /// Convert sRGB RGBA buffer to perceptual grayscale via linear-space Rec.709 luminance
    /// (`linear_to_srgb(0.2126 * lin(R) + 0.7152 * lin(G) + 0.0722 * lin(B))`).
    pub fn to_gray(&self) -> GrayBuf {
        let data = self
            .data
            .par_iter()
            .map(|p| {
                let lin_y = 0.2126 * srgb_to_linear(p[0])
                    + 0.7152 * srgb_to_linear(p[1])
                    + 0.0722 * srgb_to_linear(p[2]);
                linear_to_srgb(lin_y)
            })
            .collect::<Vec<_>>();
        GrayBuf {
            width: self.width,
            height: self.height,
            data,
        }
    }

    pub fn to_image_f32(&self) -> Result<ImageF32> {
        let pixels = self
            .data
            .iter()
            .map(|p| {
                [
                    p[0].clamp(0.0, 1.0),
                    p[1].clamp(0.0, 1.0),
                    p[2].clamp(0.0, 1.0),
                    p[3].clamp(0.0, 1.0),
                ]
            })
            .collect();
        Ok(ImageF32::from_pixels(self.width, self.height, pixels)?)
    }

    pub fn load_resized(path: impl AsRef<Path>, width: u32, height: u32) -> Result<Self> {
        let dyn_img = image::open(path)?;
        let rgba = dyn_img.to_rgba8();
        let (sw, sh) = rgba.dimensions();
        let mut raw = Vec::with_capacity((sw as usize) * (sh as usize));
        for p in rgba.pixels() {
            raw.push([
                p.0[0] as f32 / 255.0,
                p.0[1] as f32 / 255.0,
                p.0[2] as f32 / 255.0,
                p.0[3] as f32 / 255.0,
            ]);
        }
        let src = Self {
            width: sw,
            height: sh,
            data: raw,
        };
        if sw == width && sh == height {
            return Ok(src);
        }
        Ok(Self::from_fn(width, height, |_, _, u, v| {
            src.sample_uv(u, v)
        }))
    }

    pub fn byte_size(&self) -> usize {
        self.data.len() * std::mem::size_of::<[f32; 4]>()
    }

    pub fn save_png(&self, path: impl AsRef<Path>) -> Result<()> {
        let mut raw = Vec::with_capacity(self.data.len() * 4);
        for p in &self.data {
            raw.push((p[0].clamp(0.0, 1.0) * 255.0).round() as u8);
            raw.push((p[1].clamp(0.0, 1.0) * 255.0).round() as u8);
            raw.push((p[2].clamp(0.0, 1.0) * 255.0).round() as u8);
            raw.push((p[3].clamp(0.0, 1.0) * 255.0).round() as u8);
        }
        let img = RgbaImage::from_raw(self.width, self.height, raw).ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "ColorBuf data length does not match dimensions",
            )
        })?;
        img.save(path)?;
        Ok(())
    }
}

/// Reserved `tile_id` sentinel representing non-tile background.
pub const EMPTY_TILE_ID: u32 = u32::MAX;

/// Exact per-pixel tile topology and unwrapped tile-local coordinates produced by
/// [`crate::NodeOp::TileContactLayout`].
///
/// Sampled strictly via nearest-neighbor (never bilinearly interpolated) so integer tile IDs
/// and local coordinates never smear across shared masonry seams.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TileLayoutSample {
    /// Stable integer tile ID `wy * count_x + wx` (`EMPTY_TILE_ID` for background).
    pub tile_id: u32,
    /// Wrapped grid indices `(col, row)` in `0..count_x`, `0..count_y`.
    pub grid_x: u16,
    pub grid_y: u16,
    /// Unwrapped tile-local coordinates in nominal tile-cell units `[-0.5, 0.5]^2`
    /// (after shared-edge periodic displacement; nominal shared seams sit at `±0.5`).
    pub local_x: f32,
    pub local_y: f32,
    /// Signed inward distance from THIS tile's effective retreated edge in tile-cell units
    /// (`> 0` inside stone face, `<= 0` inside tight contact joint / collision pocket).
    pub dist_to_edge: f32,
    /// Unsigned inward distance to the nominal shared boundary BEFORE local contact retreat (`>= 0`).
    pub nominal_dist: f32,
}

impl Default for TileLayoutSample {
    fn default() -> Self {
        Self {
            tile_id: EMPTY_TILE_ID,
            grid_x: 0,
            grid_y: 0,
            local_x: 0.0,
            local_y: 0.0,
            dist_to_edge: -1.0,
            nominal_dist: 0.0,
        }
    }
}

/// Lossless periodic Torus masonry topology buffer carrying exact integer tile IDs and
/// unwrapped tile-local coordinates for downstream geometry operators (`PlanarChiselBevel`,
/// `EdgeSeededFracture`, etc.).
#[derive(Debug, Clone)]
pub struct TileLayoutBuf {
    pub width: u32,
    pub height: u32,
    pub count_x: u32,
    pub count_y: u32,
    pub offset_stagger: f32,
    pub offset_x: f32,
    pub offset_y: f32,
    pub seed: u64,
    pub data: Vec<TileLayoutSample>,
}

impl TileLayoutBuf {
    #[inline]
    pub fn idx(&self, x: u32, y: u32) -> usize {
        (y as usize) * (self.width as usize) + (x as usize)
    }

    #[inline]
    pub fn get_wrap(&self, x: i32, y: i32) -> TileLayoutSample {
        let wx = wrap_i32(x, self.width);
        let wy = wrap_i32(y, self.height);
        self.data[self.idx(wx, wy)]
    }

    /// Strict nearest-neighbor periodic Torus lookup (preserves exact integer `tile_id`).
    #[inline]
    pub fn sample_nearest_uv(&self, u: f32, v: f32) -> TileLayoutSample {
        let x = (u.rem_euclid(1.0) * (self.width as f32)).floor() as i32;
        let y = (v.rem_euclid(1.0) * (self.height as f32)).floor() as i32;
        self.get_wrap(x, y)
    }

    pub fn byte_size(&self) -> usize {
        self.data.len() * std::mem::size_of::<TileLayoutSample>()
    }

    /// Deterministic grayscale visualization of integer tile IDs (for thumbnails / fallback display).
    pub fn to_random_gray(&self) -> GrayBuf {
        let seed_vis = hash_u64(self.seed ^ 0x5A3C_91D7_E241_08B5);
        let data = self
            .data
            .par_iter()
            .map(|s| {
                if s.tile_id == EMPTY_TILE_ID {
                    0.0
                } else {
                    0.08 + 0.84 * hash_to_f32(hash_u64(u64::from(s.tile_id) ^ seed_vis))
                }
            })
            .collect();
        GrayBuf {
            width: self.width,
            height: self.height,
            data,
        }
    }
}

/// Polymorphic value flowing along DAG edges with automatic Gray ↔ Color promotion
/// and lossless structured [`TileLayoutBuf`] topology transport.
#[derive(Debug, Clone)]
pub enum Value {
    Gray(Arc<GrayBuf>),
    Color(Arc<ColorBuf>),
    Layout(Arc<TileLayoutBuf>),
}

impl Value {
    pub fn gray(buf: GrayBuf) -> Self {
        Self::Gray(Arc::new(buf))
    }

    pub fn color(buf: ColorBuf) -> Self {
        Self::Color(Arc::new(buf))
    }

    pub fn layout(buf: TileLayoutBuf) -> Self {
        Self::Layout(Arc::new(buf))
    }

    pub fn is_color(&self) -> bool {
        matches!(self, Self::Color(_))
    }

    pub fn is_layout(&self) -> bool {
        matches!(self, Self::Layout(_))
    }

    pub fn as_layout(&self) -> Option<Arc<TileLayoutBuf>> {
        match self {
            Self::Layout(l) => Some(Arc::clone(l)),
            _ => None,
        }
    }

    pub fn as_gray(&self) -> Arc<GrayBuf> {
        match self {
            Self::Gray(g) => Arc::clone(g),
            Self::Color(c) => Arc::new(c.to_gray()),
            Self::Layout(l) => Arc::new(l.to_random_gray()),
        }
    }

    pub fn as_color(&self) -> Arc<ColorBuf> {
        match self {
            Self::Color(c) => Arc::clone(c),
            Self::Gray(g) => Arc::new(g.to_color()),
            Self::Layout(l) => Arc::new(l.to_random_gray().to_color()),
        }
    }

    pub fn dimensions(&self) -> (u32, u32) {
        match self {
            Self::Gray(g) => (g.width, g.height),
            Self::Color(c) => (c.width, c.height),
            Self::Layout(l) => (l.width, l.height),
        }
    }

    pub fn byte_size(&self) -> usize {
        match self {
            Self::Gray(g) => g.byte_size(),
            Self::Color(c) => c.byte_size(),
            Self::Layout(l) => l.byte_size(),
        }
    }
}

/// Output bundle for a single evaluated node (supports single-port and multi-port nodes).
#[derive(Debug, Clone)]
pub struct NodeOutput {
    pub default_port: String,
    pub ports: BTreeMap<String, Value>,
}

impl NodeOutput {
    pub fn byte_size(&self) -> usize {
        self.ports
            .values()
            .map(Value::byte_size)
            .fold(0usize, usize::saturating_add)
    }
    pub fn single(value: Value) -> Self {
        let mut ports = BTreeMap::new();
        ports.insert("out".to_string(), value);
        Self {
            default_port: "out".to_string(),
            ports,
        }
    }

    pub fn multi(default_port: impl Into<String>, ports: BTreeMap<String, Value>) -> Self {
        Self {
            default_port: default_port.into(),
            ports,
        }
    }

    pub fn resolve(&self, node_id: &str, port: Option<&str>) -> Result<&Value> {
        let key = port.unwrap_or(&self.default_port);
        self.ports.get(key).ok_or_else(|| MatGraphError::UnknownPort {
            node: node_id.to_string(),
            port: key.to_string(),
        })
    }
}
