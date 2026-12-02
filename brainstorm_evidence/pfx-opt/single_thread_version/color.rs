//! Colors as 32-bit integers laid out like RGBA bytes in memory (red in the low byte), from
//! pixelfx's `src/core/color.js`.

use super::math::{clamp, int32};

/// Opaque color from channels; fractions are cut off, as in JavaScript.
pub(crate) fn rgb(r: f64, g: f64, b: f64) -> u32 {
    let ch = |v: f64| int32(v) as u32 & 255;
    0xff00_0000 | ch(b) << 16 | ch(g) << 8 | ch(r)
}

/// Opaque color from `0xrrggbb`.
pub(crate) const fn hex(code: u32) -> u32 {
    0xff00_0000 | (code & 255) << 16 | (code & 0xff00) | (code >> 16 & 255)
}

pub(crate) const WHITE: u32 = hex(0xffffff);

pub(crate) fn red(c: u32) -> f64 {
    (c & 255) as f64
}

pub(crate) fn green(c: u32) -> f64 {
    (c >> 8 & 255) as f64
}

pub(crate) fn blue(c: u32) -> f64 {
    (c >> 16 & 255) as f64
}

/// Linear mix of two colors.
pub(crate) fn mix(a: u32, b: u32, t: f64) -> u32 {
    let t = clamp(t);
    rgb(red(a) + (red(b) - red(a)) * t, green(a) + (green(b) - green(a)) * t, blue(a) + (blue(b) - blue(a)) * t)
}

/// Brightness times `k`.
pub(crate) fn scale(c: u32, k: f64) -> u32 {
    rgb((red(c) * k).min(255.0), (green(c) * k).min(255.0), (blue(c) * k).min(255.0))
}
