//! Shared by the water effects (port of `water/_lib.js`): the water ramp, droplets that fly over a water surface
//! seen at a low angle and land with rings, ripple trains, lacy foam, foam billows, wet stone.
//! The droplet sprites (a pixel, a shaded 2x2, a round bead with a highlight, each trailing a tail along its
//! motion) are adapted from Sprite Fusion's open-source blood (https://www.spritefusion.com/pixel-art-vfx/blood),
//! MIT License, Copyright (c) 2026 Hugo Duprez.

#![allow(dead_code)]

use pixelfx::core::js;
use pixelfx::core::*;

/// Water, deep to white.
pub const WATER: &[&str] = &["#0a1630", "#123063", "#1b5596", "#2a7fc4", "#45a9e3", "#86d3f5", "#cdf1ff", "#ffffff"];
/// Wet stone for props (lips, basins, vents), outline to highlight.
pub const ROCK: &[&str] = &["#141219", "#221f2b", "#34303f", "#4a4558", "#655f74", "#8a8498"];

/// A droplet at (x, y) moving at (vx, vy) px/s: s 1 a pixel, 2 a shaded 2x2, 3 a round bead. C: an 8-step
/// water ramp. JS default a = 1.
#[allow(clippy::too_many_arguments)]
pub fn bead(p: &mut Painter, x: f64, y: f64, vx: f64, vy: f64, s: f64, c: &[u32], a: f64) {
    let h = js::hypot(vx, vy);
    let sp = if h != 0.0 && !h.is_nan() { h } else { 1.0 };
    let ux = vx / sp;
    let uy = vy / sp;
    let tail = js::min(5.0, sp * 0.011);
    if tail >= 1.0 {
        let (c3, c4, c5) = (c[3], c[4], c[5]);
        p.line(x - ux * (tail + 1.0), y - uy * (tail + 1.0), x - ux * 1.2, y - uy * 1.2, move |u: f64| if u < 0.45 { c3 } else if s > 1.0 { c5 } else { c4 }, a);
    }
    if s >= 3.0 {
        p.circle(x, y, 1.75, c[4], a);
        p.circle(x - 0.25, y - 0.25, 1.15, c[6], a);
        p.dot(x - 0.7, y - 0.7, WHITE, a);
    } else if s >= 2.0 {
        let bx = x.floor();
        let by = y.floor();
        p.dot(bx, by, WHITE, a);
        p.dot(bx + 1.0, by, c[6], a);
        p.dot(bx, by + 1.0, c[5], a);
        p.dot(bx + 1.0, by + 1.0, c[4], a);
    } else {
        p.dot(x, y, if sp > 160.0 { c[6] } else { c[5] }, a);
    }
}

/// A droplet of `Drops`: `{ x: 0, z: 0, h: 0, vx: 0, vz: 0, vh: 0, s: 1, delay: 0, ...d, life (d.life ?? 4), max }`.
/// `small` is the effects' own extra key.
#[derive(Clone, Copy, Debug)]
pub struct Drop {
    pub x: f64,
    pub z: f64,
    pub h: f64,
    pub vx: f64,
    pub vz: f64,
    pub vh: f64,
    pub s: f64,
    pub delay: f64,
    pub small: bool,
    pub life: f64,
    pub max: f64,
}
impl Drop {
    pub const DEFAULT: Drop = Drop { x: 0.0, z: 0.0, h: 0.0, vx: 0.0, vz: 0.0, vh: 0.0, s: 1.0, delay: 0.0, small: false, life: 4.0, max: 4.0 };
}

/// Droplets in flight over a flat surface seen at a low angle. JS defaults: sy 0.22, g 820, drag 0.35.
pub struct Drops {
    pub sy: f64,
    pub g: f64,
    pub drag: f64,
    pub list: Vec<Drop>,
}
impl Drops {
    pub fn new(sy: f64, g: f64, drag: f64) -> Drops {
        Drops { sy, g, drag, list: Vec::new() }
    }
    pub fn add(&mut self, d: Drop) {
        self.list.push(Drop { max: d.life, ..d });
    }
    pub fn count(&self) -> usize {
        self.list.len()
    }
    pub fn update(&mut self, dt: f64) {
        self.update_with(dt, |_, _| {});
    }
    /// `update(dt)` for drops built with `onLand: (d) => ...`: `on_land(drops, d)` is called where JS calls it,
    /// after the drop is removed (it may add drops).
    pub fn update_with(&mut self, dt: f64, mut on_land: impl FnMut(&mut Drops, &Drop)) {
        let k = self.drag * dt;
        let mut i = self.list.len();
        while i > 0 {
            i -= 1;
            let d = &mut self.list[i];
            if d.delay > 0.0 {
                d.delay -= dt;
                continue;
            }
            d.life -= dt;
            if d.life <= 0.0 {
                self.list.remove(i);
                continue;
            }
            d.vh -= self.g * dt;
            d.vx -= d.vx * k;
            d.vz -= d.vz * k;
            d.vh -= d.vh * k * 0.5;
            d.x += d.vx * dt;
            d.z += d.vz * dt;
            d.h += d.vh * dt;
            if d.h <= 0.0 && d.vh < 0.0 {
                d.h = 0.0;
                let d = self.list.remove(i);
                on_land(self, &d);
            }
        }
    }
    /// Draw the drops behind z = 0 (Back), in front of it (Front), or all (None).
    pub fn draw(&self, p: &mut Painter, c: &[u32], pass: Option<Pass>) {
        for d in &self.list {
            if d.delay > 0.0 || (pass == Some(Pass::Back) && d.z >= 0.0) || (pass == Some(Pass::Front) && d.z < 0.0) {
                continue;
            }
            let x = d.x;
            let y = d.z * self.sy - d.h;
            bead(p, x, y, d.vx, d.vz * self.sy - d.vh, d.s, c, js::min(1.0, d.life / 0.2));
            p.glow(x, y, 2.5 + d.s, c[5], 0.1 + 0.05 * d.s);
        }
    }
}

/// `ring()` options: `{ n = 2, gap = 3, half = 0, hot = false, glint = 0, seed = 0, wob = 0 }`.
#[derive(Clone, Copy, Debug)]
pub struct RingOpts {
    pub n: f64,
    pub gap: f64,
    pub half: f64,
    pub hot: bool,
    pub glint: f64,
    pub seed: f64,
    pub wob: f64,
}
impl RingOpts {
    pub const DEFAULT: RingOpts = RingOpts { n: 2.0, gap: 3.0, half: 0.0, hot: false, glint: 0.0, seed: 0.0, wob: 0.0 };
}
impl Default for RingOpts {
    fn default() -> Self {
        RingOpts::DEFAULT
    }
}

/// A ripple on a surface seen at a low angle: a train of n crests gap px apart around (cx, cy), squashed by sy.
#[allow(clippy::too_many_arguments)]
pub fn ring(p: &mut Painter, cx: f64, cy: f64, r: f64, sy: f64, k: f64, c: &[u32], o: &RingOpts) {
    let RingOpts { n, gap, half, hot, glint, seed, wob } = *o;
    if k <= 0.02 || r < 0.5 {
        return;
    }
    let mut j = 0.0;
    while j < n {
        let rr = r - j * gap;
        if rr < 0.6 {
            break;
        }
        let kj = k * (1.0 - j * 0.42);
        let m = js::max(6.0, (rr * TAU * 1.3).ceil());
        let need = 1.15 - 2.3 * js::min(1.0, kj * 1.25);
        let mut i = 0.0;
        while i < m {
            let a = (i / m) * TAU;
            let s = js::sin(a);
            let near = s > 0.0;
            i += 1.0;
            if (half > 0.0 && !near) || (half < 0.0 && near) {
                continue;
            }
            if noise(a * 4.7 + seed * 13.1 + j * 5.3, seed) * 0.65 + noise(a * 11.3 + seed * 7.7, seed + 3.0) * 0.35 < need {
                continue;
            }
            let lit = kj * (if near { 1.0 } else { 0.7 }) * (0.88 - 0.12 * js::cos(a));
            let col = if hot && near && j == 0.0 {
                WHITE
            } else {
                c[if lit > 0.7 {
                    6
                } else if lit > 0.38 {
                    5
                } else {
                    4
                }]
            };
            let ra = if wob != 0.0 && !wob.is_nan() { rr + wob * noise(a * 2.6 + seed * 1.9 + j, seed + 11.0) } else { rr };
            let x = cx + js::cos(a) * ra;
            let y = cy + s * ra * sy;
            p.dot(x, y, col, 1.0);
            if j == 0.0 {
                p.light(x, y, c[4], 0.3 * lit);
            }
        }
        j += 1.0;
    }
    if glint > 0.0 && half >= 0.0 {
        let x = cx + js::cos(2.05) * r;
        let y = cy + js::sin(2.05) * r * sy;
        p.px(x, y, WHITE);
        p.glow(x, y, 3.0 + glint * 2.0, c[5], 0.35 * glint);
    }
}

/// `Ripples.add` options: `{ delay = 0, k = 1, n = 2, gap = 3, hot = 0.1, glint = 0 }`.
#[derive(Clone, Copy, Debug)]
pub struct RippleOpts {
    pub delay: f64,
    pub k: f64,
    pub n: f64,
    pub gap: f64,
    pub hot: f64,
    pub glint: f64,
}
impl RippleOpts {
    pub const DEFAULT: RippleOpts = RippleOpts { delay: 0.0, k: 1.0, n: 2.0, gap: 3.0, hot: 0.1, glint: 0.0 };
}
impl Default for RippleOpts {
    fn default() -> Self {
        RippleOpts::DEFAULT
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Ripple {
    pub x: f64,
    pub z: f64,
    pub r0: f64,
    pub r1: f64,
    pub life: f64,
    pub age: f64,
    pub k: f64,
    pub n: f64,
    pub gap: f64,
    pub hot: f64,
    pub glint: f64,
    pub seed: f64,
}

/// Ripples that spread and fade. JS default sy = 0.22.
pub struct Ripples {
    pub sy: f64,
    pub list: Vec<Ripple>,
    pub seq: f64,
}
impl Ripples {
    pub fn new(sy: f64) -> Ripples {
        Ripples { sy, list: Vec::new(), seq: 0.0 }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn add(&mut self, x: f64, z: f64, r0: f64, r1: f64, life: f64, o: &RippleOpts) {
        self.seq += 1.0;
        self.list.push(Ripple { x, z, r0, r1, life, age: -o.delay, k: o.k, n: o.n, gap: o.gap, hot: o.hot, glint: o.glint, seed: self.seq });
    }
    pub fn count(&self) -> usize {
        self.list.len()
    }
    pub fn update(&mut self, dt: f64) {
        let mut i = self.list.len();
        while i > 0 {
            i -= 1;
            self.list[i].age += dt;
            if self.list[i].age >= self.list[i].life {
                self.list.remove(i);
            }
        }
    }
    /// JS default half = 0.
    pub fn draw(&self, p: &mut Painter, c: &[u32], half: f64) {
        for q in &self.list {
            if q.age < 0.0 {
                continue;
            }
            let u = q.age / q.life;
            let r = q.r0 + (q.r1 - q.r0) * (1.0 - js::pow(1.0 - u, 2.6));
            let k = q.k * js::pow(1.0 - u, 1.7);
            ring(p, q.x, q.z * self.sy, r, self.sy, k, c, &RingOpts { n: q.n, gap: q.gap * (0.55 + 0.6 * u), half, hot: q.age < q.hot, glint: q.glint * k, seed: q.seed, ..RingOpts::DEFAULT });
        }
    }
}

/// Lacy foam floating on the surface around (cx, cy), over an rx x ry patch. JS default seed = 0.
#[allow(clippy::too_many_arguments)]
pub fn lace(p: &mut Painter, cx: f64, cy: f64, rx: f64, ry: f64, k: f64, c: &[u32], t: f64, seed: f64) {
    if k <= 0.01 || rx < 1.0 {
        return;
    }
    let sy = ry / rx;
    let c6 = c[6];
    p.shade(cx - rx, cy - ry, cx + rx, cy + ry, |x, y, o| {
        let dx = (x - cx) / rx;
        let dy = (y - cy) / ry;
        let d = dx * dx + dy * dy;
        if d > 1.0 {
            return 0;
        }
        let u = (x - cx) * 0.36;
        let v = ((y - cy) / sy) * 0.36;
        let n = noise2(u + seed * 7.13, v - t * 0.35, seed);
        let m = noise2(u * 2.2 - t * 0.3, v * 2.2 + seed * 3.1, seed + 9.0);
        let net = 1.0 - n.abs() * 4.6 + m * 0.3;
        let need = 1.02 - k * (1.15 - d * 0.9);
        if net < need {
            return 0;
        }
        o.c = if net > need + 0.4 { WHITE } else { c6 };
        0
    });
}

#[derive(Clone, Copy, Debug)]
pub struct MistPuff {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub r0: f64,
    pub r1: f64,
    pub life: f64,
    pub max: f64,
    pub c: u32,
    pub a: f64,
    pub delay: f64,
}

/// Mist: soft puffs with no hard edge that swell, drift on a slowing push and thin away.
#[derive(Default)]
pub struct Mist {
    pub list: Vec<MistPuff>,
}
impl Mist {
    pub fn new() -> Mist {
        Mist { list: Vec::new() }
    }
    /// JS defaults: a 0.25, delay 0.
    #[allow(clippy::too_many_arguments)]
    pub fn add(&mut self, x: f64, y: f64, vx: f64, vy: f64, r0: f64, r1: f64, life: f64, c: u32, a: f64, delay: f64) {
        self.list.push(MistPuff { x, y, vx, vy, r0, r1, life, max: life, c, a, delay });
    }
    pub fn count(&self) -> usize {
        self.list.len()
    }
    pub fn update(&mut self, dt: f64) {
        let mut i = self.list.len();
        while i > 0 {
            i -= 1;
            let m = &mut self.list[i];
            if m.delay > 0.0 {
                m.delay -= dt;
                continue;
            }
            m.life -= dt;
            if m.life <= 0.0 {
                self.list.remove(i);
                continue;
            }
            m.vx -= m.vx * 2.4 * dt;
            m.vy -= m.vy * 2.4 * dt + 7.0 * dt;
            m.x += m.vx * dt;
            m.y += m.vy * dt;
        }
    }
    /// haze: a color, 0 for none.
    pub fn draw(&self, p: &mut Painter, haze: u32) {
        let was = p.layer();
        p.on(Layer::Front);
        for m in &self.list {
            if m.delay > 0.0 {
                continue;
            }
            let age = 1.0 - m.life / m.max;
            let r = m.r0 + (m.r1 - m.r0) * (1.0 - js::pow(1.0 - age, 2.2));
            let a = m.a * js::min(1.0, age / 0.12) * js::pow(1.0 - age, 1.4);
            if a < 0.01 {
                continue;
            }
            p.disc(m.x, m.y, r, m.c, |d: f64, _: f64| a * (1.0 - d * d) * (1.0 - d * 0.5));
            p.disc(m.x - r * 0.2, m.y - r * 0.32, r * 0.55, WHITE, |d: f64, _: f64| a * 0.25 * (1.0 - d) * (1.0 - d));
            if haze != 0 {
                p.glow(m.x, m.y, r * 1.5, haze, (0.16 * a) / m.a * js::min(1.0, m.a * 3.0));
            }
        }
        p.on(was);
    }
}

/// A billow of churning foam: a shadowed underside, a white body, a lit cap. JS default a = 1.
pub fn billow(p: &mut Painter, x: f64, y: f64, r: f64, c: &[u32], a: f64) {
    if r < 0.9 {
        return p.dot(x, y, c[6], a);
    }
    p.circle(x + r * 0.12, y + r * 0.2, r, c[4], a);
    p.circle(x, y, r * 0.84, c[6], a);
    if r > 1.6 {
        p.circle(x - r * 0.3, y - r * 0.32, r * 0.46, WHITE, a);
    }
}

/// A pebble or rock: lit upper left, shaded lower right, a dark rim. st: a 6-step stone ramp (ROCK).
pub fn pebble(p: &mut Painter, x: f64, y: f64, r: f64, st: &[u32]) {
    p.shade(x - r - 1.0, y - r - 1.0, x + r + 1.0, y + r + 1.0, |px, py, o| {
        let dx = px - x;
        let dy = py - y;
        let d = js::hypot(dx * 1.1, dy);
        if d > r + 0.8 {
            return 0;
        }
        let lit = (dx + dy) / js::max(0.5, r);
        o.c = if d > r {
            st[0]
        } else if lit < -0.7 {
            st[5]
        } else if lit < 0.2 {
            st[4]
        } else if lit < 0.8 {
            st[3]
        } else {
            st[2]
        };
        0
    });
}

pub fn rock() -> Vec<u32> {
    ramp(ROCK)
}
