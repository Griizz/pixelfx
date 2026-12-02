//! Numbers, easing and seeded randomness, from pixelfx's `src/core/math.js`. Everything is `f64`
//! and follows JavaScript's integer semantics, so a ported effect plays exactly like the original.

pub(crate) const TAU: f64 = std::f64::consts::TAU;

pub(crate) fn clamp(x: f64) -> f64 {
    x.clamp(0.0, 1.0)
}

/// Hermite smoothstep of `x` between `e0` and `e1`.
pub(crate) fn smooth(e0: f64, e1: f64, x: f64) -> f64 {
    let t = clamp((x - e0) / (e1 - e0));
    t * t * (3.0 - 2.0 * t)
}

pub(crate) fn out_cubic(t: f64) -> f64 {
    1.0 - (1.0 - t).powf(3.0)
}

/// JavaScript's `x | 0`: truncated and wrapped to 32 bits.
pub(crate) fn int32(x: f64) -> i32 {
    if x.is_finite() { x.trunc().rem_euclid(4_294_967_296.0) as u32 as i32 } else { 0 }
}

/// 32-bit hash of integers.
fn hash(ns: &[i32]) -> u32 {
    let mut h: u32 = 0x9e37_79b9;
    for &n in ns {
        h = (h ^ n as u32).wrapping_mul(0x85eb_ca6b);
        h ^= h >> 13;
        h = h.wrapping_mul(0xc2b2_ae35);
        h ^= h >> 16;
    }
    h
}

/// Deterministic random number in 0..1 from integers.
pub(crate) fn rand(ns: &[i32]) -> f64 {
    hash(ns) as f64 / 4_294_967_296.0
}

/// Seeded random generator (mulberry32).
pub(crate) struct Rng(u32);

impl Rng {
    pub(crate) fn new(seed: u32) -> Self {
        Self(if seed == 0 { 1 } else { seed })
    }

    pub(crate) fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        (t ^ (t >> 14)) as f64 / 4_294_967_296.0
    }

    pub(crate) fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.next()
    }

    pub(crate) fn chance(&mut self, p: f64) -> bool {
        self.next() < p
    }
}
