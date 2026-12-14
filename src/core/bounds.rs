//! How far a drawing's parts reach: discs, ellipses and rays, and the bodies an effect throws (`Fly`), bounded either
//! by closed form with the forces `Particles::update_with` gives each kind, or by running the engine's own `Particles`
//! and `Bits` over the corners of the launch ranges (the kinds that bounce off a floor). Draw radii mirror
//! `Particles::draw` and `Bits::draw`. An effect's `extent` fn unions these; `reach!` fits the result.

use super::extent::{fly_box, sim_span, Extent, SIM_STEP};
use super::*;


/// The cells a disc, glow or ring of radius `r` at (`x`, `y`) covers.
pub fn reach(x: f64, y: f64, r: f64) -> Extent {
    Extent::point(x, y).grow(r + 0.5)
}

/// The cells an ellipse of radii (`rx`, `ry`) at (`cx`, `cy`) covers.
pub fn ellipse_reach(cx: f64, cy: f64, rx: f64, ry: f64) -> Extent {
    Extent::new(rx + 0.5 - cx, ry + 0.5 - cy, rx + 0.5 + cx, ry + 0.5 + cy)
}

/// The least and greatest of `cos` and `sin` over the angles `a` (`[from, to]`): they sit at the ends or at a
/// multiple of a quarter turn in between.
pub fn trig_range(a: [f64; 2]) -> ([f64; 2], [f64; 2]) {
    let mut at = vec![a[0], a[1]];
    let mut k = (a[0] / (PI / 2.0)).ceil();
    while k * (PI / 2.0) < a[1] {
        at.push(k * (PI / 2.0));
        k += 1.0;
    }
    let span = |f: fn(f64) -> f64| at.iter().fold([f64::MAX, f64::MIN], |m, &x| [m[0].min(f(x)), m[1].max(f(x))]);
    (span(js::cos), span(js::sin))
}

/// What `[a0, a1] * [b0, b1]` ranges over.
pub fn times(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    let p = [a[0] * b[0], a[0] * b[1], a[1] * b[0], a[1] * b[1]];
    [p.iter().copied().fold(f64::MAX, f64::min), p.iter().copied().fold(f64::MIN, f64::max)]
}

/// A group of bodies launched alike: where they start (`x`, `y`), how fast they leave (`vx`, `vy`), as `[lo, hi]`
/// ranges, and how long they live. `polar` is the launch the ranges came from, when there is one.
#[derive(Clone, Copy, Debug)]
pub struct Fly {
    pub x: [f64; 2],
    pub y: [f64; 2],
    pub vx: [f64; 2],
    pub vy: [f64; 2],
    pub life: f64,
    polar: Option<([f64; 2], [f64; 2])>,
    push: [[f64; 2]; 2],
}

impl Fly {
    /// Bodies that start at (`x`, `y`), at rest, and live `life` seconds.
    pub fn at(x: f64, y: f64, life: f64) -> Fly {
        Fly { x: [x, x], y: [y, y], vx: [0.0; 2], vy: [0.0; 2], life, polar: None, push: [[0.0; 2]; 2] }
    }
    /// Bodies that start anywhere in `x` and `y` (each `[lo, hi]`), leave at a speed in `vx` and `vy` and live `life` seconds.
    pub fn over(x: [f64; 2], y: [f64; 2], vx: [f64; 2], vy: [f64; 2], life: f64) -> Fly {
        Fly { x, y, vx, vy, life, polar: None, push: [[0.0; 2]; 2] }
    }
    /// They start anywhere in `x`.
    pub fn x(self, lo: f64, hi: f64) -> Fly {
        Fly { x: [self.x[0] + lo, self.x[1] + hi], ..self }
    }
    /// They start anywhere in `y`.
    pub fn y(self, lo: f64, hi: f64) -> Fly {
        Fly { y: [self.y[0] + lo, self.y[1] + hi], ..self }
    }
    /// They leave at a horizontal speed in `lo..=hi` and a vertical one in `vlo..=vhi`.
    pub fn speed(self, vx: [f64; 2], vy: [f64; 2]) -> Fly {
        Fly { vx, vy, polar: None, ..self }
    }
    /// They leave at an angle in `a` and a speed in `v`: `cos a * v` and `sin a * v`.
    pub fn polar(self, a: [f64; 2], v: [f64; 2]) -> Fly {
        let (c, s) = trig_range(a);
        Fly { vx: times(c, v), vy: times(s, v), polar: Some((a, v)), push: [[0.0; 2]; 2], ..self }
    }
    /// A push of `px` and `py` (px/s, each a range) is added to the launch (`- r.range(30, 80)` on `vy`).
    pub fn push(self, px: [f64; 2], py: [f64; 2]) -> Fly {
        Fly { vx: [self.vx[0] + px[0], self.vx[1] + px[1]], vy: [self.vy[0] + py[0], self.vy[1] + py[1]], push: [px, py], ..self }
    }
    /// The launches the engine is scanned with: the angles of `polar` at three speeds, or a grid over `vx` and `vy`.
    fn launches(&self) -> Vec<[f64; 2]> {
        const STEPS: usize = 24;
        let mut out = Vec::new();
        if let Some((a, v)) = self.polar {
            for i in 0..=STEPS {
                let g = a[0] + (a[1] - a[0]) * i as f64 / STEPS as f64;
                for s in [v[0], (v[0] + v[1]) / 2.0, v[1]] {
                    for px in &self.push[0][..if self.push[0][0] == self.push[0][1] { 1 } else { 2 }] {
                        for py in &self.push[1][..if self.push[1][0] == self.push[1][1] { 1 } else { 2 }] {
                            out.push([js::cos(g) * s + px, js::sin(g) * s + py]);
                        }
                    }
                }
            }
        } else {
            for i in 0..=4 {
                for j in 0..=4 {
                    let (u, w) = (i as f64 / 4.0, j as f64 / 4.0);
                    out.push([self.vx[0] + (self.vx[1] - self.vx[0]) * u, self.vy[0] + (self.vy[1] - self.vy[0]) * w]);
                }
            }
        }
        out
    }
    /// The ends of the start ranges, once each.
    fn starts(&self) -> Vec<[f64; 2]> {
        let (xs, ys) = (if self.x[0] == self.x[1] { vec![self.x[0]] } else { self.x.to_vec() }, if self.y[0] == self.y[1] { vec![self.y[0]] } else { self.y.to_vec() });
        xs.iter().flat_map(|&x| ys.iter().map(move |&y| [x, y])).collect()
    }
}

/// The box a body flies in under `ax`, `ay` (px/s², each a range) and drag `kx`, `ky` (1/s): the sim's semi-implicit
/// Euler is bounded by `sim_span`, axis by axis. Start ranges are added.
pub fn drift(f: &Fly, ax: [f64; 2], ay: [f64; 2], kx: f64, ky: f64) -> Extent {
    let axis = |x0: [f64; 2], v: [f64; 2], a: [f64; 2], k: f64| {
        let mut m = [f64::MAX, f64::MIN];
        for v0 in v {
            for a0 in a {
                let s = sim_span(v0, a0, k, f.life);
                m = [m[0].min(s[0]), m[1].max(s[1])];
            }
        }
        [x0[0] + m[0], x0[1] + m[1]]
    };
    let [x0, x1] = axis(f.x, f.vx, ax, kx);
    let [y0, y1] = axis(f.y, f.vy, ay, ky);
    Extent::new(-x0, -y0, x1, y1)
}

/// The box the positions fall in, tracked while `step` advances the scanned sim `n` times.
struct Seen([f64; 4]);
impl Seen {
    fn new() -> Seen {
        Seen([f64::MAX, f64::MAX, f64::MIN, f64::MIN])
    }
    fn see(&mut self, x: f64, y: f64) {
        self.0 = [self.0[0].min(x), self.0[1].min(y), self.0[2].max(x), self.0[3].max(y)];
    }
    fn extent(&self) -> Extent {
        Extent::new(-self.0[0], -self.0[1], self.0[2], self.0[3])
    }
}

/// Where the engine's own `Particles` of `kind` and `size` fly: every launch of `f` from both ends of its start
/// ranges, stepped at `SIM_STEP` over their life, the floor at `floor`.
fn scan_particles(kind: u8, size: f64, f: &Fly, floor: f64) -> Extent {
    let mut ps = Particles::new(ParticlesOpts { rng: Some(Rng::new(1.0)), ground: Some(Box::new(move |_| floor)), ..Default::default() });
    let mut seen = Seen::new();
    for [x, y] in f.starts() {
        for [vx, vy] in f.launches() {
            ps.spawn(kind, x, y, vx, vy, f.life, WHITE, size, 0.0, 0);
            seen.see(x, y);
        }
    }
    for _ in 0..(f.life / SIM_STEP).ceil() as usize + 1 {
        ps.update(SIM_STEP);
        for q in &ps.list {
            seen.see(q.x, q.y);
        }
    }
    seen.extent()
}

/// The same for the engine's `Bits`.
fn scan_bits(b: Bit, f: &Fly, floor: f64) -> Extent {
    let mut bits = Bits::new(BitsOpts { ground: Some(Box::new(move |_| floor)) });
    let mut seen = Seen::new();
    for [x, y] in f.starts() {
        for [vx, vy] in f.launches() {
            bits.add(Bit { x, y, vx, vy, life: f.life, ..b.clone() });
            seen.see(x, y);
        }
    }
    for _ in 0..(f.life / SIM_STEP).ceil() as usize + 1 {
        bits.update(SIM_STEP);
        for q in &bits.list {
            seen.see(q.x, q.y);
        }
    }
    seen.extent()
}

/// A spark's line trails 9 cells behind its head (`Particles::draw`), its glow is 3 wide.
const SPARK_R: f64 = 9.5;

/// Sparks (`P::SPARK`): they bounce off `floor`.
pub fn spark(f: &Fly, floor: f64) -> Extent {
    scan_particles(P::SPARK, 1.0, f, floor).grow(SPARK_R)
}
/// Grit (`P::GRIT`) of `size` 1 or 2: it lands and either stops or hops on.
pub fn grit(f: &Fly, floor: f64, size: f64) -> Extent {
    scan_particles(P::GRIT, size, f, floor).grow(size.ceil())
}
/// Dust (`P::DUST`): drag 4 and a slow rise (`update_with`'s default arm), a disc to `1.5 size`.
pub fn dust(f: &Fly, size: f64) -> Extent {
    drift(f, [0.0; 2], [-5.0; 2], 4.0, 4.0).grow(1.5 * size + 0.5)
}
/// A soft puff drawn at `r * (PUFF_SWELL.0 + PUFF_SWELL.1)` once it has swelled, slowed by `drag` and lifted by
/// `rise` (a range, px/s²).
pub fn puff(f: &Fly, rise: [f64; 2], drag: f64, r: f64) -> Extent {
    drift(f, [0.0; 2], [-rise[1], -rise[0]], drag, drag).grow(r * (PUFF_SWELL.0 + PUFF_SWELL.1) + 0.5)
}
/// A puff's radius starts at `PUFF_SWELL.0` of its size and swells by `PUFF_SWELL.1` as it thins.
pub const PUFF_SWELL: (f64, f64) = (0.7, 0.85);
/// Smoke (`P::SMOKE`): a rise of 16 (23 when `big`), a sway of 8, drag 1.6 and 1.2; its discs grow to
/// `size * (1.1 + 0.4)` (`0.5` when `big`), the second sits 5% of a radius off.
pub fn smoke(f: &Fly, size: f64, big: bool) -> Extent {
    let (rise, grow) = if big { (23.0, 1.6) } else { (16.0, 1.5) };
    drift(f, [-8.0, 8.0], [-rise; 2], 1.6, 1.2).grow(size * grow * 1.05 + 0.5)
}
/// Flakes (`P::FLAKE`): drag 2.2, a fall of 35 and a sway of 7 cells a second at 2.5 rad/s (at most 5.6 cells).
pub fn flake(f: &Fly) -> Extent {
    drift(f, [0.0; 2], [35.0; 2], 2.2, 2.2).grow(5.6 + 2.0)
}
/// Motes (`P::MOTE`): drag 0.6, a streak up to `min(16, 0.5 + 0.026 speed) size` long and a glow of `2.5 + size`.
pub fn mote(f: &Fly, size: f64) -> Extent {
    let speed = js::hypot(f.vx[0].abs().max(f.vx[1].abs()), f.vy[0].abs().max(f.vy[1].abs()));
    let len = js::min(16.0, 0.5 + speed * 0.026) * size;
    drift(f, [0.0; 2], [0.0; 2], 0.6, 0.6).grow(len.max(2.5 + size) + 0.5)
}
/// Stars (`P::STAR`) of `size`: drag 1.6 and a rise of 5; a cross with arms of `round(size)` and a glow of
/// `4 + 2 arm` (3 below size 1).
pub fn twinkle(f: &Fly, size: f64) -> Extent {
    let r = if size < 1.0 { 3.0 } else { 4.0 + 2.0 * js::round(size) };
    drift(f, [0.0; 2], [-5.0; 2], 1.6, 1.6).grow(r + 0.5)
}
/// What `Particles::update_with` does to a `P::EMBER`: a sway of 45 and a rise of 10 to 50 px/s², drag 1.6.
pub struct Forces {
    pub ax: [f64; 2],
    pub ay: [f64; 2],
    pub drag: f64,
}
pub const EMBER: Forces = Forces { ax: [-45.0, 45.0], ay: [-50.0, -10.0], drag: 1.6 };
/// Embers (`P::EMBER`) of `size`, loosely: `EMBER`'s forces as constant ranges, a glow of `3 + size`.
pub fn ember(f: &Fly, size: f64) -> Extent {
    drift(f, EMBER.ax, EMBER.ay, EMBER.drag, EMBER.drag).grow(3.0 + size + 0.5)
}
/// Bits (`Bit` of `kind`, from `Bits`) of size `s` that start moving as `f` says, under gravity `g`, drag and `bounce`,
/// the floor at 0; `draw_r` is how far a drawn bit reaches from its centre.
pub fn bits(kind: u8, f: &Fly, g: f64, drag: f64, bounce: f64, s: f64, draw_r: f64) -> Extent {
    scan_bits(Bit { kind, g, drag, bounce, s, ..Bit::default() }, f, 0.0).grow(draw_r)
}
/// Shards (`B::SHARD`) of length `s`: dots along it.
pub fn shard(f: &Fly, g: f64, drag: f64, bounce: f64, s: f64) -> Extent {
    bits(B::SHARD, f, g, drag, bounce, s, s / 2.0 + 1.0)
}

/// How far a ray of length `l` and half-width `w` from (`cx`, `cy`) reaches when its angle is anywhere in `a`.
pub fn ray_reach(cx: f64, cy: f64, a: [f64; 2], l: f64, w: f64) -> Extent {
    let (c, s) = trig_range(a);
    let (x0, x1) = (cx + (c[0] * l).min(0.0), cx + (c[1] * l).max(0.0));
    let (y0, y1) = (cy + (s[0] * l).min(0.0), cy + (s[1] * l).max(0.0));
    Extent::new(w + 0.5 - x0, w + 0.5 - y0, w + 0.5 + x1, w + 0.5 + y1)
}

/// How far a glow of radius `r` and strength at most `k` adds light: `Painter::add` drops a pixel's `f * f * k` at
/// 0.004 or less, so it reaches `r * (1 - sqrt(0.004 / k))`, and 0 when `k` is that faint.
pub fn glow_radius(r: f64, k: f64) -> f64 {
    if k > 0.004 {
        r * (1.0 - (0.004 / k).sqrt())
    } else {
        0.0
    }
}

/// The cells such a glow at (`x`, `y`) covers: none but its centre when `k` is too faint to light a pixel.
pub fn glow_reach(x: f64, y: f64, r: f64, k: f64) -> Extent {
    if k <= 0.004 {
        return Extent::point(x, y);
    }
    reach(x, y, glow_radius(r, k))
}

/// The farthest the light derived from drawn pixels (`Painter::glowing`) reaches past them: three cells of the
/// largest level.
pub const HALO_MAX: f64 = super::halo::REACH as f64;

/// `src` grown by what the light of `px` emitting pixels at strength `k` reaches: `px` is the most pixels the source
/// can put inside one 5 x 5 block of cells of a level (its whole pixel count when unsure). A level counts while its
/// light, `GAIN * gate(px / MU) * k`, is over the 0.004 that lights a pixel; the highest one sets the reach.
pub fn halo_reach(src: Extent, px: f64, k: f64) -> Extent {
    use super::halo::{DEAD, GAIN, MU};
    if !(k > 0.0) {
        return src;
    }
    let mut out = 0.0;
    for i in 0..MU.len() {
        let gate = ((px / f64::from(MU[i]) - f64::from(DEAD)) / (1.0 - f64::from(DEAD))).clamp(0.0, 1.0);
        if f64::from(GAIN[i]) * gate * k > 0.004 {
            out = 3.0 * f64::from(1u32 << i);
        }
    }
    if out == 0.0 {
        src
    } else {
        src.grow(out)
    }
}

/// The box `x` by `y` (each `[lo, hi]`, in cells from the origin), as is.
pub fn rect(x: [f64; 2], y: [f64; 2]) -> Extent {
    Extent::new(-x[0], -y[0], x[1], y[1])
}

/// The cells a `shade` or `each` over the local box [`x0`, `x1`] x [`y0`, `y1`] visits: a cell past each edge.
pub fn box_reach(x0: f64, y0: f64, x1: f64, y1: f64) -> Extent {
    rect([x0, x1], [y0, y1]).grow(1.0)
}

/// The cells of the box from (`x0`, `y0`) to (`x1`, `y1`), each a cell centre: half a cell more on every side.
pub fn cell_box(x0: f64, y0: f64, x1: f64, y1: f64) -> Extent {
    rect([x0, x1], [y0, y1]).grow(0.5)
}

/// What `e` covers when it is moved by any offset in `x` and `y` (each `[lo, hi]`).
pub fn sweep(e: Extent, x: [f64; 2], y: [f64; 2]) -> Extent {
    e.plus(rect(x, y))
}

/// The `[min, max]` of x and of y that a path `f(t)` visits over `[0, d]`, sampled 1024 times and grown 0.5 px for
/// what falls between the samples.
pub fn trace(d: f64, f: impl Fn(f64) -> [f64; 2]) -> ([f64; 2], [f64; 2]) {
    let (mut x, mut y) = ([f64::INFINITY, f64::NEG_INFINITY], [f64::INFINITY, f64::NEG_INFINITY]);
    for i in 0..1024 {
        let [px, py] = f(d * i as f64 / 1024.0);
        x = [x[0].min(px), x[1].max(px)];
        y = [y[0].min(py), y[1].max(py)];
    }
    ([x[0] - 0.5, x[1] + 0.5], [y[0] - 0.5, y[1] + 0.5])
}

/// Where closed-form `fly(x, y, vx, vy, t, g, drag)` bodies go: they start anywhere in `x` and `y` (each `[lo, hi]`),
/// leave at a speed in `vx` and `vy`, over `t` seconds, before the body's own radius. (`drift` bounds a sim's Euler steps.)
#[allow(clippy::too_many_arguments)]
pub fn flown(x: [f64; 2], y: [f64; 2], vx: [f64; 2], vy: [f64; 2], g: f64, drag: f64, t: f64) -> Extent {
    sweep(fly_box(0.0, 0.0, vx, vy, g, drag, t), x, y)
}

/// `flown` of the bodies `f` launches, over `f.life`.
pub fn flight(f: &Fly, g: f64, drag: f64) -> Extent {
    flown(f.x, f.y, f.vx, f.vy, g, drag, f.life)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ext(l: f64, t: f64, r: f64, b: f64) -> Extent {
        Extent::new(l, t, r, b)
    }

    #[test]
    fn a_disc_and_an_ellipse_reach_half_a_cell_past_their_radius() {
        // centre (2, -3), radius 4: right 2 + 4.5, left 4.5 - 2, up 3 + 4.5, down 4.5 - 3
        assert_eq!(reach(2.0, -3.0, 4.0), ext(2.5, 7.5, 6.5, 1.5));
        assert_eq!(ellipse_reach(1.0, 2.0, 3.0, 4.0), ext(2.5, 2.5, 4.5, 6.5));
    }

    #[test]
    fn a_ray_reaches_along_the_angles_it_may_take_and_its_width_to_each_side() {
        // a quarter turn from level to straight down, 10 long, 1 wide: nothing left of or above the start
        assert_eq!(ray_reach(0.0, 0.0, [0.0, PI / 2.0], 10.0, 1.0), ext(1.5, 1.5, 11.5, 11.5));
        // any angle: 10 each way
        let all = ray_reach(0.0, 0.0, [-PI, PI], 10.0, 1.0);
        assert_eq!((all.l, all.t, all.r, all.b), (11.5, 11.5, 11.5, 11.5));
    }

    #[test]
    fn a_polar_launch_spans_the_cos_and_sin_of_its_angles_times_the_speeds() {
        let f = Fly::at(1.0, 2.0, 0.5).polar([0.0, PI / 2.0], [10.0, 20.0]);
        assert!(f.vx[0].abs() < 1e-9 && f.vx[1] == 20.0, "{:?}", f.vx);
        assert_eq!(f.vy, [0.0, 20.0]);
        // a push shifts both ends
        let f = f.push([0.0; 2], [-5.0; 2]);
        assert_eq!(f.vy, [-5.0, 15.0]);
        // start ranges widen by what is added
        let f = Fly::at(1.0, 2.0, 0.5).x(-3.0, 4.0).y(0.0, 1.0);
        assert_eq!((f.x, f.y), ([-2.0, 5.0], [2.0, 3.0]));
    }

    #[test]
    fn a_mote_at_rest_is_a_glow_of_2_5_plus_its_size() {
        // no speed: the streak is 0.5 * size, shorter than the glow, so 3.5 + 0.5 at size 1
        assert_eq!(mote(&Fly::at(0.0, 0.0, 1.0), 1.0), Extent::ZERO.grow(4.0));
    }

    #[test]
    fn a_shard_reaches_half_its_length_and_a_cell_past_where_it_flies() {
        let still = Fly::at(3.0, -2.0, 0.1);
        // gravity 0, bounce 0, floor far below: it only falls by the engine's own gravity, so bound by the box
        let b = shard(&still, 0.0, 0.0, 0.0, 4.0);
        assert_eq!((b.l, b.r), (-3.0 + 3.0, 3.0 + 3.0));
        assert_eq!(b.t, 2.0 + 3.0);
    }

    #[test]
    fn a_glow_too_faint_to_light_a_pixel_reaches_only_its_centre() {
        assert_eq!(glow_reach(2.0, -1.0, 9.0, 0.004), Extent::point(2.0, -1.0));
        assert_eq!(glow_reach(2.0, -1.0, 9.0, 0.5), reach(2.0, -1.0, glow_radius(9.0, 0.5)));
    }

    #[test]
    fn a_halo_reaches_three_cells_of_the_highest_level_dense_and_strong_enough_to_light() {
        let src = Extent::ZERO;
        // one pixel is dense enough for levels 0 and 1 (a bound: the light of level 1 is faint); a big disc's worth for the top
        assert_eq!(halo_reach(src, 1.0, 1.0), src.grow(6.0));
        assert_eq!(halo_reach(src, 1000.0, 1.0), src.grow(HALO_MAX));
        // too faint to light a pixel, or off
        assert_eq!(halo_reach(src, 1000.0, 0.0), src);
        assert_eq!(halo_reach(src, 1.0, 0.005), src);
        // a weaker scope drops the faint top level first
        assert!(halo_reach(src, 1000.0, 0.015).r < HALO_MAX);
    }

    #[test]
    fn boxes_differ_only_in_the_margin_past_their_edges() {
        assert_eq!(rect([1.0, 3.0], [2.0, 4.0]), ext(-1.0, -2.0, 3.0, 4.0));
        assert_eq!(cell_box(1.0, 2.0, 3.0, 4.0), rect([1.0, 3.0], [2.0, 4.0]).grow(0.5));
        assert_eq!(box_reach(1.0, 2.0, 3.0, 4.0), rect([1.0, 3.0], [2.0, 4.0]).grow(1.0));
    }

    #[test]
    fn sweeping_a_shape_over_a_span_adds_the_span_to_its_reach() {
        assert_eq!(sweep(Extent::ZERO, [-2.0, 3.0], [1.0, 1.0]), ext(2.0, -1.0, 3.0, 1.0));
        assert_eq!(sweep(ext(1.0, 1.0, 1.0, 1.0), [-2.0, 3.0], [1.0, 1.0]), ext(3.0, 0.0, 4.0, 2.0));
    }
}
