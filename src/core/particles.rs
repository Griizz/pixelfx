//! Particles without a simulation (port of `particles.js`): each one's position is a closed-form function
//! of its age, so an effect can be drawn at any time t. (The little `Particles` class of particles.js is
//! shadowed by sim.js's in `index.js` and unused, so it is not ported.)

use super::js;
use super::math::{rng, Rng};

/// Where a particle is after t seconds, launched from (x, y) at (vx, vy), under gravity g and linear drag.
/// JS defaults: g 0, drag 0.
#[allow(clippy::too_many_arguments)]
pub fn fly(x: f64, y: f64, vx: f64, vy: f64, t: f64, g: f64, drag: f64) -> [f64; 2] {
    if drag <= 0.0 {
        return [x + vx * t, y + vy * t + 0.5 * g * t * t];
    }
    let f = (1.0 - js::exp(-drag * t)) / drag;
    let vt = g / drag;
    [x + vx * f, y + vt * t + (vy - vt) * f]
}
/// Its velocity at t. JS defaults: g 0, drag 0.
pub fn fly_v(vx: f64, vy: f64, t: f64, g: f64, drag: f64) -> [f64; 2] {
    if drag <= 0.0 {
        return [vx, vy + g * t];
    }
    let e = js::exp(-drag * t);
    let vt = g / drag;
    [vx * e, vt + (vy - vt) * e]
}

/// A particle's life: a number, or a function of its rng (`(g) => g.range(0.3, 0.5)`).
pub trait LifeArg {
    fn life(&self, g: &Rng) -> f64;
}
impl LifeArg for f64 {
    #[inline]
    fn life(&self, _: &Rng) -> f64 {
        *self
    }
}
impl<F: Fn(&Rng) -> f64> LifeArg for F {
    #[inline]
    fn life(&self, g: &Rng) -> f64 {
        self(g)
    }
}

/// n one-shot particles: `f(r, i)` with a repeatable rng per particle.
pub fn burst(n: usize, seed: f64, mut f: impl FnMut(&Rng, usize)) {
    for i in 0..n {
        f(&rng(&[seed, i as f64]), i);
    }
}

/// Particles that repeat every `period` seconds: `f(age, life, r, i)` for every live copy.
pub fn cycle(t: f64, period: f64, count: usize, seed: f64, life: impl LifeArg, mut f: impl FnMut(f64, f64, &Rng, usize)) {
    for i in 0..count {
        let g = rng(&[seed, i as f64, 911.0]);
        let born = g.next() * period;
        let l = life.life(&g);
        let mut age = (((t - born) % period) + period) % period;
        while age < l {
            f(age, l, &rng(&[seed, i as f64]), i);
            age += period;
        }
    }
}

/// Particles born at a steady rate between t0 and t1: `f(age, life, r, i)` for every particle alive at t.
#[allow(clippy::too_many_arguments)]
pub fn stream(t: f64, t0: f64, t1: f64, rate: f64, seed: f64, life: impl LifeArg, mut f: impl FnMut(f64, f64, &Rng, usize)) {
    let n = ((js::min(t, t1) - t0) * rate).floor();
    let mut i = 0.0;
    while i <= n {
        let born = t0 + i / rate;
        let g = rng(&[seed, i, 911.0]);
        let l = life.life(&g);
        let age = t - born;
        if age >= 0.0 && age < l {
            f(age, l, &rng(&[seed, i]), i as usize);
        }
        i += 1.0;
    }
}
