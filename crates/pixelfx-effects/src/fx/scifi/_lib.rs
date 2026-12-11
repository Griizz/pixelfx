//! Shared by the scifi effects (port of `scifi/_lib.js`). Ghosts: the toolkit's simulated particles for loops,
//! worked out from their birth each frame, so a loop is a function of t alone and has no seam. Also lights that
//! flare in loops, and electric arcs. Their motion is the toolkit's (core sim), which is adapted from Sprite
//! Fusion's open-source pixel art VFX (https://www.spritefusion.com/pixel-art-vfx), MIT License, Copyright (c)
//! 2026 Hugo Duprez.

#![allow(dead_code)]

use pixelfx::core::bounds::{glow_radius, reach};
use pixelfx::core::js;
use pixelfx::core::*;
use std::sync::Arc;

const STEP: f64 = 1.0 / 240.0;

fn soft(k: u8) -> bool {
    k == P::VAPOUR || k == P::DUST || k == P::SMOKE
}

// one toolkit step for one particle, with its own age standing in for the system clock (so it repeats)
fn mv(q: &mut Particle, hops: &mut f64, dt: f64, age: f64, ground: &dyn Fn(f64) -> f64) {
    match q.k {
        P::FIRE => {
            q.vy -= 95.0 * dt;
            q.vx += js::sin(age * 17.0 + q.seed) * 30.0 * dt;
            q.vx -= q.vx * 5.0 * dt;
            q.vy -= q.vy * 3.2 * dt;
        }
        P::GRIT => {
            q.vy += GRAVITY * dt;
            q.vx -= q.vx * 0.8 * dt;
            let g = ground(q.x);
            let ny = q.y + q.vy * dt;
            q.x += q.vx * dt;
            if q.vy > 0.0 && q.y <= g && ny >= g {
                q.y = g - 0.25;
                if q.vy > 130.0 && {
                    let h = *hops;
                    *hops += 1.0;
                    rand!(q.seed * 1000.0, h) < 0.4
                } {
                    q.vy = -q.vy * 0.25;
                    q.vx *= 0.5;
                } else {
                    q.vx = 0.0;
                    q.vy = 0.0;
                    q.life = js::min(q.life, 0.5);
                }
            } else {
                q.y = ny;
            }
            return;
        }
        P::SPARK => {
            q.vy += GRAVITY * 0.45 * dt;
            q.vx -= q.vx * 2.2 * dt;
            q.vy -= q.vy * 2.2 * dt;
            let g = ground(q.x);
            let ny = q.y + q.vy * dt;
            q.x += q.vx * dt;
            if q.vy > 0.0 && q.y <= g && ny >= g {
                q.vy = -q.vy * 0.45;
                q.vx *= 0.7;
                q.y = g - 0.25;
            } else {
                q.y = ny;
            }
            return;
        }
        P::STREAK => {
            q.vx += q.vx * 3.0 * dt;
            q.vy += q.vy * 3.0 * dt;
        }
        P::FLAKE => {
            q.vx -= q.vx * 2.2 * dt;
            q.vy -= q.vy * 2.2 * dt - 35.0 * dt;
            q.x += js::sin(age * 2.5 + q.seed) * 7.0 * dt;
        }
        P::EMBER => {
            q.vy += (-30.0 + js::sin(age * 3.0 + q.seed) * 20.0) * dt;
            q.vx += js::cos(age * 2.3 + q.seed) * 45.0 * dt;
            q.vx -= q.vx * 1.6 * dt;
            q.vy -= q.vy * 1.6 * dt;
        }
        P::SMOKE => {
            let big = q.flag & PF::BIG != 0;
            q.vy -= (if big { 23.0 } else { 16.0 }) * dt;
            q.vx += js::sin(age * 1.3 + q.seed) * 8.0 * dt;
            q.vx -= q.vx * 1.6 * dt;
            q.vy -= q.vy * 1.2 * dt;
        }
        P::MOTE => {
            q.vx -= q.vx * 0.6 * dt;
            q.vy -= q.vy * 0.6 * dt;
        }
        _ => {
            let drag = if soft(q.k) { 4.0 } else { 1.6 };
            q.vx -= q.vx * drag * dt;
            q.vy -= q.vy * drag * dt + 5.0 * dt;
        }
    }
    q.x += q.vx * dt;
    q.y += q.vy * dt;
}

/// `new Ghosts(period, opts)` options: the Particles options (ground, sparks, haze) and box [x0, y0, x1, y1].
#[derive(Default)]
pub struct GhostsOpts {
    pub ground: Option<Arc<dyn Fn(f64) -> f64 + Send + Sync>>,
    pub box_: Option<[f64; 4]>,
    pub sparks: Option<Vec<u32>>,
    pub haze: Option<u32>,
}

#[derive(Clone, Copy, Debug)]
pub struct GhostSpec {
    pub born: f64,
    pub k: u8,
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub life: f64,
    pub col: u32,
    pub size: f64,
    pub flag: u32,
    pub seed: f64,
}

/// Simulated particles for loops: add(born, ...spawn arguments) once; at(t) gives a Particles holding every
/// particle alive at t, moved there from its birth by the toolkit's physics, ready for draw(p, layer).
pub struct Ghosts {
    pub d: f64,
    pub ground: Arc<dyn Fn(f64) -> f64 + Send + Sync>,
    pub box_: Option<[f64; 4]>,
    pub ps: Particles,
    pub specs: Vec<GhostSpec>,
}
impl Ghosts {
    pub fn new(period: f64, o: GhostsOpts) -> Ghosts {
        let ground: Arc<dyn Fn(f64) -> f64 + Send + Sync> = o.ground.unwrap_or_else(|| Arc::new(|_| f64::INFINITY));
        let g2 = ground.clone();
        let ps = Particles::new(ParticlesOpts { ground: Some(Box::new(move |x| g2(x))), sparks: o.sparks, haze: o.haze, ..Default::default() });
        Ghosts { d: period, ground, box_: o.box_, ps, specs: Vec::new() }
    }
    /// `add(born, k, x, y, vx, vy, life, col = WHITE, size = 1, flag = 0)`
    #[allow(clippy::too_many_arguments)]
    pub fn add(&mut self, born: f64, k: u8, x: f64, y: f64, vx: f64, vy: f64, life: f64, col: u32, size: f64, flag: u32) {
        let n = self.specs.len() as f64;
        let d = self.d;
        // a star's twinkle runs on the clock: pick its seed so the twinkle repeats with the period too
        let mut seed = rand!(n, 41) * 100.0;
        if k == P::STAR {
            let m = ((8.0 * d) / TAU).ceil();
            let f = (TAU * m) / d - 8.0;
            if f < 5.0 {
                seed = f + 5.0 * (rand!(n, 43) * 19.0).floor();
            }
        }
        self.specs.push(GhostSpec { born: ((born % d) + d) % d, k, x, y, vx, vy, life, col, size, flag, seed });
    }
    pub fn count(&self) -> usize {
        self.specs.len()
    }
    /// The state of one particle `age` seconds after its birth, or None if it's gone.
    pub fn state(&self, s: &GhostSpec, age: f64) -> Option<Particle> {
        let mut q = Particle { k: s.k, x: s.x, y: s.y, vx: s.vx, vy: s.vy, life: s.life, max: s.life, col: s.col, size: s.size, seed: s.seed, delay: 0.0, flag: s.flag };
        let mut hops = 0.0;
        let mut a = 0.0;
        while a < age - 1e-9 {
            let dt = js::min(STEP, age - a);
            mv(&mut q, &mut hops, dt, a, &*self.ground);
            a += dt;
            q.life -= dt;
            if q.life <= 0.0 {
                // a fire puff with SMOKES turns into smoke when it dies, as in the toolkit
                if q.k != P::FIRE || q.flag & PF::SMOKES == 0 {
                    return None;
                }
                let big = q.flag & PF::BIG != 0;
                let l = if big { SPENT_LIFE[0][0] + rand!(s.seed * 7.0, 1) * SPENT_LIFE[0][1] } else { SPENT_LIFE[1][0] + rand!(s.seed * 7.0, 1) * SPENT_LIFE[1][1] };
                q.k = P::SMOKE;
                q.vx *= SPENT_SLOW;
                q.vy = q.vy * SPENT_SLOW - SPENT_LIFT;
                q.life = l;
                q.max = l;
                q.col = 0;
                q.size *= if big { SPENT_SIZE[0] } else { SPENT_SIZE[1] };
                q.flag = if big { PF::BIG } else { 0 };
            }
        }
        if let Some([x0, y0, x1, y1]) = self.box_ {
            if q.x < x0 || q.x > x1 || q.y < y0 || q.y > y1 {
                return None;
            }
        }
        Some(q)
    }
    /// Every particle alive at t, in a Particles ready to draw.
    pub fn at(&mut self, t: f64) -> &Particles {
        let d = self.d;
        let mut list = Vec::new();
        for s in &self.specs {
            // its age now, and in each earlier period it may still be alive from
            let span = if s.k == P::FIRE && s.flag & PF::SMOKES != 0 { s.life + 2.4 } else { s.life };
            let mut age = (((t - s.born) % d) + d) % d;
            while age < span {
                if let Some(q) = self.state(s, age) {
                    list.push(q);
                }
                age += d;
            }
        }
        self.ps.list = list;
        self.ps.t = t;
        &self.ps
    }
}

/// A light that flares at t0 and dies over life, for loops: k falls with life².
#[allow(clippy::too_many_arguments)]
pub fn flash(p: &mut Painter, t: f64, t0: f64, x: f64, y: f64, r: f64, c: u32, k: f64, life: f64) {
    let a = t - t0;
    if a < 0.0 || a >= life {
        return;
    }
    let q = 1.0 - a / life;
    p.glow(x, y, r * (0.55 + 0.45 * q), c, k * q * q);
}

/// Smallest positive age of an event at t0 in a loop of period D, seen at t.
pub fn since(t: f64, t0: f64, d: f64) -> f64 {
    (((t - t0) % d) + d) % d
}

/// An electric arc along a path: a dark halo, a bright body, a white-hot core while it's fresh, light along
/// it. C: [halo, body, glow]; k: 1 fresh, falling to 0; w: weight. JS defaults: k 1, w 1.
pub fn stroke_arc(p: &mut Painter, pts: &[[f64; 2]], c: &[u32], k: f64, w: f64) {
    let (halo, body, glow) = (c[0], c[1], c[2]);
    for pass in 0..3 {
        for i in 1..pts.len() {
            let [ax, ay] = pts[i - 1];
            let [bx, by] = pts[i];
            let l = js::max(1.0, js::hypot(bx - ax, by - ay));
            let mut d = 0.0;
            while d <= l {
                let x = ax + ((bx - ax) * d) / l;
                let y = ay + ((by - ay) * d) / l;
                if pass == 0 {
                    p.circle(x, y, (if k > 0.6 { ARC_HALO } else { 1.1 }) * w, halo, 1.0);
                } else if pass == 1 {
                    p.circle(x, y, (if k > 0.6 { 0.9 } else { 0.6 }) * w, body, 1.0);
                } else if k > 0.3 {
                    p.px(x, y, WHITE);
                }
                d += 0.5;
            }
            if pass == 0 && i % 3 == 0 {
                p.glow(ax, ay, ARC_GLOW * w, glow, ARC_GLOW_K * k);
            }
        }
    }
}

/// The cells `glow_ring` round a circle of radius `big_r` with a falloff of width `r` covers.
pub fn glow_ring_reach(x: f64, y: f64, big_r: f64, r: f64, k: f64) -> Extent {
    reach(x, y, big_r + glow_radius(r, k))
}

/// What `stroke_arc` draws round a path: a halo of radius `ARC_HALO * w` when fresh, a glow of `ARC_GLOW * w` at `ARC_GLOW_K * k`.
const ARC_HALO: f64 = 1.6;
const ARC_GLOW: f64 = 9.0;
const ARC_GLOW_K: f64 = 0.45;

/// How far `stroke_arc` of weight `w` and freshness at most `k` reaches past its path's points.
pub fn arc_grow(w: f64, k: f64) -> f64 {
    js::max(ARC_HALO * w, glow_radius(ARC_GLOW * w, ARC_GLOW_K * k)) + 0.5
}

/// How far a `bolt` of chord `l` strays from its straight line: the offset of a midpoint is at most `jag` of its
/// segment, and a segment is at most `sqrt(1/4 + jag^2)` of the one above it.
pub fn bolt_dev(l: f64, jag: f64, depth: f64) -> f64 {
    let q = (0.25 + jag * jag).sqrt();
    let (mut seg, mut dev, mut d) = (l, 0.0, 0.0);
    while d < depth {
        dev += jag * seg;
        seg *= q;
        d += 1.0;
    }
    dev
}
/// What a fire puff with `PF::SMOKES` turns into when it dies: smoke that lives `[base, spread]` seconds (big, small),
/// at `SPENT_SLOW` of its speed less a lift of `SPENT_LIFT`, and `SPENT_SIZE` of its size (big, small).
pub const SPENT_LIFE: [[f64; 2]; 2] = [[1.3, 1.0], [0.8, 0.6]];
pub const SPENT_SIZE: [f64; 2] = [0.85, 0.7];
pub const SPENT_SLOW: f64 = 0.6;
pub const SPENT_LIFT: f64 = 6.0;

