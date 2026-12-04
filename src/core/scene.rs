//! Preview backdrops (port of `scene.js`): what the tools and the gallery draw behind an effect.

use super::color::{hex, mix};
use super::js;
use super::math::rand;

const BAYER: [f64; 16] = [0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0];

pub const BACKDROPS: &[&str] = &["dark", "ground", "sky", "light", "black"];

/// A backdrop of w x h colors. kind: "dark" | "ground" (a stone floor from ground_y down) | "sky" | "light"
/// | "black". (JS default ground_y = h.)
pub fn backdrop(kind: &str, w: usize, h: usize, ground_y: f64) -> Vec<u32> {
    if kind == "light" {
        return vec![hex("#ebe8f0"); w * h];
    }
    if kind == "black" {
        return vec![hex("#000000"); w * h];
    }
    let sky = hex("#15131d");
    let sky_top = hex("#0d0b14");
    let sky_low = hex("#221d33");
    let floor_edge = hex("#4a4263");
    let floor = hex("#2b2639");
    let floor_dark = hex("#211d2d");
    let mortar_c = hex("#1a1724");
    let star = hex("#cfc8ff");
    let mut out = vec![0u32; w * h];
    for y in 0..h {
        for x in 0..w {
            let (xf, yf) = (x as f64, y as f64);
            let mut c = sky;
            if kind == "sky" {
                let t = yf / js::max(1.0, h as f64 - 1.0);
                let step = js::i32(t * 5.0 + BAYER[((y & 3) << 2) | (x & 3)] / 16.0) as f64;
                c = mix(sky_top, sky_low, js::min(1.0, step / 4.0));
                let r = rand(&[xf, yf, 77.0]);
                if r > 0.994 {
                    c = mix(c, star, 0.35 + (r - 0.994) * 90.0);
                }
            }
            if kind == "ground" && yf >= ground_y {
                let gy = yf - ground_y;
                if gy == 0.0 {
                    c = floor_edge;
                } else {
                    let row = ((gy - 1.0) / 5.0).floor();
                    let off = if row % 2.0 != 0.0 { 6.0 } else { 0.0 };
                    let mortar = (gy - 1.0) % 5.0 == 4.0 || (xf + off) % 12.0 == 0.0;
                    c = if mortar { mortar_c } else if gy < 3.0 { floor } else { floor_dark };
                }
            }
            out[y * w + x] = c;
        }
    }
    out
}
