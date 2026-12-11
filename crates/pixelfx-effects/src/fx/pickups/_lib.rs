//! Helpers for the pickups (port of `pickups/_lib.js`): a scratch layer to build outlined sprites in, floor
//! shadows, twinkles and bobs, coins and gems.
//! The rebuilt pickups use techniques from Sprite Fusion's open-source pickup and sparkle, MIT, Hugo Duprez.

#![allow(dead_code)]

use pixelfx::core::js;
use pixelfx::core::*;
use std::collections::HashMap;
use std::sync::LazyLock;
use pixelfx::core::bounds::{flown, glow_radius, rect, times, trig_range};

// ---- reach: the cells the helpers below cover, relative to the point they are drawn at, for `geometry`

/// The cells a `glint` of arm up to `arm` and glow strength at most `k` covers round its point: the cross `arm` cells
/// each way (the point is floored, so one more) and the glow of `3 + 2.5 arm`.
pub fn glint_reach(arm: f64, k: f64) -> Extent {
    let n = js::round(arm);
    Extent::ZERO.grow(js::max(n + 1.0, glow_radius(3.0 + n * 2.5, k) + 1.0))
}

/// The cells a `blob_shadow` of half-width up to `rx` centred anywhere in `x` (`[lo, hi]`) on row `y` covers: that row
/// and the next.
pub fn blob_shadow_reach(x: [f64; 2], rx: f64, y: f64) -> Extent {
    rect([x[0] - rx - 0.5, x[1] + rx + 0.5], [y, y + 2.0])
}

/// The cells a `draw_gem` of `g` at (`x`, `y`) covers, round that point: its scratch box, `ceil r + 2` to the sides,
/// `top + 2` up and `bottom + 2` down, from the rounded centre.
pub fn gem_reach(g: &Gem) -> Extent {
    let (rr, top, bot) = (g.r.ceil() + 2.0, (g.top + 2.0).ceil(), (g.bottom + 2.0).ceil());
    Extent::new(rr + 0.5, top + 0.5, rr + 1.5, bot + 1.5)
}

/// The cells a `coin3d` of radius `r` and thickness `th` at (`x`, `y`) covers: its scratch box of `ceil(r + th) + 2`.
pub fn coin3d_reach(r: f64, th: f64) -> Extent {
    let bb = (r + th).ceil() + 2.0;
    Extent::new(bb + 0.5, bb + 0.5, bb + 1.5, bb + 1.5)
}

/// How many launch-angle slices `fan` bounds a fan of flights by.
const FAN_SLICES: usize = 8;

/// Where closed-form `fly(x, y, cos a * v, sin a * v + lift, t, g, drag)` bodies go, launched at an angle in `a`
/// (`[lo, hi]`) and a speed in `v`, starting anywhere in `x` and `y`: the union of `flown` over `FAN_SLICES` slices of
/// the angle, which follows a fan far tighter than the whole of it at once.
#[allow(clippy::too_many_arguments)]
pub fn fan(x: [f64; 2], y: [f64; 2], a: [f64; 2], v: [f64; 2], lift: f64, g: f64, drag: f64, t: f64) -> Extent {
    let mut e: Option<Extent> = None;
    for i in 0..FAN_SLICES {
        let slice = [a[0] + (a[1] - a[0]) * i as f64 / FAN_SLICES as f64, a[0] + (a[1] - a[0]) * (i + 1) as f64 / FAN_SLICES as f64];
        let (c, s) = trig_range(slice);
        let (vx, vy) = (times(c, v), times(s, v));
        let f = flown(x, y, vx, [vy[0] + lift, vy[1] + lift], g, drag, t);
        e = Some(e.map_or(f, |e| e.union(f)));
    }
    e.unwrap()
}

/// `fit(palette, n = 8)` (the lib's own, not core's): the palette as at least n color steps, dark to bright.
/// A ramp of n - 1 or more steps repeats its brightest step (and is returned whole if longer); a short one is
/// stretched step by step (no blending). `palette` is the ramp already as colors (`palette.map(hex)`).
pub fn fit(palette: &[u32], n: usize) -> Vec<u32> {
    let mut r = palette.to_vec();
    if r.is_empty() {
        return vec![WHITE; n];
    }
    if r.len() + 1 >= n {
        while r.len() < n {
            r.push(r[r.len() - 1]);
        }
        return r;
    }
    let l = (r.len() - 1) as f64;
    (0..n).map(|i| r[js::round((i as f64 * l) / (n as f64 - 1.0)) as usize]).collect()
}

/// A scratch layer: draw a sprite into it (same local coordinates as the effect), give it a dark outline,
/// recolor it, then stamp it onto the frame. (JS keeps one per module; it is fully reset by `begin`, so a
/// fresh one per drawing is the same.)
pub struct Offscreen {
    pub f: Frame,
    tmp: Vec<u32>,
}

impl Offscreen {
    /// `new Layer(w = 64, h = 64)`
    pub fn new(w: usize, h: usize) -> Offscreen {
        Offscreen { f: create_frame(w, h, 0, 0), tmp: vec![0; w * h] }
    }
    /// Clear it and put its top-left at local (x0, y0).
    pub fn begin(&mut self, x0: f64, y0: f64) {
        let f = &mut self.f;
        f.ox = x0.floor() as i32;
        f.oy = y0.floor() as i32;
        f.color.fill(0);
        f.light.fill(0);
        f.mark_all();
    }
    /// The layer's own painter (what JS `begin` returns): reset, placed at (0, 0).
    pub fn painter(&mut self) -> Painter<'_> {
        let mut q = Painter::new(&mut self.f);
        q.place(0.0, 0.0, false, 0.0);
        q
    }
    fn idx(&self, x: f64, y: f64) -> Option<usize> {
        let f = &self.f;
        let i = x.floor() - f.ox as f64;
        let j = y.floor() - f.oy as f64;
        // NaN coordinates read nothing and write nothing, like JS (a NaN typed-array index)
        if !(i >= 0.0 && j >= 0.0 && i < f.w as f64 && j < f.h as f64) {
            None
        } else {
            Some(j as usize * f.w + i as usize)
        }
    }
    pub fn get(&self, x: f64, y: f64) -> u32 {
        self.idx(x, y).map_or(0, |i| self.f.color[i])
    }
    pub fn set(&mut self, x: f64, y: f64, c: u32) {
        if let Some(i) = self.idx(x, y) {
            self.f.color[i] = c;
        }
    }
    /// Fill each pixel from fn(x, y) at the pixel's center (x + 0.5, y + 0.5): return a color or 0.
    pub fn fill(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, mut func: impl FnMut(f64, f64) -> u32) {
        let mut y = y0.floor();
        while y <= y1 {
            let mut x = x0.floor();
            while x <= x1 {
                let c = func(x + 0.5, y + 0.5);
                if c != 0 {
                    self.set(x, y, c);
                }
                x += 1.0;
            }
            y += 1.0;
        }
    }
    /// `outline(c, corners = false)`: a 1 px outline around everything drawn.
    pub fn outline(&mut self, c: u32, corners: bool) -> &mut Self {
        self.outline_with(|_, _, _| c, corners)
    }
    /// `outline(fn, corners)`: the outline's color from fn(x, y, neighbour color).
    pub fn outline_with(&mut self, mut c: impl FnMut(f64, f64, u32) -> u32, corners: bool) -> &mut Self {
        let (w, h) = (self.f.w, self.f.h);
        let (ox, oy) = (self.f.ox as f64, self.f.oy as f64);
        let cc = &self.f.color;
        let t = &mut self.tmp;
        t.fill(0);
        let or = |v: &[(bool, usize)]| v.iter().find(|&&(ok, k)| ok && cc[k] != 0).map_or(0, |&(_, k)| cc[k]);
        for j in 0..h {
            for i in 0..w {
                let k = j * w + i;
                if cc[k] != 0 {
                    continue;
                }
                let mut n = or(&[
                    (i > 0, k.wrapping_sub(1)),
                    (i < w - 1, k + 1),
                    (j > 0, k.wrapping_sub(w)),
                    (j < h - 1, k + w),
                ]);
                if n == 0 && corners {
                    n = or(&[
                        (i > 0 && j > 0, k.wrapping_sub(w + 1)),
                        (i < w - 1 && j > 0, k.wrapping_sub(w).wrapping_add(1)),
                        (i > 0 && j < h - 1, (k + w).wrapping_sub(1)),
                        (i < w - 1 && j < h - 1, k + w + 1),
                    ]);
                }
                if n != 0 {
                    t[k] = c(i as f64 + ox, j as f64 + oy, n);
                }
            }
        }
        for k in 0..w * h {
            if t[k] != 0 {
                self.f.color[k] = t[k];
            }
        }
        self
    }
    /// Recolor every drawn pixel: fn(x, y, c) returns the new color (0 keeps it).
    pub fn map(&mut self, mut func: impl FnMut(f64, f64, u32) -> u32) -> &mut Self {
        let f = &mut self.f;
        for k in 0..f.color.len() {
            if f.color[k] != 0 {
                let c = func((k % f.w) as f64 + f.ox as f64, (k / f.w) as f64 + f.oy as f64, f.color[k]);
                if c != 0 {
                    f.color[k] = c;
                }
            }
        }
        self
    }
    /// `draw(p, dx = 0, dy = 0, a = 1, clip = null)`: stamp the layer onto p, offset by (dx, dy), at alpha a
    /// (dithered); clip [x0, x1] keeps x0 <= x < x1.
    pub fn draw(&self, p: &mut Painter, dx: f64, dy: f64, a: f64, clip: Option<[f64; 2]>) -> &Self {
        let f = &self.f;
        for k in 0..f.color.len() {
            if f.color[k] == 0 {
                continue;
            }
            let x = (k % f.w) as f64 + f.ox as f64 + dx;
            if let Some([c0, c1]) = clip {
                if x < c0 || x >= c1 {
                    continue;
                }
            }
            p.dot(x, (k / f.w) as f64 + f.oy as f64 + dy, f.color[k], a);
        }
        self
    }
}

static SHADOW: LazyLock<u32> = LazyLock::new(|| hex("#100e17"));

/// `shadow(p, x, rx, k = 1)`: a floor shadow centered on x, half-width rx: a solid dark band on the floor line
/// (y = 0) and a narrower one under it, with dithered ends.
pub fn shadow(p: &mut Painter, x: f64, rx: f64, k: f64) {
    if rx < 1.0 {
        return;
    }
    for row in 0..2 {
        let w = rx - row as f64 * 2.0;
        let mut i = (x - w).floor();
        while i < (x + w).ceil() {
            let e = (i + 0.5 - x).abs() / w;
            if e <= 1.0 {
                p.dot(i, row as f64, *SHADOW, if row != 0 { k } else { k * (if e < 0.8 { 1.0 } else { 0.5 }) });
            }
            i += 1.0;
        }
    }
}

/// `twinkle(p, x, y, s, c, mid = c, core = WHITE)`: a four-point twinkle of arm length s (whole pixels).
#[allow(clippy::too_many_arguments)]
pub fn twinkle(p: &mut Painter, x: f64, y: f64, s: f64, c: u32, mid: u32, core: u32) {
    let s = js::round(s);
    if s <= 0.0 {
        return;
    }
    let mut d = 1.0;
    while d <= s - 1.0 {
        let k = if d < s / 2.0 { mid } else { c };
        p.px(x + d, y, k);
        p.px(x - d, y, k);
        p.px(x, y + d, k);
        p.px(x, y - d, k);
        d += 1.0;
    }
    if s >= 4.0 {
        p.px(x + 1.0, y + 1.0, c);
        p.px(x - 1.0, y - 1.0, c);
        p.px(x + 1.0, y - 1.0, c);
        p.px(x - 1.0, y + 1.0, c);
    }
    p.px(x, y, core);
}

/// `bob(ph, amp, n = 1, off = 0)`: a seamless up-and-down offset in px for loop phase ph.
pub fn bob(ph: f64, amp: f64, n: f64, off: f64) -> f64 {
    -amp * js::sin((ph * n + off) * TAU)
}

/// `pillow`'s options: `{ bevel = 3, light = [-0.5, -0.6, 0.62], clip = null }`.
pub struct PillowOpts<'a> {
    pub bevel: f64,
    pub light: [f64; 3],
    pub clip: Option<&'a dyn Fn(f64, f64) -> bool>,
}
impl Default for PillowOpts<'_> {
    fn default() -> Self {
        PillowOpts { bevel: 3.0, light: [-0.5, -0.6, 0.62], clip: None }
    }
}

/// `pillow(L, x0, y0, x1, y1, sdf, color, opts)`: fill a puffy shape into layer L from a signed distance
/// sdf(x, y) (negative inside); color(b, e, x, y) gets the light b and the depth e in px from the edge.
#[allow(clippy::too_many_arguments)]
pub fn pillow(
    l: &mut Offscreen,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    sdf: impl Fn(f64, f64) -> f64,
    mut color: impl FnMut(f64, f64, f64, f64) -> u32,
    o: &PillowOpts,
) {
    l.fill(x0, y0, x1, y1, |x, y| {
        let d = sdf(x, y);
        if d > 0.0 || o.clip.is_some_and(|c| c(x, y)) {
            return 0;
        }
        let e = -d;
        let mut gx = sdf(x + 0.5, y) - sdf(x - 0.5, y);
        let mut gy = sdf(x, y + 0.5) - sdf(x, y - 0.5);
        let h = js::hypot(gx, gy);
        let gl = if h == 0.0 || h.is_nan() { 1.0 } else { h };
        gx /= gl;
        gy /= gl;
        let k = js::max(0.0, 1.0 - e / o.bevel) * 1.25;
        let sn = js::sin(k);
        let cs = js::cos(k);
        color(gx * sn * o.light[0] + gy * sn * o.light[1] + cs * o.light[2], e, x, y)
    });
}

/// `heartSdf(x, y, cx, cy, w, h = w)`: signed distance (px, roughly) to a heart of half-width w.
pub fn heart_sdf(x: f64, y: f64, cx: f64, cy: f64, w: f64, h: f64) -> f64 {
    let s = w / 1.14;
    let xx = (x - cx) / s;
    let yy = -(y - cy) / (h / 1.14) + 0.12;
    let q = xx * xx + yy * yy - 1.0;
    let f = q * q * q - xx * xx * yy * yy * yy;
    let gx = 6.0 * xx * q * q - 2.0 * xx * yy * yy * yy;
    let gy = 6.0 * yy * q * q - 3.0 * xx * xx * yy * yy;
    (f / js::max(js::hypot(gx, gy), 0.6)) * s
}

// ---- the rebuilt pickups (techniques from Sprite Fusion's open-source pickup and sparkle, MIT, Hugo Duprez)

static INK_: LazyLock<u32> = LazyLock::new(|| hex("#0b0814"));

/// `blobShadow(p, x, rx, k = 1, y = 0)`: a soft floor shadow at x, half-width rx, strength k.
pub fn blob_shadow(p: &mut Painter, x: f64, rx: f64, k: f64, y: f64) {
    if rx < 0.8 || k <= 0.0 {
        return;
    }
    let mut i = (x - rx).floor();
    while i <= (x + rx).ceil() {
        let u = (i + 0.5 - x).abs() / rx;
        if u <= 1.0 {
            let a = k * (1.0 - u * u);
            p.dot(i, y, *INK_, a * 1.1);
            if u < 0.6 {
                p.dot(i, y + 1.0, *INK_, a * 0.6);
            }
        }
        i += 1.0;
    }
}

/// `glint(p, x, y, arm, c, k = 0.4, tip = scale(c, 0.8))`: a four-point star glint with its own light.
#[allow(clippy::too_many_arguments)]
pub fn glint(p: &mut Painter, x: f64, y: f64, arm: f64, c: u32, k: f64, tip: u32) {
    let n = js::round(arm);
    let xx = x.floor();
    let yy = y.floor();
    if n < 0.0 {
        return;
    }
    let mut d = 1.0;
    while d <= n {
        let cc = if d == n && n > 1.0 { tip } else { c };
        p.px(xx + d, yy, cc);
        p.px(xx - d, yy, cc);
        p.px(xx, yy + d, cc);
        p.px(xx, yy - d, cc);
        d += 1.0;
    }
    p.px(xx, yy, if n > 0.0 { WHITE } else { c });
    p.glow(xx + 0.5, yy + 0.5, 3.0 + n * 2.5, c, k);
}

/// `pool(p, x, y, rx, ry, c, k)`: additive light in an ellipse, k at the center falling off to the rim.
#[allow(clippy::too_many_arguments)]
pub fn pool(p: &mut Painter, x: f64, y: f64, rx: f64, ry: f64, c: u32, k: f64) {
    if k <= 0.004 || rx < 1.0 {
        return;
    }
    p.shade(x - rx, y - ry, x + rx, y + ry, |px, py, out| {
        let dx = (px - x) / rx;
        let dy = (py - y) / ry;
        let d = dx * dx + dy * dy;
        if d >= 1.0 {
            return 0;
        }
        let f = 1.0 - d.sqrt();
        out.l = c;
        out.k = f * f * k;
        0
    });
}

/// `coin(L, p, x, y, r, ax, spin, C, white = false, a = 1, snap = true)`: a coin of radius r tumbling.
#[allow(clippy::too_many_arguments)]
pub fn coin(l: &mut Offscreen, p: &mut Painter, x: f64, y: f64, r: f64, ax: f64, spin: f64, c: &[u32], white: bool, a: f64, snap: bool) {
    let xx = if snap { js::round(x) } else { x };
    let yy = if snap { js::round(y) } else { y };
    let cs = js::cos(spin);
    let sn = js::sin(spin);
    let b = js::max(0.5, r * cs.abs());
    let th = 1.2 * sn * js::sign(if cs != 0.0 && !cs.is_nan() { cs } else { 1.0 });
    let ca = js::cos(ax);
    let sa = js::sin(ax);
    let face = cs.abs();
    let rr = r.ceil() + 2.0;
    l.begin(xx.floor() - rr, yy.floor() - rr);
    l.fill(xx.floor() - rr, yy.floor() - rr, xx.floor() + rr, yy.floor() + rr, |px, py| {
        let dx = px - xx;
        let dy = py - yy;
        let u = dx * ca + dy * sa;
        let w = -dx * sa + dy * ca;
        let ef = js::hypot(u / r, w / b);
        let er = js::hypot(u / r, (w - th) / b);
        if white && (ef <= 1.0 || er <= 1.0) {
            return WHITE;
        }
        if ef <= 1.0 {
            // in the face's own frame: the raised rim, a recessed ring inside it, a raised middle with a shine
            let lit = -(dx * 0.62 + dy * 0.78) / js::max(1.0, js::hypot(dx, dy));
            let dim = if face < 0.45 { 1 } else { 0 };
            if b < 1.1 {
                return if lit > 0.0 { c[6] } else { c[4] };
            }
            if ef > 0.72 {
                return c[(if lit > 0.3 { 6 } else if lit > -0.35 { 5 } else { 3 }) - dim];
            }
            if b > 2.2 && ef > 0.42 {
                return c[(if lit > 0.2 { 4 } else { 5 }) - dim];
            }
            if face > 0.6 && lit > 0.5 {
                return c[7];
            }
            return c[5 - dim];
        }
        if er <= 1.0 {
            return if (w - th).abs() < w.abs() { c[2] } else { c[3] };
        }
        0
    });
    l.outline(c[1], false).draw(p, 0.0, 0.0, a, None);
}

/// `gemlet(L, p, x, y, r, ang, G, white = false, a = 1)`: a small cut gem of radius r turned to angle `ang`.
#[allow(clippy::too_many_arguments)]
pub fn gemlet(l: &mut Offscreen, p: &mut Painter, x: f64, y: f64, r: f64, ang: f64, g: &[u32], white: bool, a: f64) {
    let xx = js::round(x);
    let yy = js::round(y);
    let ca = js::cos(ang);
    let sa = js::sin(ang);
    let n = g.len();
    let rr = (r * 1.4).ceil() + 2.0;
    let ct = r * 0.75;
    let tw = r * 0.5;
    let pv = r * 1.3;
    l.begin(xx - rr, yy - rr);
    l.fill(xx - rr, yy - rr, xx + rr - 1.0, yy + rr - 1.0, |px, py| {
        let dx = px - xx;
        let dy = py - yy;
        let u = dx * ca + dy * sa;
        let w = -dx * sa + dy * ca;
        let facet = if w < 0.0 {
            if w < -ct || u.abs() > r - ((-w) / ct) * (r - tw) {
                return 0;
            }
            if w < -ct * 0.45 && u.abs() < tw * 0.95 {
                0
            } else if u < 0.0 {
                1
            } else {
                2
            }
        } else {
            if w > pv || u.abs() > r * (1.0 - w / pv) {
                return 0;
            }
            if u.abs() < 0.5 {
                4
            } else if u < 0.0 {
                3
            } else {
                5
            }
        };
        if white {
            return WHITE;
        }
        // each facet's normal, turned with the gem; the light comes from the top left of the screen
        let nn = [[0.0, -1.0], [-0.7, -0.7], [0.7, -0.7], [-0.6, 0.8], [0.0, 1.0], [0.6, 0.8]][facet];
        let nx = nn[0] * ca - nn[1] * sa;
        let ny = nn[0] * sa + nn[1] * ca;
        let lt = -(nx * 0.62 + ny * 0.78);
        if facet == 0 && lt > 0.3 && u < 0.0 {
            return WHITE;
        }
        if lt > 0.6 {
            g[n - 1]
        } else if lt > 0.2 {
            g[n - 2]
        } else if lt > -0.2 {
            g[n - 3]
        } else if lt > -0.6 {
            g[n - 4]
        } else {
            g[n - 5]
        }
    });
    l.outline(g[0], false).draw(p, 0.0, 0.0, a, None);
}

/// A facet plane: outward unit normal n (y up, z towards the viewer), offset d, kind.
#[derive(Clone, Debug)]
pub struct Plane {
    pub n: [f64; 3],
    pub d: f64,
    pub kind: u8,
}

/// A cut gem as a convex solid: `{ planes, r, top, bottom }`.
#[derive(Clone, Debug)]
pub struct Gem {
    pub planes: Vec<Plane>,
    pub r: f64,
    pub top: f64,
    pub bottom: f64,
}

/// `brilliant({ r = 7.5, crown = 3.6, table = 0.52, pavilion = 8, girdle = 0.8, n = 8 })`
pub struct BrilliantOpts {
    pub r: f64,
    pub crown: f64,
    pub table: f64,
    pub pavilion: f64,
    pub girdle: f64,
    pub n: usize,
}
impl Default for BrilliantOpts {
    fn default() -> Self {
        BrilliantOpts { r: 7.5, crown: 3.6, table: 0.52, pavilion: 8.0, girdle: 0.8, n: 8 }
    }
}

/// `brilliant(opts)`: a round brilliant: a table, crown facets, a thin girdle, pavilion facets down to a point.
pub fn brilliant(o: &BrilliantOpts) -> Gem {
    let (r, crown, table, pavilion, girdle, n) = (o.r, o.crown, o.table, o.pavilion, o.girdle, o.n);
    let mut planes = vec![Plane { n: [0.0, 1.0, 0.0], d: crown + girdle / 2.0, kind: 0 }];
    let cs = js::atan2(crown, r * (1.0 - table));
    let ps = js::atan2(pavilion, r);
    for i in 0..n * 2 {
        let a = (i as f64 * PI) / n as f64;
        let half = i % 2 == 1;
        let c = if half { js::min(1.45, cs + 0.22) } else { cs };
        let pv = if half { ps - 0.1 } else { ps };
        // crown: main facets, and steeper ones between them by the girdle
        planes.push(Plane {
            n: [js::sin(c) * js::cos(a), js::cos(c), js::sin(c) * js::sin(a)],
            d: r * js::sin(c) * (if half { 1.012 } else { 1.0 }) + (girdle / 2.0) * js::cos(c),
            kind: if half { 2 } else { 1 },
        });
        // the girdle: a ring of thin upright faces
        planes.push(Plane { n: [js::cos(a), 0.0, js::sin(a)], d: r * 1.0, kind: 3 });
        // pavilion: main facets to the point, shallower ones between them by the girdle
        planes.push(Plane {
            n: [js::sin(pv) * js::cos(a), -js::cos(pv), js::sin(pv) * js::sin(a)],
            d: r * js::sin(pv) * (if half { 1.03 } else { 1.0 }) + (girdle / 2.0) * js::cos(pv),
            kind: if half { 5 } else { 4 },
        });
    }
    Gem { planes, r, top: crown + girdle / 2.0, bottom: pavilion + girdle / 2.0 }
}

/// `prism({ r = 4.6, half = 5.5, top = 7.5, bottom = 6, n = 6 })`
pub struct PrismOpts {
    pub r: f64,
    pub half: f64,
    pub top: f64,
    pub bottom: f64,
    pub n: usize,
}
impl Default for PrismOpts {
    fn default() -> Self {
        PrismOpts { r: 4.6, half: 5.5, top: 7.5, bottom: 6.0, n: 6 }
    }
}

/// `prism(opts)`: a crystal: an n-sided prism with a pointed cap and a shorter point (kinds 6, 7, 8).
pub fn prism(o: &PrismOpts) -> Gem {
    let (r, half, top, bottom, n) = (o.r, o.half, o.top, o.bottom, o.n);
    let mut planes = Vec::new();
    let ct = js::atan2(top, r);
    let cb = js::atan2(bottom, r);
    for i in 0..n {
        let a = (i as f64 * TAU) / n as f64;
        planes.push(Plane { n: [js::cos(a), 0.0, js::sin(a)], d: r, kind: 6 });
        planes.push(Plane { n: [js::sin(ct) * js::cos(a), js::cos(ct), js::sin(ct) * js::sin(a)], d: js::sin(ct) * r + js::cos(ct) * half, kind: 7 });
        planes.push(Plane { n: [js::sin(cb) * js::cos(a), -js::cos(cb), js::sin(cb) * js::sin(a)], d: js::sin(cb) * r + js::cos(cb) * half, kind: 8 });
    }
    Gem { planes, r: r / js::cos(PI / n as f64), top: half + top, bottom: half + bottom }
}

/// `drawGem`'s options: `{ tilt = 0.32, white = false, a = 1, edges = true, gain = 1 }`.
pub struct GemOpts {
    pub tilt: f64,
    pub white: bool,
    pub a: f64,
    pub edges: bool,
    pub gain: f64,
}
impl Default for GemOpts {
    fn default() -> Self {
        GemOpts { tilt: 0.32, white: false, a: 1.0, edges: true, gain: 1.0 }
    }
}

/// The brightest spot drawGem found: `{ x, y, k }`.
pub struct Hi {
    pub x: f64,
    pub y: f64,
    pub k: f64,
}

/// `drawGem(L, p, g, x, y, spin, C, opts)`: draw gem g turned by spin about its upright axis, its girdle at
/// (x, y), seen from a little above, into layer L with a dark outline. Returns the brightest spot.
#[allow(clippy::too_many_arguments)]
pub fn draw_gem(l: &mut Offscreen, p: &mut Painter, g: &Gem, x: f64, y: f64, spin: f64, c: &[u32], o: &GemOpts) -> Hi {
    let cs = js::cos(spin);
    let sn = js::sin(spin);
    let ct = js::cos(o.tilt);
    let st = js::sin(o.tilt);
    let pl: Vec<Plane> = g.planes.iter().map(|q| Plane { n: [q.n[0] * cs - q.n[2] * sn, q.n[1], q.n[0] * sn + q.n[2] * cs], d: q.d, kind: q.kind }).collect();
    // light from the top left, a little in front; the eye looks down the tilted z axis
    let (lx, ly, lz) = (-0.55, 0.72, 0.42);
    let dd = [0.0, -st, -ct];
    let v = [0.0, st, ct];
    let hl = js::hypot_n(&[lx + v[0], ly + v[1], lz + v[2]]);
    let hh = [(lx + v[0]) / hl, (ly + v[1]) / hl, (lz + v[2]) / hl];
    let xx = js::round(x);
    let yy = js::round(y);
    let rr = g.r.ceil() + 2.0;
    let top = (g.top + 2.0).ceil();
    let bot = (g.bottom + 2.0).ceil();
    let mut best = -1.0;
    let mut bx = xx;
    let mut by = yy;
    let mut ids: HashMap<i64, usize> = HashMap::new();
    let mut order: Vec<i64> = Vec::new();
    l.begin(xx - rr, yy - top);
    l.fill(xx - rr, yy - top, xx + rr, yy + bot, |px, py| {
        let sx = px - xx;
        let sy = -(py - yy);
        // the ray through this pixel: origin on the screen plane, straight down the view axis
        let ro = [sx, sy * ct, -sy * st];
        let mut t0 = -1e9;
        let mut t1 = 1e9;
        let mut hit: Option<usize> = None;
        for (qi, q) in pl.iter().enumerate() {
            let nd = q.n[0] * dd[0] + q.n[1] * dd[1] + q.n[2] * dd[2];
            let no = q.n[0] * ro[0] + q.n[1] * ro[1] + q.n[2] * ro[2];
            if nd.abs() < 1e-6 {
                if no > q.d {
                    return 0;
                }
                continue;
            }
            let tt = (q.d - no) / nd;
            if nd < 0.0 {
                if tt > t0 {
                    t0 = tt;
                    hit = Some(qi);
                }
            } else if tt < t1 {
                t1 = tt;
            }
        }
        let Some(hi) = hit else { return 0 };
        if t0 > t1 {
            return 0;
        }
        if o.white {
            return WHITE;
        }
        let key = (px.floor() as i64 + 500) * 1000 + py.floor() as i64 + 500;
        if ids.insert(key, hi).is_none() {
            order.push(key);
        }
        let q = &pl[hi];
        let n = q.n;
        let pav = q.kind == 4 || q.kind == 5 || q.kind == 8;
        // the pavilion shows light that came in through the crown and bounced back: mirror its normal
        let m = if pav { [n[0], -n[1] * 0.6, n[2]] } else { n };
        let ml = js::hypot_n(&m);
        let lam = js::max(0.0, (m[0] * lx + m[1] * ly + m[2] * lz) / ml);
        let spec = js::pow(js::max(0.0, (m[0] * hh[0] + m[1] * hh[1] + m[2] * hh[2]) / ml), 18.0);
        let mut b = if pav {
            0.02 + 0.72 * js::pow(lam, 2.4)
        } else if q.kind == 3 {
            0.12 + 0.4 * lam
        } else {
            0.04 + 0.66 * js::pow(lam, 1.8)
        };
        // a crystal's upright faces are lit by the light's level direction; its cap catches it from above
        if q.kind == 6 {
            b = 0.16 + 0.66 * js::pow(js::max(0.0, (n[0] * lx + n[2] * lz) / js::hypot(lx, lz)), 1.3);
        } else if q.kind == 7 {
            b = 0.22 + 0.62 * js::pow(lam, 1.2);
        }
        // a fracture shows the lit inside of the stone, rough and grainy; chips are small rough facets
        else if q.kind == 9 {
            b = 0.62 + 0.25 * lam;
        } else if q.kind == 10 {
            b = 0.3 + 0.5 * lam + (rand!((px - xx).floor(), (py - yy).floor(), 43) - 0.5) * 0.08;
        }
        if q.kind != 9 {
            b *= o.gain;
        }
        if q.kind == 0 {
            b -= 0.04;
        }
        let s = b + spec * 0.6;
        if s > best {
            best = s;
            bx = px;
            by = py;
        }
        if spec > 0.8 {
            return if pav { c[6] } else { WHITE };
        }
        c[js::max(1.0, js::min(6.0, js::round(1.0 + s * 5.6))) as usize]
    });
    // the cut: where two facets meet, a pavilion edge sinks a shade and a crown ridge catches a shade more light
    if !o.white && o.edges {
        let mut out = Vec::new();
        for &key in &order {
            let id = ids[&key];
            let kx = key.div_euclid(1000);
            let ky = key - kx * 1000;
            let x = (kx - 500) as f64;
            let y = (ky - 500) as f64;
            let r = ids.get(&(key + 1000));
            let d = ids.get(&(key + 1));
            if r.is_some_and(|&r| r != id) || d.is_some_and(|&d| d != id) {
                let cc = l.get(x, y);
                let i = c.iter().position(|&k| k == cc);
                let pav = [4, 5, 8].contains(&pl[id].kind);
                if let Some(i) = i.filter(|&i| i > 0) {
                    out.push((x, y, if pav { c[js::max(1.0, i as f64 - 1.0) as usize] } else { c[(i + 1).min(7)] }));
                }
            }
        }
        for (x, y, cc) in out {
            l.set(x, y, cc);
        }
    }
    l.outline(c[0], false).draw(p, 0.0, 0.0, o.a, None);
    Hi { x: bx, y: by, k: best }
}

/// `coin3d`'s options: `{ a = 1, white = false }`.
pub struct Coin3dOpts {
    pub a: f64,
    pub white: bool,
}
impl Default for Coin3dOpts {
    fn default() -> Self {
        Coin3dOpts { a: 1.0, white: false }
    }
}

/// `coin3d(L, p, x, y, r, th, theta, C, opts)`: a thick coin turning on its upright axis. Returns the flash
/// strength 0..1.
#[allow(clippy::too_many_arguments)]
pub fn coin3d(l: &mut Offscreen, p: &mut Painter, x: f64, y: f64, r: f64, th: f64, theta: f64, c: &[u32], o: &Coin3dOpts) -> f64 {
    let ct = js::cos(theta);
    let st = js::sin(theta);
    let sg = if ct < 0.0 { -1.0 } else { 1.0 };
    let act = ct.abs();
    let ast = st.abs();
    let xc = (th / 2.0) * st * sg;
    let nfx = st * sg;
    let (lx, ly, lz) = (-0.55, 0.45, 0.7);
    let ln = js::hypot_n(&[lx, ly, lz]);
    // the face's normal stays level, so its flash comes when it squares to the light's level direction
    let lam = (nfx * lx + act * lz) / ln;
    let hx = lx / ln;
    let hz = lz / ln + 1.0;
    let hn = js::hypot(hx, hz);
    let base = js::max(2.0, js::min(5.0, js::round(2.0 + lam * 3.2)));
    let xx = js::round(x);
    let yy = js::round(y);
    let bb = (r + th).ceil() + 2.0;
    let mut flash = 0.0;
    l.begin(xx - bb, yy - bb);
    l.fill(xx - bb, yy - bb, xx + bb, yy + bb, |px, py| {
        let sx = px - xx;
        let sy = -(py - yy);
        if sy.abs() > r {
            return 0;
        }
        let s = (1.0 - js::pow(sy / r, 2.0)).sqrt();
        let hw = r * s * act;
        let xr = -(if st < 0.0 { -1.0 } else { 1.0 }) * s * r * ct;
        let rw = (th / 2.0) * ast;
        if o.white && ((sx - xc).abs() <= hw || (sx - xr).abs() <= rw + 0.05) {
            return WHITE;
        }
        if (sx - xc).abs() <= hw && act > 0.08 {
            // on the face: un-squash to the face's own coordinates
            let fx = (sx - xc) / act;
            let fy = sy;
            let d = js::hypot(fx, fy) / r;
            // a faint curve across the face makes the flash sweep over it as it turns
            let tx = nfx + (fx / r) * 0.3 * act;
            let sp = js::pow(js::max(0.0, (tx * hx + act * hz) / hn / js::hypot(tx, act)), 130.0);
            flash = js::max(flash, sp);
            // relief in whole ramp steps so it shows at every angle
            let lit = (-fx * 0.6 + fy * 0.8) / js::max(0.5, js::hypot(fx, fy));
            let k = if d > 0.76 {
                base + (if lit > 0.75 {
                    2.0
                } else if lit > 0.3 {
                    1.0
                } else if lit < -0.35 {
                    -1.0
                } else {
                    0.0
                })
            } else {
                let q = (fx.abs() + fy.abs()) / (r * 0.52);
                if q >= 1.0 {
                    base - 1.0
                } else if q < 0.45 || (fx <= 0.0 && fy >= 0.0) {
                    base + 1.0
                } else if fx > 0.0 && fy < 0.0 {
                    base - 2.0
                } else {
                    base
                }
            };
            if sp > 0.5 {
                return if sp > 0.8 { WHITE } else { c[js::min(7.0, k + 2.0) as usize] };
            }
            return c[js::max(2.0, js::min(6.0, k)) as usize];
        }
        if (sx - xr).abs() <= rw + 0.05 {
            // the reeded edge: grooves across the band, lit by the edge's own normal
            let cphi = if xr < 0.0 { -s } else { s };
            let n = [cphi * ct, sy / r, -cphi * st];
            let lt = (n[0] * lx + n[1] * ly + n[2] * lz) / ln;
            let groove = ((js::asin(sy / r) + PI) * 9.0).floor() % 2.0;
            let edge = (sx - xr).abs() > rw - 0.6 && js::sign(sx - xr) == js::sign(xc - xr);
            return c[js::max(1.0, js::min(6.0, js::round(2.6 + lt * 2.6) - groove + (if edge { 1.0 } else { 0.0 }))) as usize];
        }
        0
    });
    l.outline(c[1], false).draw(p, 0.0, 0.0, o.a, None);
    flash
}
