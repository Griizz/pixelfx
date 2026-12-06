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
        for q in &self.list {
            if q.delay > 0.0 {
                continue;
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
                    p.glow(x, y, 3.0, head, 0.45 * k);
                }
                P::MOTE => {
                    let len = js::min(16.0, 0.5 + sp * 0.026) * q.size;
                    let a = if k < 0.35 { k / 0.35 } else { 1.0 };
                    p.line(x - ux * len, y - uy * len, x - ux * len * 0.35, y - uy * len * 0.35, scale(q.col, 0.55), a);
                    p.line(x - ux * len * 0.4, y - uy * len * 0.4, x, y, q.col, a);
                    p.glow(x, y, 2.5 + q.size, q.col, 0.4 * k);
                }
                P::STREAK => {
                    let l = clamp(sp / 30.0, 1.0, 7.0);
                    let mut d = l;
                    while d >= 0.0 {
                        let c = if d < 1.0 { WHITE } else if d < l * 0.5 { q.col } else { scale(q.col, 0.6) };
                        p.dot(x - ux * d, y - uy * d, c, if d < l * 0.5 { 1.0 } else { 1.2 - d / l });
                        d -= 0.5;
                    }
                    p.glow(x, y, 4.0, q.col, 0.4);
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
                    p.disc(x, y, r, q.col, js::pow(k, 1.3) * 0.45);
                    if let Some(h) = self.haze {
                        if h != 0 {
                            p.glow(x, y, r * 1.8, h, 0.16 * k);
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
                        if idx < 6.0 {
                            p.glow(x, y, r * 2.4 + 2.0, c, 0.18 * k);
                        }
                    }
                }
                P::BRAND => {
                    p.circle(x, y, 1.6, HOT[3], 1.0);
                    p.px(x, y, if js::sin(self.t * 40.0 + q.seed) > 0.0 { HOT[0] } else { HOT[1] });
                    p.px(x + 1.0, y, HOT[1]);
                    p.glow(x, y, 7.0, HOT[2], 0.45);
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
                    p.glow(x, y, 3.0 + q.size, c, 0.35 * k);
                }
                _ => {
                    // STAR: a twinkling cross, arms set by size
                    let tw = 0.6 + 0.4 * js::sin(self.t * (8.0 + (q.seed % 5.0)) + q.seed);
                    if q.size < 1.0 {
                        if tw * k > 0.25 {
                            p.px(x, y, if tw > 0.8 { WHITE } else { q.col });
                        }
                        p.glow(x, y, 3.0, q.col, 0.4 * k * tw);
                        continue;
                    }
                    sparkle(p, x, y, q.size * tw * js::min(1.0, k * 3.0), q.col, scale(q.col, 0.75), 0.5 * k * tw);
                }
            }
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
            p.glow(b.x, b.y, 6.0 + 5.0 * k * b.power, HOT[2], 0.3 * k * b.power);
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
