//! How far a drawing reaches from an effect's origin: the box a look's canvas (`Geometry`) is derived from, and the
//! closed-form flight reach it is built out of. A canvas is the reach times a per-effect fit, plus `PAD`.

use super::fx::Geometry;
use super::js;

/// Pixels added to each side of a fitted reach: room for the variation a drawing's own numbers do not bound.
pub const PAD: f64 = 8.0;
/// The fit an effect gets unless it sets its own: the factors `[width, height]` that scale its reach (`reach!`).
pub const FIT: [f64; 2] = [1.5, 1.5];
/// The longest sim step in seconds (`FxInstance::update` steps at 120 Hz or finer).
pub const SIM_STEP: f64 = 1.0 / 120.0;

/// What a drawing reaches from the origin, in cells: `l` left, `t` up, `r` right, `b` down. Signed: a box that
/// lies right of the origin has a negative `l`. A cell `x` fills `[x, x + 1)`, so a disc of radius `r` centred at
/// `x` reaches `r + 0.5` past it (`Extent::point(x, y).grow(r + 0.5)`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extent {
    pub l: f64,
    pub t: f64,
    pub r: f64,
    pub b: f64,
}

impl Extent {
    /// Just the origin.
    pub const ZERO: Extent = Extent { l: 0.0, t: 0.0, r: 0.0, b: 0.0 };

    pub const fn new(l: f64, t: f64, r: f64, b: f64) -> Extent {
        Extent { l, t, r, b }
    }
    /// The point (`x`, `y`) relative to the origin.
    pub fn point(x: f64, y: f64) -> Extent {
        Extent { l: -x, t: -y, r: x, b: y }
    }
    /// The box that holds both.
    pub fn union(self, o: Extent) -> Extent {
        Extent { l: self.l.max(o.l), t: self.t.max(o.t), r: self.r.max(o.r), b: self.b.max(o.b) }
    }
    /// The part both hold; a negative side means they do not meet along that axis.
    pub fn intersect(self, o: Extent) -> Extent {
        Extent { l: self.l.min(o.l), t: self.t.min(o.t), r: self.r.min(o.r), b: self.b.min(o.b) }
    }
    /// Moved by (`dx`, `dy`).
    pub fn translate(self, dx: f64, dy: f64) -> Extent {
        Extent { l: self.l - dx, t: self.t - dy, r: self.r + dx, b: self.b + dy }
    }
    /// The box that holds `o` placed anywhere in `self`: the Minkowski sum.
    pub fn plus(self, o: Extent) -> Extent {
        Extent { l: self.l + o.l, t: self.t + o.t, r: self.r + o.r, b: self.b + o.b }
    }
    /// Each side `m` further out.
    pub fn grow(self, m: f64) -> Extent {
        Extent { l: self.l + m, t: self.t + m, r: self.r + m, b: self.b + m }
    }
    /// Width and height.
    pub fn size(self) -> [f64; 2] {
        [self.l + self.r, self.t + self.b]
    }
    /// The reach a canvas is cut to: each side times its axis' factor in `fit` (`[width, height]`: the horizontal
    /// factor scales left and right, the vertical top and bottom), plus `PAD` px.
    pub fn fitted(self, fit: [f64; 2]) -> Extent {
        Extent { l: self.l * fit[0] + PAD, t: self.t * fit[1] + PAD, r: self.r * fit[0] + PAD, b: self.b * fit[1] + PAD }
    }
    /// The canvas that holds it, rounded outward to whole pixels: the origin sits at (`ceil l`, `ceil t`) and the
    /// size is `ceil l + ceil r` by `ceil t + ceil b`. A side that does not reach the origin counts as 0: a canvas
    /// always holds its origin. Float noise below 1e-9 does not cost a pixel.
    pub fn geometry(self) -> Geometry {
        let up = |v: f64| (v.max(0.0) - 1e-9).ceil().max(0.0);
        let (l, t, r, b) = (up(self.l), up(self.t), up(self.r), up(self.b));
        Geometry { size: [l + r, t + b], origin: [l, t] }
    }
}

/// How far a point moves along one axis during `[0, t]` seconds of constant acceleration `a` and linear drag
/// `drag` (`v' = a - drag v`, the closed form `fly` and `fly_v` use), launched at speed `v0`: the least and the
/// greatest displacement (the start, 0, included). With `a = 0` and `t` infinite it is the terminal reach
/// `v0 / drag`; without drag and `v0 * a < 0` the far end of the turn is the apex `v0² / 2a`. A negative `drag`
/// (growth) works the same.
pub fn fly_span(v0: f64, a: f64, drag: f64, t: f64) -> [f64; 2] {
    let at = |t: f64| {
        if drag == 0.0 {
            v0 * t + 0.5 * a * t * t
        } else if a == 0.0 {
            v0 * (1.0 - js::exp(-drag * t)) / drag
        } else {
            let vt = a / drag;
            vt * t + (v0 - vt) * (1.0 - js::exp(-drag * t)) / drag
        }
    };
    let end = at(t);
    let (mut lo, mut hi) = (end.min(0.0), end.max(0.0));
    if v0 * a < 0.0 {
        // the instant the velocity is 0
        let turn = if drag == 0.0 { -v0 / a } else { js::log(1.0 - drag * v0 / a) / drag };
        if turn.is_finite() && turn > 0.0 && turn <= t {
            let p = at(turn);
            lo = lo.min(p);
            hi = hi.max(p);
        }
    }
    [lo, hi]
}

/// `fly_span` of a sim, which steps semi-implicit Euler at up to `SIM_STEP`: without drag a sim overshoots the
/// closed form by `a * SIM_STEP * t / 2` on the side `a` pushes towards. (With drag the closed form is a bound.)
pub fn sim_span(v0: f64, a: f64, drag: f64, t: f64) -> [f64; 2] {
    let [mut lo, mut hi] = fly_span(v0, a, drag, t);
    if drag == 0.0 {
        let m = a.abs() * SIM_STEP * t / 2.0;
        if a > 0.0 {
            hi += m;
        } else {
            lo -= m;
        }
    }
    [lo, hi]
}

/// The box of `fly(x, y, vx, vy, t, g, drag)` over `[0, t]` for any launch speed in `vx` and `vy` (each `[lo, hi]`):
/// the reach is linear in the launch speed, so its ends decide. The axes are bounded one at a time, so it can be
/// loose for shots that land.
#[allow(clippy::too_many_arguments)]
pub fn fly_box(x: f64, y: f64, vx: [f64; 2], vy: [f64; 2], g: f64, drag: f64, t: f64) -> Extent {
    let drag = drag.max(0.0);
    let axis = |v: [f64; 2], a: f64| {
        let [l0, h0] = fly_span(v[0], a, drag, t);
        let [l1, h1] = fly_span(v[1], a, drag, t);
        [l0.min(l1), h0.max(h1)]
    };
    let [x0, x1] = axis(vx, 0.0);
    let [y0, y1] = axis(vy, g);
    Extent { l: -(x + x0), t: -(y + y0), r: x + x1, b: y + y1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} vs {b}");
    }
    fn ext(l: f64, t: f64, r: f64, b: f64) -> Extent {
        Extent::new(l, t, r, b)
    }

    #[test]
    fn union_takes_the_larger_reach_per_side() {
        assert_eq!(ext(1.0, 5.0, 3.0, 2.0).union(ext(4.0, 1.0, 2.0, 2.0)), ext(4.0, 5.0, 3.0, 2.0));
    }

    #[test]
    fn intersect_takes_the_smaller_reach_per_side() {
        assert_eq!(ext(1.0, 5.0, 3.0, 2.0).intersect(ext(4.0, 1.0, 2.0, 2.0)), ext(1.0, 1.0, 2.0, 2.0));
    }

    #[test]
    fn translate_moves_the_box_and_grow_widens_every_side() {
        assert_eq!(ext(2.0, 3.0, 4.0, 5.0).translate(10.0, -1.0), ext(-8.0, 4.0, 14.0, 4.0));
        assert_eq!(ext(2.0, 3.0, 4.0, 5.0).grow(0.5), ext(2.5, 3.5, 4.5, 5.5));
        assert_eq!(Extent::point(3.0, -2.0), ext(-3.0, 2.0, 3.0, -2.0));
    }

    #[test]
    fn fitted_scales_each_axis_by_its_factor_and_pads_every_side() {
        // horizontal factor on left and right, vertical on top and bottom, then 8 px
        assert_eq!(ext(40.0, 100.0, 20.0, 60.0).fitted([1.5, 1.0]), ext(68.0, 108.0, 38.0, 68.0));
        assert_eq!(ext(40.0, 100.0, 20.0, 60.0).fitted(FIT), ext(68.0, 158.0, 38.0, 98.0));
    }

    #[test]
    fn fitted_pads_even_an_empty_reach_and_a_factor_of_1_only_pads() {
        assert_eq!(Extent::ZERO.fitted([2.0, 3.0]), ext(PAD, PAD, PAD, PAD));
        assert_eq!(ext(5.0, 6.0, 7.0, 8.0).fitted([1.0, 1.0]), ext(13.0, 14.0, 15.0, 16.0));
        assert_eq!(PAD, 8.0);
    }

    #[test]
    fn a_factor_below_1_cuts_into_the_reach() {
        let g = ext(40.0, 40.0, 40.0, 40.0).fitted([0.5, 0.25]).geometry();
        assert_eq!((g.origin, g.size), ([28.0, 18.0], [56.0, 36.0]));
    }

    #[test]
    fn geometry_rounds_outward_to_whole_pixels() {
        let g = ext(2.2, 0.5, 3.1, 4.0).geometry();
        assert_eq!(g.origin, [3.0, 1.0]);
        assert_eq!(g.size, [3.0 + 4.0, 1.0 + 4.0]);
        // whole numbers stay as they are, whatever the float noise below a pixel
        let g = ext(16.0, 16.000000000001, 24.0, 8.0).geometry();
        assert_eq!((g.origin, g.size), ([16.0, 16.0], [40.0, 24.0]));
    }

    #[test]
    fn a_canvas_always_holds_its_origin() {
        // a box wholly right of and below the origin
        let g = Extent::point(5.0, 3.0).geometry();
        assert_eq!((g.origin, g.size), ([0.0, 0.0], [5.0, 3.0]));
    }

    #[test]
    fn fitted_then_geometry_of_a_small_drawing() {
        // a 10x10 drawing around the origin at the default fit: 5 * 1.5 + 8 = 15.5, rounded out to 16 cells
        let g = Extent::ZERO.grow(5.0).fitted(FIT).geometry();
        assert_eq!((g.origin, g.size), ([16.0, 16.0], [32.0, 32.0]));
    }

    #[test]
    fn without_drag_a_lob_peaks_at_v_squared_over_2g() {
        // up at 100 under 1000: apex 100^2 / 2000 = 5, back at the start after 0.2 s, 400 px below it at 1 s
        let [lo, hi] = fly_span(-100.0, 1000.0, 0.0, 1.0);
        near(lo, -5.0);
        near(hi, 400.0);
    }

    #[test]
    fn a_flight_shorter_than_its_apex_is_clipped_by_t() {
        // the apex is at 0.1 s: at 0.05 s it has climbed 100 * 0.05 - 0.5 * 1000 * 0.0025 = 3.75
        let [lo, hi] = fly_span(-100.0, 1000.0, 0.0, 0.05);
        near(lo, -3.75);
        near(hi, 0.0);
    }

    #[test]
    fn launching_with_the_pull_never_turns() {
        let [lo, hi] = fly_span(50.0, 1000.0, 0.0, 0.2);
        near(lo, 0.0);
        near(hi, 50.0 * 0.2 + 500.0 * 0.04);
    }

    #[test]
    fn drag_alone_reaches_v_over_k() {
        near(fly_span(60.0, 0.0, 3.0, f64::INFINITY)[1], 20.0);
        near(fly_span(-60.0, 0.0, 3.0, f64::INFINITY)[0], -20.0);
        // after ln2 / 3 s half of the speed is gone: 60 * (1 - 1/2) / 3
        near(fly_span(60.0, 0.0, 3.0, js::log(2.0) / 3.0)[1], 10.0);
    }

    #[test]
    fn drag_and_a_pull_peak_below_the_dragless_apex() {
        // k = 1, a = 10, v0 = -10: apex = (10 - 10 ln 2) = 3.0685 against 5 without drag
        let [lo, hi] = fly_span(-10.0, 10.0, 1.0, 10.0);
        near(lo, -(10.0 - 10.0 * js::log(2.0)));
        near(hi, 10.0 * 10.0 - 20.0 * (1.0 - js::exp(-10.0)));
    }

    #[test]
    fn a_span_holds_where_fly_ends_and_reaches_it_on_a_straight_run() {
        for (vx, vy, g, k, t) in [(30.0, -90.0, 400.0, 0.0, 0.7), (-45.0, 20.0, 150.0, 1.6, 1.3), (10.0, -60.0, 0.0, 2.2, 0.5)] {
            let [x, y] = crate::core::particles::fly(0.0, 0.0, vx, vy, t, g, k);
            let (sx, sy) = (fly_span(vx, 0.0, k, t), fly_span(vy, g, k, t));
            assert!(sy[0] - 1e-9 <= y && y <= sy[1] + 1e-9, "y {y} in {sy:?}");
            // x has no pull: it runs one way, so its end is the far end
            near(x, if vx > 0.0 { sx[1] } else { sx[0] });
        }
    }

    #[test]
    fn a_sim_without_drag_overshoots_by_a_h_t_over_2_on_the_side_of_the_pull() {
        // g 950, 2 s, 1/120 s steps: 950 * 2 / 240
        let m = 950.0 * 2.0 / 240.0;
        let [lo, hi] = sim_span(0.0, 950.0, 0.0, 2.0);
        near(lo, 0.0);
        near(hi, 0.5 * 950.0 * 4.0 + m);
        let [lo, hi] = sim_span(0.0, -950.0, 0.0, 2.0);
        near(lo, -(0.5 * 950.0 * 4.0 + m));
        near(hi, 0.0);
        // with drag the closed form already bounds the Euler flight
        assert_eq!(sim_span(30.0, 400.0, 0.8, 1.0), fly_span(30.0, 400.0, 0.8, 1.0));
    }

    #[test]
    fn the_sim_bound_holds_for_a_semi_implicit_euler_run() {
        // what `Particles` does: v += g h, then y += v h, 240 steps
        let (g, v0, t, h) = (950.0, -300.0, 2.0, SIM_STEP);
        let (mut y, mut v) = (0.0, v0);
        for _ in 0..240 {
            v += g * h;
            y += v * h;
        }
        let closed = v0 * t + 0.5 * g * t * t;
        near(y, closed + g * h * t / 2.0);
        assert!(y <= sim_span(v0, g, 0.0, t)[1] + 1e-9);
        assert!(y > fly_span(v0, g, 0.0, t)[1], "the closed form alone would miss it");
    }

    #[test]
    fn a_box_of_launch_speeds_is_the_union_of_its_ends_around_the_start() {
        // x: 30..50 px/s for 0.3 s from x 10 reaches 19..25; y: -100..-60 px/s under 1000 from y -4
        let b = fly_box(10.0, -4.0, [30.0, 50.0], [-100.0, -60.0], 1000.0, 0.0, 0.3);
        near(b.l, -10.0);
        near(b.r, 25.0);
        // the faster launch peaks 5 above the start; at 0.3 s the slower one is lowest: -60 * 0.3 + 45 = 27 below it
        near(b.t, 4.0 + 5.0);
        near(b.b, -4.0 + 27.0);
    }

    #[test]
    fn fly_box_treats_a_negative_drag_as_none_like_fly() {
        assert_eq!(fly_box(0.0, 0.0, [10.0, 10.0], [0.0, 0.0], 0.0, -3.0, 1.0), fly_box(0.0, 0.0, [10.0, 10.0], [0.0, 0.0], 0.0, 0.0, 1.0));
    }
}
