//! Shared bits for the shadow effects (port of `shadow/_lib.js`): the void palette, light that black shapes
//! cut, smoke lit from one side, violet flame, obsidian slivers, ink drops.
//! The flame puff (after sim.js's FIRE) and the swirling pull (attract) are adapted from Sprite Fusion's
//! open-source black-hole (https://www.spritefusion.com/pixel-art-vfx/black-hole),
//! MIT License, Copyright (c) 2026 Hugo Duprez.

#![allow(dead_code)]
#![allow(clippy::too_many_arguments)]

use pixelfx::core::bounds;
use pixelfx::core::js;
use pixelfx::core::*;

/// Dark magic, dark to bright: void black, deep violet, a white-lilac edge.
pub const VOID: [&str; 8] = ["#06040b", "#150c26", "#2a1150", "#461a84", "#6f2cc0", "#9d5cec", "#cfa6ff", "#f6eaff"];

/// A glow of radius `r` and strength at most `k` centred anywhere on `e`.
pub fn lit(e: Extent, r: f64, k: f64) -> Extent {
    e.grow(bounds::glow_radius(r, k) + 0.5)
}

/// Take the light back off every pixel in a local box where dark(x, y) is true, keeping a share keep (0..1).
/// JS default keep = 0.
pub fn unlight(p: &mut Painter, x0: f64, y0: f64, x1: f64, y1: f64, dark: impl Fn(f64, f64) -> bool, keep: f64) {
    let (w, ox, oy) = (p.w, p.ox, p.oy);
    p.each(x0, y0, x1, y1, |p, x, y, sx, sy| {
        if !dark(x, y) {
            return;
        }
        let i = ((sy - oy) * w + (sx - ox)) as usize;
        let d = p.frame.light[i];
        if d == 0 {
            return;
        }
        if keep <= 0.0 {
            p.frame.light[i] = 0;
        } else {
            let ch = |s: u32| js::i32(((d >> s) & 255) as f64 * keep);
            p.frame.light[i] = ((255i32 << 24) | (ch(16) << 16) | (ch(8) << 8) | ch(0)) as u32;
        }
    });
}

// the pixel cells of the annulus r0 <= d < r1 round (x, y), row by row, jumping the hole: fn(cx, cy, d)
fn annulus(x: f64, y: f64, r0: f64, r1: f64, mut f: impl FnMut(f64, f64, f64)) {
    let r02 = if r0 > 0.0 { r0 * r0 } else { -1.0 };
    let r12 = r1 * r1;
    let mut py = (y - r1).floor();
    let py1 = (y + r1).ceil();
    while py <= py1 {
        let cy = py + 0.5;
        let dy = cy - y;
        let dy2 = dy * dy;
        if dy2 >= r12 {
            py += 1.0;
            continue;
        }
        let xo = (r12 - dy2).sqrt();
        let xi = if dy2 < r02 { (r02 - dy2).sqrt() } else { 0.0 };
        let mut px = (x - xo).floor();
        let x1 = (x + xo).ceil();
        while px <= x1 {
            let cx = px + 0.5;
            let dx = cx - x;
            if xi > 0.0 && dx > -xi && dx < xi {
                px = js::max(px, (x + xi).floor() - 1.0);
                px += 1.0;
                continue;
            }
            let d2 = dx * dx + dy2;
            if d2 < r12 && d2 >= r02 {
                f(cx, cy, d2.sqrt());
            }
            px += 1.0;
        }
        py += 1.0;
    }
}

/// A ring from radius r - w out to r round (x, y), like p.ring (c and a may be functions of v: 0 inner to 1
/// outer, and angle) but visiting only the band's own pixels. JS default a = 1.
pub fn ring_fast(p: &mut Painter, x: f64, y: f64, r: f64, w: f64, c: impl ColorArg2, a: impl NumArg2) {
    if r <= 0.0 {
        return;
    }
    let r0 = js::max(0.0, r - w);
    let span = r - r0;
    let span = if span != 0.0 && !span.is_nan() { span } else { 1.0 };
    annulus(x, y, r0, r, |cx, cy, d| {
        let v = (d - r0) / span;
        // JS only computes the angle when c or a is a function; it is pure, so always computing it is the same
        let ang = js::atan2(cy - y, cx - x);
        p.dot(cx, cy, c.at(v, ang), a.at(v, ang));
    });
}

/// Light hugging a circle of radius R at (x, y), falling off over w either side, only where keep(x, y).
/// JS default keep = null.
pub fn ring_light(p: &mut Painter, x: f64, y: f64, big_r: f64, w: f64, c: u32, k: f64, keep: Option<&dyn Fn(f64, f64) -> bool>) {
    if w < 1.0 || k <= 0.004 {
        return;
    }
    annulus(x, y, js::max(0.0, big_r - w), big_r + w, |cx, cy, d| {
        if let Some(keep) = keep {
            if !keep(cx, cy) {
                return;
            }
        }
        let f = 1.0 - (d - big_r).abs() / w;
        p.light(cx, cy, c, f * f * k);
    });
}

/// A ring of light hugging a black disc: k at radius r0, falling to nothing at r1, and none inside r0.
pub fn halo(p: &mut Painter, x: f64, y: f64, r0: f64, r1: f64, c: u32, k: f64) {
    if r1 <= r0 || k <= 0.004 {
        return;
    }
    let w = r1 - r0;
    annulus(x, y, js::max(0.0, r0), r1, |cx, cy, d| {
        let f = 1.0 - (d - r0) / w;
        p.light(cx, cy, c, f * f * k);
    });
}

/// A black star rasterized once (`blackStar(cy, L, rot, short = 0.46, q = 0.32)`).
pub struct BlackStar {
    pub r0: f64,
    n: usize,
    cy: f64,
    data: Vec<u8>,
}

pub fn black_star(cy: f64, l: f64, rot: f64, short: f64, q: f64) -> BlackStar {
    let r0 = l.ceil() + 2.0;
    let n = (r0 * 2.0 + 1.0) as usize;
    let mut data = vec![0u8; n * n];
    for j in 0..n {
        for i in 0..n {
            let x = i as f64 - r0 + 0.5;
            let y = cy + j as f64 - r0 + 0.5;
            if in_star(x, y, 0.0, cy, l, rot, q) || in_star(x, y, 0.0, cy, l * short, rot + PI / 4.0, q) {
                data[j * n + i] = 1;
            }
        }
    }
    for a in 0..4 {
        let ca = js::cos(rot + (a as f64 * PI) / 2.0);
        let sa = js::sin(rot + (a as f64 * PI) / 2.0);
        let mut d = 0.0;
        while d < l - 1.0 {
            let i = (ca * d).floor() + r0;
            let j = (sa * d).floor() + r0;
            let k = j * n as f64 + i;
            if k >= 0.0 && k < (n * n) as f64 {
                data[k as usize] = 1;
            }
            d += 0.5;
        }
    }
    BlackStar { r0, n, cy, data }
}

impl BlackStar {
    pub fn at(&self, x: f64, y: f64) -> bool {
        let n = self.n as f64;
        let i = x.floor() + self.r0;
        let j = (y - self.cy).floor() + self.r0;
        i >= 0.0 && j >= 0.0 && i < n && j < n && self.data[(j * n + i) as usize] == 1
    }
    /// take the light off its black cells (call last, like unlight)
    pub fn unlight(&self, p: &mut Painter) {
        let (w, h, ox, oy) = (p.w, p.h, p.ox, p.oy);
        let n = self.n;
        for j in 0..n {
            for i in 0..n {
                if self.data[j * n + i] == 0 {
                    continue;
                }
                let x = i as f64 - self.r0 + 0.5;
                let y = self.cy + j as f64 - self.r0 + 0.5;
                let sx = p.cell_x(x, y) - ox;
                let sy = p.cell_y(x, y) - oy;
                if sx >= 0.0 && sy >= 0.0 && sx < w && sy < h {
                    p.frame.light[(sy * w + sx) as usize] = 0;
                }
            }
        }
    }
    pub fn draw(&self, p: &mut Painter, c: u32, rim: u32, skip: impl Fn(f64, f64) -> bool) {
        let n = self.n;
        for j in 0..n {
            for i in 0..n {
                let x = i as f64 - self.r0 + 0.5;
                let y = self.cy + j as f64 - self.r0 + 0.5;
                if self.data[j * n + i] != 0 {
                    p.px(x, y, c);
                } else if rim != 0 && !skip(x, y) && (self.at(x - 1.0, y) || self.at(x + 1.0, y) || self.at(x, y - 1.0) || self.at(x, y + 1.0)) {
                    p.px(x, y, rim);
                }
            }
        }
    }
}

/// Is (x, y) inside a four-point star at (cx, cy), arms L long, turned rot? JS default q = 0.42.
pub fn in_star(x: f64, y: f64, cx: f64, cy: f64, l: f64, rot: f64, q: f64) -> bool {
    if l <= 0.0 {
        return false;
    }
    let c = js::cos(rot);
    let s = js::sin(rot);
    let dx = x - cx;
    let dy = y - cy;
    let u = (dx * c + dy * s).abs() / l;
    let v = (-dx * s + dy * c).abs() / l;
    u < 1.0 && v < 1.0 && js::min(u, v) <= js::pow(0.5, 1.0 / q) && js::pow(u, q) + js::pow(v, q) <= 1.0
}

/// Anything `attract` can pull: x, y, vx, vy, delay.
pub trait Pullable {
    fn pos(&self) -> (f64, f64, f64);
    fn vel(&mut self) -> (&mut f64, &mut f64);
}
impl Pullable for Particle {
    fn pos(&self) -> (f64, f64, f64) {
        (self.x, self.y, self.delay)
    }
    fn vel(&mut self) -> (&mut f64, &mut f64) {
        (&mut self.vx, &mut self.vy)
    }
}
impl Pullable for Puff {
    fn pos(&self) -> (f64, f64, f64) {
        (self.x, self.y, self.delay)
    }
    fn vel(&mut self) -> (&mut f64, &mut f64) {
        (&mut self.vx, &mut self.vy)
    }
}

/// Pull particles toward (x, y): gravity softened at r0, a swirl round it, drag that grows inside reach.
/// Those that reach r0 are eaten (removed); returns how many. w(q) weighs each one.
/// JS defaults: w = () => 1, vmax = Infinity.
pub fn attract<T: Pullable>(list: &mut Vec<T>, x: f64, y: f64, g: f64, reach: f64, swirl: f64, r0: f64, dt: f64, w: impl Fn(&T) -> f64, vmax: f64) -> usize {
    let mut eaten = 0;
    let mut i = list.len();
    while i > 0 {
        i -= 1;
        let wt = w(&list[i]);
        let (qx, qy, delay) = list[i].pos();
        if wt == 0.0 || wt.is_nan() || delay > 0.0 {
            continue;
        }
        let dx = x - qx;
        let dy = y - qy;
        let d2 = dx * dx + dy * dy;
        if d2 > reach * reach {
            continue;
        }
        let d = d2.sqrt();
        let d = if d != 0.0 && !d.is_nan() { d } else { 1.0 };
        if d < r0 {
            list.remove(i);
            eaten += 1;
            continue;
        }
        let a = (g / (d2 + r0 * r0)) * js::min(1.0, (reach - d) / (reach * 0.25)) * wt * dt;
        let ux = dx / d;
        let uy = dy / d;
        let (vx, vy) = list[i].vel();
        *vx += (ux - uy * swirl) * a;
        *vy += (uy + ux * swirl) * a;
        let drag = js::min(0.2, (1.0 - d / reach) * 1.6 * dt);
        *vx -= *vx * drag;
        *vy -= *vy * drag;
        let v = js::hypot(*vx, *vy);
        if v > vmax {
            *vx *= vmax / v;
            *vy *= vmax / v;
        }
    }
    eaten
}

/// Puff kinds: FLAME (a ball of flame cooling down a ramp), SOOT (dark smoke lit on the side facing a light).
pub struct PK;
impl PK {
    pub const FLAME: u8 = 0;
    pub const SOOT: u8 = 1;
}

#[derive(Clone, Debug)]
pub struct Puff {
    pub k: u8,
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub life: f64,
    pub max: f64,
    pub size: f64,
    pub delay: f64,
    pub smokes: bool,
    pub seed: f64,
}

/// `Puffs` options: `{ rng, flame, soot: [fresh, old], cap, rim: [hot, warm, dim], floor }`.
pub struct PuffsOpts {
    pub rng: Rng,
    pub flame: Vec<u32>,
    pub soot: Vec<u32>,
    pub cap: u32,
    pub rim: Vec<u32>,
    pub floor: Option<Box<dyn Fn(f64) -> f64 + Send>>,
}

/// What the soot's rims face: `{ x, y, k, reach }`.
#[derive(Clone, Copy, Debug)]
pub struct PuffLight {
    pub x: f64,
    pub y: f64,
    pub k: f64,
    pub reach: f64,
}

/// Violet flame and dark smoke.
pub struct Puffs {
    pub r: Rng,
    pub list: Vec<Puff>,
    pub t: f64,
    pub f: Vec<u32>,
    pub soot: Vec<u32>,
    pub cap: u32,
    pub rim: Vec<u32>,
    pub floor: Option<Box<dyn Fn(f64) -> f64 + Send>>,
}

impl Puffs {
    pub fn new(o: PuffsOpts) -> Puffs {
        Puffs { r: o.rng, list: Vec::new(), t: 0.0, f: o.flame, soot: o.soot, cap: o.cap, rim: o.rim, floor: o.floor }
    }
    /// `spawn(k, x, y, vx, vy, life, size, delay = 0, smokes = false)`
    pub fn spawn(&mut self, k: u8, x: f64, y: f64, vx: f64, vy: f64, life: f64, size: f64, delay: f64, smokes: bool) {
        let seed = self.r.next() * 100.0;
        self.list.push(Puff { k, x, y, vx, vy, life, max: life, size, delay, smokes, seed });
    }
    pub fn count(&self) -> usize {
        self.list.len()
    }
    pub fn update(&mut self, dt: f64) {
        self.t += dt;
        let t = self.t;
        let mut i = self.list.len();
        while i > 0 {
            i -= 1;
            let q = &mut self.list[i];
            if q.delay > 0.0 {
                q.delay -= dt;
                continue;
            }
            q.life -= dt;
            if q.life <= 0.0 {
                if q.k == PK::FLAME && q.smokes {
                    let (x, y, vx, vy, size) = (q.x, q.y, q.vx, q.vy, q.size);
                    let life = self.r.range(0.9, 1.6);
                    self.spawn(PK::SOOT, x, y - 1.0, vx * 0.5, vy * 0.5 - 6.0, life, size * 1.25, 0.0, false);
                }
                self.list.remove(i);
                continue;
            }
            if q.k == PK::FLAME {
                q.vy -= FLAME_PUSH.0 * dt;
                q.vx += js::sin(t * 17.0 + q.seed) * FLAME_PUSH.1 * dt;
                q.vx -= q.vx * FLAME_PUSH.2 * dt;
                q.vy -= q.vy * FLAME_PUSH.3 * dt;
            } else {
                q.vy -= SOOT_PUSH.0 * dt;
                q.vx += js::sin(t * 1.3 + q.seed) * SOOT_PUSH.1 * dt;
                q.vx -= q.vx * SOOT_PUSH.2 * dt;
                q.vy -= q.vy * SOOT_PUSH.3 * dt;
            }
            q.x += q.vx * dt;
            q.y += q.vy * dt;
            // smoke rolls along the floor rather than through it
            if let Some(floor) = &self.floor {
                if q.k == PK::SOOT {
                    let f = floor(q.x) - q.size * 0.6;
                    if q.y > f {
                        q.y = f;
                        q.vy = js::min(0.0, q.vy);
                        q.vx *= 1.0 - 2.0 * dt;
                    }
                }
            }
        }
    }
    /// `draw(p, kind, light = null)`
    pub fn draw(&self, p: &mut Painter, kind: u8, light: Option<PuffLight>) {
        let f = &self.f;
        let n = f.len();
        let nf = n as f64;
        for q in &self.list {
            if q.delay > 0.0 || q.k != kind {
                continue;
            }
            let k = q.life / q.max;
            let age = 1.0 - k;
            let (x, y) = (q.x, q.y);
            if q.k == PK::FLAME {
                // a ball of flame: a darker rim, a lit core up and left, a tongue on top, a hot heart while young
                let heat = js::min(0.999, js::pow(age, 0.62) + (q.seed % 1.0) * 0.1);
                let idx = js::min(nf - 2.0, (heat * (nf - 1.0)).floor());
                let r = q.size * (0.55 + 0.45 * js::min(1.0, age * 7.0)) * (1.0 - age * 0.55);
                let c = f[idx as usize];
                if idx >= nf - 3.0 {
                    p.disc(x, y, r, c, js::min(1.0, k * 3.0) * 0.8);
                } else {
                    p.circle(x, y, r, f[js::min(nf - 1.0, idx + 2.0) as usize], 1.0);
                    p.circle(x - r * 0.16, y - r * 0.22, r * 0.78, c, 1.0);
                    if r > 1.6 {
                        p.circle(x, y - r * 0.9, r * 0.42, c, 1.0);
                    }
                    if idx <= 3.0 && r > 1.8 {
                        p.circle(x - r * 0.28, y - r * 0.34, r * 0.36, f[js::max(0.0, idx - 1.0) as usize], 1.0);
                    }
                    if idx < 6.0 {
                        p.glow(x, y, r * 2.4 + 2.0, c, 0.2 * k);
                    }
                }
                continue;
            }
            // soot: a soft body and a denser core, a dim cap on top, lit from the side facing the light
            let r = q.size * (0.65 + js::min(1.0, age * 2.5) * 0.45 + age * 0.45);
            let a = js::min(1.0, age * 10.0) * js::min(1.0, k * 2.2) * 0.72;
            let body = mix(self.soot[0], self.soot[1], age);
            let edge = a * 0.5;
            let core = 1.0 - (1.0 - a * 0.5) * (1.0 - a * 0.62);
            p.disc(x, y + r * 0.06, r, body, |d: f64, _: f64| if d < 0.72 { core } else { edge });
            let lk = match light {
                Some(l) => l.k,
                None => 0.0,
            };
            if lk < 0.5 {
                p.disc(x - r * 0.2, y - r * 0.32, r * 0.48, self.cap, a * 0.32 * (1.0 - age * 0.7) * (1.0 - lk * 2.0));
            }
            if lk <= 0.02 {
                continue;
            }
            let light = light.unwrap();
            let lx = light.x - x;
            let ly = light.y - y;
            let dl = (lx * lx + ly * ly).sqrt();
            let dl = if dl != 0.0 && !dl.is_nan() { dl } else { 1.0 };
            let ux = lx / dl;
            let uy = ly / dl;
            let lit = js::min(1.0, light.k * clamp01(1.3 - dl / light.reach)) * a;
            if lit <= 0.02 {
                continue;
            }
            let (hot, warm, dim) = (self.rim[0], self.rim[1], self.rim[2]);
            p.disc(x + ux * r * 0.26, y + uy * r * 0.26, r * 0.72, dim, lit * 0.55);
            p.disc(x + ux * r * 0.5, y + uy * r * 0.5, r * 0.46, warm, lit * 0.5);
            if r > 3.0 {
                p.disc(x + ux * r * 0.68, y + uy * r * 0.68, r * 0.24, hot, lit * 0.4);
            }
        }
    }
}

/// An obsidian shard from core Bits: a thin triangle pointing along its spin angle, lit on the edge facing
/// (lx, ly). C is an 8-step palette.
pub fn shard(p: &mut Painter, b: &Bit, c: &[u32], lx: f64, ly: f64, lk: f64) {
    let fa = js::min(1.0, b.life / 0.4);
    let ca = js::cos(b.a);
    let sa = js::sin(b.a);
    let l = js::max(2.0, b.s);
    let w = js::max(2.0, l * 0.55);
    let side = if -sa * (lx - b.x) + ca * (ly - b.y) > 0.0 { 1.0 } else { -1.0 };
    let rim = if lk > 0.6 { c[6] } else if lk > 0.3 { c[5] } else if lk > 0.08 { c[4] } else { c[3] };
    let e = l / 2.0 + 1.5;
    let rim_i = c.iter().position(|&x| x == rim).map(|i| i as i64).unwrap_or(-1);
    let rim_dark = c[js::max(3.0, (rim_i - 1) as f64) as usize];
    let (bx, by) = (b.x, b.y);
    p.shade(bx - e, by - e, bx + e, by + e, |x, y, out| {
        let dx = x - bx;
        let dy = y - by;
        let u = dx * ca + dy * sa;
        let v = (-dx * sa + dy * ca) * side;
        if u < -l / 2.0 - 0.4 || u > l / 2.0 + 0.4 {
            return 0;
        }
        let half = ((w / 2.0) * (l / 2.0 - u)) / l + 0.4;
        if v.abs() > half {
            return 0;
        }
        out.a = fa;
        if u > l / 2.0 - 1.3 && lk > 0.3 {
            return WHITE;
        }
        if v > half - 1.0 {
            return if u > -l / 4.0 { rim } else { rim_dark };
        }
        if v < -half + 1.0 {
            c[1]
        } else {
            c[2]
        }
    });
    if lk > 0.04 {
        p.glow(b.x, b.y, 3.0 + l * 0.6, c[5], 0.2 * lk * fa);
    }
}

/// One ink drop.
#[derive(Clone, Copy, Debug)]
pub struct Drop {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub size: f64,
}

/// Ink drops: fly under gravity, land on the floor (y = floor(x)) and call on_land(x, y, speed, size).
/// JS `new Drops({ floor = () => 0, onLand, g = 0.8 })`: on_land is passed to `update` instead.
pub struct Drops {
    pub list: Vec<Drop>,
    pub floor: Box<dyn Fn(f64) -> f64 + Send>,
    pub g: f64,
}

impl Drops {
    pub fn new(floor: Option<Box<dyn Fn(f64) -> f64 + Send>>, g: f64) -> Drops {
        Drops { list: Vec::new(), floor: floor.unwrap_or_else(|| Box::new(|_| 0.0)), g }
    }
    /// `add(x, y, vx, vy, size = 1)`
    pub fn add(&mut self, x: f64, y: f64, vx: f64, vy: f64, size: f64) {
        self.list.push(Drop { x, y, vx, vy, size });
    }
    pub fn update(&mut self, dt: f64, mut on_land: impl FnMut(f64, f64, f64, f64)) {
        let mut i = self.list.len();
        while i > 0 {
            i -= 1;
            let d = &mut self.list[i];
            d.vy += GRAVITY * self.g * dt;
            d.vx -= d.vx * DROP_DRAG * dt;
            d.x += d.vx * dt;
            d.y += d.vy * dt;
            let f = (self.floor)(d.x);
            if d.vy > 0.0 && d.y >= f {
                let (x, vy, size) = (d.x, d.vy, d.size);
                on_land(x, f, vy, size);
                self.list.remove(i);
            }
        }
    }
    pub fn draw(&self, p: &mut Painter, body: u32, shine: u32) {
        for d in &self.list {
            let up = d.vy < 0.0;
            p.px(d.x, d.y, body);
            if d.size > 1.4 {
                p.px(d.x, d.y + if up { 1.0 } else { -1.0 }, body);
            }
            p.px(d.x, d.y - if d.size > 1.4 && !up { 1.0 } else { 0.0 }, shine);
        }
    }
}

/// A ripple on a floor pool: `{ x, t0, life, w }`.
#[derive(Clone, Copy, Debug)]
pub struct Ripple {
    pub x: f64,
    pub t0: f64,
    pub life: f64,
    pub w: f64,
}

/// A dark pool opened in the floor, seen at a slant (radius rx, centred on the floor at x = 0).
pub fn floor_pool(p: &mut Painter, c: &[u32], rx: f64, t: f64, ripples: &[Ripple]) {
    if rx < 1.0 {
        return;
    }
    let ry = rx * 0.17 + 0.6;
    p.shade(-rx - 3.0, -ry - 2.0, rx + 3.0, ry + 2.0, |x, y, _| {
        let dx = x / rx;
        let dy = (y - 0.5) / ry;
        let d = (dx * dx + dy * dy).sqrt();
        if d > 1.18 {
            return 0;
        }
        if d > 1.0 {
            if dy < 0.0 && d < 1.09 {
                return if dx.abs() < 0.55 { c[6] } else if dx.abs() < 0.85 { c[5] } else { c[4] };
            }
            if dy >= 0.0 && d < 1.09 {
                return c[2];
            }
            return if y > -0.5 && noise(x * 0.7, 9.0) > 0.15 { c[1] } else { 0 };
        }
        // ripples: ellipses on the slanted surface, kept about a pixel thick all the way round
        for r in ripples {
            let age = t - r.t0;
            let rr = age * 46.0 * r.w + 1.0;
            let ex = x - r.x;
            let ey = (y - 0.5) / 0.17;
            let e = (ex * ex + ey * ey).sqrt();
            let e = if e != 0.0 && !e.is_nan() { e } else { 1.0 };
            let g = (ex * ex + js::pow(ey / 0.17, 2.0)).sqrt() / e;
            if (e - rr).abs() < 0.55 * g && age < r.life {
                return if age < r.life * 0.5 { c[4] } else { c[3] };
            }
        }
        if dy < -0.55 && dy > -0.85 && noise(x * 0.25 + t * 1.3, 4.0) > 0.2 {
            return if noise(x * 0.6 - t * 2.0, 6.0) > 0.55 { c[5] } else { c[2] };
        }
        // the far inner wall catches the glow from below: violet just under the lip, falling to black
        if dy < -0.35 && d > 0.72 {
            return if d > 0.9 { c[3] } else { c[2] };
        }
        if d > 0.86 {
            c[1]
        } else {
            c[0]
        }
    });
}

// what `Puffs::update` does to a puff: (a rise in px/s², a sway, drag along x, drag along y) of a flame and of soot
pub const FLAME_PUSH: (f64, f64, f64, f64) = (95.0, 30.0, 5.0, 3.2);
pub const SOOT_PUSH: (f64, f64, f64, f64) = (18.0, 8.0, 1.6, 1.3);
// a soot puff is drawn as wide as this many of its `size` once it has aged; its discs sit up to 6% of a radius off
const SOOT_GROW: f64 = 1.55;

/// Where puffs of `kind` and `size` that start as `f` fly, with what they draw: a flame's disc and the tongue on it
/// (0.9 radius up, 0.42 wide) and its glow, soot's discs.
pub fn puff_reach(kind: u8, f: &bounds::Fly, size: f64) -> Extent {
    let (rise, sway, kx, ky) = if kind == PK::FLAME { FLAME_PUSH } else { SOOT_PUSH };
    let at = bounds::drift(f, [-sway, sway], [-rise; 2], kx, ky);
    if kind == PK::FLAME {
        at.grow(size * 1.32 + 0.5).union(lit(at, size * 2.4 + 2.0, 0.2))
    } else {
        at.grow(size * SOOT_GROW * 1.06 + 0.5)
    }
}

/// Vapour (`P::VAPOUR`) of `size`: it drifts as dust does (drag 4, a rise of 5), drawn as a disc to 1.5 size with a
/// glow to 1.8 times that when the system has a haze.
pub fn vapour(f: &bounds::Fly, size: f64, haze: bool) -> Extent {
    let at = bounds::drift(f, [0.0; 2], [-5.0; 2], 4.0, 4.0);
    let r = size * 1.5;
    if haze {
        at.grow(r + 0.5).union(lit(at, r * 1.8, 0.16))
    } else {
        at.grow(r + 0.5)
    }
}

/// How fast an ink drop's sideways speed fades (1/s).
pub const DROP_DRAG: f64 = 0.4;
