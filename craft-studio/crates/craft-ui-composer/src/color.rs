use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

use crate::error::{Result, UiComposerError};

/// sRGB 8-bit RGBA color with ergonomic `#RRGGBB` / `#RRGGBBAA` JSON serialization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const TRANSPARENT: Self = Self::rgba(0, 0, 0, 0);
    pub const WHITE: Self = Self::rgb(255, 255, 255);
    pub const BLACK: Self = Self::rgb(0, 0, 0);

    #[inline]
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    #[inline]
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// Construct from hex string `#RRGGBB` or `#RRGGBBAA` (leading `#` optional).
    pub fn from_hex(s: &str) -> Result<Self> {
        let hex = s.trim().strip_prefix('#').unwrap_or(s.trim());
        match hex.len() {
            6 => {
                let r = parse_hex_byte(&hex[0..2], s)?;
                let g = parse_hex_byte(&hex[2..4], s)?;
                let b = parse_hex_byte(&hex[4..6], s)?;
                Ok(Self::rgb(r, g, b))
            }
            8 => {
                let r = parse_hex_byte(&hex[0..2], s)?;
                let g = parse_hex_byte(&hex[2..4], s)?;
                let b = parse_hex_byte(&hex[4..6], s)?;
                let a = parse_hex_byte(&hex[6..8], s)?;
                Ok(Self::rgba(r, g, b, a))
            }
            _ => Err(UiComposerError::InvalidColor {
                input: s.to_owned(),
            }),
        }
    }

    /// Format as `#RRGGBB` (when opaque) or `#RRGGBBAA`.
    pub fn to_hex(self) -> String {
        if self.a == 255 {
            format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
        } else {
            format!(
                "#{:02X}{:02X}{:02X}{:02X}",
                self.r, self.g, self.b, self.a
            )
        }
    }

    #[inline]
    pub fn to_rgba_f32(self) -> [f32; 4] {
        [
            f32::from(self.r) / 255.0,
            f32::from(self.g) / 255.0,
            f32::from(self.b) / 255.0,
            f32::from(self.a) / 255.0,
        ]
    }

    #[inline]
    pub fn to_rgb_f32(self) -> [f32; 3] {
        [
            f32::from(self.r) / 255.0,
            f32::from(self.g) / 255.0,
            f32::from(self.b) / 255.0,
        ]
    }

    #[inline]
    pub fn from_rgba_f32(v: [f32; 4]) -> Self {
        Self {
            r: (v[0].clamp(0.0, 1.0) * 255.0).round() as u8,
            g: (v[1].clamp(0.0, 1.0) * 255.0).round() as u8,
            b: (v[2].clamp(0.0, 1.0) * 255.0).round() as u8,
            a: (v[3].clamp(0.0, 1.0) * 255.0).round() as u8,
        }
    }

    #[inline]
    pub fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    #[inline]
    pub fn with_alpha_f32(self, a: f32) -> Self {
        Self {
            a: (a.clamp(0.0, 1.0) * 255.0).round() as u8,
            ..self
        }
    }

    #[inline]
    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let a = self.to_rgba_f32();
        let b = other.to_rgba_f32();
        Self::from_rgba_f32([
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t,
            a[2] + (b[2] - a[2]) * t,
            a[3] + (b[3] - a[3]) * t,
        ])
    }

    #[inline]
    pub fn brighten(self, amount: f32) -> Self {
        let c = self.to_rgba_f32();
        let f = 1.0 + amount;
        Self::from_rgba_f32([
            (c[0] * f + amount * 0.12).clamp(0.0, 1.0),
            (c[1] * f + amount * 0.12).clamp(0.0, 1.0),
            (c[2] * f + amount * 0.12).clamp(0.0, 1.0),
            c[3],
        ])
    }

    #[inline]
    pub fn darken(self, factor: f32) -> Self {
        let s = (1.0 - factor).clamp(0.0, 1.0);
        let c = self.to_rgba_f32();
        Self::from_rgba_f32([c[0] * s, c[1] * s, c[2] * s, c[3]])
    }

    #[inline]
    pub fn desaturate(self, amount: f32) -> Self {
        let t = amount.clamp(0.0, 1.0);
        let c = self.to_rgba_f32();
        let luma = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        Self::from_rgba_f32([
            c[0] + (luma - c[0]) * t,
            c[1] + (luma - c[1]) * t,
            c[2] + (luma - c[2]) * t,
            c[3],
        ])
    }

    /// Composite `self` (foreground) over `bg` using straight alpha compositing.
    #[inline]
    pub fn over(self, bg: Self) -> Self {
        let fg = self.to_rgba_f32();
        let dst = bg.to_rgba_f32();
        let out_a = fg[3] + dst[3] * (1.0 - fg[3]);
        if out_a <= 1e-6 {
            return Self::TRANSPARENT;
        }
        let inv = 1.0 / out_a;
        Self::from_rgba_f32([
            (fg[0] * fg[3] + dst[0] * dst[3] * (1.0 - fg[3])) * inv,
            (fg[1] * fg[3] + dst[1] * dst[3] * (1.0 - fg[3])) * inv,
            (fg[2] * fg[3] + dst[2] * dst[3] * (1.0 - fg[3])) * inv,
            out_a,
        ])
    }

    /// WCAG 2.1 relative luminance in `[0.0, 1.0]`.
    #[inline]
    pub fn relative_luminance(self) -> f32 {
        let r = srgb_channel_to_linear(f32::from(self.r) / 255.0);
        let g = srgb_channel_to_linear(f32::from(self.g) / 255.0);
        let b = srgb_channel_to_linear(f32::from(self.b) / 255.0);
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }
}

/// Convert single sRGB channel `[0, 1]` to linear light `[0, 1]` per WCAG 2.1 / IEC 61966-2-1.
#[inline]
pub fn srgb_channel_to_linear(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Compute WCAG 2.1 contrast ratio between foreground and background colors in `[1.0, 21.0]`.
///
/// If `fg` is semi-transparent, it is composited over `bg` first so the ratio reflects
/// the actually rendered foreground luminance.
pub fn contrast_ratio(fg: Color, bg: Color) -> f32 {
    let effective_fg = if fg.a < 255 {
        fg.over(bg.with_alpha(255))
    } else {
        fg
    };
    let l1 = effective_fg.relative_luminance();
    let l2 = bg.relative_luminance();
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

fn parse_hex_byte(pair: &str, full: &str) -> Result<u8> {
    u8::from_str_radix(pair, 16).map_err(|_| UiComposerError::InvalidColor {
        input: full.to_owned(),
    })
}

impl Serialize for Color {
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct ColorVisitor;

        impl<'de> de::Visitor<'de> for ColorVisitor {
            type Value = Color;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a hex color string (#RRGGBB or #RRGGBBAA) or [r, g, b, a] array")
            }

            fn visit_str<E>(self, v: &str) -> std::result::Result<Color, E>
            where
                E: de::Error,
            {
                Color::from_hex(v).map_err(E::custom)
            }

            fn visit_seq<A>(self, mut seq: A) -> std::result::Result<Color, A::Error>
            where
                A: de::SeqAccess<'de>,
            {
                let r = seq
                    .next_element::<u8>()?
                    .ok_or_else(|| de::Error::invalid_length(0, &self))?;
                let g = seq
                    .next_element::<u8>()?
                    .ok_or_else(|| de::Error::invalid_length(1, &self))?;
                let b = seq
                    .next_element::<u8>()?
                    .ok_or_else(|| de::Error::invalid_length(2, &self))?;
                let a = seq.next_element::<u8>()?.unwrap_or(255);
                Ok(Color::rgba(r, g, b, a))
            }
        }

        deserializer.deserialize_any(ColorVisitor)
    }
}
