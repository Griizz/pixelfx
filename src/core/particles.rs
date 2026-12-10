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

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, eps: f64) -> bool {
        (a - b).abs() <= eps
    }

    /// Every (index, age, life) a cycle emits at t, sorted.
    fn cycle_at(t: f64, period: f64, count: usize, seed: f64, life: impl LifeArg) -> Vec<(usize, f64, f64)> {
        let mut out = Vec::new();
        cycle(t, period, count, seed, life, |age, l, _, i| out.push((i, age, l)));
        out.sort_by(|a, b| a.partial_cmp(b).unwrap());
        out
    }

    #[test]
    fn fly_without_drag_follows_x_plus_vx_t_and_y_plus_vy_t_plus_half_g_t_squared() {
        // x = 10 + 4*0.5, y = 20 - 6*0.5 + 0.5*8*0.25
        assert_eq!(fly(10.0, 20.0, 4.0, -6.0, 0.5, 8.0, 0.0), [12.0, 18.0]);
        assert_eq!(fly(10.0, 20.0, 4.0, -6.0, 0.0, 8.0, 0.0), [10.0, 20.0]);
    }

    #[test]
    fn fly_v_without_drag_keeps_vx_and_adds_g_t_to_vy() {
        assert_eq!(fly_v(4.0, -6.0, 0.5, 8.0, 0.0), [4.0, -2.0]);
    }

    #[test]
    fn fly_with_drag_starts_at_the_launch_point_with_the_launch_velocity() {
        let p = fly(3.0, 5.0, 10.0, -4.0, 0.0, 20.0, 2.0);
        assert!(close(p[0], 3.0, 1e-12) && close(p[1], 5.0, 1e-12), "{p:?}");
        let v = fly_v(10.0, -4.0, 0.0, 20.0, 2.0);
        assert!(close(v[0], 10.0, 1e-12) && close(v[1], -4.0, 1e-12), "{v:?}");
    }

    #[test]
    fn drag_halves_velocity_after_ln2_over_drag_and_stops_the_particle_at_vx_over_drag() {
        // no gravity: v(t) = v0 * e^(-drag t) and the particle coasts to x0 + v0 / drag
        let drag = 2.0;
        let v = fly_v(10.0, -6.0, std::f64::consts::LN_2 / drag, 0.0, drag);
        assert!(close(v[0], 5.0, 1e-9) && close(v[1], -3.0, 1e-9), "{v:?}");
        let p = fly(1.0, 2.0, 10.0, -6.0, 50.0, 0.0, drag);
        assert!(close(p[0], 6.0, 1e-9) && close(p[1], -1.0, 1e-9), "{p:?}");
    }

    #[test]
    fn drag_with_gravity_falls_towards_terminal_velocity_g_over_drag() {
        let v = fly_v(0.0, 0.0, 50.0, 30.0, 3.0);
        assert!(close(v[1], 10.0, 1e-9), "{v:?}");
    }

    #[test]
    fn fly_v_is_the_derivative_of_fly_with_drag() {
        let (vx, vy, g, drag, h) = (12.0, -7.0, 40.0, 1.5, 1e-5);
        for t in [0.1, 0.5, 1.3] {
            let a = fly(0.0, 0.0, vx, vy, t - h, g, drag);
            let b = fly(0.0, 0.0, vx, vy, t + h, g, drag);
            let v = fly_v(vx, vy, t, g, drag);
            assert!(close((b[0] - a[0]) / (2.0 * h), v[0], 1e-5), "x at {t}");
            assert!(close((b[1] - a[1]) / (2.0 * h), v[1], 1e-5), "y at {t}");
        }
    }

    #[test]
    fn a_vanishing_drag_converges_on_the_dragless_flight() {
        let free = fly(2.0, 3.0, 9.0, -5.0, 0.8, 25.0, 0.0);
        let faint = fly(2.0, 3.0, 9.0, -5.0, 0.8, 25.0, 1e-3);
        assert!(close(free[0], faint[0], 1e-2) && close(free[1], faint[1], 1e-2), "{free:?} vs {faint:?}");
    }

    #[test]
    fn burst_calls_f_once_per_particle_in_index_order() {
        let mut seen = Vec::new();
        burst(5, 3.0, |_, i| seen.push(i));
        assert_eq!(seen, [0, 1, 2, 3, 4]);
    }

    #[test]
    fn a_burst_particles_numbers_do_not_depend_on_the_burst_size_or_on_its_siblings() {
        let mut small = Vec::new();
        burst(3, 7.0, |r, _| small.push(r.next()));
        let mut big = Vec::new();
        // each particle burns an index-dependent number of draws; the next particle must not notice
        burst(6, 7.0, |r, i| {
            let first = r.next();
            for _ in 0..i {
                r.next();
            }
            big.push(first);
        });
        assert_eq!(small, big[..3]);
        assert!(small[0] != small[1] && small[1] != small[2], "particles must not share one stream: {small:?}");
    }

    #[test]
    fn burst_with_another_seed_gives_other_numbers() {
        let first = |seed| {
            let mut v = Vec::new();
            burst(4, seed, |r, _| v.push(r.next()));
            v
        };
        assert_eq!(first(5.0), first(5.0));
        assert_ne!(first(5.0), first(6.0));
    }

    #[test]
    fn a_cycling_particle_is_alive_for_life_out_of_every_period() {
        // one particle, life 0.5 of period 2: 25% of the samples over one period
        let (mut alive, mut ages) = (0, Vec::new());
        for k in 0..200 {
            let hits = cycle_at(k as f64 * 0.01, 2.0, 1, 4.0, 0.5);
            assert!(hits.len() <= 1, "life < period: never two copies");
            if let Some(&(i, age, life)) = hits.first() {
                assert_eq!((i, life), (0, 0.5));
                assert!((0.0..0.5).contains(&age), "age {age} outside its life");
                alive += 1;
                ages.push(age);
            }
        }
        assert!((49..=51).contains(&alive), "{alive} live samples of 200");
        // it ages with t: consecutive live samples are 0.01 apart
        for w in ages.windows(2).filter(|w| w[1] > w[0]) {
            assert!(close(w[1] - w[0], 0.01, 1e-9), "{w:?}");
        }
    }

    #[test]
    fn a_cycle_repeats_every_period_and_also_before_t_zero() {
        let mut live = 0;
        for k in 0..20 {
            let t = k as f64 * 0.37;
            let a = cycle_at(t, 2.0, 5, 9.0, 0.8);
            live += a.len();
            for shifted in [t + 6.0, t - 4.0] {
                let b = cycle_at(shifted, 2.0, 5, 9.0, 0.8);
                assert_eq!(a.len(), b.len(), "t={t} vs {shifted}");
                for (x, y) in a.iter().zip(&b) {
                    assert!(x.0 == y.0 && close(x.1, y.1, 1e-9), "{x:?} vs {y:?}");
                }
            }
        }
        assert!(live > 0, "the check never saw a live particle");
    }

    #[test]
    fn a_particle_living_longer_than_the_period_overlaps_its_next_copy() {
        // life 3, period 2: always alive, and twice while the older copy is younger than 1
        let mut doubled = 0;
        for k in 0..100 {
            let hits = cycle_at(k as f64 * 0.05, 2.0, 1, 2.0, 3.0);
            match hits.as_slice() {
                [(_, age, _)] => assert!(*age >= 1.0 - 1e-9, "single copy must be the old one: {age}"),
                [(_, young, _), (_, old, _)] => {
                    assert!(close(old - young, 2.0, 1e-9), "{young} {old}");
                    doubled += 1;
                }
                other => panic!("{other:?}"),
            }
        }
        assert!(doubled > 30 && doubled < 70, "{doubled}");
    }

    #[test]
    fn cycle_life_closure_gives_each_particle_one_stable_life_in_range() {
        let life = |g: &Rng| g.range(0.3, 0.5);
        let mut lives = [None::<f64>; 8];
        let mut seen = 0;
        for k in 0..60 {
            for (i, _, l) in cycle_at(k as f64 * 0.11, 1.0, 8, 3.0, life) {
                assert!((0.3..0.5).contains(&l), "{l}");
                assert_eq!(*lives[i].get_or_insert(l), l, "particle {i} changed its life");
                seen += 1;
            }
        }
        assert!(seen > 0);
        let distinct = lives.iter().flatten().fold(Vec::<f64>::new(), |mut v, &l| {
            if !v.contains(&l) {
                v.push(l);
            }
            v
        });
        assert!(distinct.len() > 1, "all particles got the same life: {lives:?}");
    }

    #[test]
    fn cycle_gives_f_the_same_rng_stream_for_a_particle_at_every_time() {
        let first_at = |t: f64| {
            let mut v = Vec::new();
            cycle(t, 1.0, 6, 5.0, 2.0, |_, _, r, i| v.push((i, r.next())));
            v
        };
        let a = first_at(0.2);
        let b = first_at(1.7);
        assert!(!a.is_empty() && !b.is_empty());
        for (i, x) in &a {
            if let Some((_, y)) = b.iter().find(|(j, _)| j == i) {
                assert_eq!(x, y, "particle {i}");
            }
        }
    }

    #[test]
    fn cycle_is_pure_and_the_seed_picks_the_births() {
        assert_eq!(cycle_at(0.7, 1.0, 6, 5.0, 0.4), cycle_at(0.7, 1.0, 6, 5.0, 0.4));
        let births = |seed| (0..100).map(|k| cycle_at(k as f64 * 0.01, 1.0, 6, seed, 0.4).len()).collect::<Vec<_>>();
        assert_ne!(births(5.0), births(6.0));
    }

    #[test]
    fn stream_emits_particles_born_at_the_rate_that_are_still_alive() {
        // rate 10/s from t0 = 1: births at 1.0, 1.1, 1.2, 1.3...; life 0.2, at t = 1.35 only the 1.2 and 1.3 ones live
        let mut hits = Vec::new();
        stream(1.35, 1.0, 3.0, 10.0, 8.0, 0.2, |age, life, _, i| hits.push((i, age, life)));
        assert_eq!(hits.len(), 2, "{hits:?}");
        assert_eq!(hits[0].0, 2);
        assert!(close(hits[0].1, 0.15, 1e-9));
        assert_eq!(hits[1].0, 3);
        assert!(close(hits[1].1, 0.05, 1e-9));
        assert!(hits.iter().all(|h| h.2 == 0.2));
    }

    #[test]
    fn stream_has_no_particles_before_t0_and_stops_birthing_after_t1() {
        let count = |t: f64| {
            let mut n = 0;
            stream(t, 1.0, 2.05, 10.0, 8.0, 100.0, |_, _, _, _| n += 1);
            n
        };
        assert_eq!(count(0.9), 0);
        assert_eq!(count(1.35), 4); // born at 1.0, 1.1, 1.2, 1.3
        assert_eq!(count(2.5), 11); // 1.0 ..= 2.0, nothing born after t1
        assert_eq!(count(50.0), 11);
    }

    #[test]
    fn stream_particles_die_after_their_life_and_keep_their_rng_stream_between_frames() {
        let mut firsts = Vec::new();
        for t in [1.5, 1.52] {
            let mut v = Vec::new();
            stream(t, 1.0, 3.0, 10.0, 8.0, 0.4, |_, _, r, i| v.push((i, r.next())));
            firsts.push(v);
        }
        // at 1.5 the 1.2..1.5 births live; at 1.52 the 1.2 one is still there with the same numbers
        let common: Vec<_> = firsts[0].iter().filter(|x| firsts[1].contains(x)).collect();
        assert!(common.len() >= 2, "{firsts:?}");
        let mut late = 0;
        stream(5.0, 1.0, 3.0, 10.0, 8.0, 0.4, |_, _, _, _| late += 1);
        assert_eq!(late, 0);
    }

    #[test]
    fn stream_gives_f_the_same_rng_as_burst_for_the_same_seed_and_index() {
        let mut want = Vec::new();
        burst(8, 8.0, |r, i| want.push((i, r.next(), r.next())));
        let mut got = Vec::new();
        // a closure life draws from the life rng first; f's rng must not notice
        stream(1.5, 1.0, 3.0, 10.0, 8.0, |g: &Rng| g.range(0.3, 0.9), |_, _, r, i| got.push((i, r.next(), r.next())));
        assert!(got.len() >= 3, "{got:?}");
        for g in &got {
            assert_eq!(g, &want[g.0], "particle {}", g.0);
        }
    }

    #[test]
    fn stream_life_closure_gives_each_particle_one_stable_life_in_range() {
        let life = |g: &Rng| g.range(0.3, 0.5);
        let mut lives = [None::<f64>; 20];
        let mut seen = 0;
        for k in 0..60 {
            stream(1.0 + k as f64 * 0.03, 1.0, 3.0, 10.0, 8.0, life, |age, l, _, i| {
                assert!((0.3..0.5).contains(&l), "{l}");
                assert!((0.0..l).contains(&age), "age {age} outside its life {l}");
                assert_eq!(*lives[i].get_or_insert(l), l, "particle {i} changed its life");
                seen += 1;
            });
        }
        assert!(seen > 0);
        let first = lives.iter().flatten().next().unwrap();
        assert!(lives.iter().flatten().any(|l| l != first), "all particles got the same life: {lives:?}");
    }
}
