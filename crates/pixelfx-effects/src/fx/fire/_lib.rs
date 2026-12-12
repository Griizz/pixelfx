//! Shared by the fire effects (port of `fire/_lib.js`). Flame tongues, licks, flame puffs that cool into smoke,
//! embers and sparks, with their motion in closed form so looping effects can draw them from t alone.
//! The tongue, lick, puff, smoke, ember and spark recipes are adapted from Sprite Fusion's open-source fire
//! (https://www.spritefusion.com/pixel-art-vfx/fire), MIT License, Copyright (c) 2026 Hugo Duprez.

#![allow(dead_code)]

use pixelfx::core::bounds::{self, ellipse_reach, glow_radius, ray_reach, reach, Fly};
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

/// Calls `f(p, sx, sy)` for each screen pixel whose centre is in the disc of radius r round local (x, y), in screen
/// space. The tests are measured from the placement, so a whole origin cannot flip a pixel at an exact tie; the
/// screen rows and columns only pick the candidates, with a pixel to spare.
fn disc_cells(p: &mut Painter, x: f64, y: f64, r: f64, mut f: impl FnMut(&mut Painter, f64, f64)) {
    let (tx, ty) = (p.to_x(0.0, 0.0), p.to_y(0.0, 0.0));
    let (ex, ey) = (p.offset_x(x, y), p.offset_y(x, y));
    let (cx, cy) = (tx + ex, ty + ey);
    let r2 = r * r;
    let mut sy = (cy - r).floor() - 1.0;
    while sy <= (cy + r).ceil() + 1.0 {
        let dy = (sy + 0.5 - ty) - ey;
        let s2 = r2 - dy * dy;
        if s2 >= 0.0 {
            let s = s2.sqrt();
            let mut sx = (cx - s - 0.5).ceil() - 1.0;
            while sx <= (cx + s - 0.5).floor() + 1.0 {
                let u = sx + 0.5 - tx;
                if ex - s <= u && u <= ex + s {
                    f(p, sx, sy);
                }
                sx += 1.0;
            }
        }
        sy += 1.0;
    }
}

/// A solid disc drawn straight in screen space (fast; a disc looks the same mirrored or turned).
pub fn solid(p: &mut Painter, x: f64, y: f64, r: f64, c: u32) {
    if r < 0.6 {
        return p.px(x, y, c);
    }
    disc_cells(p, x, y, r, |p, sx, sy| p.put(sx, sy, c, 1.0));
}

/// A translucent disc in screen space: smoke and haze.
pub fn soft(p: &mut Painter, x: f64, y: f64, r: f64, c: u32, a: f64) {
    if a <= 0.004 {
        return;
    }
    if r < 0.5 {
        return p.blend(x, y, c, a);
    }
    disc_cells(p, x, y, r, |p, sx, sy| p.blend_px(sx, sy, c, a));
}

/// A flame puff's glow is `r * PUFF_GLOW.0 + PUFF_GLOW.1` wide, `r` at most its `size`.
pub const PUFF_GLOW: (f64, f64) = (2.4, 2.0);
/// Smoke's radius is `size * (SMOKE_R.0 + swell * SMOKE_R.1 + age * SMOKE_GROW)`, the grow for plain and big.
pub const SMOKE_R: (f64, f64) = (0.65, 0.45);
pub const SMOKE_GROW: (f64, f64) = (0.4, 0.5);
/// A big ember's light is this wide.
pub const EMBER_GLOW: f64 = 8.0;
/// A spark's streak is at most this long.
pub const SPARK_LEN: f64 = 9.0;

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
        p.glow(x, y, r * PUFF_GLOW.0 + PUFF_GLOW.1, c, glow_k * k);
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
    let r = size * (SMOKE_R.0 + js::min(1.0, age * 2.5) * SMOKE_R.1 + age * (if big { SMOKE_GROW.1 } else { SMOKE_GROW.0 }));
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
        p.glow(x, y, EMBER_GLOW, c, 0.4 * k);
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
    let len = js::min(SPARK_LEN, 1.0 + sp * 0.022);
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

/// A range `[lo, hi]`.
pub type Span = [f64; 2];
/// A draw from `s`.
pub fn between(r: &Rng, s: Span) -> f64 {
    r.range(s[0], s[1])
}

// ---- the shapes of a flame's motion and what it sheds. Every number that decides how far a fire reaches sits
// here, read by the drawing and by `burn_reach`/`tongue_reach`; the drift triples are (accel y, drag x, drag y).
/// A tongue's height is `h * (1 + H_SWING * noise + LEAP.1 * max(0, noise - LEAP.0))`, at most `h * 1.88`.
pub const H_SWING: f64 = 0.25;
pub const LEAP: (f64, f64) = (0.55, 1.4);
/// A tip's sweep: `noise * (1 + h * SWEEP.0) + lean * h * SWEEP.1 - clamp(dx * SWEEP.2, ±SWEEP.3)`.
pub const SWEEP: (f64, f64, f64, f64) = (0.08, 0.9, 0.3, 2.5);
/// Where a tip sits: its sweep times `.0`, up by `.1` of its height, down by `.2`.
pub const TIP: (f64, f64, f64) = (0.85, 0.88, 3.0);
/// A tongue's edge is torn by noise of `TONGUE_JIT` and swayed by `WOB.0 + h * WOB.1`.
pub const TONGUE_JIT: f64 = 0.5;
pub const WOB: (f64, f64) = (1.1, 0.04);
const TONGUE_DX: f64 = 0.3;
const TONGUE_BASE: f64 = 2.0;
const TONGUE_H: Span = [0.92, 1.08];
const TONGUE_W: Span = [0.92, 1.08];
// the smoke plume
const PLUME_X: f64 = 0.7;
const PLUME_Y: (f64, Span) = (0.8, [0.0, 6.0]);
const PLUME_VX: Span = [-2.0, 2.0];
const PLUME_VY: Span = [10.0, 17.0];
const PLUME_SIZE: Span = [0.7, 1.1];
pub const PLUME_PULL: (f64, f64, f64) = (-20.0, 1.6, 1.0);
const PLUME_SWAY: (f64, f64) = (1.5, 2.5);
// the puffs shed from the tips: burn `SHED_FIRE`, some then smoke for up to `SHED_SL[1]` more
pub const SHED_FIRE: Span = [0.14, 0.3];
pub const SHED_SMOKES: f64 = 0.45;
pub const SHED_SL: Span = [0.8, 1.4];
pub const SHED_OX: Span = [-1.0, 1.0];
pub const SHED_OY: Span = [0.0, 4.0];
pub const SHED_VX: Span = [-4.0, 4.0];
pub const SHED_VY: Span = [15.0, 30.0];
pub const SHED_SIZE: Span = [0.8, 1.6];
pub const SHED_ENV: (f64, f64) = (0.8, 0.6);
pub const SHED_PULL: (f64, f64, f64) = (-95.0, 5.0, 3.2);
/// The smoke starts at `.0` of the puff's speed, lifted by `.1`, a size of `.2` of its puff.
pub const SHED_SMOKE: (f64, f64, f64) = (0.6, -6.0, 0.7);
pub const SHED_SMOKE_PULL: (f64, f64, f64) = (-16.0, 1.6, 1.2);
// the licks torn off the tips
pub const LICK_VX: Span = [-3.0, 3.0];
pub const LICK_VY: Span = [12.0, 22.0];
pub const LICK_SIZE: Span = [0.9, 1.6];
pub const LICK_ENV: (f64, f64) = (0.8, 0.5);
pub const LICK_LIFE: f64 = 0.26;
pub const LICK_LIFT: f64 = 2.0;
// the embers
pub const EMBER_Y: Span = [0.3, 0.8];
pub const EMBER_VX: Span = [-15.0, 15.0];
pub const EMBER_VY: Span = [25.0, 60.0];
pub const EMBER_LIFE: Span = [1.1, 2.4];
pub const EMBER_BIG: f64 = 0.15;
pub const EMBER_SIZE: Span = [1.0, 1.6];
pub const EMBER_PULL: (f64, f64, f64) = (-30.0, 1.6, 1.6);
/// An ember wanders sideways by up to `.0 * 2` and up and down by `.1 * 2`.
pub const EMBER_SWAY: (f64, f64) = (7.0, 2.0);
// the light: the wash leans by `lean * BURN_LEAN_LIGHT`; (rise as a share of height, radius as a share of `glow_r`)
const BURN_LEAN_LIGHT: f64 = 12.0;
const BURN_LIGHT: [(f64, f64, f64); 3] = [(0.35, 1.5, 0.22), (0.75, 1.0, 0.34), (0.2, 0.32, 0.2)];
const BURN_HEART: (f64, f64, f64) = (2.0, 8.0, 0.14);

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
        let leap = js::max(0.0, self.nl.at(tt, 2.6, n + 70.0, 0.0) - LEAP.0) * LEAP.1;
        (h + H_SWING * h * self.nl.at(tt, 3.3, n, 0.0) + h * leap) * (0.9 + 0.1 * self.fla(tt))
    }
    fn sweep(&self, i: usize, tt: f64, h: f64) -> f64 {
        self.nl.at(tt, 2.2, self.tt[i].n + 40.0, 0.0) * (1.0 + h * SWEEP.0) + self.lean(tt) * h * SWEEP.1 - clamp(self.tt[i].dx * SWEEP.2, -SWEEP.3, SWEEP.3)
    }
    /// Where tongue i's tip is at time tt: [x, y, height].
    pub fn tip(&self, i: usize, tt: f64) -> [f64; 3] {
        let h = self.height(i, tt);
        [self.x + self.tt[i].dx + self.sweep(i, tt, h) * TIP.0, self.y + self.tt[i].y - h * TIP.1 + TIP.2, h]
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
            let dx = dx + r.range(-TONGUE_DX, TONGUE_DX);
            let h2 = TONGUE_BASE + hc * h * between(&r, TONGUE_H);
            let w2 = wd * between(&r, TONGUE_W);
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
        flame_tongue(p, bx + tg.dx, by + tg.y, h, tg.w, b.sweep(i, t, h), &nf, tg.n, hh, layers, TONGUE_JIT, WOB.0 + h * WOB.1);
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
            let x = r.range(-w, w) * PLUME_X;
            let y = -hc * PLUME_Y.0 - between(r, PLUME_Y.1);
            let vx = between(r, PLUME_VX);
            let vy = -between(r, PLUME_VY);
            let life = r.range(sl0, sl1);
            let s = between(r, PLUME_SIZE) * smoke_size;
            Plume { x, y, vx, vy, life, s }
        },
        |q| q.life,
        |q, age, _| {
            let [x, y, _, _] = drift(q.x, q.y, q.vx, q.vy, age, wind, PLUME_PULL.0, PLUME_PULL.1, PLUME_PULL.2);
            smoke_puff(p, bx + x + nl.at(t - age, 0.8, s + 60.0, 0.0) * (PLUME_SWAY.0 + PLUME_SWAY.1 * age), by + y, 1.0 - age / q.life, q.s, smoke, false, 1.0);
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
            let fire = between(r, SHED_FIRE);
            let smokes = r.chance(SHED_SMOKES);
            let sl = between(r, SHED_SL);
            let ox = between(r, SHED_OX);
            let oy = between(r, SHED_OY);
            let vx = between(r, SHED_VX);
            let vy = -between(r, SHED_VY);
            let sz = between(r, SHED_SIZE) * (SHED_ENV.0 + SHED_ENV.1 * b.tt[i].env);
            let f = r.next();
            Shed { i, fire, sl, ox, oy, vx, vy, s: sz, f, life: fire + (if smokes { SHED_SL[1] } else { 0.0 }) }
        },
        |q| q.life,
        |q, age, _| {
            let [tx, ty, _] = b.tip(q.i, t - age);
            let [x, y, vx, vy] = drift(tx + q.ox, ty + q.oy, q.vx, q.vy, js::min(age, q.fire), 0.0, SHED_PULL.0, SHED_PULL.1, SHED_PULL.2);
            if age < q.fire {
                puffs.push([x, y, 1.0 - age / q.fire, q.s, q.f]);
                return;
            }
            if age - q.fire > q.sl {
                return;
            }
            let [sx, sy, _, _] = drift(x, y, vx * SHED_SMOKE.0, vy * SHED_SMOKE.0 + SHED_SMOKE.1, age - q.fire, wind, SHED_SMOKE_PULL.0, SHED_SMOKE_PULL.1, SHED_SMOKE_PULL.2);
            smoke_puff(p, sx, sy, 1.0 - (age - q.fire) / q.sl, q.s * SHED_SMOKE.2, 0, false, 1.0);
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
            let vx = between(r, LICK_VX);
            let vy = -between(r, LICK_VY);
            let sz = between(r, LICK_SIZE) * (LICK_ENV.0 + LICK_ENV.1 * b.tt[j % n_t].env);
            Lick { i: j % n_t, vx, vy, s: sz, life: LICK_LIFE }
        },
        |q| q.life,
        |q, age, _| {
            let [tx, ty, _] = b.tip(q.i, t - age);
            lick(p, tx + q.vx * age, ty - LICK_LIFT + q.vy * age, 1.0 - age / q.life, q.s, hh);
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
            let y = -r.range(hc * EMBER_Y[0], hc * EMBER_Y[1]);
            let vx = between(r, EMBER_VX);
            let vy = -between(r, EMBER_VY);
            let life = between(r, EMBER_LIFE);
            let sz = if r.chance(EMBER_BIG) { 2.0 } else { between(r, EMBER_SIZE) };
            let a = r.range(0.0, 6.3);
            let bb = r.range(0.0, 6.3);
            Ember { x, y, vx, vy, life, s: sz, a, b: bb }
        },
        |q| q.life,
        |q, age, _| {
            let [x, y, _, _] = drift(q.x, q.y, q.vx, q.vy, age, 0.0, EMBER_PULL.0, EMBER_PULL.1, EMBER_PULL.2);
            ember(
                p,
                bx + x + EMBER_SWAY.0 * (js::sin(age * 2.3 + q.a) - js::sin(q.a)),
                by + y + EMBER_SWAY.1 * (js::sin(age * 3.0 + q.b) - js::sin(q.b)),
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
        let lx = bx + b.lean(t) * BURN_LEAN_LIGHT;
        p.glow(lx, by - hc * BURN_LIGHT[0].0, r1 * BURN_LIGHT[0].1, glow, BURN_LIGHT[0].2 * fl * g);
        p.glow(lx, by - hc * BURN_LIGHT[1].0, r1 * BURN_LIGHT[1].1, glow, BURN_LIGHT[1].2 * fl * g);
        p.glow(bx, by - hc * BURN_LIGHT[2].0, r1 * BURN_LIGHT[2].1, hh[2], BURN_LIGHT[2].2 * fl * g);
        p.glow(bx, by - BURN_HEART.0, BURN_HEART.1, hh[0], BURN_HEART.2 * fl * g);
    }
    b
}

// ---- Reach: how far a fire reaches from its origin. The numbers are the drawing's own (the consts above, each
// effect's own); these turn them into boxes. Generic ones (`drift_box`, the flights) could live in `core::bounds`.

/// The x range of a box.
pub fn xs(e: &Extent) -> Span {
    [-e.l, e.r]
}
/// The y range of a box.
pub fn ys(e: &Extent) -> Span {
    [-e.t, e.b]
}
/// `e` wider by `dx` and taller by `dy` on every side.
pub fn widen(e: Extent, dx: f64, dy: f64) -> Extent {
    Extent::new(e.l + dx, e.t + dy, e.r + dx, e.b + dy)
}
/// Every value of `a + b`.
pub fn plus(a: Span, b: Span) -> Span {
    [a[0] + b[0], a[1] + b[1]]
}
/// Every value of `-a`.
pub fn neg(a: Span) -> Span {
    [-a[1], -a[0]]
}
/// Every value of `k * a`.
pub fn times(a: Span, k: f64) -> Span {
    if k < 0.0 {
        [a[1] * k, a[0] * k]
    } else {
        [a[0] * k, a[1] * k]
    }
}
/// The span that holds both.
pub fn hull(a: Span, b: Span) -> Span {
    [a[0].min(b[0]), a[1].max(b[1])]
}

/// A flame's flight: `bounds::drift` with no push of its own, `pull` the `(accel y, drag x, drag y)`.
pub fn flight(x: Span, y: Span, vx: Span, vy: Span, life: f64, pull: (f64, f64, f64)) -> Extent {
    bounds::drift(&Fly::over(x, y, vx, vy, life), [0.0; 2], [pull.0; 2], pull.1, pull.2)
}

/// How far a flame puff of `size` reaches past its centre: its light of strength `glow_k` (`PUFF_GLOW`), or the
/// blobs it throws off to the side, `1.8 size`.
pub fn puff_r(size: f64, glow_k: f64) -> f64 {
    (size * 1.8).max(glow_radius(size * PUFF_GLOW.0 + PUFF_GLOW.1, glow_k)) + 0.5
}
/// A puff of smoke of `size` at its fullest.
pub fn smoke_r(size: f64, big: bool) -> f64 {
    size * (SMOKE_R.0 + SMOKE_R.1 + if big { SMOKE_GROW.1 } else { SMOKE_GROW.0 }) + 0.5
}
/// A lick torn off a tip.
pub fn lick_r(size: f64) -> f64 {
    size + 0.6 + 0.5
}
/// An ember's light (`ember`), a spark's streak and light (`spark`).
pub fn ember_r() -> f64 {
    glow_radius(EMBER_GLOW, 0.4) + 0.5
}
pub const SPARK_R: f64 = SPARK_LEN + 1.5;

/// Engine `P::FIRE` puffs of up to `size` launched from `x`, `y` with `vx`, `vy` and living `life`: up 95, drag 5 and 3.2 and a
/// shove sideways of 30; `smokes` (`Some(big)`) are the smoke they turn into at the end of their life, with 0.6 of the speed
/// the drag has left them (bounded in slices of when the fire ends).
pub fn fire_chain(x: Span, y: Span, vx: Span, vy: Span, life: f64, size: f64, smokes: Option<bool>) -> Extent {
    const SLICES: usize = 6;
    let fire = bounds::drift(&Fly::over(x, y, vx, vy, life), [-30.0, 30.0], [-95.0; 2], 5.0, 3.2);
    let mut e = fire.grow(puff_r(size, 0.18));
    if let Some(big) = smokes {
        let (sl, k, up) = if big { (2.3, 0.85, -23.0) } else { (1.4, 0.7, -16.0) };
        // the speed left `a` seconds in: the launch decayed, what the shove and the lift settle at added
        let left = |a: f64| {
            let (dx, dy) = (js::exp(-5.0 * a), js::exp(-3.2 * a));
            let lift = 95.0 / 3.2 * (1.0 - dy);
            let shove = 6.0 * (1.0 - dx);
            ([vx[0] * dx - shove, vx[1] * dx + shove], [vy[0] * dy - lift, vy[1] * dy - lift])
        };
        for i in 0..SLICES {
            let (a, b) = (life * i as f64 / SLICES as f64, life * (i + 1) as f64 / SLICES as f64);
            let (s0, s1) = (left(a), left(b));
            let svx = times(hull(s0.0, s1.0), 0.6);
            let svy = plus(times(hull(s0.1, s1.1), 0.6), [-6.0; 2]);
            let start = bounds::drift(&Fly::over(x, y, vx, vy, b), [-30.0, 30.0], [-95.0; 2], 5.0, 3.2);
            let smoke = bounds::drift(&Fly::over(xs(&start), ys(&start), svx, svy, sl), [-8.0, 8.0], [up; 2], 1.6, 1.2);
            e = e.union(smoke.grow(smoke_r(size * k, big)));
        }
    }
    e
}
/// Where engine `P::EMBER`s fly (centres): up 30 with a swell of 20 (`sin 3t`), a shove sideways of 45 (`cos 2.3t`), drag 1.6.
/// The shove and the swell oscillate, so they move a body by at most their amplitude through the drag over their frequency,
/// plus the first swing (25 across, 8 up) rather than pushing one way all life.
pub fn ember_box(x: Span, y: Span, vx: Span, vy: Span, life: f64) -> Extent {
    let b = bounds::drift(&Fly::over(x, y, vx, vy, life), [0.0; 2], [-30.0; 2], 1.6, 1.6);
    Extent { l: b.l + 25.0, r: b.r + 25.0, t: b.t + 8.0, b: b.b + 8.0 }
}
/// Where engine `P::BRAND`s fly (centres) before they land on `floor`: gravity 0.8, drag 0.9 along x only.
pub fn brand_box(x: Span, y: Span, vx: Span, vy: Span, life: f64, floor: f64) -> Extent {
    let e = bounds::drift(&Fly::over(x, y, vx, vy, life), [0.0; 2], [0.8 * GRAVITY; 2], 0.9, 0.0);
    Extent { b: e.b.min(floor), ..e }
}

/// A fire's tongues, as the drawing sets them up: `hc` the height every tongue's share is of, `base` a tongue's least
/// height, `dx_jit` how far each is moved sideways, `h_hi` and `w_hi` how much taller and wider than its share, `lean`.
#[derive(Clone, Copy)]
pub struct TongueSet {
    pub hc: f64,
    pub base: f64,
    pub dx_jit: f64,
    pub h_hi: f64,
    pub w_hi: f64,
    pub lean: f64,
}
/// What one tongue covers and where its tip wanders.
pub struct TongueReach {
    pub drawn: Extent,
    pub tip_x: Span,
    pub tip_y: Span,
    pub env: f64,
}
/// The tongue `def` of fire `f` rooted at (`bx`, `by`).
pub fn tongue_reach(bx: f64, by: f64, def: &TongueDef, f: &TongueSet) -> TongueReach {
    let [dx, dy, share, wd, _] = *def;
    // tallest: the leap and the swing at their peak, the flicker at 1
    let h = (f.base + f.hc * share * f.h_hi) * (1.0 + H_SWING + LEAP.1 * (1.0 - LEAP.0));
    let sweep = 1.0 + h * SWEEP.0 + f.lean * h * SWEEP.1 + (SWEEP.2 * (dx.abs() + f.dx_jit)).min(SWEEP.3);
    // a row's half-width, the torn edge, a cell of rounding either side
    let x_reach = sweep + WOB.0 + h * WOB.1 + wd * f.w_hi + TONGUE_JIT + 1.5;
    let (x0, y0) = (bx + dx, by + dy);
    let tip = TIP.0 * sweep + f.dx_jit;
    TongueReach {
        drawn: Extent::new(f.dx_jit + x_reach - x0, h + 1.0 - y0, x0 + f.dx_jit + x_reach, y0 + 1.0),
        tip_x: [x0 - tip, x0 + tip],
        tip_y: [y0 - TIP.1 * h + TIP.2, y0 + TIP.2],
        env: share,
    }
}

/// How far `burn` reaches: its tongues, plume, puffs, licks, embers and light.
pub fn burn_reach(tongues: &[TongueDef], o: &BurnOpts) -> Extent {
    let on = |rate: f64| js::round(rate * o.d) > 0.0;
    let (bx, by, hc, w) = (o.x, o.y, o.height, o.spread);
    let flame = TongueSet { hc, base: TONGUE_BASE, dx_jit: TONGUE_DX, h_hi: TONGUE_H[1], w_hi: TONGUE_W[1], lean: o.lean };
    let mut e = Extent::ZERO;
    let (mut tip_x, mut tip_y, mut env) = ([f64::MAX, f64::MIN], [f64::MAX, f64::MIN], 0.0f64);
    for def in tongues {
        let t = tongue_reach(bx, by, def, &flame);
        e = e.union(t.drawn);
        (tip_x, tip_y, env) = (hull(tip_x, t.tip_x), hull(tip_y, t.tip_y), env.max(t.env));
    }
    let at_base = |b: Extent| b.translate(bx, by);
    if on(o.smoke) {
        let y = -hc * PLUME_Y.0;
        let b = bounds::drift(&Fly::over([-w * PLUME_X, w * PLUME_X], [y - PLUME_Y.1[1], y - PLUME_Y.1[0]], PLUME_VX, neg(PLUME_VY), o.smoke_life[1]), [o.wind; 2], [PLUME_PULL.0; 2], PLUME_PULL.1, PLUME_PULL.2);
        let sway = PLUME_SWAY.0 + PLUME_SWAY.1 * o.smoke_life[1];
        e = e.union(at_base(widen(b, sway, 0.0).grow(smoke_r(PLUME_SIZE[1] * o.smoke_size, false))));
    }
    if !tongues.is_empty() && on(o.puffs) {
        let size = SHED_SIZE[1] * (SHED_ENV.0 + SHED_ENV.1 * env);
        let (vx, vy) = (SHED_VX, neg(SHED_VY));
        let fire = bounds::drift(&Fly::over(plus(tip_x, SHED_OX), plus(tip_y, SHED_OY), vx, vy, SHED_FIRE[1]), [0.0; 2], [SHED_PULL.0; 2], SHED_PULL.1, SHED_PULL.2);
        e = e.union(fire.grow(puff_r(size, 0.18)));
        let vx = times(vx, SHED_SMOKE.0);
        let vy = [vy[0] * SHED_SMOKE.0 + SHED_SMOKE.1, SHED_SMOKE.1];
        let smoke = bounds::drift(&Fly::over(xs(&fire), ys(&fire), vx, vy, SHED_SL[1]), [o.wind; 2], [SHED_SMOKE_PULL.0; 2], SHED_SMOKE_PULL.1, SHED_SMOKE_PULL.2);
        e = e.union(smoke.grow(smoke_r(size * SHED_SMOKE.2, false)));
    }
    if !tongues.is_empty() && on(o.licks) {
        let b = bounds::drift(&Fly::over(tip_x, plus(tip_y, [-LICK_LIFT; 2]), LICK_VX, neg(LICK_VY), LICK_LIFE), [0.0; 2], [0.0; 2], 0.0, 0.0);
        e = e.union(b.grow(lick_r(LICK_SIZE[1] * (LICK_ENV.0 + LICK_ENV.1 * env))));
    }
    if on(o.embers) {
        let b = bounds::drift(&Fly::over([-w, w], neg(times(EMBER_Y, hc)), EMBER_VX, neg(EMBER_VY), EMBER_LIFE[1]), [0.0; 2], [EMBER_PULL.0; 2], EMBER_PULL.1, EMBER_PULL.2);
        e = e.union(at_base(widen(b, 2.0 * EMBER_SWAY.0, 2.0 * EMBER_SWAY.1).grow(ember_r())));
    }
    if o.glow > 0.0 {
        let (l, lean) = (o.glow_r, o.lean * BURN_LEAN_LIGHT);
        for (i, &(rise, r, k)) in BURN_LIGHT.iter().enumerate() {
            let b = reach(bx, by - hc * rise, glow_radius(l * r, k * o.glow));
            e = e.union(if i < 2 { widen(b, lean, 0.0) } else { b });
        }
        e = e.union(reach(bx, by - BURN_HEART.0, glow_radius(BURN_HEART.1, BURN_HEART.2 * o.glow)));
    }
    e.union(at_base(Extent::ZERO))
}
/// What `floor_light` of radii `rx`, `ry` and strength at most `k` at (`x`, `y`) lights.
pub fn floor_light_reach(x: f64, y: f64, rx: f64, ry: f64, k: f64) -> Extent {
    ellipse_reach(x, y, glow_radius(rx, k), glow_radius(ry, k))
}
/// What a `flame_tongue` rooted at (`x`, `y`) covers: `h` tall, `w` its half-width at the base, its tip swept `sx`, its edge torn
/// by `jit` and swayed by `wob`; a cell of rounding either side.
pub fn tongue_box(x: f64, y: f64, h: f64, w: f64, sx: f64, jit: f64, wob: f64) -> Extent {
    let r = sx.abs() + wob + w + jit + 1.5;
    Extent::new(r - x, h + 1.0 - y, x + r, y + 1.0)
}
/// What a `flame_blade` rooted at (`x`, `y`) covers when it points anywhere in the angles `a` (radians): `len` long, `w` its
/// half-width, bent by `bend`, torn by `jit`, swayed by `wob`.
#[allow(clippy::too_many_arguments)]
pub fn blade_box(x: f64, y: f64, a: Span, len: f64, w: f64, bend: f64, jit: f64, wob: f64) -> Extent {
    ray_reach(x, y, a, len, w + bend.abs() + jit + wob + 1.0)
}
/// A fan of things thrown up at `speed` within `lean` radians either side of straight up (`d` in `-pi/2..=pi/2`, positive to
/// the right), cut into `n` slices, each as the `(vx, vy)` spans it needs: bounding the slices apart is much tighter than
/// one box, since a fast sideways throw is a slow upward one.
pub fn fan(d: Span, speed: Span, n: usize) -> Vec<(Span, Span)> {
    (0..n)
        .map(|i| {
            let (d0, d1) = (d[0] + (d[1] - d[0]) * i as f64 / n as f64, d[0] + (d[1] - d[0]) * (i + 1) as f64 / n as f64);
            let s = [js::sin(d0), js::sin(d1)];
            let c = [js::cos(d0).min(js::cos(d1)), if d0 <= 0.0 && d1 >= 0.0 { 1.0 } else { js::cos(d0).max(js::cos(d1)) }];
            (bounds::times(s, speed), neg(bounds::times(c, speed)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    type Drawing = Box<dyn Fn(&mut Painter)>;

    /// The colour cells of a disc drawn at origin `o`, relative to the origin.
    fn cells(o: f64, draw: impl Fn(&mut Painter)) -> Vec<(i64, i64, u32)> {
        let mut f = create_frame(400, 400, 0, 0);
        {
            let mut p = Painter::new(&mut f);
            p.place(o, o, false, 0.0);
            draw(&mut p);
        }
        (0..400 * 400).filter(|&i| f.color[i] != 0).map(|i| ((i % 400) as i64 - o as i64, (i / 400) as i64 - o as i64, f.color[i])).collect()
    }

    #[test]
    fn solid_and_soft_do_not_depend_on_where_the_origin_sits() {
        // A row's edge a few ulps either side of a pixel centre (the row through the disc's centre is half a pixel
        // off it, so its half width is sqrt(r * r - 0.25)): the same pixels at every origin.
        for r in [2.6, 3.7, 5.2] {
            let s = (r * r - 0.25f64).sqrt();
            for n in -8..=8 {
                let x = 5.0 + 0.5 - s + n as f64 * 8.9e-16;
                let discs: [(&str, Drawing); 2] = [("solid", Box::new(move |p| solid(p, x, 0.0, r, 0xffff_0000))), ("soft", Box::new(move |p| soft(p, x, 0.0, r, 0xffff_0000, 0.9)))];
                for (name, draw) in &discs {
                    let want = cells(13.0, draw);
                    assert!(!want.is_empty());
                    for o in [48.0, 70.0, 132.0, 300.0] {
                        assert!(cells(o, draw) == want, "{name} r {r} x {x:.17}: origin {o} differs from origin 13");
                    }
                }
            }
        }
    }

    /// The colour cells of a disc drawn at a whole origin of a small frame, relative to the origin.
    fn small_cells(o: f64, draw: &dyn Fn(&mut Painter)) -> Vec<(i64, i64, u32)> {
        let mut f = create_frame(64, 64, 0, 0);
        {
            let mut p = Painter::new(&mut f);
            p.place(o, o, false, 0.0);
            draw(&mut p);
        }
        (0..64 * 64).filter(|&i| f.color[i] != 0).map(|i| ((i % 64) as i64 - o as i64, (i / 64) as i64 - o as i64, f.color[i])).collect()
    }

    /// Every drawing is the same at the other origins as at the first.
    fn same_at_every_origin(what: &str, draw: &dyn Fn(&mut Painter)) {
        let want = small_cells(16.0, draw);
        assert!(!want.is_empty(), "{what}: nothing drawn");
        for o in [21.0, 30.0, 44.0] {
            assert!(small_cells(o, draw) == want, "{what}: origin {o} differs from origin 16");
        }
    }

    #[test]
    fn discs_with_ties_on_either_side_or_at_the_top_do_not_depend_on_where_the_origin_sits() {
        let ulp = |v: f64, n: i64| f64::from_bits((v.to_bits() as i64 + n * if v < 0.0 { -1 } else { 1 }) as u64);
        // Row ties on both sides of a row through the disc, at a centre y that is exact or not.
        for r in [1.5f64, 2.6, 3.7, 5.2] {
            for y in [0.0f64, 0.3, -1.7, 0.1 + 0.2] {
                for k in [-1.0, 0.0, 2.0] {
                    let dy = (y + k).floor() + 0.5 - y;
                    if r * r <= dy * dy {
                        continue;
                    }
                    let s = (r * r - dy * dy).sqrt();
                    for px in [-3.5, 0.5, 4.5] {
                        for side in [-1.0, 1.0] {
                            for n in -3..=3 {
                                let x = ulp(px - side * s, n);
                                same_at_every_origin("solid", &|p| solid(p, x, y, r, 0xffff_0000));
                                same_at_every_origin("soft", &|p| soft(p, x, y, r, 0xffff_0000, 0.9));
                            }
                        }
                    }
                }
            }
        }
        // The top and bottom pixel: the centre exactly r from a pixel centre.
        for r in [1.3, 2.6, 3.7, 5.2] {
            for sign in [-1.0, 1.0] {
                for x in [0.5, 0.3, -1.2] {
                    for n in -4..=4 {
                        let y = ulp(0.5 + sign * r, n);
                        same_at_every_origin("solid", &|p| solid(p, x, y, r, 0xffff_0000));
                        same_at_every_origin("soft", &|p| soft(p, x, y, r, 0xffff_0000, 0.9));
                    }
                }
            }
        }
    }
}
