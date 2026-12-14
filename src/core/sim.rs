//! Simulated particles, debris and lights (port of `sim.js`), for effects that want real physics.
//! Adapted from Sprite Fusion's open-source pixel art VFX (https://www.spritefusion.com/pixel-art-vfx),
//! MIT License, Copyright (c) 2026 Hugo Duprez.

use super::color::{hex, mix, scale, WHITE};
use super::js;
use super::math::{clamp, Rng, TAU};
use super::painter::{Layer, Pass, Painter};
use std::sync::LazyLock;

pub const GRAVITY: f64 = 950.0; // px/s²
const CROSS: [[f64; 2]; 4] = [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]];
const DIAG: [[f64; 2]; 4] = [[1.0, 1.0], [1.0, -1.0], [-1.0, 1.0], [-1.0, -1.0]];
static HOT: LazyLock<[u32; 4]> = LazyLock::new(|| [hex("#fff3a6"), hex("#ffe26b"), hex("#ff8a2a"), hex("#f2561d")]);
/// Fire from white-hot to smouldering: the ramp FIRE puffs walk down.
pub static FIRE_RAMP: LazyLock<Vec<u32>> = LazyLock::new(|| {
    ["#ffffff", "#fff3a6", "#ffe26b", "#ffc23d", "#ff8a2a", "#f2561d", "#c9281f", "#8a1f17", "#4a1712"].iter().map(|s| hex(s)).collect()
});
/// Smoke from fresh to thin.
pub static SMOKE_RAMP: LazyLock<Vec<u32>> =
    LazyLock::new(|| ["#7b6f72", "#5d5660", "#433d48", "#2b2630", "#1a171e"].iter().map(|s| hex(s)).collect());
fn ramp_at(r: &[u32], t: f64) -> u32 {
    r[js::min(r.len() as f64 - 1.0, js::max(0.0, (t * r.len() as f64).floor())) as usize]
}

/// Particle kinds (`P.SPARK` → `P::SPARK`).
pub struct P;
impl P {
    pub const SPARK: u8 = 0;
    pub const MOTE: u8 = 1;
    pub const STREAK: u8 = 2;
    pub const FLAKE: u8 = 3;
    pub const VAPOUR: u8 = 4;
    pub const DUST: u8 = 5;
    pub const STAR: u8 = 6;
    pub const EMBER: u8 = 7;
    pub const SMOKE: u8 = 8;
    pub const FIRE: u8 = 9;
    pub const BRAND: u8 = 10;
    pub const GRIT: u8 = 11;
}
/// Particle flags: SMOKES, BIG, BACK (`PF.BACK` → `PF::BACK`).
pub struct PF;
impl PF {
    pub const SMOKES: u32 = 1;
    pub const BIG: u32 = 2;
    pub const BACK: u32 = 4;
}
#[inline]
fn soft(k: u8) -> bool {
    k == P::VAPOUR || k == P::DUST || k == P::SMOKE
}

/// One simulated particle.
#[derive(Clone, Copy, Debug)]
pub struct Particle {
    pub k: u8,
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub life: f64,
    pub max: f64,
    pub col: u32,
    pub size: f64,
    pub seed: f64,
    pub delay: f64,
    pub flag: u32,
}

/// `new Particles(opts)` options: `{ rng, seed, ground, sparks, haze }` (onLand: see `update_with`).
#[derive(Default)]
pub struct ParticlesOpts {
    /// `rng`: share an Rng (pass `R.clone()`).
    pub rng: Option<Rng>,
    pub seed: Option<f64>,
    /// `ground: (x) => floor y`
    pub ground: Option<Box<dyn Fn(f64) -> f64 + Send>>,
    /// `sparks: [head..tail]` colors for SPARK and EMBER.
    pub sparks: Option<Vec<u32>>,
    /// `haze`: the color vapour glows with.
    pub haze: Option<u32>,
}

/// A particle system: spawn(kind, ...); update(dt); draw(p, pass).
pub struct Particles {
    /// `R`: the system's rng (shared with whoever passed it in).
    pub r: Rng,
    pub list: Vec<Particle>,
    pub t: f64,
    pub ground: Box<dyn Fn(f64) -> f64 + Send>,
    pub sparks: Vec<u32>,
    pub haze: Option<u32>,
    /// How strongly each kind (indexed by kind) throws light when drawn inside `Painter::glowing`, as a share of the
    /// scope's strength: the kinds that glowed on their own are 1, the rest 0. Vapour's is its haze's.
    pub glow: [f64; 12],
}

impl Particles {
    pub fn new(o: ParticlesOpts) -> Particles {
        Particles {
            r: o.rng.unwrap_or_else(|| Rng::new(o.seed.unwrap_or(1.0))),
            list: Vec::new(),
            t: 0.0,
            ground: o.ground.unwrap_or_else(|| Box::new(|_| f64::INFINITY)),
            sparks: o.sparks.unwrap_or_else(|| HOT.to_vec()),
            haze: o.haze,
            glow: {
                let mut g = [0.0; 12];
                for k in [P::SPARK, P::MOTE, P::STREAK, P::STAR, P::EMBER, P::FIRE, P::BRAND] {
                    g[k as usize] = 1.0;
                }
                g[P::VAPOUR as usize] = if o.haze.is_some_and(|h| h != 0) { 1.0 } else { 0.0 };
                g
            },
        }
    }
    /// `spawn(k, x, y, vx, vy, life, col = WHITE, size = 1, delay = 0, flag = 0)`; col 0 lets FIRE and
    /// SMOKE use their own ramps.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn(&mut self, k: u8, x: f64, y: f64, vx: f64, vy: f64, life: f64, col: u32, size: f64, delay: f64, flag: u32) {
        let seed = self.r.next() * 100.0;
        self.list.push(Particle { k, x, y, vx, vy, life, max: life, col, size, seed, delay, flag });
    }
    pub fn count(&self) -> usize {
        self.list.len()
    }
    /// `update(dt)` with no `onLand`.
    pub fn update(&mut self, dt: f64) {
        self.update_with(dt, |_, _| {});
    }
    /// `update(dt)` for a system built with `onLand: (x, y) => ...`: on_land is called the moment a BRAND hits
    /// the floor, exactly where JS calls it.
    pub fn update_with(&mut self, dt: f64, mut on_land: impl FnMut(f64, f64)) {
        self.t += dt;
        let r = self.r.clone();
        let t = self.t;
        let mut i = self.list.len();
        while i > 0 {
            i -= 1;
            let mut p = self.list[i];
            if p.delay > 0.0 {
                p.delay -= dt;
                self.list[i] = p;
                continue;
            }
            p.life -= dt;
            if p.life <= 0.0 {
                if p.k == P::FIRE && p.flag & PF::SMOKES != 0 {
                    let big = p.flag & PF::BIG != 0;
                    let life = if big { r.range(1.3, 2.3) } else { r.range(0.8, 1.4) };
                    self.spawn(P::SMOKE, p.x, p.y, p.vx * 0.6, p.vy * 0.6 - 6.0, life, 0, p.size * (if big { 0.85 } else { 0.7 }), 0.0, if big { PF::BIG } else { 0 });
                }
                self.list.remove(i);
                continue;
            }
            match p.k {
                P::FIRE => {
                    p.vy -= 95.0 * dt;
                    p.vx += js::sin(t * 17.0 + p.seed) * 30.0 * dt;
                    p.vx -= p.vx * 5.0 * dt;
                    p.vy -= p.vy * 3.2 * dt;
                }
                P::GRIT => {
                    p.vy += GRAVITY * dt;
                    p.vx -= p.vx * 0.8 * dt;
                    let g = (self.ground)(p.x);
                    let ny = p.y + p.vy * dt;
                    p.x += p.vx * dt;
                    if p.vy > 0.0 && p.y <= g && ny >= g {
                        p.y = g - 0.25;
                        if p.vy > 130.0 && r.chance(0.4) {
                            p.vy = -p.vy * 0.25;
                            p.vx = p.vx * 0.5 + r.range(-10.0, 10.0);
                        } else {
                            p.vx = 0.0;
                            p.vy = 0.0;
                            p.life = js::min(p.life, 0.5);
                        }
                    } else {
                        p.y = ny;
                    }
                    self.list[i] = p;
                    continue;
                }
                P::BRAND => {
                    // a burning chunk: arcs, trails flame, and starts a little fire where it lands
                    p.vy += GRAVITY * 0.8 * dt;
                    p.vx -= p.vx * 0.9 * dt;
                    if r.chance(0.9 * js::min(1.0, dt * 60.0)) {
                        let vx = p.vx * 0.1 + r.range(-7.0, 7.0);
                        let vy = p.vy * 0.1 - 10.0;
                        let life = r.range(0.16, 0.32);
                        let size = r.range(0.9, 1.7) * (0.5 + (p.life / p.max) * 0.6);
                        let flag = if r.chance(0.4) { PF::SMOKES } else { 0 };
                        self.spawn(P::FIRE, p.x, p.y, vx, vy, life, 0, size, 0.0, flag);
                    }
                    let g = (self.ground)(p.x);
                    let ny = p.y + p.vy * dt;
                    p.x += p.vx * dt;
                    if p.vy > 0.0 && p.y <= g && ny >= g {
                        on_land(p.x, g);
                        self.list.remove(i);
                    } else {
                        p.y = ny;
                        self.list[i] = p;
                    }
                    continue;
                }
                P::SPARK => {
                    p.vy += GRAVITY * 0.45 * dt;
                    p.vx -= p.vx * 2.2 * dt;
                    p.vy -= p.vy * 2.2 * dt;
                    let g = (self.ground)(p.x);
                    let ny = p.y + p.vy * dt;
                    p.x += p.vx * dt;
                    if p.vy > 0.0 && p.y <= g && ny >= g {
                        p.vy = -p.vy * 0.45;
                        p.vx *= 0.7;
                        p.y = g - 0.25;
                    } else {
                        p.y = ny;
                    }
                    self.list[i] = p;
                    continue;
                }
                P::STREAK => {
                    p.vx += p.vx * 3.0 * dt;
                    p.vy += p.vy * 3.0 * dt;
                }
                P::FLAKE => {
                    p.vx -= p.vx * 2.2 * dt;
                    p.vy -= p.vy * 2.2 * dt - 35.0 * dt;
                    p.x += js::sin(self.t * 2.5 + p.seed) * 7.0 * dt;
                }
                P::EMBER => {
                    p.vy += (-30.0 + js::sin(t * 3.0 + p.seed) * 20.0) * dt;
                    p.vx += js::cos(t * 2.3 + p.seed) * 45.0 * dt;
                    p.vx -= p.vx * 1.6 * dt;
                    p.vy -= p.vy * 1.6 * dt;
                }
                P::SMOKE => {
                    let big = p.flag & PF::BIG != 0;
                    p.vy -= (if big { 23.0 } else { 16.0 }) * dt;
                    p.vx += js::sin(t * 1.3 + p.seed) * 8.0 * dt;
                    p.vx -= p.vx * 1.6 * dt;
                    p.vy -= p.vy * 1.2 * dt;
                }
                P::MOTE => {
                    p.vx -= p.vx * 0.6 * dt;
                    p.vy -= p.vy * 0.6 * dt;
                }
                _ => {
                    let drag = if soft(p.k) { 4.0 } else { 1.6 };
                    p.vx -= p.vx * drag * dt;
                    p.vy -= p.vy * drag * dt + 5.0 * dt;
                }
            }
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            self.list[i] = p;
        }
    }
    /// `draw(p, pass)`: Some(Back) draws the soft kinds (vapour, dust, smoke) and BACK-flagged ones,
    /// Some(Front) the rest, None all. Soft kinds and sparks go on the Front layer, the rest on the caller's.
    pub fn draw(&self, p: &mut Painter, pass: Option<Pass>) {
        let was = p.layer();
        // Inside `glowing` each kind emits at its own share of the scope's strength, and the raw glows are left out.
        let emitting = p.emitting();
        let base = p.emit;
        for q in &self.list {
            if q.delay > 0.0 {
                continue;
            }
            if emitting {
                p.emit = base * self.glow.get(q.k as usize).copied().unwrap_or(0.0);
            }
            if let Some(l) = pass {
                let ql = if soft(q.k) || q.flag & PF::BACK != 0 { Pass::Back } else { Pass::Front };
                if ql != l {
                    continue;
                }
            }
            p.on(if soft(q.k) || q.k == P::SPARK { Layer::Front } else { was });
            let k = q.life / q.max;
            let x = q.x;
            let y = q.y;
            let h = js::hypot(q.vx, q.vy);
            let sp = if h == 0.0 || h.is_nan() { 1.0 } else { h };
            let ux = q.vx / sp;
            let uy = q.vy / sp;
            match q.k {
                P::SPARK => {
                    let s = &self.sparks;
                    let head = if k > 0.6 { s[0] } else if k > 0.3 { s[1] } else { s[2] };
                    let len = js::min(9.0, 1.0 + sp * 0.022);
                    p.line(x - ux * len, y - uy * len, x - ux * len * 0.4, y - uy * len * 0.4, if k > 0.5 { head } else { s[s.len() - 1] }, 1.0);
                    p.line(x - ux * len * 0.45, y - uy * len * 0.45, x, y, head, 1.0);
                    if !emitting {
                        p.glow(x, y, 3.0, head, 0.45 * k);
                    }
                }
                P::MOTE => {
                    let len = js::min(16.0, 0.5 + sp * 0.026) * q.size;
                    let a = if k < 0.35 { k / 0.35 } else { 1.0 };
                    p.line(x - ux * len, y - uy * len, x - ux * len * 0.35, y - uy * len * 0.35, scale(q.col, 0.55), a);
                    p.line(x - ux * len * 0.4, y - uy * len * 0.4, x, y, q.col, a);
                    if !emitting {
                        p.glow(x, y, 2.5 + q.size, q.col, 0.4 * k);
                    }
                }
                P::STREAK => {
                    let l = clamp(sp / 30.0, 1.0, 7.0);
                    let mut d = l;
                    while d >= 0.0 {
                        let c = if d < 1.0 { WHITE } else if d < l * 0.5 { q.col } else { scale(q.col, 0.6) };
                        p.dot(x - ux * d, y - uy * d, c, if d < l * 0.5 { 1.0 } else { 1.2 - d / l });
                        d -= 0.5;
                    }
                    if !emitting {
                        p.glow(x, y, 4.0, q.col, 0.4);
                    }
                }
                P::FLAKE => {
                    let a = js::min(1.0, k * 3.0);
                    p.dot(x, y, q.col, a);
                    if q.size > 1.3 {
                        for [dx, dy] in CROSS {
                            p.dot(x + dx, y + dy, scale(q.col, 0.8), a * 0.8);
                        }
                    }
                }
                P::VAPOUR => {
                    let r = q.size * (0.6 + (1.0 - k) * 0.9);
                    // vapour's own mass never emits; its haze is a raw glow, scaled by the scope when there is one
                    let at = p.emit;
                    p.emit = 0.0;
                    p.disc(x, y, r, q.col, js::pow(k, 1.3) * 0.45);
                    p.emit = at;
                    if let Some(h) = self.haze {
                        if h != 0 {
                            let s = if emitting { base * self.glow[P::VAPOUR as usize] } else { 1.0 };
                            p.glow(x, y, r * 1.8, h, 0.16 * k * s);
                        }
                    }
                }
                P::DUST => p.disc(x, y, q.size * (0.6 + (1.0 - k) * 0.9), q.col, js::pow(k, 1.3) * 0.7),
                P::SMOKE => {
                    // three soft discs: a body, a denser core sitting low, a lit cap while it's young
                    let age = 1.0 - k;
                    let big = q.flag & PF::BIG != 0;
                    let r = q.size * (0.65 + js::min(1.0, age * 2.5) * 0.45 + age * (if big { 0.5 } else { 0.4 }));
                    let a = js::min(1.0, age * 12.0) * js::min(1.0, k * 2.4) * (if big { 0.7 } else { 0.58 });
                    let c = if q.col != 0 { mix(q.col, ramp_at(&SMOKE_RAMP, age), age) } else { ramp_at(&SMOKE_RAMP, age * 1.05) };
                    p.disc(x, y, r, c, a * 0.45);
                    p.disc(x + r * 0.05, y + r * 0.06, r * 0.74, c, a * 0.62);
                    if age < 0.5 {
                        p.disc(x - r * 0.22, y - r * 0.3, r * 0.5, mix(c, WHITE, 0.12), a * 0.4 * (1.0 - age * 2.0));
                    }
                }
                P::FIRE => {
                    // a ball of flame that cools down the ramp as it rises
                    let age = 1.0 - k;
                    let heat = js::min(0.999, js::pow(age, 0.62) + (q.seed % 1.0) * 0.1);
                    let f = &*FIRE_RAMP;
                    let n = f.len() as f64;
                    let idx = js::min(n - 2.0, (heat * (n - 1.0)).floor());
                    let r = q.size * (0.55 + 0.45 * js::min(1.0, age * 7.0)) * (1.0 - age * 0.55);
                    let c = f[idx as usize];
                    if idx >= n - 2.0 {
                        p.disc(x, y, r, c, js::min(1.0, k * 3.0) * 0.85);
                    } else {
                        p.circle(x, y, r, f[js::min(n - 1.0, idx + 2.0) as usize], 1.0);
                        p.circle(x - r * 0.16, y - r * 0.22, r * 0.78, c, 1.0);
                        if r > 1.6 {
                            p.circle(x, y - r * 0.9, r * 0.42, c, 1.0);
                        }
                        if idx <= 3.0 && r > 1.8 {
                            p.circle(x - r * 0.28, y - r * 0.34, r * 0.36, f[js::max(0.0, idx - 1.0) as usize], 1.0);
                        }
                        if idx < 6.0 && !emitting {
                            p.glow(x, y, r * 2.4 + 2.0, c, 0.18 * k);
                        }
                    }
                }
                P::BRAND => {
                    p.circle(x, y, 1.6, HOT[3], 1.0);
                    p.px(x, y, if js::sin(self.t * 40.0 + q.seed) > 0.0 { HOT[0] } else { HOT[1] });
                    p.px(x + 1.0, y, HOT[1]);
                    if !emitting {
                        p.glow(x, y, 7.0, HOT[2], 0.45);
                    }
                }
                P::GRIT => {
                    if k > 0.25 || k * 4.0 > 0.5 {
                        p.px(x, y, q.col);
                        if q.size >= 2.0 {
                            p.px(x + 1.0, y, q.col);
                            p.px(x, y + 1.0, scale(q.col, 0.8));
                            p.px(x + 1.0, y + 1.0, scale(q.col, 0.7));
                        }
                    }
                }
                P::EMBER => {
                    let c = if k > 0.6 { self.sparks[0] } else if k > 0.3 { self.sparks[1] } else { self.sparks[2] };
                    if k < 0.25 && js::sin(self.t * 40.0 + q.seed) < 0.0 {
                        continue;
                    }
                    p.px(x, y, c);
                    if q.size > 1.5 {
                        p.px(x, y + 1.0, self.sparks[self.sparks.len() - 1]);
                    }
                    if !emitting {
                        p.glow(x, y, 3.0 + q.size, c, 0.35 * k);
                    }
                }
                _ => {
                    // STAR: a twinkling cross, arms set by size
                    let tw = 0.6 + 0.4 * js::sin(self.t * (8.0 + (q.seed % 5.0)) + q.seed);
                    if q.size < 1.0 {
                        if tw * k > 0.25 {
                            p.px(x, y, if tw > 0.8 { WHITE } else { q.col });
                        }
                        if !emitting {
                            p.glow(x, y, 3.0, q.col, 0.4 * k * tw);
                        }
                        continue;
                    }
                    sparkle(p, x, y, q.size * tw * js::min(1.0, k * 3.0), q.col, scale(q.col, 0.75), if emitting { 0.0 } else { 0.5 * k * tw });
                }
            }
        }
        if emitting {
            p.emit = base;
        }
        p.on(was);
    }
}

/// One little fire.
#[derive(Clone, Copy, Debug)]
pub struct Blaze {
    pub x: f64,
    pub y: f64,
    pub life: f64,
    pub max: f64,
    pub acc: f64,
    pub power: f64,
}

/// Little fires burning where something landed (`new Blazes(ps)`): add(x, y, life, power) feeds FIRE puffs
/// into the particle system. JS kept `ps` inside; here `update` takes it, and the rng is shared with it.
pub struct Blazes {
    pub r: Rng,
    pub list: Vec<Blaze>,
}

impl Blazes {
    /// `new Blazes(ps)`
    pub fn new(ps: &Particles) -> Blazes {
        Blazes { r: ps.r.clone(), list: Vec::new() }
    }
    pub fn add(&mut self, x: f64, y: f64, life: f64, power: f64) {
        let acc = self.r.next();
        self.list.push(Blaze { x, y, life, max: life, acc, power });
    }
    pub fn count(&self) -> usize {
        self.list.len()
    }
    /// `update(dt)`; ps is the system passed to `new Blazes(ps)`.
    pub fn update(&mut self, dt: f64, ps: &mut Particles) {
        let r = ps.r.clone();
        let mut i = self.list.len();
        while i > 0 {
            i -= 1;
            let b = &mut self.list[i];
            b.life -= dt;
            if b.life <= 0.0 {
                self.list.remove(i);
                continue;
            }
            let k = b.life / b.max;
            let intensity = b.power * (if k > 0.7 { 1.0 } else { 0.35 + (k / 0.7) * 0.65 });
            b.acc += dt * (6.0 + 16.0 * intensity);
            while b.acc > 1.0 {
                let s = r.range(1.2, 2.8) * intensity;
                let x = b.x + r.range(-1.5, 1.5);
                let vx = r.range(-6.0, 6.0);
                let vy = r.range(-30.0, -12.0);
                let life = r.range(0.28, 0.6);
                let flag = PF::BACK | (if r.chance(0.3) { PF::SMOKES } else { 0 });
                ps.spawn(P::FIRE, x, b.y - s * 0.6, vx, vy, life, 0, s, 0.0, flag);
                if r.chance(0.06) {
                    let vx = r.range(-15.0, 15.0);
                    let vy = r.range(-45.0, -15.0);
                    let life = r.range(0.6, 1.4);
                    ps.spawn(P::EMBER, b.x, b.y - 1.5, vx, vy, life, HOT[2], 1.0, 0.0, PF::BACK);
                }
                b.acc -= 1.0;
            }
        }
    }
    pub fn draw_back(&self, p: &mut Painter) {
        for b in &self.list {
            let k = b.life / b.max;
            p.px(b.x, b.y, if k > 0.4 { if js::sin(b.life * 31.0 + b.x) > 0.0 { HOT[1] } else { HOT[2] } } else { HOT[3] });
            if !p.emitting() {
                p.glow(b.x, b.y, 6.0 + 5.0 * k * b.power, HOT[2], 0.3 * k * b.power);
            }
        }
    }
}

/// Debris kinds (`B.SHARD` → `B::SHARD`).
pub struct B;
impl B {
    pub const SHARD: u8 = 0;
    pub const CHUNK: u8 = 1;
    pub const DRIP: u8 = 2;
}

/// One piece of debris. `Bit { x, y, vx, .., ..Bit::default() }` gives the JS defaults
/// (kind SHARD, s 1, c WHITE, g 1, life 1, the rest 0).
#[derive(Clone, Debug)]
pub struct Bit {
    pub kind: u8,
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub a: f64,
    pub va: f64,
    pub s: f64,
    pub c: u32,
    /// chunk shading, dark to bright
    pub ramp: Option<Vec<u32>>,
    pub g: f64,
    pub drag: f64,
    pub bounce: f64,
    pub life: f64,
    pub max: f64,
    pub rest: bool,
}
impl Default for Bit {
    fn default() -> Self {
        Bit { kind: B::SHARD, x: 0.0, y: 0.0, vx: 0.0, vy: 0.0, a: 0.0, va: 0.0, s: 1.0, c: WHITE, ramp: None, g: 1.0, drag: 0.0, bounce: 0.0, life: 1.0, max: 1.0, rest: false }
    }
}

/// `Bits` options: `{ ground }`.
#[derive(Default)]
pub struct BitsOpts {
    pub ground: Option<Box<dyn Fn(f64) -> f64 + Send>>,
}

/// Rigid debris that tumbles, bounces and settles.
pub struct Bits {
    pub list: Vec<Bit>,
    pub ground: Box<dyn Fn(f64) -> f64 + Send>,
}

static CHUNK_RAMP: LazyLock<Vec<u32>> =
    LazyLock::new(|| ["#1c2030", "#3a4a66", "#6e86a8", "#a8c0dc", "#e8f2ff"].iter().map(|s| hex(s)).collect());

impl Bits {
    pub fn new(o: BitsOpts) -> Bits {
        Bits { list: Vec::new(), ground: o.ground.unwrap_or_else(|| Box::new(|_| f64::INFINITY)) }
    }
    pub fn add(&mut self, mut b: Bit) {
        b.max = b.life;
        self.list.push(b);
    }
    pub fn count(&self) -> usize {
        self.list.len()
    }
    pub fn update(&mut self, dt: f64) {
        let mut i = self.list.len();
        while i > 0 {
            i -= 1;
            let b = &mut self.list[i];
            b.life -= dt;
            if b.life <= 0.0 {
                self.list.remove(i);
                continue;
            }
            if b.rest {
                continue;
            }
            b.vy += GRAVITY * b.g * dt;
            b.vx -= b.vx * b.drag * dt;
            b.vy -= b.vy * b.drag * dt;
            b.x += b.vx * dt;
            b.y += b.vy * dt;
            b.a += b.va * dt;
            let floor = (self.ground)(b.x);
            let sp = b.vy;
            if b.g <= 0.0 || b.y < floor || sp <= 0.0 {
                continue;
            }
            b.y = floor - 0.01;
            if b.kind == B::DRIP {
                b.life = 0.0;
            } else if b.bounce > 0.0 && sp > 70.0 {
                b.vy = -sp * b.bounce;
                b.vx *= 0.7;
                b.va *= 0.6;
            } else {
                b.rest = true;
                b.vx = 0.0;
                b.vy = 0.0;
            }
        }
    }
    pub fn draw(&self, p: &mut Painter) {
        for b in &self.list {
            let a = js::min(1.0, b.life / 0.4);
            let ca = js::cos(b.a);
            let sa = js::sin(b.a);
            if b.kind == B::SHARD {
                let mut d = -b.s / 2.0;
                while d <= b.s / 2.0 {
                    p.dot(b.x + ca * d, b.y + sa * d, if d > b.s / 2.0 - 0.6 { WHITE } else { b.c }, a);
                    d += 0.5;
                }
            } else if b.kind == B::DRIP {
                p.dot(b.x, b.y, b.c, a);
                p.dot(b.x, b.y - 1.0, b.c, a * 0.5);
            } else {
                // a shaded chunk: lit top-left, dark bottom-right, a dark rim
                let r = b.ramp.as_deref().unwrap_or(&CHUNK_RAMP);
                let n = r.len();
                let x = js::round(b.x);
                let y = js::round(b.y);
                let rr = b.s.ceil() + 1.0;
                let mut py = -rr;
                while py <= rr {
                    let mut px = -rr;
                    while px <= rr {
                        let u = (px + 0.5) * ca + (py + 0.5) * sa;
                        let v = -(px + 0.5) * sa + (py + 0.5) * ca;
                        let d = u.abs() / b.s + v.abs() / (b.s * 0.62);
                        if d <= 1.3 {
                            let c = if d > 1.0 {
                                r[0]
                            } else if v < 0.0 {
                                if u < 0.0 { r[n - 1] } else { r[n - 2] }
                            } else if u < 0.0 {
                                r[n - 3]
                            } else {
                                r[js::max(1.0, n as f64 - 4.0) as usize]
                            };
                            p.dot(x + px, y + py, c, a);
                        }
                        px += 1.0;
                    }
                    py += 1.0;
                }
            }
        }
    }
}

/// One light.
#[derive(Clone, Copy, Debug)]
pub struct Light {
    pub x: f64,
    pub y: f64,
    pub r: f64,
    pub color: u32,
    pub k: f64,
    pub life: f64,
    pub max: f64,
}

/// Lights that flare and die: add(x, y, r, color, k, life); update(dt); draw(p).
#[derive(Default)]
pub struct Lights {
    pub list: Vec<Light>,
}
impl Lights {
    pub fn new() -> Lights {
        Lights::default()
    }
    pub fn add(&mut self, x: f64, y: f64, r: f64, color: u32, k: f64, life: f64) {
        self.list.push(Light { x, y, r, color, k, life, max: life });
    }
    pub fn update(&mut self, dt: f64) {
        let mut i = self.list.len();
        while i > 0 {
            i -= 1;
            self.list[i].life -= dt;
            if self.list[i].life <= 0.0 {
                self.list.remove(i);
            }
        }
    }
    pub fn draw(&self, p: &mut Painter) {
        for l in &self.list {
            let k = l.life / l.max;
            p.glow(l.x, l.y, l.r * (0.55 + 0.45 * k), l.color, l.k * k * k);
        }
    }
}

/// A star glint: arms of length arm in color c with tips in tip, a white heart, light.
/// JS defaults: tip = c, k = 0.6.
#[allow(clippy::too_many_arguments)]
pub fn sparkle(p: &mut Painter, x: f64, y: f64, arm: f64, c: u32, tip: u32, k: f64) {
    let n = js::round(arm);
    if n < 1.0 {
        return;
    }
    let bx = x.floor();
    let by = y.floor();
    let mut d = 1.0;
    while d <= n {
        let cc = if d > n * 0.6 { tip } else { c };
        for [dx, dy] in CROSS {
            p.px(bx + dx * d, by + dy * d, cc);
        }
        d += 1.0;
    }
    if n >= 3.0 {
        for [dx, dy] in DIAG {
            p.px(bx + dx, by + dy, c);
        }
    }
    if n >= 6.0 {
        for [dx, dy] in DIAG {
            p.px(bx + dx * 2.0, by + dy * 2.0, tip);
        }
    }
    p.px(bx, by, WHITE);
    p.glow(x, y, 4.0 + n * 2.0, c, k);
}

/// An 8-ray flare: long rays on the axes, shorter between, fading out along their length. ramp dark to bright.
pub fn flare(p: &mut Painter, x: f64, y: f64, l: f64, k: f64, ramp: &[u32]) {
    if l < 1.0 {
        return;
    }
    let n = ramp.len();
    for i in 0..8 {
        let an = (i as f64 * std::f64::consts::PI) / 4.0;
        let len = if i % 4 == 0 { l } else if i % 2 == 0 { l * 0.6 } else { l * 0.3 };
        let ca = js::cos(an);
        let sa = js::sin(an);
        let mut d = 0.0;
        while d <= len {
            let u = d / len;
            p.dot(x + ca * d, y + sa * d, if u < 0.35 { WHITE } else if u < 0.7 { ramp[n - 2] } else { ramp[n - 3] }, if u < 0.6 { 1.0 } else { k * 1.5 * (1.0 - u) + 0.2 });
            d += 0.5;
        }
    }
}

/// A ring on a tilted plane, thickness th inward, alpha k, colored by depth through the band with ramp.
/// keep(angle) picks which part to draw (JS default: everything, `|_| true`). JS default hot = false.
#[allow(clippy::too_many_arguments)]
pub fn band(p: &mut Painter, cx: f64, cy: f64, r: f64, sy: f64, th: f64, k: f64, ramp: &[u32], keep: impl Fn(f64) -> bool, hot: bool) {
    if r <= 0.0 || k <= 0.0 {
        return;
    }
    let n = ramp.len();
    let m = (r * TAU * 1.2).ceil();
    let mut j = 0.0;
    while j < m {
        let ang = (j / m) * TAU;
        let ca = js::cos(ang);
        let sa = js::sin(ang);
        if keep(ang) {
            let mut o = th;
            while o >= 0.0 {
                let u = o / th;
                let c = if u < 0.15 {
                    if hot { WHITE } else { ramp[n - 1] }
                } else if u < 0.4 {
                    ramp[n - 2]
                } else if u < 0.7 {
                    ramp[n - 3]
                } else {
                    ramp[n - 4]
                };
                p.dot(cx + ca * (r - o), cy + sa * (r - o) * sy, c, k * (if u < 0.4 { 1.2 } else { 1.15 - u }));
                o -= 0.5;
            }
        }
        j += 1.0;
    }
}

/// `crystal()` options: `{ a, white, glint }`. JS defaults: a 1, white false, glint -1.
#[derive(Clone, Copy, Debug)]
pub struct CrystalOpts {
    pub a: f64,
    pub white: bool,
    pub glint: f64,
}
impl Default for CrystalOpts {
    fn default() -> Self {
        CrystalOpts { a: 1.0, white: false, glint: -1.0 }
    }
}

/// A faceted crystal spike standing on (x, base), height h, base width w, leaning lean px at the tip,
/// shaded in ramp (dark to bright, 6+ steps).
#[allow(clippy::too_many_arguments)]
pub fn crystal(p: &mut Painter, x: f64, base: f64, h: f64, w: f64, lean: f64, ramp: &[u32], opts: &CrystalOpts) {
    if h < 1.5 {
        return;
    }
    let n = ramp.len();
    let cr = |i: f64| ramp[js::max(0.0, n as f64 - 1.0 - i) as usize];
    let a = opts.a;
    let top = base - h;
    let ridge0 = x - w * 0.14;
    let glint = opts.glint;
    let inside = |px: f64, py: f64| {
        let u = (base - (py + 0.5)) / h;
        (0.0..=1.0).contains(&u) && (px + 0.5 - (x + lean * u)).abs() <= (w / 2.0) * (1.0 - u) + 0.35
    };
    let mut py = top.floor() - 1.0;
    while py < base.ceil() {
        let mut px = (x - w / 2.0 - lean.abs() - 2.0).floor();
        while px <= (x + w / 2.0 + lean.abs() + 2.0).ceil() {
            if !inside(px, py) {
                if inside(px - 1.0, py) || inside(px + 1.0, py) || inside(px, py + 1.0) || (inside(px, py - 1.0) && py < base - 1.0) {
                    p.dot(px, py, ramp[0], a);
                }
                px += 1.0;
                continue;
            }
            if opts.white {
                p.dot(px, py, WHITE, a);
                px += 1.0;
                continue;
            }
            let u = (base - (py + 0.5)) / h;
            let rx = ridge0 + (x + lean - ridge0) * u;
            let c = x + lean * u;
            let hw = (w / 2.0) * (1.0 - u) + 0.35;
            let fx = px + 0.5;
            let mut col = if u > 0.9 {
                WHITE
            } else if (fx - rx).abs() < 0.55 {
                cr(1.0)
            } else if fx < rx {
                if fx - (c - hw) < 1.0 {
                    cr(1.0)
                } else if (fx - (c - hw)) / js::max(1.0, rx - (c - hw)) > 0.55 {
                    cr(2.0)
                } else {
                    cr(3.0)
                }
            } else if c + hw - fx < 1.2 {
                cr(js::min(n as f64 - 2.0, 6.0))
            } else if (fx - rx) / js::max(1.0, c + hw - rx) > 0.5 {
                cr(5.0)
            } else {
                cr(4.0)
            };
            if glint >= 0.0 && fx <= rx + 0.6 {
                let g = (u - glint).abs();
                if g < 0.05 {
                    col = WHITE;
                } else if g < 0.1 {
                    col = cr(1.0);
                }
            }
            p.dot(px, py, col, a);
            px += 1.0;
        }
        py += 1.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::fx::{create_split_frame, painter_for, Frame};
    use crate::core::testkit::{art, drawn};

    const DT: f64 = 1.0 / 120.0;

    fn red() -> u32 {
        hex("#e03030")
    }
    fn at(f: &Frame, l: Layer, x: usize, y: usize) -> u32 {
        f.pixels(l)[y * f.w + x]
    }
    /// A 32 x 32 split frame (painting Base) after `draw` ran on its painter.
    fn scene(draw: impl FnOnce(&mut Painter<'_>)) -> Frame {
        let mut f = create_split_frame(32, 32, 0, 0);
        draw(&mut painter_for(&mut f));
        f
    }
    fn pixels_of(f: &Frame) -> Vec<Vec<u32>> {
        Layer::ALL.iter().map(|&l| f.pixels(l).to_vec()).collect()
    }
    /// A mid-life particle at (16, 16) flying right, so every kind has something to draw.
    fn mid(k: u8) -> Particle {
        Particle { k, x: 16.0, y: 16.0, vx: 20.0, vy: 0.0, life: 0.5, max: 1.0, col: hex("#40c0ff"), size: 3.0, seed: 0.0, delay: 0.0, flag: 0 }
    }
    fn ps_with(list: Vec<Particle>) -> Particles {
        let mut ps = Particles::new(ParticlesOpts::default());
        ps.list = list;
        ps
    }
    fn lone(k: u8, x: f64, y: f64, life: f64) -> Particles {
        let mut ps = Particles::new(ParticlesOpts::default());
        ps.spawn(k, x, y, 0.0, 0.0, life, WHITE, 1.0, 0.0, 0);
        ps
    }

    // ---- determinism --------------------------------------------------------------------------------------

    /// Every sim of the file stepped for a quarter second and drawn: Particles of several kinds, Blazes feeding them,
    /// Bits, Lights.
    fn world(seed: f64) -> Frame {
        let mut ps = Particles::new(ParticlesOpts { seed: Some(seed), ground: Some(Box::new(|_| 28.0)), ..Default::default() });
        let mut blazes = Blazes::new(&ps);
        let mut bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 28.0)) });
        let mut lights = Lights::new();
        blazes.add(8.0, 28.0, 1.0, 1.0);
        for k in 0..4 {
            ps.spawn(P::SPARK, 16.0, 10.0, 40.0 - 25.0 * k as f64, -60.0, 1.0, WHITE, 1.0, 0.0, 0);
        }
        ps.spawn(P::BRAND, 20.0, 5.0, -20.0, -40.0, 1.0, WHITE, 1.0, 0.0, 0);
        ps.spawn(P::EMBER, 12.0, 20.0, 5.0, -20.0, 1.0, WHITE, 2.0, 0.0, 0);
        ps.spawn(P::STAR, 24.0, 12.0, 0.0, 0.0, 1.0, red(), 2.0, 0.0, 0);
        ps.spawn(P::FLAKE, 4.0, 4.0, 0.0, 10.0, 1.0, WHITE, 2.0, 0.0, 0);
        ps.spawn(P::SMOKE, 26.0, 26.0, 0.0, -5.0, 1.0, 0, 3.0, 0.0, 0);
        bits.add(Bit { x: 16.0, y: 8.0, vx: 30.0, vy: -50.0, va: 6.0, s: 3.0, c: red(), bounce: 0.5, life: 2.0, ..Bit::default() });
        lights.add(16.0, 16.0, 10.0, hex("#ffcc66"), 0.8, 1.0);
        for _ in 0..30 {
            ps.update(DT);
            blazes.update(DT, &mut ps);
            bits.update(DT);
            lights.update(DT);
        }
        scene(|p| {
            p.on(Layer::Back);
            blazes.draw_back(p);
            p.on(Layer::Base);
            ps.draw(p, None);
            bits.draw(p);
            lights.draw(p);
        })
    }

    #[test]
    fn the_same_seed_gives_the_same_frames_from_particles_blazes_bits_and_lights() {
        let a = world(11.0);
        // the scene must actually have drawn on every layer, or the comparison proves nothing
        assert_eq!(drawn(&a), Layer::ALL.to_vec());
        assert_eq!(pixels_of(&a), pixels_of(&world(11.0)));
    }

    #[test]
    fn another_seed_gives_other_particle_frames() {
        assert_ne!(pixels_of(&world(11.0)), pixels_of(&world(12.0)));
    }

    #[test]
    fn a_particles_system_built_on_a_shared_rng_draws_from_that_rng() {
        let r = Rng::new(5.0);
        let before = r.state();
        let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ..Default::default() });
        ps.spawn(P::MOTE, 0.0, 0.0, 0.0, 0.0, 1.0, WHITE, 1.0, 0.0, 0);
        assert_ne!(r.state(), before, "spawning must advance the caller's rng, which the system shares");
        assert_eq!(ps.r.state(), r.state());
    }

    // ---- stepping -----------------------------------------------------------------------------------------

    #[test]
    fn every_particle_kind_is_gone_once_its_life_has_run_out() {
        for k in [P::SPARK, P::MOTE, P::STREAK, P::FLAKE, P::VAPOUR, P::DUST, P::STAR, P::EMBER, P::SMOKE, P::FIRE, P::GRIT] {
            let mut ps = lone(k, 10.0, 10.0, 0.5);
            assert_eq!(ps.count(), 1);
            ps.update(0.25);
            assert_eq!(ps.count(), 1, "kind {k} died early");
            ps.update(0.25);
            assert_eq!(ps.count(), 0, "kind {k} outlived its life");
        }
    }

    #[test]
    fn a_delayed_particle_is_invisible_and_does_not_age_until_its_delay_is_over() {
        let mut ps = Particles::new(ParticlesOpts::default());
        ps.spawn(P::FLAKE, 16.0, 16.0, 0.0, 0.0, 1.0, WHITE, 1.0, 0.5, 0);
        let shows = |ps: &Particles| !drawn(&scene(|p| ps.draw(p, None))).is_empty();
        assert!(!shows(&ps));
        ps.update(0.25);
        assert!(!shows(&ps));
        ps.update(0.25); // delay now 0
        assert!(shows(&ps));
        assert_eq!(ps.list[0].life, 1.0, "the delay must not eat into the life");
        for _ in 0..3 {
            ps.update(0.25);
        }
        assert_eq!(ps.count(), 1);
        ps.update(0.25);
        assert_eq!(ps.count(), 0, "full life of 1 s after the delay");
    }

    #[test]
    fn grit_falls_under_gravity() {
        // dropped from rest, the sum of the Euler steps is exactly y = g dt^2 n (n + 1) / 2
        let mut ps = lone(P::GRIT, 5.0, 0.0, 5.0);
        let (dt, steps) = (1.0 / 240.0, 120);
        for _ in 0..steps {
            ps.update(dt);
        }
        // semi-implicit Euler: vy += g dt, then y += vy dt, so after n steps y = g dt^2 n (n + 1) / 2
        let n = steps as f64;
        let y = ps.list[0].y;
        let want = GRAVITY * dt * dt * n * (n + 1.0) / 2.0;
        assert!((y - want).abs() < 1e-6, "fell {y} px, the discrete sum says {want}");
        assert_eq!(ps.list[0].x, 5.0, "no sideways drift without a sideways velocity");
    }

    #[test]
    fn fire_smoke_and_embers_rise_while_flakes_and_sparks_fall() {
        let y_after = |k: u8| {
            let mut ps = lone(k, 0.0, 50.0, 5.0);
            for _ in 0..30 {
                ps.update(DT);
            }
            ps.list[0].y
        };
        for k in [P::FIRE, P::SMOKE, P::EMBER] {
            assert!(y_after(k) < 50.0, "kind {k} should rise (y shrinks)");
        }
        for k in [P::FLAKE, P::SPARK, P::GRIT] {
            assert!(y_after(k) > 50.0, "kind {k} should fall (y grows)");
        }
    }

    #[test]
    fn a_smoking_fire_puff_leaves_a_smoke_puff_where_it_died_and_a_plain_one_leaves_nothing() {
        let mut ps = Particles::new(ParticlesOpts::default());
        ps.spawn(P::FIRE, 10.0, 20.0, 0.0, 0.0, 0.25, 0, 2.0, 0.0, PF::SMOKES);
        ps.spawn(P::FIRE, 30.0, 20.0, 0.0, 0.0, 0.25, 0, 2.0, 0.0, 0);
        ps.update(0.25);
        assert_eq!(ps.count(), 1);
        let s = ps.list[0];
        assert_eq!((s.k, s.x, s.y), (P::SMOKE, 10.0, 20.0));
        assert!(s.vy < 0.0, "smoke drifts up");
        assert!(s.life > 0.0 && s.life == s.max);
    }

    #[test]
    fn grit_never_sinks_through_the_ground_and_comes_to_rest() {
        let mut ps = Particles::new(ParticlesOpts { ground: Some(Box::new(|_| 40.0)), seed: Some(3.0), ..Default::default() });
        ps.spawn(P::GRIT, 0.0, 0.0, 0.0, 0.0, 10.0, WHITE, 1.0, 0.0, 0);
        for _ in 0..240 {
            ps.update(DT);
            if let Some(g) = ps.list.first() {
                assert!(g.y < 40.0, "grit at y {} is below the ground", g.y);
            }
        }
        // settled grit lingers at most half a second, then is gone (life was 10 s)
        assert_eq!(ps.count(), 0);
    }

    #[test]
    fn sparks_bounce_off_the_ground_and_never_cross_it() {
        let mut ps = Particles::new(ParticlesOpts { ground: Some(Box::new(|_| 40.0)), ..Default::default() });
        ps.spawn(P::SPARK, 0.0, 0.0, 0.0, 0.0, 10.0, WHITE, 1.0, 0.0, 0);
        let (mut fell, mut bounced) = (false, false);
        for _ in 0..360 {
            ps.update(DT);
            let q = ps.list[0];
            assert!(q.y < 40.0, "spark at y {} is below the ground", q.y);
            fell |= q.vy > 0.0;
            bounced |= fell && q.vy < 0.0;
        }
        assert!(bounced);
    }

    #[test]
    fn a_brand_calls_on_land_once_where_it_hits_the_ground_and_is_removed() {
        let mut ps = Particles::new(ParticlesOpts { ground: Some(Box::new(|_| 30.0)), seed: Some(2.0), ..Default::default() });
        ps.spawn(P::BRAND, 5.0, 0.0, 0.0, 0.0, 5.0, WHITE, 1.0, 0.0, 0);
        let mut landed = Vec::new();
        for _ in 0..120 {
            ps.update_with(DT, |x, y| landed.push((x, y)));
        }
        assert_eq!(landed, [(5.0, 30.0)]);
        assert!(ps.list.iter().all(|q| q.k != P::BRAND), "the brand must be gone after landing");
    }

    #[test]
    fn blazes_feed_back_flagged_puffs_at_their_own_spot_and_burn_out_after_their_life() {
        let mut ps = Particles::new(ParticlesOpts { seed: Some(9.0), ..Default::default() });
        let mut bl = Blazes::new(&ps);
        bl.add(10.0, 20.0, 0.5, 1.0);
        for _ in 0..30 {
            bl.update(DT, &mut ps);
        }
        assert_eq!(bl.count(), 1);
        assert!(ps.count() >= 4, "a full-power blaze feeds several puffs a quarter second");
        for q in &ps.list {
            assert!(q.k == P::FIRE || q.k == P::EMBER, "kind {}", q.k);
            assert!(q.flag & PF::BACK != 0, "puffs belong behind the character");
            assert!((q.x - 10.0).abs() <= 1.5 && q.y <= 20.0, "puff at ({}, {}) is not at the blaze", q.x, q.y);
        }
        for _ in 0..31 {
            bl.update(DT, &mut ps);
        }
        assert_eq!(bl.count(), 0);
    }

    #[test]
    fn a_stronger_blaze_feeds_more_puffs() {
        let puffs = |power: f64| {
            let mut ps = Particles::new(ParticlesOpts { seed: Some(9.0), ..Default::default() });
            let mut bl = Blazes::new(&ps);
            bl.add(10.0, 20.0, 2.0, power);
            for _ in 0..30 {
                bl.update(DT, &mut ps);
            }
            ps.count()
        };
        assert!(puffs(1.0) > puffs(0.2), "{} vs {}", puffs(1.0), puffs(0.2));
    }

    #[test]
    fn bits_fall_under_gravity_scaled_by_g_and_a_weightless_bit_flies_straight() {
        let vy_after = |g: f64| {
            let mut b = Bits::new(BitsOpts::default());
            b.add(Bit { g, life: 5.0, ..Bit::default() });
            b.update(0.01);
            b.list[0].vy
        };
        assert!((vy_after(1.0) - GRAVITY * 0.01).abs() < 1e-9);
        assert!((vy_after(2.0) - 2.0 * GRAVITY * 0.01).abs() < 1e-9);
        assert_eq!(vy_after(0.0), 0.0);

        // g = 0 ignores the ground too: a ground below it does not catch it
        let mut b = Bits::new(BitsOpts { ground: Some(Box::new(|_| -100.0)) });
        b.add(Bit { g: 0.0, vx: 60.0, life: 5.0, ..Bit::default() });
        for _ in 0..10 {
            b.update(0.1);
        }
        let q = &b.list[0];
        assert!((q.x - 60.0).abs() < 1e-9 && q.y == 0.0 && !q.rest, "{q:?}");
    }

    #[test]
    fn drag_slows_a_bit_down_like_an_exponential() {
        let mut b = Bits::new(BitsOpts::default());
        b.add(Bit { g: 0.0, vx: 100.0, drag: 2.0, life: 5.0, ..Bit::default() });
        for _ in 0..480 {
            b.update(1.0 / 480.0);
        }
        let want = 100.0 * (-2.0f64).exp();
        assert!((b.list[0].vx - want).abs() < 0.03 * want, "{} vs {want}", b.list[0].vx);
    }

    #[test]
    fn a_bit_without_bounce_lands_on_the_floor_and_stays_put() {
        let mut b = Bits::new(BitsOpts { ground: Some(Box::new(|_| 40.0)) });
        b.add(Bit { vx: 20.0, life: 10.0, ..Bit::default() });
        for _ in 0..360 {
            b.update(DT);
            assert!(b.list[0].y < 40.0, "sank to {}", b.list[0].y);
        }
        let q = b.list[0].clone();
        assert!(q.rest && q.vx == 0.0 && q.vy == 0.0, "{q:?}");
        assert!((q.y - 40.0).abs() < 0.05, "resting on the floor, not {}", q.y);
        b.update(DT);
        assert_eq!((b.list[0].x, b.list[0].y), (q.x, q.y));
    }

    #[test]
    fn a_bouncy_bit_rebounds_to_bounce_squared_of_its_drop_and_finally_settles() {
        let mut b = Bits::new(BitsOpts { ground: Some(Box::new(|_| 40.0)) });
        b.add(Bit { bounce: 0.5, life: 20.0, ..Bit::default() });
        let dt = 1.0 / 480.0;
        let (mut fell, mut rising, mut apex) = (false, false, f64::INFINITY);
        for _ in 0..480 {
            b.update(dt);
            let q = &b.list[0];
            fell |= q.vy > 0.0;
            rising |= fell && q.vy < 0.0;
            // first rebound only: until the bit turns around again
            if rising && q.vy < 0.0 {
                apex = apex.min(q.y);
            }
            if rising && q.vy >= 0.0 {
                break;
            }
        }
        // dropped 40 px; speed after the bounce is half, so it climbs a quarter of the drop
        assert!((apex - 30.0).abs() < 1.5, "apex at y {apex}");
        for _ in 0..(480 * 6) {
            b.update(dt);
        }
        assert!(b.list[0].rest, "a bounce that loses energy every time ends at rest");
        assert!(b.list[0].y < 40.0);
    }

    #[test]
    fn a_drip_vanishes_when_it_hits_the_floor() {
        let mut b = Bits::new(BitsOpts { ground: Some(Box::new(|_| 40.0)) });
        b.add(Bit { kind: B::DRIP, life: 10.0, ..Bit::default() });
        b.update(DT * 6.0);
        assert_eq!(b.count(), 1, "still falling");
        for _ in 0..120 {
            b.update(DT);
        }
        assert_eq!(b.count(), 0);
    }

    #[test]
    fn bits_and_lights_disappear_when_their_life_is_up_even_a_bit_at_rest() {
        let mut b = Bits::new(BitsOpts::default());
        b.add(Bit { rest: true, life: 0.5, ..Bit::default() });
        b.add(Bit { life: 0.5, ..Bit::default() });
        let mut l = Lights::new();
        l.add(5.0, 5.0, 4.0, WHITE, 1.0, 0.5);
        b.update(0.25);
        l.update(0.25);
        assert_eq!((b.count(), l.list.len()), (2, 1));
        b.update(0.25);
        l.update(0.25);
        assert_eq!((b.count(), l.list.len()), (0, 0));
    }

    // ---- drawing and layers -------------------------------------------------------------------------------

    #[test]
    fn each_particle_kind_draws_on_the_layers_its_doc_says_when_the_caller_is_on_base() {
        // soft kinds (vapour, dust, smoke) and sparks go on Front; the rest on the caller's layer; glow on Light
        use Layer::{Base, Front, Light};
        let want: [(u8, &str, Vec<Layer>); 12] = [
            (P::SPARK, "spark", vec![Front, Light]),
            (P::MOTE, "mote", vec![Base, Light]),
            (P::STREAK, "streak", vec![Base, Light]),
            (P::FLAKE, "flake", vec![Base]),
            (P::VAPOUR, "vapour", vec![Front]),
            (P::DUST, "dust", vec![Front]),
            (P::STAR, "star", vec![Base, Light]),
            (P::EMBER, "ember", vec![Base, Light]),
            (P::SMOKE, "smoke", vec![Front]),
            (P::FIRE, "fire", vec![Base, Light]),
            (P::BRAND, "brand", vec![Base, Light]),
            (P::GRIT, "grit", vec![Base]),
        ];
        for (k, name, layers) in want {
            let ps = ps_with(vec![mid(k)]);
            let f = scene(|p| ps.draw(p, None));
            assert_eq!(drawn(&f), layers, "{name}");
        }
    }

    #[test]
    fn the_kinds_that_follow_the_caller_draw_on_whichever_layer_it_is_on() {
        // (kind, does it glow on Light as well)
        let kinds = [(P::MOTE, true), (P::STREAK, true), (P::FLAKE, false), (P::FIRE, true), (P::BRAND, true), (P::GRIT, false), (P::EMBER, true), (P::STAR, true)];
        for was in [Layer::Back, Layer::Front] {
            for (k, glows) in kinds {
                let ps = ps_with(vec![mid(k)]);
                let f = scene(|p| {
                    p.on(was);
                    ps.draw(p, None);
                });
                let want = if glows { vec![was, Layer::Light] } else { vec![was] };
                assert_eq!(drawn(&f), want, "kind {k} on {was:?}");
            }
        }
    }

    #[test]
    fn particles_draw_gives_the_painter_back_on_the_layer_it_found() {
        // ends on kinds that switch to Front, so the restore at the end is what the caller sees
        let kinds = [P::GRIT, P::BRAND, P::FIRE, P::EMBER, P::STAR, P::FLAKE, P::STREAK, P::MOTE, P::DUST, P::VAPOUR, P::SMOKE, P::SPARK];
        for was in [Layer::Back, Layer::Base, Layer::Front] {
            let ps = ps_with(kinds.iter().map(|&k| mid(k)).collect());
            let mut f = create_split_frame(32, 32, 0, 0);
            {
                let mut p = painter_for(&mut f);
                p.on(was);
                ps.draw(&mut p, None);
                assert_eq!(p.layer(), was, "after drawing every kind");
                // ... and what the caller paints next lands there, not on the Front layer the sparks used
                p.px(1.0, 1.0, red());
            }
            assert_eq!(f.pixels(was)[32 + 1], red(), "{was:?}");
        }
    }

    #[test]
    fn a_pass_draws_only_its_own_particles_soft_and_back_flagged_ones_are_the_back_pass() {
        let list = vec![
            Particle { x: 8.0, y: 8.0, ..mid(P::SMOKE) },                      // soft: back pass, drawn on Front
            Particle { x: 8.0, y: 24.0, flag: PF::BACK, ..mid(P::MOTE) },      // flagged: back pass, on the caller's layer
            Particle { x: 24.0, y: 24.0, vx: 0.0, ..mid(P::FLAKE) },           // front pass, on the caller's layer
        ];
        let ps = ps_with(list);
        let back = scene(|p| ps.draw(p, Some(Pass::Back)));
        assert!(!art(&back, Layer::Front).is_empty() && art(&back, Layer::Front).contains('#'), "smoke missing from the back pass");
        assert!(at(&back, Layer::Base, 24, 24) == 0, "the flake is not a back-pass particle");
        assert!(back.pixels(Layer::Base).iter().any(|&c| c != 0), "the BACK-flagged mote is in the back pass");
        assert!(back.pixels(Layer::Light).iter().any(|&c| c != 0));

        let front = scene(|p| ps.draw(p, Some(Pass::Front)));
        assert_ne!(at(&front, Layer::Base, 24, 24), 0);
        assert_eq!(drawn(&front), [Layer::Base], "only the flake belongs to the front pass");

        let all = scene(|p| ps.draw(p, None));
        assert_eq!(drawn(&all), [Layer::Base, Layer::Front, Layer::Light]);
    }

    #[test]
    fn a_fresh_spark_is_drawn_in_the_colour_the_system_was_given_for_sparks() {
        let c = hex("#12ab34");
        let mut ps = Particles::new(ParticlesOpts { sparks: Some(vec![c, hex("#ab1234"), hex("#3412ab")]), ..Default::default() });
        ps.list.push(Particle { life: 1.0, ..mid(P::SPARK) });
        let f = scene(|p| ps.draw(p, None));
        let lit: Vec<u32> = f.pixels(Layer::Front).iter().copied().filter(|&p| p != 0).collect();
        assert!(!lit.is_empty() && lit.iter().all(|&p| p == c), "{lit:x?}");
    }

    #[test]
    fn vapour_glows_on_light_only_with_a_haze_colour() {
        let mut ps = Particles::new(ParticlesOpts::default());
        ps.list.push(mid(P::VAPOUR));
        assert_eq!(drawn(&scene(|p| ps.draw(p, None))), [Layer::Front]);
        ps.haze = Some(hex("#88aaff"));
        assert_eq!(drawn(&scene(|p| ps.draw(p, None))), [Layer::Front, Layer::Light]);
    }

    #[test]
    fn blazes_draw_back_paints_a_spark_on_the_callers_layer_and_a_glow_on_light() {
        let ps = Particles::new(ParticlesOpts::default());
        let mut bl = Blazes::new(&ps);
        bl.add(16.0, 16.0, 1.0, 1.0);
        let f = scene(|p| {
            p.on(Layer::Back);
            bl.draw_back(p);
        });
        assert_eq!(drawn(&f), [Layer::Back, Layer::Light]);
        assert_ne!(at(&f, Layer::Back, 16, 16), 0, "the ember sits at the blaze");
    }

    #[test]
    fn a_shard_is_a_line_of_its_length_through_its_centre_with_a_white_tip() {
        let mut bits = Bits::new(BitsOpts::default());
        bits.add(Bit { x: 16.5, y: 16.5, s: 4.0, c: red(), ..Bit::default() });
        let f = scene(|p| bits.draw(p));
        let row = (0..32).map(|x| if at(&f, Layer::Base, x, 16) != 0 { '#' } else { '.' }).collect::<String>();
        assert_eq!(row, "..............#####.............");
        assert_eq!(drawn(&f), [Layer::Base], "bits paint the caller's layer only");
        assert_eq!(art(&f, Layer::Base).matches('#').count(), 5, "and nothing off that row");
        // samples every half pixel from x - 2 to x + 2; only those past x + s/2 - 0.6 (x + 1.4) are white
        assert_eq!([14, 15, 16, 17].map(|x| at(&f, Layer::Base, x, 16)), [red(); 4]);
        assert_eq!(at(&f, Layer::Base, 18, 16), WHITE);

        // turned a quarter, it stands upright
        let mut bits = Bits::new(BitsOpts::default());
        bits.add(Bit { x: 16.5, y: 16.5, s: 4.0, a: std::f64::consts::FRAC_PI_2, c: red(), ..Bit::default() });
        let f = scene(|p| bits.draw(p));
        assert_eq!((14..19).filter(|&y| at(&f, Layer::Base, 16, y) != 0).count(), 5);
        assert_eq!(art(&f, Layer::Base).matches('#').count(), 5);
    }

    #[test]
    fn bits_draw_on_front_when_the_caller_is_on_front() {
        let mut bits = Bits::new(BitsOpts::default());
        bits.add(Bit { x: 16.5, y: 16.5, s: 4.0, kind: B::CHUNK, ..Bit::default() });
        let f = scene(|p| {
            p.on(Layer::Front);
            bits.draw(p);
        });
        assert_eq!(drawn(&f), [Layer::Front]);
    }

    #[test]
    fn lights_paint_only_the_light_buffer_and_dim_as_they_age() {
        let centre = |age: f64, on: Layer| {
            let mut l = Lights::new();
            l.add(10.5, 10.5, 6.0, WHITE, 1.0, 1.0);
            l.update(age);
            let f = scene(|p| {
                p.on(on);
                l.draw(p);
            });
            assert_eq!(drawn(&f), [Layer::Light], "lights are additive light, whichever layer the caller is on");
            f.pixels(Layer::Light)[10 * 32 + 10] & 0xff
        };
        let (fresh, half, nearly) = (centre(0.0, Layer::Base), centre(0.5, Layer::Front), centre(0.9, Layer::Back));
        assert!(fresh > half && half > nearly && nearly > 0, "{fresh} {half} {nearly}");
    }

    #[test]
    fn a_dead_light_draws_nothing() {
        let mut l = Lights::new();
        l.add(10.5, 10.5, 6.0, WHITE, 1.0, 0.5);
        l.update(0.5);
        assert!(drawn(&scene(|p| l.draw(p))).is_empty());
    }

    // ---- helpers ------------------------------------------------------------------------------------------

    #[test]
    fn sparkle_draws_a_plus_of_its_arm_length_with_a_white_heart_and_adds_diagonals_from_arm_3() {
        let f = |arm: f64| {
            let mut f = create_split_frame(9, 9, 0, 0);
            sparkle(&mut painter_for(&mut f), 4.5, 4.5, arm, red(), hex("#3030e0"), 0.6);
            f
        };
        let two = f(2.0);
        assert_eq!(
            art(&two, Layer::Base),
            ".........\n.........\n....#....\n....#....\n..#####..\n....#....\n....#....\n.........\n........."
        );
        assert_eq!(at(&two, Layer::Base, 4, 4), WHITE);
        assert_eq!((at(&two, Layer::Base, 5, 4), at(&two, Layer::Base, 6, 4)), (red(), hex("#3030e0")), "arm in c, last steps in tip");
        assert!(two.pixels(Layer::Light).iter().any(|&c| c != 0));
        let three = f(3.0);
        assert_eq!(
            art(&three, Layer::Base),
            ".........\n....#....\n....#....\n...###...\n.#######.\n...###...\n....#....\n....#....\n........."
        );
    }

    #[test]
    fn a_sparkle_shorter_than_one_pixel_draws_nothing() {
        let mut f = create_split_frame(9, 9, 0, 0);
        sparkle(&mut painter_for(&mut f), 4.5, 4.5, 0.4, red(), red(), 0.6);
        assert!(drawn(&f).is_empty());
    }

    #[test]
    fn a_flare_has_rays_that_fade_from_white_through_the_ramp_to_their_length() {
        let (a, b, c, d) = (hex("#101010"), hex("#2020a0"), hex("#40c040"), hex("#e0e040"));
        let mut f = create_split_frame(20, 20, 0, 0);
        flare(&mut painter_for(&mut f), 8.0, 8.0, 3.0, 10.0, &[a, b, c, d]);
        // +x ray, length 3: pixels at 8, 9 (d up to 1.5: ramp[n-2]), then 10 (d 2.5: ramp[n-3]); -x mirrors it
        assert_eq!(at(&f, Layer::Base, 9, 8), c);
        assert_eq!(at(&f, Layer::Base, 10, 8), b);
        assert_eq!(at(&f, Layer::Base, 5, 8), b);
        assert_ne!(at(&f, Layer::Base, 8, 8), 0);
        // the +x ray ends at x = 11.0 with alpha 0.2: that last cell is up to the dither, the next one is out of reach
        assert_eq!(at(&f, Layer::Base, 12, 8), 0, "no pixel beyond the ray length");

        let mut g = create_split_frame(20, 20, 0, 0);
        flare(&mut painter_for(&mut g), 8.0, 8.0, 0.9, 10.0, &[a, b, c, d]);
        assert!(drawn(&g).is_empty());
    }

    #[test]
    fn a_band_covers_only_the_angles_keep_accepts_and_is_squashed_by_sy() {
        let ramp = FIRE_RAMP.clone();
        let rows = |keep: fn(f64) -> bool| {
            let mut f = create_split_frame(32, 32, 0, 0);
            band(&mut painter_for(&mut f), 16.0, 16.0, 8.0, 0.5, 2.0, 1.0, &ramp, keep, false);
            let art = art(&f, Layer::Base);
            art.lines().enumerate().filter(|(_, r)| r.contains('#')).map(|(y, _)| y).collect::<Vec<_>>()
        };
        let all = rows(|_| true);
        // radius 8 squashed to 4 rows up and down of the centre row
        assert!(*all.first().unwrap() >= 12 && *all.last().unwrap() <= 20, "{all:?}");
        assert!(*all.first().unwrap() <= 13 && *all.last().unwrap() >= 19, "{all:?}");
        // angles 0..PI have sin >= 0: the lower half on screen
        let lower = rows(|a| a < std::f64::consts::PI);
        assert!(*lower.first().unwrap() >= 16 && *lower.last().unwrap() >= 19, "{lower:?}");
        let upper = rows(|a| a >= std::f64::consts::PI);
        assert!(*upper.last().unwrap() <= 16 && *upper.first().unwrap() <= 13, "{upper:?}");
    }

    #[test]
    fn a_band_with_no_radius_or_no_alpha_draws_nothing() {
        let ramp = FIRE_RAMP.clone();
        for (r, k) in [(0.0, 1.0), (8.0, 0.0)] {
            let mut f = create_split_frame(32, 32, 0, 0);
            band(&mut painter_for(&mut f), 16.0, 16.0, r, 1.0, 2.0, k, &ramp, |_| true, false);
            assert!(drawn(&f).is_empty());
        }
    }

    #[test]
    fn a_crystal_stands_on_its_base_inside_its_box_leans_toward_lean_and_is_white_when_asked() {
        let ramp = FIRE_RAMP.clone();
        let draw = |lean: f64, white: bool| {
            let mut f = create_split_frame(32, 32, 0, 0);
            crystal(&mut painter_for(&mut f), 16.0, 28.0, 14.0, 8.0, lean, &ramp, &CrystalOpts { white, ..CrystalOpts::default() });
            f
        };
        let upright = draw(0.0, true);
        let a = art(&upright, Layer::Base);
        let rows: Vec<&str> = a.lines().collect();
        assert!(rows[..13].iter().all(|r| !r.contains('#')) && rows[28..].iter().all(|r| !r.contains('#')), "outside the crystal's rows");
        for (y, r) in rows.iter().enumerate() {
            for (x, ch) in r.chars().enumerate() {
                if ch == '#' {
                    assert!((10..=22).contains(&x), "column {x} outside the base width");
                    let c = at(&upright, Layer::Base, x, y);
                    assert!(c == WHITE || c == ramp[0], "{c:x} at ({x}, {y})");
                }
            }
        }
        assert_eq!(at(&upright, Layer::Base, 16, 20), WHITE, "body in white mode");

        // lean 6 moves the tip right: the upper half sits further right than the lower half
        let mean_x = |f: &Frame, ys: std::ops::Range<usize>| {
            let (mut sum, mut n) = (0.0, 0.0);
            for y in ys {
                for x in 0..32 {
                    if at(f, Layer::Base, x, y) != 0 {
                        sum += x as f64;
                        n += 1.0;
                    }
                }
            }
            sum / n
        };
        let leaning = draw(6.0, false);
        assert!(mean_x(&leaning, 13..20) > mean_x(&leaning, 20..28) + 2.0);
        assert!((mean_x(&upright, 13..20) - mean_x(&upright, 20..28)).abs() < 0.5);
    }

    #[test]
    fn a_crystal_shorter_than_a_pixel_and_a_half_draws_nothing() {
        let mut f = create_split_frame(32, 32, 0, 0);
        crystal(&mut painter_for(&mut f), 16.0, 28.0, 1.4, 8.0, 0.0, &FIRE_RAMP, &CrystalOpts::default());
        assert!(drawn(&f).is_empty());
    }

    // ---- review follow-ups --------------------------------------------------------------------------------

    #[test]
    fn a_dying_fire_puff_hands_its_size_drift_and_big_flag_to_its_smoke() {
        // (flags, smoke size factor, smoke life range, smoke is BIG)
        for (flag, factor, (lo, hi), big) in [(PF::SMOKES, 0.7, (0.8, 1.4), false), (PF::SMOKES | PF::BIG, 0.85, (1.3, 2.3), true)] {
            let mut ps = Particles::new(ParticlesOpts::default());
            ps.spawn(P::FIRE, 10.0, 20.0, 10.0, -20.0, 0.25, 0, 2.0, 0.0, flag);
            ps.update(0.25);
            assert_eq!(ps.count(), 1);
            let s = ps.list[0];
            assert_eq!(s.k, P::SMOKE);
            assert!((s.size - 2.0 * factor).abs() < 1e-9, "size {} for flag {flag}", s.size);
            assert_eq!(s.flag & PF::BIG != 0, big, "flag {flag}");
            assert!((lo..hi).contains(&s.life), "life {} outside {lo}..{hi}", s.life);
            // 0.6 of the fire's velocity, and a little extra lift
            assert!((s.vx - 6.0).abs() < 1e-9 && (s.vy - (-12.0 - 6.0)).abs() < 1e-9, "({}, {})", s.vx, s.vy);
        }
    }

    #[test]
    fn a_flying_brand_trails_short_lived_flames_behind_it() {
        let mut ps = Particles::new(ParticlesOpts { seed: Some(2.0), ..Default::default() });
        ps.spawn(P::BRAND, 5.0, 0.0, 0.0, 0.0, 5.0, WHITE, 1.0, 0.0, 0);
        for _ in 0..60 {
            ps.update(DT);
        }
        assert_eq!(ps.list.iter().filter(|q| q.k == P::BRAND).count(), 1, "still in flight");
        let fires: Vec<_> = ps.list.iter().filter(|q| q.k == P::FIRE).collect();
        // about 0.45 per step for the last 0.32 s at the very most
        assert!(fires.len() >= 3, "{} flames", fires.len());
        for q in fires {
            assert!((0.16..0.32).contains(&q.max), "flame life {}", q.max);
            assert!((q.x - 5.0).abs() < 3.0, "flame at x {} is not on the brand's line", q.x);
            assert!(q.flag & !PF::SMOKES == 0);
        }
    }

    #[test]
    fn grit_that_lands_fast_may_bounce_at_a_quarter_speed_and_slow_grit_always_rests() {
        // landing speed is sqrt(2 g h): about 275 px/s from 40 px, about 97 from 5 px; the bounce threshold is 130
        // returns (bounced with (speed in, speed out, vx out), came to rest)
        let first_landing = |seed: f64, ground: f64| {
            let mut ps = Particles::new(ParticlesOpts { ground: Some(Box::new(move |_| ground)), seed: Some(seed), ..Default::default() });
            ps.spawn(P::GRIT, 0.0, 0.0, 0.0, 0.0, 10.0, WHITE, 1.0, 0.0, 0);
            for _ in 0..240 {
                let before = ps.list[0].vy;
                ps.update(DT);
                let q = ps.list[0];
                if before > 0.0 && q.vy < 0.0 {
                    return (Some((before + GRAVITY * DT, q.vy, q.vx)), false);
                }
                if before > 0.0 && q.vy == 0.0 {
                    return (None, true);
                }
            }
            panic!("never landed");
        };
        let (mut bounced, mut rested) = (0, 0);
        for seed in 1..=30 {
            match first_landing(seed as f64, 40.0) {
                (Some((vin, vout, vx)), false) => {
                    assert!((vout + 0.25 * vin).abs() < 1e-9, "in {vin}, out {vout}");
                    assert!(vx.abs() <= 10.0, "sideways kick {vx}");
                    bounced += 1;
                }
                (None, true) => rested += 1,
                other => panic!("{other:?}"),
            }
        }
        assert!(bounced > 0 && rested > 0, "fast grit bounces about 40%: {bounced} bounced, {rested} rested");
        for seed in 1..=30 {
            assert_eq!(first_landing(seed as f64, 5.0), (None, true), "seed {seed}: slow grit must not bounce");
        }
    }

    #[test]
    fn sparks_age_from_head_colour_one_through_two_to_the_last_with_a_dark_tail() {
        let cols = [hex("#111111"), hex("#222222"), hex("#333333"), hex("#444444")];
        let used = |k: f64| {
            let mut ps = Particles::new(ParticlesOpts { sparks: Some(cols.to_vec()), ..Default::default() });
            ps.list.push(Particle { vx: 300.0, life: k, ..mid(P::SPARK) });
            let f = scene(|p| ps.draw(p, None));
            let mut v: Vec<u32> = f.pixels(Layer::Front).iter().copied().filter(|&c| c != 0).collect();
            v.sort();
            v.dedup();
            v
        };
        // head: first colour above 0.6 of the life, second above 0.3, third below; the tail takes the head's colour
        // above half the life and the last colour otherwise
        assert_eq!(used(0.8), [cols[0]]);
        assert_eq!(used(0.55), [cols[1]]);
        assert_eq!(used(0.45), [cols[1], cols[3]]);
        assert_eq!(used(0.2), [cols[2], cols[3]]);
    }

    #[test]
    fn the_systems_clock_advances_with_update_and_drives_the_flicker_of_embers_and_brands() {
        // an empty system still ages its clock; seed 0 means sin(40 t): negative at t = 0.1, positive at t = 0.2
        let clock = |t: f64, p: Particle| {
            let mut ps = Particles::new(ParticlesOpts::default());
            ps.update(t);
            assert!((ps.t - t).abs() < 1e-12);
            ps.list.push(p);
            scene(|pt| ps.draw(pt, None))
        };
        // an ember in the last quarter of its life blinks out where the sine is negative
        let ember = Particle { life: 0.1, max: 1.0, x: 16.5, y: 16.5, ..mid(P::EMBER) };
        assert!(drawn(&clock(0.1, ember)).is_empty(), "blinked out");
        assert!(drawn(&clock(0.2, ember)).contains(&Layer::Base), "lit");
        // a brand's core pixel flips between the first and second hot colour with the same sine
        let brand = Particle { x: 16.5, y: 16.5, ..mid(P::BRAND) };
        assert_eq!(at(&clock(0.2, brand), Layer::Base, 16, 16), HOT[0]);
        assert_eq!(at(&clock(0.1, brand), Layer::Base, 16, 16), HOT[1]);
    }

    #[test]
    fn a_chunk_is_shaded_lit_top_left_dark_bottom_right_with_a_dark_rim_in_the_ramp_given() {
        let ramp: Vec<u32> = ["#111111", "#222222", "#333333", "#444444", "#555555"].iter().map(|s| hex(s)).collect();
        let pic = |f: &Frame| {
            (14..18)
                .map(|y| (12..20).map(|x| ramp.iter().position(|&c| c == at(f, Layer::Base, x, y)).map_or('.', |i| char::from(b'0' + i as u8))).collect::<String>())
                .collect::<Vec<_>>()
        };
        // s 3 and no turn: pixel (u, v) = (px + 0.5, py + 0.5), inside while |u| / 3 + |v| / 1.86 <= 1.3, rim above 1
        let mut bits = Bits::new(BitsOpts::default());
        bits.add(Bit { kind: B::CHUNK, x: 16.0, y: 16.0, s: 3.0, ramp: Some(ramp.clone()), ..Bit::default() });
        let f = scene(|p| bits.draw(p));
        assert_eq!(pic(&f), ["...43...", ".044330.", ".022110.", "...21..."]);
        assert_eq!(art(&f, Layer::Base).matches('#').count(), 16, "nothing outside those rows");

        // without a ramp the built-in one is used: brightest top-left, darkest rim
        let mut bits = Bits::new(BitsOpts::default());
        bits.add(Bit { kind: B::CHUNK, x: 16.0, y: 16.0, s: 3.0, ..Bit::default() });
        let f = scene(|p| bits.draw(p));
        assert_eq!(at(&f, Layer::Base, 15, 14), CHUNK_RAMP[4]);
        assert_eq!(at(&f, Layer::Base, 13, 15), CHUNK_RAMP[0]);
    }

    #[test]
    fn a_bit_fades_out_over_its_last_0_4_seconds() {
        let row = |life: f64| {
            let mut bits = Bits::new(BitsOpts::default());
            bits.add(Bit { x: 16.5, y: 16.5, s: 4.0, c: red(), life, ..Bit::default() });
            let f = scene(|p| bits.draw(p));
            (12..20).map(|x| if at(&f, Layer::Base, x, 16) != 0 { '#' } else { '.' }).collect::<String>()
        };
        // alpha is life / 0.4, dithered on row 16 where a cell shows when alpha beats (0.5, 8.5, 2.5, 10.5) / 16 for x mod 4 = 0..3
        assert_eq!(row(0.4), "..#####."); // alpha 1
        assert_eq!(row(5.0), "..#####."); // capped at 1
        assert_eq!(row(0.2), "..#.#.#."); // alpha 0.5: x = 14, 16, 18
        assert_eq!(row(0.04), "....#..."); // alpha 0.1: x = 16 only
    }

    #[test]
    fn a_drip_is_a_dot_with_a_fainter_one_above_it() {
        let mut bits = Bits::new(BitsOpts::default());
        bits.add(Bit { kind: B::DRIP, x: 16.5, y: 17.5, c: red(), ..Bit::default() });
        let f = scene(|p| bits.draw(p));
        assert_eq!(at(&f, Layer::Base, 16, 17), red());
        // the upper dot has alpha 0.5, which beats the dither threshold of its cell (16, 16)
        assert_eq!(at(&f, Layer::Base, 16, 16), red());
        assert_eq!(art(&f, Layer::Base).matches('#').count(), 2);
    }

    #[test]
    fn a_sparkle_of_arm_6_adds_tip_coloured_diagonals_two_out_and_a_tip_past_60_percent() {
        let (c, tip) = (red(), hex("#3030e0"));
        let draw = |arm: f64| {
            let mut f = create_split_frame(15, 15, 0, 0);
            sparkle(&mut painter_for(&mut f), 7.5, 7.5, arm, c, tip, 0.6);
            f
        };
        let six = draw(6.0);
        for (x, y) in [(9, 9), (5, 5), (9, 5), (5, 9)] {
            assert_eq!(at(&six, Layer::Base, x, y), tip, "({x}, {y})");
        }
        assert_eq!(at(&six, Layer::Base, 8, 8), c, "the inner diagonals stay in c");
        // cross arms: c up to 3.6 px, tip beyond
        assert_eq!((at(&six, Layer::Base, 10, 7), at(&six, Layer::Base, 11, 7), at(&six, Layer::Base, 13, 7)), (c, tip, tip));
        // from arm 5 on there are no outer diagonals
        assert_eq!(at(&draw(5.0), Layer::Base, 9, 9), 0);
    }

    #[test]
    fn flare_rays_between_the_axes_are_shorter_than_the_vertical_ray_which_is_shorter_than_l() {
        let ramp = [hex("#101010"), hex("#2020a0"), hex("#40c040"), hex("#e0e040")];
        let mut f = create_split_frame(24, 24, 0, 0);
        flare(&mut painter_for(&mut f), 8.0, 8.0, 10.0, 10.0, &ramp);
        // the horizontal rays reach l = 10 (the last full-alpha sample is at 9), nothing at 11
        assert_ne!(at(&f, Layer::Base, 17, 8), 0);
        assert_eq!(at(&f, Layer::Base, 19, 8), 0);
        // the downward ray reaches 0.6 l = 6: full alpha at 5, nothing from 7 on
        assert_ne!(at(&f, Layer::Base, 8, 13), 0);
        assert_eq!(at(&f, Layer::Base, 8, 15), 0);
        // the diagonals reach 0.3 l = 3, which is 2.1 px each way
        assert_ne!(at(&f, Layer::Base, 9, 9), 0);
        assert_eq!(at(&f, Layer::Base, 11, 11), 0);
    }

    #[test]
    fn a_hot_band_has_a_white_rim_and_a_cold_one_the_last_ramp_colour() {
        let ramp: Vec<u32> = ["#102030", "#203040", "#304050", "#405060", "#506070", "#607080"].iter().map(|s| hex(s)).collect();
        let rim = |hot: bool| {
            let mut f = create_split_frame(32, 32, 0, 0);
            band(&mut painter_for(&mut f), 16.0, 16.0, 8.0, 1.0, 2.0, 1.0, &ramp, |_| true, hot);
            at(&f, Layer::Base, 24, 16)
        };
        assert_eq!(rim(true), WHITE);
        assert_eq!(rim(false), ramp[5]);
    }

    #[test]
    fn a_crystals_glint_whitens_a_band_of_its_lit_side_at_the_given_height() {
        let ramp: Vec<u32> = (1..=8).map(|i| hex(&format!("#{:02x}3020", i * 20))).collect();
        let whites = |glint: f64| {
            let mut f = create_split_frame(32, 32, 0, 0);
            crystal(&mut painter_for(&mut f), 16.0, 28.0, 14.0, 8.0, 0.0, &ramp, &CrystalOpts { glint, ..CrystalOpts::default() });
            let mut v = Vec::new();
            for y in 0..32 {
                for x in 0..32 {
                    if at(&f, Layer::Base, x, y) == WHITE {
                        v.push((x, y));
                    }
                }
            }
            v
        };
        // this crystal has no white of its own (its tip is only the outline), so without a glint there is none
        assert_eq!(whites(-1.0), []);
        // glint 0.5: rows 20 and 21 (heights 0.54 and 0.46, within 0.05 of 0.5), left of the ridge at x = 15.5
        assert_eq!(whites(0.5), [(14, 20), (15, 20), (14, 21), (15, 21)]);
    }

    // ---- light from drawn pixels --------------------------------------------------------------------------

    fn lit_count(f: &Frame) -> usize {
        f.light.iter().filter(|&&c| c != 0).count()
    }

    #[test]
    fn a_spark_inside_glowing_lights_from_its_pixels_alone() {
        let draw = |ps: &Particles, k: f64| scene(|p| p.glowing(k, |p| ps.draw(p, None)));
        let mut ps = ps_with(vec![mid(P::SPARK)]);
        let on = draw(&ps, 1.0);
        assert!(lit_count(&on) > 0);
        // the raw glow is left out: no spark pixels (kind off) means no light at all, and strength 0 is the same
        ps.glow[P::SPARK as usize] = 0.0;
        let off = draw(&ps, 1.0);
        assert_eq!(lit_count(&off), 0);
        assert_eq!(off.color, draw(&ps, 0.0).color);
        assert_eq!(on.color, scene(|p| ps_with(vec![mid(P::SPARK)]).draw(p, None)).color);
        // outside a scope the raw glow still lights
        assert!(lit_count(&scene(|p| ps_with(vec![mid(P::SPARK)]).draw(p, None))) > 0);
    }

    #[test]
    fn a_kind_throws_the_share_of_the_scopes_light_its_glow_gives_it() {
        let mut ps = ps_with(vec![mid(P::EMBER)]);
        let light_of = |ps: &Particles| scene(|p| p.glowing(1.0, |p| ps.draw(p, None))).light.iter().map(|&c| u64::from(c & 255)).sum::<u64>();
        let whole = light_of(&ps);
        ps.glow[P::EMBER as usize] = 0.5;
        let half = light_of(&ps);
        assert!(whole > 0 && half > whole / 3 && half < whole * 2 / 3 + 8, "{half} of {whole}");
    }

    #[test]
    fn vapour_haze_follows_the_scopes_strength_and_its_mass_throws_none() {
        let mut ps = Particles::new(ParticlesOpts { haze: Some(hex("#ffc060")), ..Default::default() });
        ps.list = vec![mid(P::VAPOUR)];
        let light_with = |k: f64| scene(|p| p.glowing(k, |p| ps.draw(p, None))).light.iter().map(|&c| u64::from(c & 255)).sum::<u64>();
        let (one, half) = (light_with(1.0), light_with(0.5));
        assert!(one > 0 && half > 0 && half < one);
        assert_eq!(light_with(0.0), 0);
        // without haze the vapour's body lights nothing
        let bare = ps_with(vec![mid(P::VAPOUR)]);
        assert_eq!(lit_count(&scene(|p| p.glowing(1.0, |p| bare.draw(p, None)))), 0);
    }

    #[test]
    fn blazes_drawn_inside_glowing_light_from_their_pixels() {
        let ps = Particles::new(ParticlesOpts::default());
        let mut blazes = Blazes::new(&ps);
        blazes.add(16.0, 16.0, 1.0, 1.0);
        let raw = scene(|p| blazes.draw_back(p));
        let scoped = scene(|p| p.glowing(1.0, |p| blazes.draw_back(p)));
        assert_eq!(raw.color, scoped.color);
        assert!(lit_count(&raw) > 0 && lit_count(&scoped) > 0);
        assert_ne!(raw.light, scoped.light);
        assert_eq!(lit_count(&scene(|p| p.glowing(0.0, |p| blazes.draw_back(p)))), 0);
    }
}
