//! Shared by the fire effects (port of `fire/_lib.js`). Flame tongues, licks, flame puffs that cool into smoke,
//! embers and sparks, with their motion in closed form so looping effects can draw them from t alone.
//! The tongue, lick, puff, smoke, ember and spark recipes are adapted from Sprite Fusion's open-source fire
//! (https://www.spritefusion.com/pixel-art-vfx/fire), MIT License, Copyright (c) 2026 Hugo Duprez.

#![allow(dead_code)]

use pixelfx::core::js;
use pixelfx::core::*;
use std::sync::LazyLock;

/// Smooth value noise in [-1, 1] that repeats every `period` cells (a whole number). JS default seed 0.
pub fn pnoise(x: f64, period: f64, seed: f64) -> f64 {
    let i = x.floor();
    let f = x - i;
    let u = f * f * (3.0 - 2.0 * f);
    let a = rand!(wrap(i, period), seed);
    let b = rand!(wrap(i + 1.0, period), seed);
    (a + (b - a) * u) * 2.0 - 1.0
}

/// Noise for a loop D seconds long (`noiseFor(D)`): `nl.at(tt, rate, seed, off)` wobbles about `rate` times a
/// second and is the same at tt and tt + D. D = 0 gives plain noise (no repeat). JS defaults: seed 0, off 0.
#[derive(Clone, Copy, Debug)]
pub struct NoiseFor(pub f64);
impl NoiseFor {
    pub fn at(&self, tt: f64, rate: f64, seed: f64, off: f64) -> f64 {
        let d = self.0;
        if d == 0.0 || d.is_nan() {
            return noise(tt * rate + off, seed);
        }
        let p = js::max(1.0, js::round(rate * d));
        pnoise((tt / d) * p + off, p, seed)
    }
}
/// `noiseFor(D)`
pub fn noise_for(d: f64) -> NoiseFor {
    NoiseFor(d)
}

/// Seamless particles for a loop D seconds long: count particles, each born at its own phase and reborn every
/// D. `make(r, i)` builds particle i from its own rng; `life(&q)` reads its `.life`; `draw(&q, age, i)` is
/// called for every live copy.
pub fn looped<Q>(t: f64, d: f64, count: usize, seed: f64, mut make: impl FnMut(&Rng, usize) -> Q, life: impl Fn(&Q) -> f64, mut draw: impl FnMut(&Q, f64, usize)) {
    for i in 0..count {
        let r = rng!(seed, i);
        let born = r.next() * d;
        let q = make(&r, i);
        let l = life(&q);
        let mut age = wrap(t - born, d);
        while age < l {
            draw(&q, age, i);
            age += d;
        }
    }
}

/// Hugo's flicker, 0.74 to 1: a slow breath and a fast crackle. `n(rate, seed, off)` at the current time.
/// JS default s = 0.
pub fn flicker(n: impl Fn(f64, f64, f64) -> f64, s: f64) -> f64 {
    0.74 + 0.16 * n(7.3, 1.0 + s, 0.0) + 0.1 * n(19.0, 2.0 + s, 0.0)
}

/// A fire ramp hot-first (H[0] white .. H[8] smouldering) from a palette dark to bright, any length.
pub fn hot_first(f: &[u32]) -> Vec<u32> {
    f.iter().rev().copied().collect()
}

/// A tongue layer: [width share, height share, step of the hot-first ramp].
pub type Layers = &'static [[f64; 3]];
/// Tongue layers: red rim, orange, yellow, white heart.
pub const LAYERS: Layers = &[[1.0, 1.0, 6.0], [0.76, 0.86, 4.0], [0.54, 0.68, 2.0], [0.3, 0.42, 0.0]];
/// Layers for big tongues: more orange and a smaller white heart.
pub const BIG_LAYERS: Layers = &[[1.0, 1.0, 6.0], [0.8, 0.9, 5.0], [0.62, 0.78, 4.0], [0.44, 0.6, 3.0], [0.26, 0.4, 1.0], [0.12, 0.22, 0.0]];
/// The same layers a step cooler, for flames further back.
pub const BACK_LAYERS: Layers = &[[1.0, 1.0, 7.0], [0.76, 0.86, 5.0], [0.54, 0.68, 3.0], [0.3, 0.42, 2.0]];

/// A flame tongue standing at (x, y), h tall, w its half-width at the base, its tip swept sx px sideways.
/// `nf(rate, seed, off)` is the effect's noise at this frame; n seeds this tongue. H: hot-first ramp.
/// JS defaults: layers LAYERS, jit 0.5, wob 1.1.
#[allow(clippy::too_many_arguments)]
pub fn flame_tongue(p: &mut Painter, x: f64, y: f64, h: f64, w: f64, sx: f64, nf: &dyn Fn(f64, f64, f64) -> f64, n: f64, hh: &[u32], layers: Layers, jit: f64, wob: f64) {
    if h < 1.0 {
        return;
    }
    for &[lw, lh, ri] in layers {
        let l = h * lh;
        let c = hh[ri as usize];
        let mut r = 0.0;
        while r <= l {
            let u = r / js::max(1.0, l);
            let half = w * lw * js::pow(1.0 - u, 0.85) * js::min(1.0, (r + 1.5) / 3.5) + nf(9.0, n, r * 0.45) * jit;
            if half >= 0.3 {
                let cx = x + sx * u * u * lh + nf(4.0, n + 7.0, r * 0.2) * u * wob;
                let yy = js::round(y - r);
                let mut px = js::round(cx - half);
                let x1 = js::round(cx + half);
                while px <= x1 {
                    p.px(px, yy, c);
                    px += 1.0;
                }
            }
            r += 1.0;
        }
    }
}

/// The same tongue lying along any direction (ux, uy) from its root (x, y): for jets, breath and comet tails.
/// JS defaults: layers LAYERS, jit 0.5, wob 1.1.
#[allow(clippy::too_many_arguments)]
pub fn flame_blade(
    p: &mut Painter,
    x: f64,
    y: f64,
    ux: f64,
    uy: f64,
    len: f64,
    w: f64,
    bend: f64,
    nf: &dyn Fn(f64, f64, f64) -> f64,
    n: f64,
    hh: &[u32],
    layers: Layers,
    jit: f64,
    wob: f64,
) {
    if len < 1.0 {
        return;
    }
    let nx = -uy;
    let ny = ux;
    for &[lw, lh, ri] in layers {
        let l = len * lh;
        let c = hh[ri as usize];
        let mut r = 0.0;
        while r <= l {
            let u = r / js::max(1.0, l);
            let half = w * lw * js::pow(1.0 - u, 0.85) * js::min(1.0, (r + 1.5) / 3.5) + nf(9.0, n, r * 0.45) * jit;
            if half >= 0.3 {
                let off = bend * u * u * lh + nf(4.0, n + 7.0, r * 0.2) * u * wob;
                let cx = x + ux * r + nx * off;
                let cy = y + uy * r + ny * off;
                let mut q = -half;
                while q <= half {
                    p.px(cx + nx * q, cy + ny * q, c);
                    q += 0.5;
                }
            }
            r += 0.5;
        }
    }
}

/// A solid disc drawn straight in screen space (fast; a disc looks the same mirrored or turned).
pub fn solid(p: &mut Painter, x: f64, y: f64, r: f64, c: u32) {
    if r < 0.6 {
        return p.px(x, y, c);
    }
    let cx = p.to_x(x, y);
    let cy = p.to_y(x, y);
    let r2 = r * r;
    let mut sy = (cy - r).floor();
    while sy <= (cy + r).ceil() {
        let dy = sy + 0.5 - cy;
        let s2 = r2 - dy * dy;
        if s2 >= 0.0 {
            let s = s2.sqrt();
            let mut sx = (cx - s - 0.5).ceil();
            while sx <= (cx + s - 0.5).floor() {
                p.put(sx, sy, c, 1.0);
                sx += 1.0;
            }
        }
        sy += 1.0;
    }
}

/// A translucent disc in screen space: smoke and haze.
pub fn soft(p: &mut Painter, x: f64, y: f64, r: f64, c: u32, a: f64) {
    if a <= 0.004 {
        return;
    }
    if r < 0.5 {
        return p.blend(x, y, c, a);
    }
    let cx = p.to_x(x, y);
    let cy = p.to_y(x, y);
    let r2 = r * r;
    let mut sy = (cy - r).floor();
    while sy <= (cy + r).ceil() {
        let dy = sy + 0.5 - cy;
        let s2 = r2 - dy * dy;
        if s2 >= 0.0 {
            let s = s2.sqrt();
            let mut sx = (cx - s - 0.5).ceil();
            while sx <= (cx + s - 0.5).floor() {
                p.blend_px(sx, sy, c, a);
                sx += 1.0;
            }
        }
        sy += 1.0;
    }
}

/// A ball of flame with life left k cooling down the hot-first ramp H as it ages.
/// JS defaults: glow_k 0.18, tx 0, ty -1.
#[allow(clippy::too_many_arguments)]
pub fn fire_puff(p: &mut Painter, x: f64, y: f64, k: f64, size: f64, frac: f64, hh: &[u32], glow_k: f64, tx: f64, ty: f64) {
    let age = 1.0 - k;
    let n = hh.len() as f64;
    let heat = js::min(0.999, js::pow(age, 0.62) + frac * 0.1);
    let idx = js::min(n - 2.0, (heat * (n - 1.0)).floor());
    let r = size * (0.55 + 0.45 * js::min(1.0, age * 7.0)) * (1.0 - age * 0.55);
    let c = hh[idx as usize];
    if idx >= n - 2.0 {
        return soft(p, x, y, r, c, js::min(1.0, k * 3.0) * 0.85);
    }
    solid(p, x, y, r, hh[js::min(n - 1.0, idx + 2.0) as usize]);
    if r > 1.6 && ty > -0.99 {
        solid(p, x + tx * r * 1.5, y + ty * r * 1.5, r * 0.3, hh[js::min(n - 1.0, idx + 1.0) as usize]);
    }
    solid(p, x - r * 0.16, y - r * 0.22, r * 0.78, c);
    if r > 1.6 {
        solid(p, x + tx * r * 0.9, y + ty * r * 0.9, r * 0.42, c);
    }
    if idx <= 3.0 && r > 1.8 {
        solid(p, x - r * 0.28, y - r * 0.34, r * 0.36, hh[js::max(0.0, idx - 1.0) as usize]);
    }
    if idx < 6.0 {
        p.glow(x, y, r * 2.4 + 2.0, c, glow_k * k);
    }
}

/// A lick: a blob of flame torn off a tongue's tip, shrinking as it rises.
pub fn lick(p: &mut Painter, x: f64, y: f64, k: f64, s: f64, hh: &[u32]) {
    let r = s * (0.4 + 0.6 * k);
    solid(p, x, y, r + 0.6, if k > 0.5 { hh[5] } else { hh[6] });
    if k > 0.35 {
        solid(p, x, y - 0.3, r * 0.6, if k > 0.7 { hh[2] } else { hh[4] });
    }
}

fn ramp_at(r: &[u32], t: f64) -> u32 {
    r[js::min(r.len() as f64 - 1.0, js::max(0.0, (t * r.len() as f64).floor())) as usize]
}

/// A puff of smoke with life left k. col tints it (0 for plain smoke); big for slower, fuller smoke.
/// JS defaults: col 0, big false, a_mul 1.
#[allow(clippy::too_many_arguments)]
pub fn smoke_puff(p: &mut Painter, x: f64, y: f64, k: f64, size: f64, col: u32, big: bool, a_mul: f64) {
    let was = p.layer();
    p.on(Layer::Front);
    let age = 1.0 - k;
    let r = size * (0.65 + js::min(1.0, age * 2.5) * 0.45 + age * (if big { 0.5 } else { 0.4 }));
    let a = js::min(1.0, age * 12.0) * js::min(1.0, k * 2.4) * (if big { 0.7 } else { 0.58 }) * a_mul;
    let c = if col != 0 { mix(col, ramp_at(&SMOKE_RAMP, age), age) } else { ramp_at(&SMOKE_RAMP, age * 1.05) };
    soft(p, x, y, r, c, a * 0.45);
    soft(p, x + r * 0.05, y + r * 0.06, r * 0.74, c, a * 0.62);
    if age < 0.5 {
        soft(p, x - r * 0.22, y - r * 0.3, r * 0.5, mix(c, WHITE, 0.12), a * 0.4 * (1.0 - age * 2.0));
    }
    p.on(was);
}

/// An ember with life left k: a hot pixel cooling through cols [hot, warm, cool, rim], flickering out near
/// the end (ph: its flicker phase), with its own light.
#[allow(clippy::too_many_arguments)]
pub fn ember(p: &mut Painter, x: f64, y: f64, k: f64, size: f64, cols: &[u32], ph: f64) {
    if k < 0.25 && js::sin(ph) < 0.0 {
        return;
    }
    let c = if k > 0.6 { cols[0] } else if k > 0.3 { cols[1] } else { cols[2] };
    if size >= 2.0 {
        let rim = if k > 0.45 { cols[2] } else { cols[3] };
        p.px(x - 1.0, y, rim);
        p.px(x + 1.0, y, rim);
        p.px(x, y - 1.0, rim);
        p.px(x, y + 1.0, rim);
        p.px(x, y, c);
        p.glow(x, y, 8.0, c, 0.4 * k);
        return;
    }
    p.px(x, y, c);
    if size > 1.4 {
        p.px(x, y + 1.0, cols[3]);
    }
    p.glow(x, y, 3.0 + size, c, 0.35 * k);
}

/// A spark: a streak stretched along its velocity, a hot head and a cooler tail, and a point of light.
#[allow(clippy::too_many_arguments)]
pub fn spark(p: &mut Painter, x: f64, y: f64, vx: f64, vy: f64, k: f64, cols: &[u32]) {
    let was = p.layer();
    p.on(Layer::Front);
    let h = js::hypot(vx, vy);
    let sp = if h == 0.0 || h.is_nan() { 1.0 } else { h };
    let ux = vx / sp;
    let uy = vy / sp;
    let len = js::min(9.0, 1.0 + sp * 0.022);
    let head = if k > 0.6 { cols[0] } else if k > 0.3 { cols[1] } else { cols[2] };
    p.line(x - ux * len, y - uy * len, x - ux * len * 0.4, y - uy * len * 0.4, if k > 0.5 { head } else { cols[cols.len() - 1] }, 1.0);
    p.line(x - ux * len * 0.45, y - uy * len * 0.45, x, y, head, 1.0);
    p.glow(x, y, 3.0, head, 0.45 * k);
    p.on(was);
}

fn along(x: f64, v: f64, a: f64, k: f64, t: f64) -> [f64; 2] {
    if k <= 0.0 {
        return [x + v * t + 0.5 * a * t * t, v + a * t];
    }
    let e = js::exp(-k * t);
    let vt = a / k;
    [x + vt * t + ((v - vt) * (1.0 - e)) / k, vt + (v - vt) * e]
}

/// Where a body is t seconds after launch from (x, y) at (vx, vy), under acceleration (ax, ay) and linear
/// drag kx, ky: [x, y, vx, vy].
#[allow(clippy::too_many_arguments)]
pub fn drift(x: f64, y: f64, vx: f64, vy: f64, t: f64, ax: f64, ay: f64, kx: f64, ky: f64) -> [f64; 4] {
    let xx = along(x, vx, ax, kx, t);
    let yy = along(y, vy, ay, ky, t);
    [xx[0], yy[0], xx[1], yy[1]]
}

/// A spark's flight: falls, drags, and bounces off the floor at y = floor. JS defaults: floor 0, g 427, k 2.2.
#[allow(clippy::too_many_arguments)]
pub fn spark_at(x: f64, y: f64, vx: f64, vy: f64, t: f64, floor: f64, g: f64, k: f64) -> [f64; 4] {
    let mut s = [x, y, vx, vy];
    let mut left = t;
    for _ in 0..3 {
        let e = drift(s[0], s[1], s[2], s[3], left, 0.0, g, k, k);
        if e[1] < floor || s[1] >= floor {
            return e;
        }
        let mut lo = 0.0;
        let mut hi = left;
        for _ in 0..16 {
            let m = (lo + hi) / 2.0;
            if drift(s[0], s[1], s[2], s[3], m, 0.0, g, k, k)[1] < floor {
                lo = m;
            } else {
                hi = m;
            }
        }
        let c = drift(s[0], s[1], s[2], s[3], hi, 0.0, g, k, k);
        s = [c[0], floor - 0.25, c[2] * 0.7, -c[3].abs() * 0.45];
        left -= hi;
    }
    let e = drift(s[0], s[1], s[2], s[3], left, 0.0, g, k, k);
    if e[1] < floor {
        e
    } else {
        [e[0], floor - 0.25, e[2], 0.0]
    }
}

/// A pool of light on the floor: an ellipse of glow, k at its middle falling to 0 at its rim.
#[allow(clippy::too_many_arguments)]
pub fn floor_light(p: &mut Painter, x: f64, y: f64, rx: f64, ry: f64, c: u32, k: f64) {
    if k <= 0.004 || rx < 1.0 || ry < 0.5 {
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

/// A core Particles system drawn with its flame puffs recoloured down the hot-first ramp H.
pub fn sim_draw(p: &mut Painter, ps: &mut Particles, hh: &[u32], pass: Option<Pass>) {
    let all = std::mem::take(&mut ps.list);
    let (fire, rest): (Vec<Particle>, Vec<Particle>) = all.iter().partition(|q| q.k == P::FIRE);
    let puffs = |p: &mut Painter, back: bool| {
        for q in &fire {
            if q.delay <= 0.0 && (q.flag & PF::BACK != 0) == back {
                fire_puff(p, q.x, q.y, q.life / q.max, q.size, q.seed % 1.0, hh, 0.18, 0.0, -1.0);
            }
        }
    };
    ps.list = rest;
    if pass != Some(Pass::Front) {
        ps.draw(p, Some(Pass::Back));
        puffs(p, true);
    }
    if pass != Some(Pass::Back) {
        puffs(p, false);
        ps.draw(p, Some(Pass::Front));
    }
    ps.list = all;
}

static SMOKE1: LazyLock<u32> = LazyLock::new(|| hex("#5b5566"));

/// `burn()` options. `BurnOpts::new(H, D, NL, S, height)` sets the JS defaults for everything else.
pub struct BurnOpts<'a> {
    pub h: &'a [u32],
    pub d: f64,
    pub nl: NoiseFor,
    pub s: f64,
    pub height: f64,
    pub x: f64,
    pub y: f64,
    pub lean: f64,
    pub spread: f64,
    pub puffs: f64,
    pub licks: f64,
    pub smoke: f64,
    pub smoke_size: f64,
    pub smoke_life: [f64; 2],
    pub embers: f64,
    pub glow_r: f64,
    pub glow: f64,
    pub wind: f64,
    /// `mid()`: called after the tongues, with the painter and this frame's flicker.
    #[allow(clippy::type_complexity)]
    pub mid: Option<&'a mut dyn FnMut(&mut Painter, f64)>,
}
impl<'a> BurnOpts<'a> {
    pub fn new(h: &'a [u32], d: f64, nl: NoiseFor, s: f64, height: f64) -> BurnOpts<'a> {
        BurnOpts {
            h,
            d,
            nl,
            s,
            height,
            x: 0.0,
            y: 0.0,
            lean: 0.1,
            spread: 6.0,
            puffs: 8.0,
            licks: 4.0,
            smoke: 12.0,
            smoke_size: 3.0,
            smoke_life: [1.6, 2.6],
            embers: 8.0,
            glow_r: 46.0,
            glow: 1.0,
            wind: 3.0,
            mid: None,
        }
    }
}

/// A tongue: `[dx, dy, height share, half-width, back row?]`.
pub type TongueDef = [f64; 5];

struct Tongue {
    dx: f64,
    y: f64,
    h: f64,
    w: f64,
    back: bool,
    env: f64,
    n: f64,
}

/// What `burn` returns: `tip(i, tt)` and this frame's flicker `fl`.
pub struct Burn {
    tt: Vec<Tongue>,
    nl: NoiseFor,
    s: f64,
    x: f64,
    y: f64,
    lean: f64,
    pub fl: f64,
}
impl Burn {
    fn fla(&self, tt: f64) -> f64 {
        0.74 + 0.16 * self.nl.at(tt, 7.3, self.s + 1.0, 0.0) + 0.1 * self.nl.at(tt, 19.0, self.s + 2.0, 0.0)
    }
    fn lean(&self, tt: f64) -> f64 {
        self.nl.at(tt, 0.67, self.s + 90.0, 0.0) * self.lean
    }
    fn height(&self, i: usize, tt: f64) -> f64 {
        let Tongue { h, n, .. } = self.tt[i];
        let leap = js::max(0.0, self.nl.at(tt, 2.6, n + 70.0, 0.0) - 0.55) * 1.4;
        (h + 0.25 * h * self.nl.at(tt, 3.3, n, 0.0) + h * leap) * (0.9 + 0.1 * self.fla(tt))
    }
    fn sweep(&self, i: usize, tt: f64, h: f64) -> f64 {
        self.nl.at(tt, 2.2, self.tt[i].n + 40.0, 0.0) * (1.0 + h * 0.08) + self.lean(tt) * h * 0.9 - clamp(self.tt[i].dx * 0.3, -2.5, 2.5)
    }
    /// Where tongue i's tip is at time tt: [x, y, height].
    pub fn tip(&self, i: usize, tt: f64) -> [f64; 3] {
        let h = self.height(i, tt);
        [self.x + self.tt[i].dx + self.sweep(i, tt, h) * 0.85, self.y + self.tt[i].y - h * 0.88 + 3.0, h]
    }
}

struct Plume {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    life: f64,
    s: f64,
}
struct Shed {
    i: usize,
    fire: f64,
    sl: f64,
    ox: f64,
    oy: f64,
    vx: f64,
    vy: f64,
    s: f64,
    f: f64,
    life: f64,
}
struct Lick {
    i: usize,
    vx: f64,
    vy: f64,
    s: f64,
    life: f64,
}
struct Ember {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    life: f64,
    s: f64,
    a: f64,
    b: f64,
}

/// A fire for loops, drawn from t alone: tongues `tt_defs` from the base (o.x, o.y), back row first then outer
/// to inner; licks torn off their tips, flame puffs that burn out into smoke, a smoke plume, embers, light.
pub fn burn(p: &mut Painter, t: f64, tongues: &[TongueDef], o: BurnOpts) -> Burn {
    let BurnOpts { h: hh, d, nl, s, height: hc, x: bx, y: by, spread: w, glow: g, .. } = o;
    let nf = |rate: f64, seed: f64, off: f64| nl.at(t, rate, seed, off);
    let smoke = mix(*SMOKE1, hh[6], 0.25);
    let emb = [hh[1], hh[2], hh[4], hh[6]];
    let glow = mix(mix(hh[3], hh[4], 0.5), WHITE, 0.25);
    let r = rng!(s, 77);
    let count = |rate: f64| js::round(rate * d) as usize;
    let tt: Vec<Tongue> = tongues
        .iter()
        .enumerate()
        .map(|(i, &[dx, dy, h, wd, back])| {
            let dx = dx + r.range(-0.3, 0.3);
            let h2 = 2.0 + hc * h * r.range(0.92, 1.08);
            let w2 = wd * r.range(0.92, 1.08);
            Tongue { dx, y: dy, h: h2, w: w2, back: back != 0.0 && !back.is_nan(), env: h, n: (s * 7.0 + i as f64) * 13.0 }
        })
        .collect();
    let mut b = Burn { tt, nl, s, x: bx, y: by, lean: o.lean, fl: 0.0 };
    b.fl = b.fla(t);
    let fl = b.fl;
    let n_t = b.tt.len();
    let tongue_at = |p: &mut Painter, b: &Burn, i: usize| {
        let tg = &b.tt[i];
        let h = b.height(i, t);
        let layers = if tg.back { BACK_LAYERS } else if tg.w > 2.2 { BIG_LAYERS } else { LAYERS };
        flame_tongue(p, bx + tg.dx, by + tg.y, h, tg.w, b.sweep(i, t, h), &nf, tg.n, hh, layers, 0.5, 1.1 + h * 0.04);
    };

    // the plume: each puff keeps the sway the plume had when it left, so the wiggle climbs it
    let (sl0, sl1) = (o.smoke_life[0], o.smoke_life[1]);
    let (smoke_size, wind) = (o.smoke_size, o.wind);
    looped(
        t,
        d,
        count(o.smoke),
        s + 300.0,
        |r, _| {
            let x = r.range(-w, w) * 0.7;
            let y = -hc * 0.8 - r.range(0.0, 6.0);
            let vx = r.range(-2.0, 2.0);
            let vy = -r.range(10.0, 17.0);
            let life = r.range(sl0, sl1);
            let s = r.range(0.7, 1.1) * smoke_size;
            Plume { x, y, vx, vy, life, s }
        },
        |q| q.life,
        |q, age, _| {
            let [x, y, _, _] = drift(q.x, q.y, q.vx, q.vy, age, wind, -20.0, 1.6, 1.0);
            smoke_puff(p, bx + x + nl.at(t - age, 0.8, s + 60.0, 0.0) * (1.5 + 2.5 * age), by + y, 1.0 - age / q.life, q.s, smoke, false, 1.0);
        },
    );
    // flame puffs shed from the tips
    let mut puffs: Vec<[f64; 5]> = Vec::new();
    looped(
        t,
        d,
        n_t * count(o.puffs),
        s + 200.0,
        |r, j| {
            let i = j % n_t;
            let fire = r.range(0.14, 0.3);
            let smokes = r.chance(0.45);
            let sl = r.range(0.8, 1.4);
            let ox = r.range(-1.0, 1.0);
            let oy = r.range(0.0, 4.0);
            let vx = r.range(-4.0, 4.0);
            let vy = -r.range(15.0, 30.0);
            let sz = r.range(0.8, 1.6) * (0.8 + 0.6 * b.tt[i].env);
            let f = r.next();
            Shed { i, fire, sl, ox, oy, vx, vy, s: sz, f, life: fire + (if smokes { 1.4 } else { 0.0 }) }
        },
        |q| q.life,
        |q, age, _| {
            let [tx, ty, _] = b.tip(q.i, t - age);
            let [x, y, vx, vy] = drift(tx + q.ox, ty + q.oy, q.vx, q.vy, js::min(age, q.fire), 0.0, -95.0, 5.0, 3.2);
            if age < q.fire {
                puffs.push([x, y, 1.0 - age / q.fire, q.s, q.f]);
                return;
            }
            if age - q.fire > q.sl {
                return;
            }
            let [sx, sy, _, _] = drift(x, y, vx * 0.6, vy * 0.6 - 6.0, age - q.fire, wind, -16.0, 1.6, 1.2);
            smoke_puff(p, sx, sy, 1.0 - (age - q.fire) / q.sl, q.s * 0.7, 0, false, 1.0);
        },
    );
    for i in 0..n_t {
        if b.tt[i].back {
            tongue_at(p, &b, i);
        }
    }
    for i in 0..n_t {
        if !b.tt[i].back {
            tongue_at(p, &b, i);
        }
    }
    if let Some(mid) = o.mid {
        mid(p, fl);
    }
    // licks torn off the tips, rising and shrinking
    looped(
        t,
        d,
        n_t * count(o.licks),
        s + 220.0,
        |r, j| {
            let vx = r.range(-3.0, 3.0);
            let vy = -r.range(12.0, 22.0);
            let sz = r.range(0.9, 1.6) * (0.8 + 0.5 * b.tt[j % n_t].env);
            Lick { i: j % n_t, vx, vy, s: sz, life: 0.26 }
        },
        |q| q.life,
        |q, age, _| {
            let [tx, ty, _] = b.tip(q.i, t - age);
            lick(p, tx + q.vx * age, ty - 2.0 + q.vy * age, 1.0 - age / q.life, q.s, hh);
        },
    );
    for &[x, y, k, sz, f] in &puffs {
        fire_puff(p, x, y, k, sz, f, hh, 0.18, 0.0, -1.0);
    }
    // embers carried up by the heat, wandering and cooling
    looped(
        t,
        d,
        count(o.embers),
        s + 500.0,
        |r, _| {
            let x = r.range(-w, w);
            let y = -r.range(hc * 0.3, hc * 0.8);
            let vx = r.range(-15.0, 15.0);
            let vy = -r.range(25.0, 60.0);
            let life = r.range(1.1, 2.4);
            let sz = if r.chance(0.15) { 2.0 } else { r.range(1.0, 1.6) };
            let a = r.range(0.0, 6.3);
            let bb = r.range(0.0, 6.3);
            Ember { x, y, vx, vy, life, s: sz, a, b: bb }
        },
        |q| q.life,
        |q, age, _| {
            let [x, y, _, _] = drift(q.x, q.y, q.vx, q.vy, age, 0.0, -30.0, 1.6, 1.6);
            ember(
                p,
                bx + x + 7.0 * (js::sin(age * 2.3 + q.a) - js::sin(q.a)),
                by + y + 2.0 * (js::sin(age * 3.0 + q.b) - js::sin(q.b)),
                1.0 - age / q.life,
                q.s,
                &emb,
                age * 40.0 + q.a,
            );
        },
    );
    // light: a broad warm wash, lights on the flames, a hot heart at the base
    if g > 0.0 {
        let r1 = o.glow_r;
        let lx = bx + b.lean(t) * 12.0;
        p.glow(lx, by - hc * 0.35, r1 * 1.5, glow, 0.22 * fl * g);
        p.glow(lx, by - hc * 0.75, r1, glow, 0.34 * fl * g);
        p.glow(bx, by - hc * 0.2, r1 * 0.32, hh[2], 0.2 * fl * g);
        p.glow(bx, by - 2.0, 8.0, hh[0], 0.14 * fl * g);
    }
    b
}
