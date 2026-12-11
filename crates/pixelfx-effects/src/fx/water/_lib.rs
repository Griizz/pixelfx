//! Shared by the water effects (port of `water/_lib.js`): the water ramp, droplets that fly over a water surface
//! seen at a low angle and land with rings, ripple trains, lacy foam, foam billows, wet stone.
//! The droplet sprites (a pixel, a shaded 2x2, a round bead with a highlight, each trailing a tail along its
//! motion) are adapted from Sprite Fusion's open-source blood (https://www.spritefusion.com/pixel-art-vfx/blood),
//! MIT License, Copyright (c) 2026 Hugo Duprez.

#![allow(dead_code)]

use pixelfx::core::bounds::{drift, ellipse_reach, glow_radius, glow_reach, reach, sweep, Fly};
use pixelfx::core::extent::SIM_STEP;
use pixelfx::core::js;
use pixelfx::core::*;

/// Water, deep to white.
pub const WATER: &[&str] = &["#0a1630", "#123063", "#1b5596", "#2a7fc4", "#45a9e3", "#86d3f5", "#cdf1ff", "#ffffff"];
/// Wet stone for props (lips, basins, vents), outline to highlight.
pub const ROCK: &[&str] = &["#141219", "#221f2b", "#34303f", "#4a4558", "#655f74", "#8a8498"];

/// A droplet at (x, y) moving at (vx, vy) px/s: s 1 a pixel, 2 a shaded 2x2, 3 a round bead. C: an 8-step
/// water ramp. JS default a = 1.
#[allow(clippy::too_many_arguments)]
pub fn bead(p: &mut Painter, x: f64, y: f64, vx: f64, vy: f64, s: f64, c: &[u32], a: f64) {
    let h = js::hypot(vx, vy);
    let sp = if h != 0.0 && !h.is_nan() { h } else { 1.0 };
    let ux = vx / sp;
    let uy = vy / sp;
    let tail = js::min(5.0, sp * 0.011);
    if tail >= 1.0 {
        let (c3, c4, c5) = (c[3], c[4], c[5]);
        p.line(x - ux * (tail + 1.0), y - uy * (tail + 1.0), x - ux * 1.2, y - uy * 1.2, move |u: f64| if u < 0.45 { c3 } else if s > 1.0 { c5 } else { c4 }, a);
    }
    if s >= 3.0 {
        p.circle(x, y, 1.75, c[4], a);
        p.circle(x - 0.25, y - 0.25, 1.15, c[6], a);
        p.dot(x - 0.7, y - 0.7, WHITE, a);
    } else if s >= 2.0 {
        let bx = x.floor();
        let by = y.floor();
        p.dot(bx, by, WHITE, a);
        p.dot(bx + 1.0, by, c[6], a);
        p.dot(bx, by + 1.0, c[5], a);
        p.dot(bx + 1.0, by + 1.0, c[4], a);
    } else {
        p.dot(x, y, if sp > 160.0 { c[6] } else { c[5] }, a);
    }
}

/// How far `bead` reaches from (x, y) at a speed up to `sp`: its tail (at most 5 + 1 cells behind) or its 2x2 / bead.
pub fn bead_reach(x: f64, y: f64, sp: f64) -> Extent {
    reach(x, y, js::max(2.0, js::min(5.0, sp * 0.011) + 1.0))
}

/// The droplets `Drops` launches at once: where they start (`x`, `z`, `h`: across, along and above the surface), how
/// they leave (`vx`, `vz`, `vh`), each a `[lo, hi]`, their size `s` and life.
#[derive(Clone, Copy, Debug)]
pub struct Launch {
    pub x: [f64; 2],
    pub z: [f64; 2],
    pub h: [f64; 2],
    pub vx: [f64; 2],
    pub vz: [f64; 2],
    pub vh: [f64; 2],
    pub s: f64,
    pub life: f64,
}

/// What `Drops` of `launch` reach: what they draw (a bead and its glow) while they fly, and where they land (the ends
/// of `x` and of `z`). Both ends of every launch range are run through the sim at `SIM_STEP`; the path is monotone in
/// each of them, so the ends are the extremes.
pub fn drops_reach(sy: f64, g: f64, drag: f64, l: &Launch) -> (Extent, [f64; 2], [f64; 2]) {
    let ends = |r: [f64; 2]| if r[0] == r[1] { vec![r[0]] } else { r.to_vec() };
    let mut drops = Drops::new(sy, g, drag);
    for x in ends(l.x) {
        for z in ends(l.z) {
            for h in ends(l.h) {
                for vx in ends(l.vx) {
                    for vz in ends(l.vz) {
                        for vh in ends(l.vh) {
                            drops.add(Drop { x, z, h, vx, vz, vh, s: l.s, life: l.life, ..Drop::DEFAULT });
                        }
                    }
                }
            }
        }
    }
    // x, y (on screen), speed and z seen; z and x of the landings
    let mut seen = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    let mut speed: f64 = 0.0;
    let mut land = [[f64::MAX, f64::MIN], [f64::MAX, f64::MIN]];
    let mut see = |x: f64, z: f64, h: f64, vx: f64, vz: f64, vh: f64| {
        let y = z * sy - h;
        seen = [seen[0].min(x), seen[1].min(y), seen[2].max(x), seen[3].max(y)];
        speed = speed.max(js::hypot(vx, vz * sy - vh));
    };
    for d in &drops.list {
        see(d.x, d.z, d.h, d.vx, d.vz, d.vh);
    }
    for _ in 0..(l.life / SIM_STEP).ceil() as usize + 1 {
        let mut landed = Vec::new();
        drops.update_with(SIM_STEP, |_, d| landed.push(*d));
        for d in landed {
            see(d.x, d.z, d.h, d.vx, d.vz, d.vh);
            land = [[land[0][0].min(d.x), land[0][1].max(d.x)], [land[1][0].min(d.z), land[1][1].max(d.z)]];
        }
        for d in &drops.list {
            see(d.x, d.z, d.h, d.vx, d.vz, d.vh);
        }
    }
    let bead = bead_reach(0.0, 0.0, speed).union(glow_reach(0.0, 0.0, 2.5 + l.s, 0.1 + 0.05 * l.s));
    (sweep(bead, [seen[0], seen[2]], [seen[1], seen[3]]), land[0], land[1])
}

/// A droplet of `Drops`: `{ x: 0, z: 0, h: 0, vx: 0, vz: 0, vh: 0, s: 1, delay: 0, ...d, life (d.life ?? 4), max }`.
/// `small` is the effects' own extra key.
#[derive(Clone, Copy, Debug)]
pub struct Drop {
    pub x: f64,
    pub z: f64,
    pub h: f64,
    pub vx: f64,
    pub vz: f64,
    pub vh: f64,
    pub s: f64,
    pub delay: f64,
    pub small: bool,
    pub life: f64,
    pub max: f64,
}
impl Drop {
    pub const DEFAULT: Drop = Drop { x: 0.0, z: 0.0, h: 0.0, vx: 0.0, vz: 0.0, vh: 0.0, s: 1.0, delay: 0.0, small: false, life: 4.0, max: 4.0 };
}

/// Droplets in flight over a flat surface seen at a low angle. JS defaults: sy 0.22, g 820, drag 0.35.
pub struct Drops {
    pub sy: f64,
    pub g: f64,
    pub drag: f64,
    pub list: Vec<Drop>,
}
impl Drops {
    pub fn new(sy: f64, g: f64, drag: f64) -> Drops {
        Drops { sy, g, drag, list: Vec::new() }
    }
    pub fn add(&mut self, d: Drop) {
        self.list.push(Drop { max: d.life, ..d });
    }
    pub fn count(&self) -> usize {
        self.list.len()
    }
    pub fn update(&mut self, dt: f64) {
        self.update_with(dt, |_, _| {});
    }
    /// `update(dt)` for drops built with `onLand: (d) => ...`: `on_land(drops, d)` is called where JS calls it,
    /// after the drop is removed (it may add drops).
    pub fn update_with(&mut self, dt: f64, mut on_land: impl FnMut(&mut Drops, &Drop)) {
        let k = self.drag * dt;
        let mut i = self.list.len();
        while i > 0 {
            i -= 1;
            let d = &mut self.list[i];
            if d.delay > 0.0 {
                d.delay -= dt;
                continue;
            }
            d.life -= dt;
            if d.life <= 0.0 {
                self.list.remove(i);
                continue;
            }
            d.vh -= self.g * dt;
            d.vx -= d.vx * k;
            d.vz -= d.vz * k;
            d.vh -= d.vh * k * 0.5;
            d.x += d.vx * dt;
            d.z += d.vz * dt;
            d.h += d.vh * dt;
            if d.h <= 0.0 && d.vh < 0.0 {
                d.h = 0.0;
                let d = self.list.remove(i);
                on_land(self, &d);
            }
        }
    }
    /// Draw the drops behind z = 0 (Back), in front of it (Front), or all (None).
    pub fn draw(&self, p: &mut Painter, c: &[u32], pass: Option<Pass>) {
        for d in &self.list {
            if d.delay > 0.0 || (pass == Some(Pass::Back) && d.z >= 0.0) || (pass == Some(Pass::Front) && d.z < 0.0) {
                continue;
            }
            let x = d.x;
            let y = d.z * self.sy - d.h;
            bead(p, x, y, d.vx, d.vz * self.sy - d.vh, d.s, c, js::min(1.0, d.life / 0.2));
            p.glow(x, y, 2.5 + d.s, c[5], 0.1 + 0.05 * d.s);
        }
    }
}

/// `ring()` options: `{ n = 2, gap = 3, half = 0, hot = false, glint = 0, seed = 0, wob = 0 }`.
#[derive(Clone, Copy, Debug)]
pub struct RingOpts {
    pub n: f64,
    pub gap: f64,
    pub half: f64,
    pub hot: bool,
    pub glint: f64,
    pub seed: f64,
    pub wob: f64,
}
impl RingOpts {
    pub const DEFAULT: RingOpts = RingOpts { n: 2.0, gap: 3.0, half: 0.0, hot: false, glint: 0.0, seed: 0.0, wob: 0.0 };
}
impl Default for RingOpts {
    fn default() -> Self {
        RingOpts::DEFAULT
    }
}

/// A ripple on a surface seen at a low angle: a train of n crests gap px apart around (cx, cy), squashed by sy.
#[allow(clippy::too_many_arguments)]
pub fn ring(p: &mut Painter, cx: f64, cy: f64, r: f64, sy: f64, k: f64, c: &[u32], o: &RingOpts) {
    let RingOpts { n, gap, half, hot, glint, seed, wob } = *o;
    if k <= 0.02 || r < 0.5 {
        return;
    }
    let mut j = 0.0;
    while j < n {
        let rr = r - j * gap;
        if rr < 0.6 {
            break;
        }
        let kj = k * (1.0 - j * 0.42);
        let m = js::max(6.0, (rr * TAU * 1.3).ceil());
        let need = 1.15 - 2.3 * js::min(1.0, kj * 1.25);
        let mut i = 0.0;
        while i < m {
            let a = (i / m) * TAU;
            let s = js::sin(a);
            let near = s > 0.0;
            i += 1.0;
            if (half > 0.0 && !near) || (half < 0.0 && near) {
                continue;
            }
            if noise(a * 4.7 + seed * 13.1 + j * 5.3, seed) * 0.65 + noise(a * 11.3 + seed * 7.7, seed + 3.0) * 0.35 < need {
                continue;
            }
            let lit = kj * (if near { 1.0 } else { 0.7 }) * (0.88 - 0.12 * js::cos(a));
            let col = if hot && near && j == 0.0 {
                WHITE
            } else {
                c[if lit > 0.7 {
                    6
                } else if lit > 0.38 {
                    5
                } else {
                    4
                }]
            };
            let ra = if wob != 0.0 && !wob.is_nan() { rr + wob * noise(a * 2.6 + seed * 1.9 + j, seed + 11.0) } else { rr };
            let x = cx + js::cos(a) * ra;
            let y = cy + s * ra * sy;
            p.dot(x, y, col, 1.0);
            if j == 0.0 {
                p.light(x, y, c[4], 0.3 * lit);
            }
        }
        j += 1.0;
    }
    if glint > 0.0 && half >= 0.0 {
        let x = cx + js::cos(2.05) * r;
        let y = cy + js::sin(2.05) * r * sy;
        p.px(x, y, WHITE);
        p.glow(x, y, 3.0 + glint * 2.0, c[5], 0.35 * glint);
    }
}

/// How far `ring` reaches around (cx, cy) with its outer crest at up to `r`: dots on an ellipse that wanders by `wob`
/// (noise in -1..1), a light on each, and the glint (up to `glint`) at 2.05 rad.
pub fn ring_reach(cx: f64, cy: f64, r: f64, sy: f64, wob: f64, glint: f64) -> Extent {
    let ra = r + wob.abs();
    let mut e = ellipse_reach(cx, cy, ra, ra * sy);
    if glint > 0.0 {
        // the glint sits on a ray from the centre: its glow lies between those at the centre and at `r`
        let g = glow_reach(cx, cy, 3.0 + glint * 2.0, 0.35 * glint);
        e = e.union(g).union(glow_reach(cx + js::cos(2.05) * r, cy + js::sin(2.05) * r * sy, 3.0 + glint * 2.0, 0.35 * glint));
    }
    e
}

/// `Ripples.add` options: `{ delay = 0, k = 1, n = 2, gap = 3, hot = 0.1, glint = 0 }`.
#[derive(Clone, Copy, Debug)]
pub struct RippleOpts {
    pub delay: f64,
    pub k: f64,
    pub n: f64,
    pub gap: f64,
    pub hot: f64,
    pub glint: f64,
}
impl RippleOpts {
    pub const DEFAULT: RippleOpts = RippleOpts { delay: 0.0, k: 1.0, n: 2.0, gap: 3.0, hot: 0.1, glint: 0.0 };
}
impl Default for RippleOpts {
    fn default() -> Self {
        RippleOpts::DEFAULT
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Ripple {
    pub x: f64,
    pub z: f64,
    pub r0: f64,
    pub r1: f64,
    pub life: f64,
    pub age: f64,
    pub k: f64,
    pub n: f64,
    pub gap: f64,
    pub hot: f64,
    pub glint: f64,
    pub seed: f64,
}

/// Ripples that spread and fade. JS default sy = 0.22.
pub struct Ripples {
    pub sy: f64,
    pub list: Vec<Ripple>,
    pub seq: f64,
}
impl Ripples {
    pub fn new(sy: f64) -> Ripples {
        Ripples { sy, list: Vec::new(), seq: 0.0 }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn add(&mut self, x: f64, z: f64, r0: f64, r1: f64, life: f64, o: &RippleOpts) {
        self.seq += 1.0;
        self.list.push(Ripple { x, z, r0, r1, life, age: -o.delay, k: o.k, n: o.n, gap: o.gap, hot: o.hot, glint: o.glint, seed: self.seq });
    }
    pub fn count(&self) -> usize {
        self.list.len()
    }
    pub fn update(&mut self, dt: f64) {
        let mut i = self.list.len();
        while i > 0 {
            i -= 1;
            self.list[i].age += dt;
            if self.list[i].age >= self.list[i].life {
                self.list.remove(i);
            }
        }
    }
    /// JS default half = 0.
    pub fn draw(&self, p: &mut Painter, c: &[u32], half: f64) {
        for q in &self.list {
            if q.age < 0.0 {
                continue;
            }
            let u = q.age / q.life;
            let r = q.r0 + (q.r1 - q.r0) * (1.0 - js::pow(1.0 - u, 2.6));
            let k = q.k * js::pow(1.0 - u, 1.7);
            ring(p, q.x, q.z * self.sy, r, self.sy, k, c, &RingOpts { n: q.n, gap: q.gap * (0.55 + 0.6 * u), half, hot: q.age < q.hot, glint: q.glint * k, seed: q.seed, ..RingOpts::DEFAULT });
        }
    }
}

/// Lacy foam floating on the surface around (cx, cy), over an rx x ry patch. JS default seed = 0.
#[allow(clippy::too_many_arguments)]
pub fn lace(p: &mut Painter, cx: f64, cy: f64, rx: f64, ry: f64, k: f64, c: &[u32], t: f64, seed: f64) {
    if k <= 0.01 || rx < 1.0 {
        return;
    }
    let sy = ry / rx;
    let c6 = c[6];
    p.shade(cx - rx, cy - ry, cx + rx, cy + ry, |x, y, o| {
        let dx = (x - cx) / rx;
        let dy = (y - cy) / ry;
        let d = dx * dx + dy * dy;
        if d > 1.0 {
            return 0;
        }
        let u = (x - cx) * 0.36;
        let v = ((y - cy) / sy) * 0.36;
        let n = noise2(u + seed * 7.13, v - t * 0.35, seed);
        let m = noise2(u * 2.2 - t * 0.3, v * 2.2 + seed * 3.1, seed + 9.0);
        let net = 1.0 - n.abs() * 4.6 + m * 0.3;
        let need = 1.02 - k * (1.15 - d * 0.9);
        if net < need {
            return 0;
        }
        o.c = if net > need + 0.4 { WHITE } else { c6 };
        0
    });
}

#[derive(Clone, Copy, Debug)]
pub struct MistPuff {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub r0: f64,
    pub r1: f64,
    pub life: f64,
    pub max: f64,
    pub c: u32,
    pub a: f64,
    pub delay: f64,
}

/// Mist slows by `MIST_DRAG` a second and is lifted by `MIST_LIFT` px/s²; its haze is a glow of `HAZE.0` radii and
/// strength up to `HAZE.1` (reached at a puff alpha of `1 / HAZE.2`).
pub const MIST_DRAG: f64 = 2.4;
pub const MIST_LIFT: f64 = 7.0;
pub const HAZE: (f64, f64, f64) = (1.5, 0.16, 3.0);

/// Where `Mist` puffs of alpha up to `a` that swell to `r1` go when they start in `fly`'s ranges: their disc and haze.
pub fn mist_reach(fly: &Fly, r1: f64, a: f64) -> Extent {
    let haze = glow_radius(r1 * HAZE.0, HAZE.1 * js::min(1.0, a * HAZE.2));
    drift(fly, [0.0; 2], [-MIST_LIFT; 2], MIST_DRAG, MIST_DRAG).grow(js::max(r1, haze) + 0.5)
}

/// A kind of mist puff: where it starts (`x`, `y`), how hard it is pushed (`vx`, `vy`), how big it swells (`r1`), its
/// life and its alpha. Where a range is a distance up the page or to either side, the use says so.
pub struct Puff {
    pub x: [f64; 2],
    pub y: [f64; 2],
    pub vx: [f64; 2],
    pub vy: [f64; 2],
    pub r1: [f64; 2],
    pub life: [f64; 2],
    pub a: f64,
}
/// A kind of spray particle: where it starts, how it leaves, its life and size.
pub struct Spray {
    pub x: [f64; 2],
    pub y: [f64; 2],
    pub vx: [f64; 2],
    pub vy: [f64; 2],
    pub life: [f64; 2],
    pub size: [f64; 2],
}

/// What the puff `p` reaches from where it starts, in `x` and `y`, pushed by `vx` and `vy`.
pub fn puff_reach(p: &Puff, x: [f64; 2], y: [f64; 2], vx: [f64; 2], vy: [f64; 2]) -> Extent {
    mist_reach(&Fly::over(x, y, vx, vy, p.life[1]), p.r1[1], p.a)
}

/// A range's range as a pair `[-m, m]` of its largest end (to either side), and as `[-hi, -lo]` (up the page).
pub fn both(r: [f64; 2]) -> [f64; 2] {
    let m = r[0].abs().max(r[1].abs());
    [-m, m]
}
pub fn up(r: [f64; 2]) -> [f64; 2] {
    [-r[1], -r[0]]
}

/// `r.range(x[0], x[1])`.
pub fn rg(r: &Rng, x: [f64; 2]) -> f64 {
    r.range(x[0], x[1])
}

/// `Launch` of drops thrown at a speed `v` (to either side along both axes) and `vh` up from `x`, `z`, `h`.
pub fn thrown(x: [f64; 2], z: [f64; 2], h: [f64; 2], v: [f64; 2], vh: [f64; 2], s: f64, life: f64) -> Launch {
    Launch { x, z, h, vx: both(v), vz: both(v), vh, s, life }
}

/// Mist: soft puffs with no hard edge that swell, drift on a slowing push and thin away.
#[derive(Default)]
pub struct Mist {
    pub list: Vec<MistPuff>,
}
impl Mist {
    pub fn new() -> Mist {
        Mist { list: Vec::new() }
    }
    /// JS defaults: a 0.25, delay 0.
    #[allow(clippy::too_many_arguments)]
    pub fn add(&mut self, x: f64, y: f64, vx: f64, vy: f64, r0: f64, r1: f64, life: f64, c: u32, a: f64, delay: f64) {
        self.list.push(MistPuff { x, y, vx, vy, r0, r1, life, max: life, c, a, delay });
    }
    pub fn count(&self) -> usize {
        self.list.len()
    }
    pub fn update(&mut self, dt: f64) {
        let mut i = self.list.len();
        while i > 0 {
            i -= 1;
            let m = &mut self.list[i];
            if m.delay > 0.0 {
                m.delay -= dt;
                continue;
            }
            m.life -= dt;
            if m.life <= 0.0 {
                self.list.remove(i);
                continue;
            }
            m.vx -= m.vx * MIST_DRAG * dt;
            m.vy -= m.vy * MIST_DRAG * dt + MIST_LIFT * dt;
            m.x += m.vx * dt;
            m.y += m.vy * dt;
        }
    }
    /// haze: a color, 0 for none.
    pub fn draw(&self, p: &mut Painter, haze: u32) {
        let was = p.layer();
        p.on(Layer::Front);
        for m in &self.list {
            if m.delay > 0.0 {
                continue;
            }
            let age = 1.0 - m.life / m.max;
            let r = m.r0 + (m.r1 - m.r0) * (1.0 - js::pow(1.0 - age, 2.2));
            let a = m.a * js::min(1.0, age / 0.12) * js::pow(1.0 - age, 1.4);
            if a < 0.01 {
                continue;
            }
            p.disc(m.x, m.y, r, m.c, |d: f64, _: f64| a * (1.0 - d * d) * (1.0 - d * 0.5));
            p.disc(m.x - r * 0.2, m.y - r * 0.32, r * 0.55, WHITE, |d: f64, _: f64| a * 0.25 * (1.0 - d) * (1.0 - d));
            if haze != 0 {
                p.glow(m.x, m.y, r * HAZE.0, haze, (HAZE.1 * a) / m.a * js::min(1.0, m.a * HAZE.2));
            }
        }
        p.on(was);
    }
}

/// A billow of churning foam: a shadowed underside, a white body, a lit cap. JS default a = 1.
pub fn billow(p: &mut Painter, x: f64, y: f64, r: f64, c: &[u32], a: f64) {
    if r < 0.9 {
        return p.dot(x, y, c[6], a);
    }
    p.circle(x + r * 0.12, y + r * 0.2, r, c[4], a);
    p.circle(x, y, r * 0.84, c[6], a);
    if r > 1.6 {
        p.circle(x - r * 0.3, y - r * 0.32, r * 0.46, WHITE, a);
    }
}

/// A pebble or rock: lit upper left, shaded lower right, a dark rim. st: a 6-step stone ramp (ROCK).
pub fn pebble(p: &mut Painter, x: f64, y: f64, r: f64, st: &[u32]) {
    p.shade(x - r - 1.0, y - r - 1.0, x + r + 1.0, y + r + 1.0, |px, py, o| {
        let dx = px - x;
        let dy = py - y;
        let d = js::hypot(dx * 1.1, dy);
        if d > r + 0.8 {
            return 0;
        }
        let lit = (dx + dy) / js::max(0.5, r);
        o.c = if d > r {
            st[0]
        } else if lit < -0.7 {
            st[5]
        } else if lit < 0.2 {
            st[4]
        } else if lit < 0.8 {
            st[3]
        } else {
            st[2]
        };
        0
    });
}

pub fn rock() -> Vec<u32> {
    ramp(ROCK)
}
