//! Shared by the screen transitions (port of `transitions/_lib.js`): a 320 x 180 screen with its origin at the
//! top-left. Each one covers the screen in o.color by about 45% of its duration, holds, then uncovers so the
//! last frame is empty.
//! glint() is adapted from Sprite Fusion's open-source sparkle (https://www.spritefusion.com/pixel-art-vfx/sparkle),
//! MIT License, Copyright (c) 2026 Hugo Duprez.

#![allow(dead_code)]

use pixelfx::core::js;
use pixelfx::core::*;

pub const W: f64 = 320.0;
pub const H: f64 = 180.0;
pub const WU: usize = 320;
pub const HU: usize = 180;

/// `screenMeta({ name, desc, tags, duration, options })`: the meta every transition shares. `options` is the
/// JSON of `{ color: "#0b0a10", seed: 1, ...options }` written out in that key order.
macro_rules! screen_meta {
    (name: $name:expr, desc: $desc:expr, tags: [$($tag:expr),* $(,)?], duration: $dur:expr, options: $opts:expr $(, controls: $controls:expr)? $(, layers: $layers:expr)? $(,)?) => {
        ::pixelfx::core::Meta {
            name: $name,
            desc: $desc,
            tags: &["transition", "screen", $($tag,)* "one-shot"],
            size: [$crate::fx::transitions::lib_::W, $crate::fx::transitions::lib_::H],
            origin: [0.0, 0.0],
            duration: $dur,
            loop_: false,
            fps: 30.0,
            bg: "sky",
            options: $opts,
            $(controls: $controls,)?
            $(layers: $layers,)?
            ..::pixelfx::core::Meta::DEFAULT
        }
    };
}
pub(crate) use screen_meta;

/// `clipTo(p)`: the painter, clipped to the screen, so sparks, smoke and light that fly past an edge are cut
/// there instead of spilling outside the canvas. JS subclasses the painter (every put/add/blendPx checks that
/// the pixel's center maps inside the screen); here `run(p, |p| ..)` draws with the painter's clip box set to
/// the screen. When the whole frame lies inside the screen (the usual case) it draws straight through.
#[derive(Clone, Copy)]
pub struct Clip {
    full: bool,
}

fn inside(p: &Painter, sx: f64, sy: f64) -> bool {
    let lx = p.from_x(sx + 0.5, sy + 0.5);
    let ly = p.from_y(sx + 0.5, sy + 0.5);
    lx >= 0.0 && ly >= 0.0 && lx < W && ly < H
}

impl Clip {
    pub fn to(p: &Painter) -> Clip {
        // unrotated, the screen test is monotone in sx and in sy: the frame's corner pixels decide it
        let full = unrotated(p) && {
            let (x0, y0) = (p.ox, p.oy);
            let (x1, y1) = (p.ox + p.w - 1.0, p.oy + p.h - 1.0);
            inside(p, x0, y0) && inside(p, x1, y0) && inside(p, x0, y1) && inside(p, x1, y1)
        };
        Clip { full }
    }
    /// Draw through the clipped painter.
    pub fn run(&self, p: &mut Painter, f: impl FnOnce(&mut Painter)) {
        if self.full {
            return f(p);
        }
        let was = p.clip.replace((W, H));
        f(p);
        p.clip = was;
    }
}

// screen column of local pixel column x, for an unrotated painter: x maps to b + fx * x
fn unrotated(p: &Painter) -> bool {
    p.sn == 0.0 && p.cs == 1.0
}
fn col0(p: &Painter) -> f64 {
    if p.fx > 0.0 {
        (p.tx + 0.5).floor()
    } else {
        (p.tx - 0.5).floor()
    }
}

/// `rect(p, x, y, w, h, c)`: p.rect for opaque fills, mapping each row to the screen once; through p.rect
/// itself when the painter is rotated.
pub fn rect(p: &mut Painter, x: f64, y: f64, w: f64, h: f64, c: u32) {
    if !unrotated(p) {
        return p.rect(x, y, w, h, c, 1.0);
    }
    let x0 = js::round(x);
    let x1 = js::round(x + w);
    let y0 = js::round(y);
    let y1 = js::round(y + h);
    let fx = p.fx;
    let b = col0(p);
    let mut yy = y0;
    while yy < y1 {
        let sy = (p.ty + yy + 0.5).floor();
        let mut xx = x0;
        while xx < x1 {
            p.put(b + fx * xx, sy, c, 1.0);
            xx += 1.0;
        }
        yy += 1.0;
    }
}

/// `fillConvex(p, pts, c, a = 1)`: fill a convex polygon row by row, clipped to the screen. c is called as
/// `c(p, x, y)` for every pixel (JS: a color or fn(x, y) -> color; 0 skips the pixel); a is the alpha.
pub fn fill_convex(p: &mut Painter, pts: &[[f64; 2]], mut c: impl FnMut(&mut Painter, f64, f64) -> u32, a: f64) {
    let mut y0 = f64::INFINITY;
    let mut y1 = f64::NEG_INFINITY;
    for q in pts {
        y0 = js::min(y0, q[1]);
        y1 = js::max(y1, q[1]);
    }
    let r0 = js::max(0.0, (y0 - 0.5).ceil());
    let r1 = js::min(H - 1.0, (y1 - 0.5).floor());
    let n = pts.len();
    let mut y = r0;
    while y <= r1 {
        let yc = y + 0.5;
        let mut xl = f64::INFINITY;
        let mut xr = f64::NEG_INFINITY;
        let mut j = n.wrapping_sub(1);
        for i in 0..n {
            let [xi, yi] = pts[i];
            let [xj, yj] = pts[j];
            j = i;
            if (yi > yc) == (yj > yc) {
                continue;
            }
            let x = xi + ((yc - yi) * (xj - xi)) / (yj - yi);
            if x < xl {
                xl = x;
            }
            if x > xr {
                xr = x;
            }
        }
        let c0 = js::max(0.0, (xl - 0.5).ceil());
        let c1 = js::min(W - 1.0, (xr - 0.5).floor());
        if unrotated(p) {
            let fx = p.fx;
            let b = col0(p);
            let sy = (p.ty + yc).floor();
            let mut x = c0;
            while x <= c1 {
                let col = c(p, x + 0.5, yc);
                if col != 0 {
                    p.put(b + fx * x, sy, col, a);
                }
                x += 1.0;
            }
        } else {
            let mut x = c0;
            while x <= c1 {
                let col = c(p, x + 0.5, yc);
                if col != 0 {
                    p.dot(x, y, col, a);
                }
                x += 1.0;
            }
        }
        y += 1.0;
    }
}

/// `halfPlane(pts, cx, cy, nx, ny)`: the part of polygon pts on the side of the line through (cx, cy) that
/// normal (nx, ny) points to.
pub fn half_plane(pts: &[[f64; 2]], cx: f64, cy: f64, nx: f64, ny: f64) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    let side = |q: [f64; 2]| (q[0] - cx) * nx + (q[1] - cy) * ny;
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        let sa = side(a);
        let sb = side(b);
        if sa >= 0.0 {
            out.push(a);
        }
        if (sa >= 0.0) != (sb >= 0.0) {
            let k = sa / (sa - sb);
            out.push([a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k]);
        }
    }
    out
}

/// `field(fn, gmin, gmax)`: a scalar field over the screen (pixel centers) as Float32Arrays, g one over its
/// gradient's length, ny the gradient's vertical share, order the pixels from the lowest value to the highest.
pub struct Field {
    pub f: Vec<f32>,
    pub g: Vec<f32>,
    pub ny: Vec<f32>,
    pub lo: f64,
    pub hi: f64,
    pub order: Vec<u32>,
    sorted: Vec<f32>,
}

impl Field {
    /// `field(fn, gmin = 0.45, gmax = 3)`
    pub fn new(mut func: impl FnMut(f64, f64) -> f64, gmin: f64, gmax: f64) -> Field {
        let n = WU * HU;
        let mut f = vec![0f32; n];
        let mut g = vec![0f32; n];
        let mut ny = vec![0f32; n];
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        for y in 0..HU {
            for x in 0..WU {
                let v = func(x as f64 + 0.5, y as f64 + 0.5);
                f[y * WU + x] = v as f32;
                if v < lo {
                    lo = v;
                }
                if v > hi {
                    hi = v;
                }
            }
        }
        for y in 0..HU {
            for x in 0..WU {
                let xa = x.saturating_sub(1);
                let xb = (x + 1).min(WU - 1);
                let ya = y.saturating_sub(1);
                let yb = (y + 1).min(HU - 1);
                let gx = (f[y * WU + xb] as f64 - f[y * WU + xa] as f64) / (xb as f64 - xa as f64);
                let gy = (f[yb * WU + x] as f64 - f[ya * WU + x] as f64) / (yb as f64 - ya as f64);
                let l = js::hypot(gx, gy);
                g[y * WU + x] = (1.0 / clamp(l, gmin, gmax)) as f32;
                ny[y * WU + x] = (if l > 1e-6 { gy / l } else { 0.0 }) as f32;
            }
        }
        let mut order: Vec<u32> = (0..n as u32).collect();
        order.sort_by(|&a, &b| (f[a as usize] as f64 - f[b as usize] as f64).partial_cmp(&0.0).unwrap());
        let sorted = order.iter().map(|&i| f[i as usize]).collect();
        Field { f, g, ny, lo, hi, order, sorted }
    }
    /// `below(v)`: pixels f < v are order[0 .. below(v)).
    pub fn below(&self, v: f64) -> usize {
        let mut a = 0;
        let mut b = self.sorted.len();
        while a < b {
            let m = (a + b) >> 1;
            if (self.sorted[m] as f64) < v {
                a = m + 1;
            } else {
                b = m;
            }
        }
        a
    }
}

/// `pixels(p)`: write whole screen pixels by index: `at(p, i)` picks pixel i = y * W + x, then put / add /
/// blend write it (straight to the frame when the painter is unrotated, else through it).
pub struct Pixels {
    unrot: bool,
    tx: f64,
    ty: f64,
    fx: f64,
    sx: f64,
    sy: f64,
    i0: usize,
}

impl Pixels {
    pub fn new(p: &Painter) -> Pixels {
        Pixels { unrot: p.sn == 0.0 && p.cs == 1.0, tx: p.tx, ty: p.ty, fx: p.fx, sx: 0.0, sy: 0.0, i0: 0 }
    }
    pub fn at(&mut self, i: usize) {
        if self.unrot {
            self.sx = (self.tx + ((i % WU) as f64 + 0.5) * self.fx).floor();
            self.sy = (self.ty + (i / WU) as f64 + 0.5).floor();
        } else {
            self.i0 = i;
        }
    }
    fn x(&self) -> f64 {
        (self.i0 % WU) as f64 + 0.5
    }
    fn y(&self) -> f64 {
        (self.i0 / WU) as f64 + 0.5
    }
    /// `put(c, a = 1)`
    pub fn put(&self, p: &mut Painter, c: u32, a: f64) {
        if self.unrot {
            p.put(self.sx, self.sy, c, a)
        } else {
            p.dot(self.x(), self.y(), c, a)
        }
    }
    pub fn add(&self, p: &mut Painter, c: u32, k: f64) {
        if self.unrot {
            p.add(self.sx, self.sy, c, k)
        } else {
            p.light(self.x(), self.y(), c, k)
        }
    }
    pub fn blend(&self, p: &mut Painter, c: u32, a: f64) {
        if self.unrot {
            p.blend_px(self.sx, self.sy, c, a)
        } else {
            p.blend(self.x(), self.y(), c, a)
        }
    }
}

/// `glint(p, x, y, L, ang, c1, c2, a = 1)`: a spinning 8-ray glint at (x, y).
#[allow(clippy::too_many_arguments)]
pub fn glint(p: &mut Painter, x: f64, y: f64, l: f64, ang: f64, c1: u32, c2: u32, a: f64) {
    if l < 0.8 || a <= 0.0 {
        return;
    }
    for i in 0..8 {
        let diag = i % 2 == 1;
        let an = ang + (i as f64 * TAU) / 8.0;
        let len = if diag { l * 0.42 } else { l };
        let ca = js::cos(an);
        let sa = js::sin(an);
        let mut d = 0.0;
        while d <= len {
            let u = d / len;
            let c = if diag {
                if u < 0.5 {
                    c1
                } else {
                    c2
                }
            } else if u < 0.3 {
                WHITE
            } else if u < 0.65 {
                c1
            } else {
                c2
            };
            p.dot(x + ca * d, y + sa * d, c, a * (if u < 0.7 { 1.0 } else { 1.0 - (u - 0.7) / 0.35 }));
            if !diag && u < 0.22 && l > 4.0 {
                p.dot(x + ca * d - sa, y + sa * d + ca, c1, a);
                p.dot(x + ca * d + sa, y + sa * d - ca, c1, a);
            }
            d += 0.5;
        }
    }
    p.dot(x, y, WHITE, a);
    p.glow(x, y, 4.0 + l * 1.4, c1, 0.5 * a);
    p.glow(x, y, 2.0 + l * 0.5, WHITE, 0.4 * a);
}

/// `lifeLeft(life, t, end)`: the smaller of life and what's left before `end`.
pub fn life_left(life: f64, t: f64, end: f64) -> f64 {
    js::min(life, end - t)
}
