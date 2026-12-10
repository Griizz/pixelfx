//! Numbers, easing, randomness and noise (port of `math.js`). Everything here is pure and deterministic,
//! so an effect drawn at time t always looks the same.

use super::js;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

pub const TAU: f64 = std::f64::consts::PI * 2.0;
pub const PI: f64 = std::f64::consts::PI;

/// `clamp(x, a, b)`: `x < a ? a : x > b ? b : x` (NaN stays NaN).
#[inline]
pub fn clamp(x: f64, a: f64, b: f64) -> f64 {
    if x < a {
        a
    } else if x > b {
        b
    } else {
        x
    }
}
/// `clamp(x)` with the JS defaults (0, 1).
#[inline]
pub fn clamp01(x: f64) -> f64 {
    clamp(x, 0.0, 1.0)
}
#[inline]
pub fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
#[inline]
pub fn inv_lerp(a: f64, b: f64, x: f64) -> f64 {
    if b == a {
        0.0
    } else {
        (x - a) / (b - a)
    }
}
#[inline]
pub fn remap(x: f64, a0: f64, a1: f64, b0: f64, b1: f64) -> f64 {
    lerp(b0, b1, inv_lerp(a0, a1, x))
}
#[inline]
pub fn fract(x: f64) -> f64 {
    x - x.floor()
}
/// `((x % m) + m) % m`
#[inline]
pub fn wrap(x: f64, m: f64) -> f64 {
    ((x % m) + m) % m
}
/// Progress 0..1 of t through the window [t0, t1]: 0 before it, 1 after it.
#[inline]
pub fn seg(t: f64, t0: f64, t1: f64) -> f64 {
    clamp01((t - t0) / (t1 - t0))
}
/// Hermite smoothstep of x between e0 and e1.
#[inline]
pub fn smooth(e0: f64, e1: f64, x: f64) -> f64 {
    let t = seg(x, e0, e1);
    t * t * (3.0 - 2.0 * t)
}
/// 0 → 1 → 0 over the window [t0, t1] (sine bump).
#[inline]
pub fn bump(t: f64, t0: f64, t1: f64) -> f64 {
    if t <= t0 || t >= t1 {
        0.0
    } else {
        js::sin(PI * seg(t, t0, t1))
    }
}
#[inline]
pub fn pingpong(x: f64) -> f64 {
    1.0 - (wrap(x, 2.0) - 1.0).abs()
}
#[inline]
pub fn dist(x0: f64, y0: f64, x1: f64, y1: f64) -> f64 {
    js::hypot(x1 - x0, y1 - y0)
}
#[inline]
pub fn angle_to(x0: f64, y0: f64, x1: f64, y1: f64) -> f64 {
    js::atan2(y1 - y0, x1 - x0)
}

/// Easing curves: input 0..1, output 0..1 (back and elastic overshoot). `ease.inQuad` → `ease::in_quad`.
pub mod ease {
    use super::super::js;
    use super::PI;
    pub fn linear(t: f64) -> f64 {
        t
    }
    pub fn in_quad(t: f64) -> f64 {
        t * t
    }
    pub fn out_quad(t: f64) -> f64 {
        1.0 - (1.0 - t) * (1.0 - t)
    }
    pub fn in_out_quad(t: f64) -> f64 {
        if t < 0.5 {
            2.0 * t * t
        } else {
            1.0 - js::pow(-2.0 * t + 2.0, 2.0) / 2.0
        }
    }
    pub fn in_cubic(t: f64) -> f64 {
        t * t * t
    }
    pub fn out_cubic(t: f64) -> f64 {
        1.0 - js::pow(1.0 - t, 3.0)
    }
    pub fn in_out_cubic(t: f64) -> f64 {
        if t < 0.5 {
            4.0 * t * t * t
        } else {
            1.0 - js::pow(-2.0 * t + 2.0, 3.0) / 2.0
        }
    }
    pub fn in_quart(t: f64) -> f64 {
        t * t * t * t
    }
    pub fn out_quart(t: f64) -> f64 {
        1.0 - js::pow(1.0 - t, 4.0)
    }
    pub fn in_expo(t: f64) -> f64 {
        if t <= 0.0 {
            0.0
        } else {
            js::pow(2.0, 10.0 * t - 10.0)
        }
    }
    pub fn out_expo(t: f64) -> f64 {
        if t >= 1.0 {
            1.0
        } else {
            1.0 - js::pow(2.0, -10.0 * t)
        }
    }
    pub fn in_sine(t: f64) -> f64 {
        1.0 - js::cos((t * PI) / 2.0)
    }
    pub fn out_sine(t: f64) -> f64 {
        js::sin((t * PI) / 2.0)
    }
    pub fn in_out_sine(t: f64) -> f64 {
        -(js::cos(PI * t) - 1.0) / 2.0
    }
    /// `ease.inBack(t)` (s = 1.70158).
    pub fn in_back(t: f64) -> f64 {
        in_back_s(t, 1.70158)
    }
    /// `ease.inBack(t, s)`.
    pub fn in_back_s(t: f64, s: f64) -> f64 {
        if t <= 0.0 {
            0.0
        } else if t >= 1.0 {
            1.0
        } else {
            (s + 1.0) * t * t * t - s * t * t
        }
    }
    /// `ease.outBack(t)` (s = 1.70158).
    pub fn out_back(t: f64) -> f64 {
        out_back_s(t, 1.70158)
    }
    /// `ease.outBack(t, s)`.
    pub fn out_back_s(t: f64, s: f64) -> f64 {
        if t <= 0.0 {
            0.0
        } else if t >= 1.0 {
            1.0
        } else {
            1.0 + (s + 1.0) * js::pow(t - 1.0, 3.0) + s * js::pow(t - 1.0, 2.0)
        }
    }
    pub fn out_elastic(t: f64) -> f64 {
        if t <= 0.0 {
            0.0
        } else if t >= 1.0 {
            1.0
        } else {
            js::pow(2.0, -10.0 * t) * js::sin((t * 10.0 - 0.75) * ((2.0 * PI) / 3.0)) + 1.0
        }
    }
    pub fn out_bounce(mut t: f64) -> f64 {
        let n = 7.5625;
        let d = 2.75;
        if t < 1.0 / d {
            return n * t * t;
        }
        if t < 2.0 / d {
            t -= 1.5 / d;
            return n * t * t + 0.75;
        }
        if t < 2.5 / d {
            t -= 2.25 / d;
            return n * t * t + 0.9375;
        }
        t -= 2.625 / d;
        n * t * t + 0.984375
    }
    /// `ease[name]` by its JS name ("outCubic", ...), for effects that pick a curve from an option.
    pub fn by_name(name: &str) -> Option<fn(f64) -> f64> {
        Some(match name {
            "linear" => linear,
            "inQuad" => in_quad,
            "outQuad" => out_quad,
            "inOutQuad" => in_out_quad,
            "inCubic" => in_cubic,
            "outCubic" => out_cubic,
            "inOutCubic" => in_out_cubic,
            "inQuart" => in_quart,
            "outQuart" => out_quart,
            "inExpo" => in_expo,
            "outExpo" => out_expo,
            "inSine" => in_sine,
            "outSine" => out_sine,
            "inOutSine" => in_out_sine,
            "inBack" => in_back,
            "outBack" => out_back,
            "outElastic" => out_elastic,
            "outBounce" => out_bounce,
            _ => return None,
        })
    }
}

/// 32-bit integer hash of any number of integers (each truncated with `| 0`).
pub fn hash(ns: &[f64]) -> u32 {
    let mut h: u32 = 0x9e3779b9;
    for &n in ns {
        h = (h ^ js::i32(n) as u32).wrapping_mul(0x85ebca6b);
        h ^= h >> 13;
        h = h.wrapping_mul(0xc2b2ae35);
        h ^= h >> 16;
    }
    h
}
/// Deterministic random number in [0, 1) from integers (seed, particle index, which value...).
#[inline]
pub fn rand(ns: &[f64]) -> f64 {
    hash(ns) as f64 / 4294967296.0
}

/// `hash(a, b, ...)`: any numeric expressions (usize, i32, f64...).
#[macro_export]
macro_rules! hash {
    ($($x:expr),* $(,)?) => { $crate::core::math::hash(&[$(($x) as f64),*]) };
}
/// `rand(a, b, ...)`: any numeric expressions (usize, i32, f64...).
#[macro_export]
macro_rules! rand {
    ($($x:expr),* $(,)?) => { $crate::core::math::rand(&[$(($x) as f64),*]) };
}
/// `rng(a, b, ...)`: any numeric expressions (usize, i32, f64...).
#[macro_export]
macro_rules! rng {
    ($($x:expr),* $(,)?) => { $crate::core::math::rng(&[$(($x) as f64),*]) };
}

/// Seeded random generator (mulberry32).
///
/// Like a JS object it is a *reference*: `clone()` shares the same state (pass `R.clone()` where JS passes
/// `R` to a Particles, Feathers...), and every method takes `&self`, so closures can capture `&R`.
#[derive(Clone, Debug)]
pub struct Rng(Arc<AtomicU32>);

impl Default for Rng {
    fn default() -> Self {
        Rng::new(1.0)
    }
}

impl Rng {
    /// `new Rng(seed)`: `seed >>> 0 || 1`.
    pub fn new(seed: f64) -> Rng {
        let s = js::u32(seed);
        Rng(Arc::new(AtomicU32::new(if s == 0 { 1 } else { s })))
    }
    /// The state (`this.s`).
    pub fn state(&self) -> u32 {
        self.0.load(Ordering::Relaxed)
    }
    pub fn next(&self) -> f64 {
        let s = self.0.fetch_add(0x6d2b79f5, Ordering::Relaxed).wrapping_add(0x6d2b79f5);
        let mut t = s;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        (t ^ (t >> 14)) as f64 / 4294967296.0
    }
    pub fn range(&self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.next()
    }
    pub fn int(&self, a: f64, b: f64) -> f64 {
        self.range(a, b + 1.0).floor()
    }
    pub fn chance(&self, p: f64) -> bool {
        self.next() < p
    }
    pub fn sign(&self) -> f64 {
        if self.next() < 0.5 {
            -1.0
        } else {
            1.0
        }
    }
    /// `pick(list)`: an element (cloned).
    pub fn pick<T: Clone>(&self, list: &[T]) -> T {
        list[self.pick_index(list.len())].clone()
    }
    /// The index `pick` would take: `Math.floor(next() * len)`.
    pub fn pick_index(&self, len: usize) -> usize {
        (self.next() * len as f64).floor() as usize
    }
    /// Roughly normal, mean 0, sd 1.
    pub fn gauss(&self) -> f64 {
        (self.next() + self.next() + self.next() + self.next() - 2.0) * 1.732
    }
}

/// A generator for one particle: `rng(&[seed, i])` gives the same numbers every frame.
pub fn rng(ns: &[f64]) -> Rng {
    Rng::new(hash(ns) as f64)
}

/// Smooth 1D value noise in [-1, 1]. (`noise(x)` in JS = `noise(x, 0.0)`.)
pub fn noise(x: f64, seed: f64) -> f64 {
    let i = x.floor();
    let f = x - i;
    let u = f * f * (3.0 - 2.0 * f);
    lerp(rand(&[i, seed]), rand(&[i + 1.0, seed]), u) * 2.0 - 1.0
}
/// Smooth 2D value noise in [-1, 1].
pub fn noise2(x: f64, y: f64, seed: f64) -> f64 {
    let ix = x.floor();
    let iy = y.floor();
    let fx = x - ix;
    let fy = y - iy;
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);
    let a = rand(&[ix, iy, seed]);
    let b = rand(&[ix + 1.0, iy, seed]);
    let c = rand(&[ix, iy + 1.0, seed]);
    let d = rand(&[ix + 1.0, iy + 1.0, seed]);
    lerp(lerp(a, b, ux), lerp(c, d, ux), uy) * 2.0 - 1.0
}
/// Fractal 2D noise in about [-1, 1]. JS defaults: seed 0, octaves 3.
pub fn fbm(mut x: f64, mut y: f64, seed: f64, octaves: f64) -> f64 {
    let mut s = 0.0;
    let mut a = 0.5;
    let mut n = 0.0;
    let mut o = 0.0;
    while o < octaves {
        s += noise2(x, y, seed + o * 101.0) * a;
        n += a;
        x *= 2.03;
        y *= 2.03;
        a *= 0.5;
        o += 1.0;
    }
    s / n
}
/// 2D value noise whose lattice repeats every px cells in x and py cells in y (0: no repeat).
/// JS defaults: px 0, py 0, seed 0.
pub fn tile_noise(x: f64, y: f64, px: f64, py: f64, seed: f64) -> f64 {
    let ix = x.floor();
    let iy = y.floor();
    let fx = x - ix;
    let fy = y - iy;
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);
    // `px ? ... : ...`: 0 and NaN are falsy
    let tx = px != 0.0 && !px.is_nan();
    let ty = py != 0.0 && !py.is_nan();
    let x0 = if tx { wrap(ix, px) } else { ix };
    let x1 = if tx { wrap(ix + 1.0, px) } else { ix + 1.0 };
    let y0 = if ty { wrap(iy, py) } else { iy };
    let y1 = if ty { wrap(iy + 1.0, py) } else { iy + 1.0 };
    let a = rand(&[x0, y0, seed]);
    let b = rand(&[x1, y0, seed]);
    let c = rand(&[x0, y1, seed]);
    let d = rand(&[x1, y1, seed]);
    lerp(lerp(a, b, ux), lerp(c, d, ux), uy) * 2.0 - 1.0
}
/// Fractal tileNoise. JS defaults: px 0, py 0, seed 0, octaves 3.
pub fn tile_fbm(x: f64, y: f64, px: f64, py: f64, seed: f64, octaves: f64) -> f64 {
    let mut s = 0.0;
    let mut a = 0.5;
    let mut n = 0.0;
    let mut k = 1.0;
    let mut o = 0.0;
    while o < octaves {
        s += tile_noise(x * k, y * k, px * k, py * k, seed + o * 101.0) * a;
        n += a;
        a *= 0.5;
        k *= 2.0;
        o += 1.0;
    }
    s / n
}
/// Noise that loops: the same value at phase 0 and phase 1. JS defaults: radius 1, seed 0.
pub fn loop_noise(phase: f64, radius: f64, seed: f64) -> f64 {
    let a = phase * TAU;
    noise2(js::cos(a) * radius + 50.0, js::sin(a) * radius + 50.0, seed)
}

/// An integer pixel rectangle: top-left (x, y), size w x h.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clones_draw_one_interleaved_sequence() {
        let fresh = Rng::new(42.0);
        let want = [fresh.next(), fresh.next()];
        let a = Rng::new(42.0);
        let b = a.clone();
        assert_eq!([a.next(), b.next()], want);
    }

    #[test]
    fn moved_to_another_thread_continues_the_sequence() {
        let fresh = Rng::new(7.0);
        let want: Vec<f64> = (0..4).map(|_| fresh.next()).collect();
        let r = Rng::new(7.0);
        let first = [r.next(), r.next()];
        let rest = std::thread::spawn(move || [r.next(), r.next()]).join().unwrap();
        assert_eq!([first[0], first[1], rest[0], rest[1]].to_vec(), want);
    }

    #[test]
    fn same_seed_same_sequence_different_seed_different_sequence() {
        let (a, b, c) = (Rng::new(5.0), Rng::new(5.0), Rng::new(6.0));
        let sa: Vec<f64> = (0..8).map(|_| a.next()).collect();
        let sb: Vec<f64> = (0..8).map(|_| b.next()).collect();
        let sc: Vec<f64> = (0..8).map(|_| c.next()).collect();
        assert_eq!(sa, sb);
        assert_ne!(sa, sc);
        assert!(sa.iter().all(|v| (0.0..1.0).contains(v)));
    }

    #[test]
    fn seed_zero_behaves_like_seed_one() {
        let (z, o) = (Rng::new(0.0), Rng::new(1.0));
        assert_eq!(z.state(), 1);
        assert_eq!((0..4).map(|_| z.next()).collect::<Vec<_>>(), (0..4).map(|_| o.next()).collect::<Vec<_>>());
        assert_eq!(Rng::default().state(), 1);
    }

    #[test]
    fn rng_range_and_int_stay_inside_their_bounds() {
        let r = Rng::new(9.0);
        for _ in 0..200 {
            let v = r.range(-3.0, 5.0);
            assert!((-3.0..5.0).contains(&v));
            let i = r.int(2.0, 4.0);
            assert!(i == 2.0 || i == 3.0 || i == 4.0, "{i}");
        }
    }

    #[test]
    fn hash_and_rand_are_pure_and_depend_on_every_argument_and_order() {
        assert_eq!(hash(&[1.0, 2.0, 3.0]), hash(&[1.0, 2.0, 3.0]));
        assert_ne!(hash(&[1.0, 2.0]), hash(&[2.0, 1.0]));
        assert_ne!(hash(&[1.0, 2.0]), hash(&[1.0, 3.0]));
        assert_eq!(hash(&[1.9]), hash(&[1.0])); // `| 0` truncation
        for i in 0..200 {
            let v = rand(&[7.0, i as f64]);
            assert!((0.0..1.0).contains(&v));
            assert_eq!(v, rand(&[7.0, i as f64]));
        }
    }

    #[test]
    fn clamp_limits_both_sides_and_keeps_nan() {
        assert_eq!(clamp(-2.0, 0.0, 1.0), 0.0);
        assert_eq!(clamp(3.0, 0.0, 1.0), 1.0);
        assert_eq!(clamp(0.4, 0.0, 1.0), 0.4);
        assert!(clamp(f64::NAN, 0.0, 1.0).is_nan());
    }

    #[test]
    fn remap_maps_between_ranges_and_collapsed_input_range_gives_the_start() {
        assert_eq!(remap(5.0, 0.0, 10.0, 100.0, 200.0), 150.0);
        assert_eq!(remap(0.0, 0.0, 10.0, 200.0, 100.0), 200.0);
        assert_eq!(remap(3.0, 4.0, 4.0, 7.0, 9.0), 7.0);
    }

    #[test]
    fn wrap_is_never_negative() {
        assert_eq!(wrap(-1.0, 3.0), 2.0);
        assert_eq!(wrap(-0.5, 1.0), 0.5);
        assert_eq!(wrap(7.0, 3.0), 1.0);
    }

    #[test]
    fn pingpong_goes_up_and_back_with_period_two() {
        for (x, want) in [(0.0, 0.0), (0.5, 0.5), (1.0, 1.0), (1.5, 0.5), (2.0, 0.0), (2.5, 0.5), (-0.5, 0.5), (-1.0, 1.0)] {
            assert!((pingpong(x) - want).abs() < 1e-12, "{x}");
        }
    }

    #[test]
    fn every_named_easing_runs_from_0_to_1() {
        let names = [
            "linear", "inQuad", "outQuad", "inOutQuad", "inCubic", "outCubic", "inOutCubic", "inQuart", "outQuart",
            "inExpo", "outExpo", "inSine", "outSine", "inOutSine", "inBack", "outBack", "outElastic", "outBounce",
        ];
        for n in names {
            let f = ease::by_name(n).unwrap_or_else(|| panic!("{n} missing"));
            assert!(f(0.0).abs() < 1e-9, "{n}(0) = {}", f(0.0));
            assert!((f(1.0) - 1.0).abs() < 1e-9, "{n}(1) = {}", f(1.0));
        }
        assert!(ease::by_name("nope").is_none());
    }
}
