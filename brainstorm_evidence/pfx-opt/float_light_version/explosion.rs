//! An explosion seen from above, for the arena's blasts: a white-hot flash, a shock ring out to the
//! blast's edge, fireballs thrown outward that cool into smoke, sparks, hot shrapnel, and a scorch
//! that glows, cools to soot and fades. It burns in an 8-step ramp, dark to bright, so each
//! weapon's blasts take its colour. Local space: (0, 0) is the blast's center, 1 unit = 1 px.

use super::color::{hex, mix, scale, WHITE};
use super::math::{clamp, out_cubic, rand, smooth, Rng, TAU};
use super::painter::Painter;
use super::Layer;

/// Seconds until the scorch has faded; nothing is drawn after.
pub(crate) const DURATION: f64 = 1.6;
const FLASH_TIME: f64 = 0.07;
/// Seconds the shock ring takes to reach the blast's edge.
const RING_TIME: f64 = 0.28;
/// Seconds the blast lights its surroundings.
const LIGHT_TIME: f64 = 0.35;
/// Seconds the scorch glows before it is soot.
const SCORCH_HEAT: f64 = 0.7;
/// What smoke turns to as it thins.
const SMOKE: u32 = hex(0x3a3540);
const SOOT: u32 = hex(0x120e16);

/// An 8-step ramp around `c`, dark to bright: deep shadow, `c` in the middle, white-hot on top.
pub(crate) fn ramp(c: u32) -> [u32; 8] {
    [
        mix(scale(c, 0.18), SOOT, 0.5),
        scale(c, 0.38),
        scale(c, 0.6),
        scale(c, 0.82),
        c,
        mix(c, WHITE, 0.35),
        mix(c, WHITE, 0.7),
        WHITE,
    ]
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// A ball of flame flung outward, cooling down the ramp; leaves smoke half the time.
    Fire,
    /// A speed-stretched streak.
    Spark,
    /// A hot fragment that cools to a dark chip.
    Shrapnel,
    /// A soft translucent puff that swells and thins.
    Smoke,
}

struct Bit {
    k: Kind,
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    /// Share of its speed lost per second.
    drag: f64,
    life: f64,
    max: f64,
    size: f64,
}

impl Bit {
    /// 0 when it appears, 1 when it is gone.
    fn age(&self) -> f64 {
        1.0 - self.life / self.max
    }
}

pub(crate) struct Explosion {
    ramp: [u32; 8],
    /// Of the blast, px.
    radius: f64,
    bits: Vec<Bit>,
    rng: Rng,
    seed: i32,
    t: f64,
    /// The scorch's pixels once it has its full size: frame pixel, distance from the center as a
    /// share of the scorch's radius, and the pixel's own random number. They never change, so
    /// they are worked out on the first frame that needs them. Holds for one origin only.
    scorched: std::cell::OnceCell<Vec<(i32, i32, f64, f64)>>,
}

impl Explosion {
    /// A blast `radius` px across from its center, burning in `ramp` (dark to bright).
    pub(crate) fn new(ramp: [u32; 8], radius: f64, seed: u32) -> Self {
        let rad = radius.max(3.0);
        let mut fx = Self { ramp, radius: rad, bits: Vec::new(), rng: Rng::new(seed), seed: seed as i32, t: 0.0, scorched: std::cell::OnceCell::new() };
        // Fireballs from the heart, coming to rest between a third of the radius and its edge: a
        // body slowing under drag `k` from speed v covers v / k.
        for _ in 0..(5.0 + rad * 0.5).round() as usize {
            let (a, d, reach) = (fx.rng.range(0.0, TAU), fx.rng.range(0.0, 0.3) * rad, fx.rng.range(0.35, 1.0) * rad);
            let (life, size) = (fx.rng.range(0.35, 0.7), (fx.rng.range(0.28, 0.45) * rad).max(1.5));
            fx.fling(Kind::Fire, a, d, reach, 7.0, life, size);
        }
        // Smoke rolling out under them.
        for _ in 0..(3.0 + rad * 0.25).round() as usize {
            let (a, d, reach) = (fx.rng.range(0.0, TAU), fx.rng.range(0.3, 0.7) * rad, fx.rng.range(0.2, 0.5) * rad);
            let (life, size) = (fx.rng.range(0.9, 1.4), fx.rng.range(0.3, 0.5) * rad);
            fx.fling(Kind::Smoke, a, d, reach, 3.0, life, size);
        }
        // Sparks well past the edge, shrapnel just past it.
        for _ in 0..(6.0 + rad * 0.9).round() as usize {
            let (a, reach, life) = (fx.rng.range(0.0, TAU), fx.rng.range(1.0, 2.2) * rad, fx.rng.range(0.18, 0.4));
            fx.fling(Kind::Spark, a, 0.0, reach, 4.0, life, 1.0);
        }
        for _ in 0..(3.0 + rad * 0.25).round() as usize {
            let (a, reach, life) = (fx.rng.range(0.0, TAU), fx.rng.range(0.9, 1.8) * rad, fx.rng.range(0.5, 0.9));
            let size = if fx.rng.chance(0.4) { 2.0 } else { 1.0 };
            fx.fling(Kind::Shrapnel, a, 0.0, reach, 3.0, life, size);
        }
        fx
    }

    /// A `k` starting `d` from the center towards angle `a`, coming to rest `reach` further out.
    #[allow(clippy::too_many_arguments)]
    fn fling(&mut self, k: Kind, a: f64, d: f64, reach: f64, drag: f64, life: f64, size: f64) {
        let (c, s) = (a.cos(), a.sin());
        let v = reach * drag;
        self.bits.push(Bit { k, x: c * d, y: s * d, vx: c * v, vy: s * v, drag, life, max: life, size });
    }

    pub(crate) fn update(&mut self, dt: f64) {
        self.t += dt;
        let mut smoke = Vec::new();
        for b in &mut self.bits {
            b.life -= dt;
            if b.life <= 0.0 && b.k == Kind::Fire && self.rng.chance(0.5) {
                let life = self.rng.range(0.6, 1.0);
                smoke.push(Bit { k: Kind::Smoke, vx: b.vx * 0.3, vy: b.vy * 0.3, drag: 2.0, life, max: life, size: b.size * 0.9, ..*b });
            }
            b.vx -= b.vx * b.drag * dt;
            b.vy -= b.vy * b.drag * dt;
            b.x += b.vx * dt;
            b.y += b.vy * dt;
        }
        self.bits.retain(|b| b.life > 0.0);
        self.bits.extend(smoke);
    }

    /// `Layer::Back`: the scorch and smoke, under everything; the rest in front.
    pub(crate) fn draw(&self, p: &mut Painter, layer: Layer) {
        let mut at = std::time::Instant::now();
        let mut lap = |i: usize| {
            let now = std::time::Instant::now();
            PROF.with(|c| { let mut v = c.get(); v[i] += (now - at).as_secs_f64(); c.set(v); });
            at = now;
        };
        match layer {
            Layer::Back => {
                self.scorch(p);
                lap(0);
                for b in self.bits.iter().filter(|b| b.k == Kind::Smoke) {
                    self.smoke(p, b);
                }
                lap(1);
            }
            Layer::Front => {
                for b in self.bits.iter().filter(|b| b.k == Kind::Shrapnel) {
                    self.shrapnel(p, b);
                }
                lap(2);
                for b in self.bits.iter().filter(|b| b.k == Kind::Fire) {
                    self.fire(p, b);
                }
                lap(3);
                self.ring(p);
                lap(4);
                for b in self.bits.iter().filter(|b| b.k == Kind::Spark) {
                    self.spark(p, b);
                }
                lap(5);
                self.flash(p);
                lap(6);
            }
        }
    }

    /// Burnt ground with a ragged edge: glowing in the middle at first, cooling through the ramp,
    /// then translucent soot, darkest at the heart, fading away.
    fn scorch(&self, p: &mut Painter) {
        let r = self.radius * 0.75 * (self.t / 0.06).min(1.0);
        let fade = 1.0 - smooth(DURATION - 0.6, DURATION, self.t);
        if r < 1.0 || fade <= 0.0 {
            return;
        }
        let (c, heat, seed) = (&self.ramp, clamp(1.0 - self.t / SCORCH_HEAT), self.seed);
        let edge = |x: f64, y: f64| {
            let d = x.hypot(y) / r;
            let n = rand(&[x.floor() as i32, y.floor() as i32, seed]);
            (d <= 1.0 - n * 0.35).then_some((d, n))
        };
        let paint = |p: &mut Painter, sx: i32, sy: i32, d: f64, n: f64| {
            let h = heat * (1.1 - d) - n * 0.3;
            if h > 0.25 {
                let col = if h > 0.45 { c[5] } else { c[3] };
                p.put(sx, sy, col, fade);
                p.add(sx, sy, col, 0.25 * h * fade);
            } else {
                let col = if h > 0.1 { c[1] } else { SOOT };
                p.blend_px(sx, sy, col, fade * (0.75 - 0.5 * d));
            }
        };
        if self.t < 0.06 {
            // Still growing: a different set of pixels every frame.
            return p.each_in(r + 0.5, |p, x, y, sx, sy| {
                if let Some((d, n)) = edge(x, y) {
                    paint(p, sx, sy, d, n);
                }
            });
        }
        let pixels = self.scorched.get_or_init(|| {
            let mut pixels = Vec::new();
            p.each_in(r + 0.5, |_, x, y, sx, sy| {
                if let Some((d, n)) = edge(x, y) {
                    pixels.push((sx, sy, d, n));
                }
            });
            pixels
        });
        p.mark_box(-r - 0.5, -r - 0.5, r + 0.5, r + 0.5);
        for &(sx, sy, d, n) in pixels {
            paint(p, sx, sy, d, n);
        }
    }

    fn smoke(&self, p: &mut Painter, b: &Bit) {
        let u = b.age();
        let r = b.size * (0.7 + 0.9 * u);
        let a = (u * 8.0).min(1.0) * (1.0 - u).powf(1.2) * 0.55;
        let col = mix(self.ramp[1], SMOKE, 0.6 + 0.4 * u);
        p.disc(b.x, b.y, r, col, a);
        if u < 0.5 {
            p.disc(b.x - r * 0.2, b.y - r * 0.25, r * 0.55, mix(col, WHITE, 0.12), a * 0.5 * (1.0 - 2.0 * u));
        }
    }

    /// Glowing at first, then a dark chip.
    fn shrapnel(&self, p: &mut Painter, b: &Bit) {
        let u = b.age();
        let c = &self.ramp;
        let col = if u < 0.15 { c[6] } else if u < 0.35 { c[4] } else if u < 0.6 { c[2] } else { c[1] };
        p.px(b.x, b.y, col);
        if b.size >= 2.0 {
            p.px(b.x + 1.0, b.y, col);
            p.px(b.x, b.y + 1.0, scale(col, 0.8));
            p.px(b.x + 1.0, b.y + 1.0, scale(col, 0.6));
        }
        if u < 0.35 {
            p.glow(b.x, b.y, 3.0 + b.size, col, 0.4 * (1.0 - u / 0.35));
        }
    }

    /// A darker rim, a lit core towards the top left, a white-hot heart while it is young.
    fn fire(&self, p: &mut Painter, b: &Bit) {
        let u = b.age();
        let c = &self.ramp;
        let idx = 7 - ((u.powf(0.7) * 7.0) as usize).min(6);
        let r = b.size * (0.6 + 0.4 * (u * 6.0).min(1.0)) * (1.0 - 0.45 * u);
        if idx <= 2 {
            p.disc(b.x, b.y, r, c[idx], (1.0 - u) * 0.9);
            return;
        }
        p.circle(b.x, b.y, r, c[idx - 2]);
        p.circle(b.x - r * 0.15, b.y - r * 0.2, r * 0.75, c[idx]);
        if idx >= 5 {
            p.circle(b.x - r * 0.25, b.y - r * 0.3, r * 0.35, c[(idx + 1).min(7)]);
        }
        p.glow(b.x, b.y, r * 2.0 + 2.0, c[idx], 0.2 * (1.0 - u));
    }

    /// The shock front, slowing as it reaches the blast's edge.
    fn ring(&self, p: &mut Painter) {
        let k = self.t / RING_TIME;
        if k >= 1.0 {
            return;
        }
        let r = self.radius * (0.35 + 0.8 * out_cubic(k));
        let col = if k < 0.4 { self.ramp[6] } else { self.ramp[5] };
        p.ring(0.0, 0.0, r, (2.5 * (1.0 - k)).max(1.0), col, 1.2 - k);
    }

    fn spark(&self, p: &mut Painter, b: &Bit) {
        let k = b.life / b.max;
        let sp = b.vx.hypot(b.vy).max(1e-9);
        let len = (1.0 + sp * 0.03).min(6.0);
        let (ux, uy) = (b.vx / sp, b.vy / sp);
        let c = &self.ramp;
        let head = if k > 0.5 { c[7] } else { c[6] };
        p.line(b.x - ux * len, b.y - uy * len, b.x - ux * len * 0.4, b.y - uy * len * 0.4, if k > 0.5 { c[5] } else { c[4] });
        p.line(b.x - ux * len * 0.45, b.y - uy * len * 0.45, b.x, b.y, head);
        p.glow(b.x, b.y, 3.0, head, 0.4 * k);
    }

    /// The first frames: a white-hot disc, and the light the blast throws around.
    fn flash(&self, p: &mut Painter) {
        let c = &self.ramp;
        if self.t < FLASH_TIME {
            let k = 1.0 - self.t / FLASH_TIME;
            let r = self.radius * 0.75 * (0.85 + 0.15 * k);
            p.circle(0.0, 0.0, r + 1.0, c[5]);
            p.circle(0.0, 0.0, r, c[6]);
            p.circle(0.0, 0.0, r * 0.6, WHITE);
        }
        if self.t < LIGHT_TIME {
            let k = 1.0 - self.t / LIGHT_TIME;
            p.glow(0.0, 0.0, self.radius * 3.0 * (0.6 + 0.4 * k), c[5], 0.9 * k * k);
        }
    }
}
thread_local! { pub static PROF: std::cell::Cell<[f64; 7]> = const { std::cell::Cell::new([0.0; 7]) }; }
