//! Shared by the lightning effects (port of `lightning/_lib.js`): bolts that fork and thin as they split, inked
//! at the 2x character scale, thin crackles, bowed arcs, heat scorch, and trajectories for pure loops.
//! The bolt shape and the way a bolt is inked are adapted from Sprite Fusion's open-source lightning
//! (https://www.spritefusion.com/pixel-art-vfx/lightning), MIT License, Copyright (c) 2026 Hugo Duprez.

#![allow(dead_code)]

use pixelfx::core::bounds::{self, Fly};
use pixelfx::core::js;
use pixelfx::core::*;
use std::cell::RefCell;
use std::sync::LazyLock;

/// Default palette, dark to bright: deep violet shadow, electric blue, icy white.
pub const VOLT: &[&str] = &["#120a33", "#2a1b78", "#4630c0", "#5a62f0", "#58a6ff", "#9ed8ff", "#e4f6ff", "#ffffff"];
/// Plasma sparks, head to tail.
pub const PLASMA: &[&str] = &["#ffffff", "#c8f8ff", "#7ff3ff", "#1ab8e6"];
pub static SOOT: LazyLock<u32> = LazyLock::new(|| hex("#110c16"));
pub static SOOT2: LazyLock<u32> = LazyLock::new(|| hex("#1c1522"));

/// One stroke of a bolt: its points and its width share (1: the trunk).
#[derive(Clone, Debug)]
pub struct Path {
    pub pts: Vec<[f64; 2]>,
    pub w: f64,
}
/// `{ paths: [...] }`, the trunk first.
#[derive(Clone, Debug, Default)]
pub struct Bolt {
    pub paths: Vec<Path>,
}

/// A bolt from (x0, y0) to (x1, y1) by midpoint displacement, with forks.
/// JS defaults: jag 0.32, forks 0.35, w 1, depth 0.
#[allow(clippy::too_many_arguments)]
pub fn zigzag(r: &Rng, x0: f64, y0: f64, x1: f64, y1: f64, jag: f64, forks: f64, w: f64, depth: f64) -> Bolt {
    let mut out = Bolt::default();
    let l = js::hypot(x1 - x0, y1 - y0);
    let mut pts: Vec<[f64; 2]> = vec![[x0, y0], [x1, y1]];
    let mut off = l * jag;
    while (pts.len() as f64) < 2.0 + l / 3.0 {
        let mut nxt = vec![pts[0]];
        for i in 0..pts.len() - 1 {
            let [ax, ay] = pts[i];
            let [bx, by] = pts[i + 1];
            let mut ll = js::hypot(bx - ax, by - ay);
            if ll == 0.0 || ll.is_nan() {
                ll = 1.0;
            }
            let o = r.range(-off, off);
            nxt.push([(ax + bx) / 2.0 + (-(by - ay) / ll) * o, (ay + by) / 2.0 + ((bx - ax) / ll) * o]);
            nxt.push([bx, by]);
        }
        pts = nxt;
        off *= 0.52;
    }
    out.paths.push(Path { pts: pts.clone(), w });
    if depth < 2.0 {
        let n = pts.len();
        let mut i = 2usize;
        while (i as f64) < n as f64 - 3.0 {
            if r.chance(forks / (1.0 + depth) / js::max(4.0, n as f64 / 6.0)) {
                let [ax, ay] = pts[i];
                let [bx, by] = pts[(n - 1).min(i + 3)];
                let a = js::atan2(by - ay, bx - ax) + r.sign() * r.range(0.35, 0.9);
                let ll = (l - (i as f64 / n as f64) * l) * r.range(0.25, 0.55);
                let sub = zigzag(r, ax, ay, ax + js::cos(a) * ll, ay + js::sin(a) * ll, jag * 1.1, forks, w * 0.55, depth + 1.0);
                out.paths.extend(sub.paths);
            }
            i += 1;
        }
    }
    out
}

/// A bolt bowed off the straight line by `bow` px at its middle. JS defaults: jag 0.22, forks 0.4.
#[allow(clippy::too_many_arguments)]
pub fn bowed(r: &Rng, x0: f64, y0: f64, x1: f64, y1: f64, bow: f64, jag: f64, forks: f64) -> Bolt {
    let mut l = js::hypot(x1 - x0, y1 - y0);
    if l == 0.0 || l.is_nan() {
        l = 1.0;
    }
    let nx = -(y1 - y0) / l;
    let ny = (x1 - x0) / l;
    let mx = (x0 + x1) / 2.0 + nx * bow + r.range(-2.0, 2.0);
    let my = (y0 + y1) / 2.0 + ny * bow;
    let a = zigzag(r, x0, y0, mx, my, jag, forks, 1.0, 0.0);
    let b = zigzag(r, mx, my, x1, y1, jag, forks, 1.0, 0.0);
    let mut pts = a.paths[0].pts.clone();
    pts.extend_from_slice(&b.paths[0].pts[1..]);
    let mut paths = vec![Path { pts, w: 1.0 }];
    paths.extend(a.paths.into_iter().skip(1));
    paths.extend(b.paths.into_iter().skip(1));
    Bolt { paths }
}

/// Move every point of a bolt: `f(x, y) -> [x, y]`.
pub fn bend(b: &Bolt, f: impl Fn(f64, f64) -> [f64; 2]) -> Bolt {
    Bolt { paths: b.paths.iter().map(|q| Path { w: q.w, pts: q.pts.iter().map(|&[x, y]| f(x, y)).collect() }).collect() }
}

// ---- inking. Pixels are gathered in a grid at a level (higher wins), then drawn once each.
const N: usize = 1024;
const HALF: f64 = 512.0;
struct Grid {
    grid: Vec<u8>,
    hit: Vec<usize>,
}
thread_local! {
    static GRID: RefCell<Grid> = RefCell::new(Grid { grid: vec![0; N * N], hit: Vec::new() });
}
impl Grid {
    /// Clear what an interrupted draw left behind (a panic between marking and `flush`).
    fn reset(&mut self) {
        for &i in &self.hit {
            self.grid[i] = 0;
        }
        self.hit.clear();
    }
    fn mark(&mut self, x: f64, y: f64, lvl: u8) {
        let gx = x.floor() + HALF;
        let gy = y.floor() + HALF;
        // NaN marks draw nothing in JS either
        if !(gx >= 0.0 && gy >= 0.0 && gx < N as f64 && gy < N as f64) {
            return;
        }
        let i = gy as usize * N + gx as usize;
        let v = self.grid[i];
        if v == 0 {
            self.hit.push(i);
        }
        if lvl > v {
            self.grid[i] = lvl;
        }
    }
    fn stamp(&mut self, x: f64, y: f64, r: f64, lvl: u8) {
        if r <= 0.5 {
            return self.mark(js::round(x), js::round(y), lvl);
        }
        let r2 = r * r;
        let mut py = (y - r).floor();
        while py <= (y + r).ceil() {
            let dy = py + 0.5 - y;
            let mut px = (x - r).floor();
            while px <= (x + r).ceil() {
                let dx = px + 0.5 - x;
                if dx * dx + dy * dy <= r2 {
                    self.mark(px, py, lvl);
                }
                px += 1.0;
            }
            py += 1.0;
        }
    }
    /// Draw what was gathered: level n in cols[n - 1] at alpha alphas[n - 1].
    fn flush(&mut self, p: &mut Painter, cols: [u32; 4], alphas: [f64; 4]) {
        for &i in &self.hit {
            let v = self.grid[i] as usize;
            self.grid[i] = 0;
            let x = (i % N) as f64 - HALF;
            let y = (i / N) as f64 - HALF;
            let a = alphas[v - 1];
            if a >= 1.0 {
                p.px(x, y, cols[v - 1]);
            } else if a > 0.0 {
                p.dot(x, y, cols[v - 1], a);
            }
        }
        self.hit.clear();
    }
}
fn walk(pts: &[[f64; 2]], mut f: impl FnMut(f64, f64, usize)) {
    for i in 0..pts.len().saturating_sub(1) {
        let [ax, ay] = pts[i];
        let [bx, by] = pts[i + 1];
        let l = js::max(1.0, js::hypot(bx - ax, by - ay));
        let mut d = 0.0;
        while d <= l {
            f(ax + ((bx - ax) * d) / l, ay + ((by - ay) * d) / l, i);
            d += 0.5;
        }
    }
}

/// `stroke()` options: { hero, light, a, upTo, core, minY }.
#[derive(Clone, Copy, Debug)]
pub struct StrokeOpts {
    pub hero: bool,
    /// glow strength (JS `o.light ?? 0.5`)
    pub light: f64,
    /// alpha (JS `o.a ?? 1`)
    pub a: f64,
    pub up_to: Option<f64>,
    /// radius of a thicker white core (0: none, JS falsy)
    pub core: f64,
    pub min_y: Option<f64>,
}
impl Default for StrokeOpts {
    fn default() -> Self {
        StrokeOpts { hero: false, light: 0.5, a: 1.0, up_to: None, core: 0.0, min_y: None }
    }
}

/// A bolt at full power: a deep halo, a pale body, a white core on the trunk, light every few points.
/// JS defaults: s 1, o {}.
pub fn stroke(p: &mut Painter, b: &Bolt, k: f64, c: &[u32], s: f64, o: &StrokeOpts) {
    if k <= 0.02 {
        return;
    }
    let lk = o.light;
    GRID.with_borrow_mut(|g| {
        g.reset();
        for q in &b.paths {
            let trunk = q.w >= 1.0;
            if !trunk && k < 0.5 {
                continue;
            }
            let rh = (if trunk { if k > 0.6 { 2.1 } else { 1.6 } } else { 1.1 }) * s;
            let rb = (if trunk { if k > 0.6 { 1.3 } else { 0.8 } } else { 0.5 }) * s;
            let pts: &[[f64; 2]] = match o.up_to {
                Some(u) if trunk => {
                    let n = js::max(2.0, (q.pts.len() as f64 * u).ceil()) as usize;
                    &q.pts[..n.min(q.pts.len())]
                }
                _ => &q.pts,
            };
            walk(pts, |x, y, _| {
                g.stamp(x, y, rh, 1);
                g.stamp(x, y, rb, if trunk { 3 } else { 2 });
                if trunk && k > 0.3 {
                    if o.core != 0.0 && !o.core.is_nan() {
                        g.stamp(x, y, o.core, 4);
                    } else {
                        g.mark(x, y, 4);
                    }
                }
            });
            let mut i = 0;
            while i + 1 < pts.len() {
                if o.min_y.is_none_or(|m| pts[i][1] > m) {
                    p.glow(pts[i][0], pts[i][1], (if trunk { 14.0 } else { 7.0 }) * s, c[4], lk * k * q.w);
                }
                i += 3;
            }
        }
        let a = o.a;
        g.flush(p, if o.hero { [c[3], c[6], c[7], c[7]] } else { [c[2], c[4], c[5], c[7]] }, [a, a, a, a]);
    });
}

const CROSS: [[f64; 2]; 4] = [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]];

/// A thin crackle: a 1 px core, a 2 px pale body, a dithered halo while k is high, light along it.
/// JS defaults: glowK 0.5, a 1.
pub fn crackle(p: &mut Painter, b: &Bolt, k: f64, c: &[u32], glow_k: f64, a: f64) {
    if k <= 0.02 {
        return;
    }
    GRID.with_borrow_mut(|g| {
        g.reset();
        for q in &b.paths {
            let thick = q.w >= 1.0;
            walk(&q.pts, |x, y, _| {
                if k > 0.45 && thick {
                    for [dx, dy] in CROSS {
                        g.mark(x + dx * 1.5, y + dy * 1.5, 1);
                    }
                }
                if k > 0.25 && (thick || q.w > 0.4) {
                    g.mark(x + 1.0, y, 2);
                    g.mark(x, y + 1.0, 2);
                }
                g.mark(x, y, if thick && k > 0.3 { 4 } else { 3 });
            });
            let mut i = 0;
            while i + 1 < q.pts.len() {
                p.glow(q.pts[i][0], q.pts[i][1], (if thick { 9.0 } else { 5.0 }) * (0.5 + k * 0.5), c[4], glow_k * k * q.w);
                i += 3;
            }
        }
        g.flush(p, [c[3], c[5], c[5], c[7]], [js::min(1.0, (k - 0.45) * 1.6) * a, a, a, a]);
    });
}

/// A bolt's trunk as a 1 px line in one color. JS defaults: a 1, from 0, to pts.length - 1.
pub fn trace(p: &mut Painter, pts: &[[f64; 2]], c: u32, a: f64, from: f64, to: f64) {
    let mut i = js::max(0.0, from);
    while i < js::min(to, pts.len() as f64 - 1.0) {
        let j = i as usize;
        p.line(pts[j][0], pts[j][1], pts[j + 1][0], pts[j + 1][1], c, a);
        i += 1.0;
    }
}

/// Heat left on the floor: a flat ellipse cooling through the fire ramp to soot.
/// JS defaults: fade 1, ry = max(2.5, rx * 0.12) (pass `None`).
pub fn scorch(p: &mut Painter, cx: f64, cy: f64, rx: f64, t0: f64, fade: f64, ry: Option<f64>) {
    let ry = ry.unwrap_or_else(|| js::max(2.5, rx * 0.12));
    if fade <= 0.0 {
        return;
    }
    let was = p.layer();
    p.on(Layer::Back);
    let fr = &*FIRE_RAMP;
    let mut y = cy.floor();
    while y <= cy + ry {
        let mut x = (cx - rx).floor();
        while x <= (cx + rx).ceil() {
            let dx = (x + 0.5 - cx) / rx;
            let dy = (y + 0.5 - cy) / ry;
            let d = (dx * dx + dy * dy).sqrt();
            if d <= 1.0 {
                let n = rand!(x, y, 41);
                let t = t0 * (1.25 - d) - n * 0.35;
                if t > 0.06 {
                    let c = fr[js::min(fr.len() as f64 - 1.0, ((1.0 - js::min(1.0, t)) * (fr.len() as f64 - 1.0)).floor()) as usize];
                    p.dot(x, y, c, fade);
                    if (js::i32(x) & 3) == 0 {
                        p.glow(x + 0.5, y, 6.0, c, 0.18 * t * fade);
                    }
                } else {
                    p.dot(x, y, if d < 0.5 { *SOOT } else { *SOOT2 }, (if d < 0.95 - n * 0.3 { 1.0 } else { 1.0 - d }) * fade);
                }
            }
            x += 1.0;
        }
        y += 1.0;
    }
    p.on(was);
}

/// A heat-ramp color for T (1 white-hot .. 0 cold), or 0 when it's cold.
pub fn heat(t: f64) -> u32 {
    let fr = &*FIRE_RAMP;
    if t > 0.06 {
        fr[js::min(fr.len() as f64 - 1.0, ((1.0 - js::min(1.0, t)) * (fr.len() as f64 - 1.0)).floor()) as usize]
    } else {
        0
    }
}

/// `flight()` options. JS defaults: g 0.45, drag 2.2, floor Infinity, bounce 0.45.
#[derive(Clone, Copy, Debug)]
pub struct FlightOpts {
    pub g: f64,
    pub drag: f64,
    pub floor: f64,
    pub bounce: f64,
}
impl Default for FlightOpts {
    fn default() -> Self {
        FlightOpts { g: 0.45, drag: 2.2, floor: f64::INFINITY, bounce: 0.45 }
    }
}
/// `{ floor: 0 }`
pub const FLOOR0: FlightOpts = FlightOpts { g: 0.45, drag: 2.2, floor: 0.0, bounce: 0.45 };

/// Where a spark launched at (x, y, vx, vy) is after `age` seconds. Returns [x, y, vx, vy].
pub fn flight(mut x: f64, mut y: f64, mut vx: f64, mut vy: f64, age: f64, o: &FlightOpts) -> [f64; 4] {
    let dt = 1.0 / 120.0;
    let mut s = 0.0;
    while s < age {
        let h = js::min(dt, age - s);
        vy += GRAVITY * o.g * h;
        vx -= vx * o.drag * h;
        vy -= vy * o.drag * h;
        let ny = y + vy * h;
        x += vx * h;
        if vy > 0.0 && y <= o.floor && ny >= o.floor {
            vy = -vy * o.bounce;
            vx *= 0.7;
            y = o.floor - 0.25;
        } else {
            y = ny;
        }
        s += dt;
    }
    [x, y, vx, vy]
}

/// A spark drawn the way the simulation draws one, for pure loops.
pub fn spark(p: &mut Painter, x: f64, y: f64, vx: f64, vy: f64, k: f64, s: &[u32]) {
    let was = p.layer();
    p.on(Layer::Front);
    let mut sp = js::hypot(vx, vy);
    if sp == 0.0 || sp.is_nan() {
        sp = 1.0;
    }
    let ux = vx / sp;
    let uy = vy / sp;
    let head = if k > 0.6 { s[0] } else if k > 0.3 { s[1] } else { s[2] };
    let len = js::min(9.0, 1.0 + sp * 0.022);
    p.line(x - ux * len, y - uy * len, x - ux * len * 0.4, y - uy * len * 0.4, if k > 0.5 { head } else { s[s.len() - 1] }, 1.0);
    p.line(x - ux * len * 0.45, y - uy * len * 0.45, x, y, head, 1.0);
    p.glow(x, y, 3.0, head, 0.45 * k);
    p.on(was);
}

/// A soft smoke puff at age u (0..1) of its life, for pure loops.
pub fn puff(p: &mut Painter, x: f64, y: f64, size: f64, u: f64, c: u32) {
    let k = 1.0 - u;
    let r = size * (0.65 + js::min(1.0, u * 2.5) * 0.45 + u * 0.4);
    let a = js::min(1.0, u * 12.0) * js::min(1.0, k * 2.4) * 0.58;
    if a <= 0.01 {
        return;
    }
    let was = p.layer();
    p.on(Layer::Front);
    let sr = &*SMOKE_RAMP;
    let col = mix(c, sr[js::min(sr.len() as f64 - 1.0, (u * sr.len() as f64).floor()) as usize], u);
    p.disc(x, y, r, col, a * 0.45);
    p.disc(x + r * 0.05, y + r * 0.06, r * 0.74, col, a * 0.62);
    if u < 0.5 {
        p.disc(x - r * 0.22, y - r * 0.3, r * 0.5, mix(col, hex("#ffffff"), 0.12), a * 0.4 * (1.0 - u * 2.0));
    }
    p.on(was);
}

/// A seeded generator for frame f of a loop. JS default salt 0.
pub fn frame_rng(seed: f64, f: f64, salt: f64) -> Rng {
    rng!(seed, salt, f)
}

// ---- reach: how far the drawing above goes, for each effect's `geometry`

/// The light a glow of radius `r` and strength `k` adds: `Painter::glow` stops where `k * f * f` falls to 0.004,
/// `1 - sqrt(0.004 / k)` of the way out.
pub fn glow_reach(x: f64, y: f64, r: f64, k: f64) -> Extent {
    if k <= 0.004 {
        return Extent::point(x, y);
    }
    bounds::reach(x, y, r * (1.0 - (0.004 / k).sqrt()))
}

/// How far a `zigzag` of chord length `l` can lie from its chord at each `u = i / (len - 1)`. Each level adds a
/// displacement of at most `l * jag` (shrinking by 0.52 per level, until the bolt has `2 + l / 3` points) to the
/// midpoint of two points it already has, which moves the bolt at `u` by that times a tent (1 at the new point, 0 at
/// the old ones). The tents of one level never overlap, so the sum of the levels' tents is the bound.
fn zigzag_devs(l: f64, jag: f64) -> Vec<f64> {
    let (mut off, mut n, mut offs) = (l * jag, 2.0, Vec::new());
    while n < 2.0 + l / 3.0 {
        offs.push(off);
        off *= 0.52;
        n = 2.0 * n - 1.0;
    }
    let m = 1usize << offs.len();
    (0..=m)
        .map(|i| {
            let u = i as f64 / m as f64;
            offs.iter().enumerate().map(|(k, o)| o * (1.0 - ((u * (2u64 << k) as f64) % 2.0 - 1.0).abs())).sum()
        })
        .collect()
}

/// The most of `devs` on `u0..=u1`.
fn slice_dev(devs: &[f64], u0: f64, u1: f64) -> f64 {
    let m = (devs.len() - 1) as f64;
    let (a, b) = ((u0 * m).floor() as usize, ((u1 * m).ceil() as usize).min(devs.len() - 1));
    devs[a..=b].iter().copied().fold(0.0, f64::max)
}

/// How far a bolt of `zigzag` and chord length `l` strays from its chord.
pub fn zigzag_dev(l: f64, jag: f64) -> f64 {
    slice_dev(&zigzag_devs(l, jag), 0.0, 1.0)
}

/// Slices a chord is cut in to follow how its straying varies along it.
const SLICES: usize = 16;

/// The farthest any point of a `zigzag` and its forks lies from its start: a point of the chord strays by `dev`, a
/// fork leaves it at `u` (and is at most 0.55 of what is left of the chord) and strays on its own.
fn zigzag_far(l: f64, jag: f64, forks: bool, depth: f64) -> f64 {
    let devs = zigzag_devs(l, jag);
    let mut far: f64 = 0.0;
    for j in 0..SLICES {
        let (u0, u1) = (j as f64 / SLICES as f64, (j + 1) as f64 / SLICES as f64);
        let mut m = u1 * l + slice_dev(&devs, u0, u1);
        if forks && depth < 2.0 {
            m += zigzag_far(0.55 * (1.0 - u0) * l, jag * 1.1, forks, depth + 1.0);
        }
        far = far.max(m);
    }
    far
}

/// The least and greatest of `cos` and `sin` over the angles `a` (`[from, to]`): at the ends or a quarter turn.
fn trig_range(a: [f64; 2]) -> ([f64; 2], [f64; 2]) {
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
fn times(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    let p = [a[0] * b[0], a[0] * b[1], a[1] * b[0], a[1] * b[1]];
    [p.iter().copied().fold(f64::MAX, f64::min), p.iter().copied().fold(f64::MIN, f64::max)]
}

/// The box the paths of a `zigzag` fall in from its start, when its chord is `l` long at any angle in `a`: each slice
/// of the chord grown by how far it strays there and, when it forks (`forks` is whether it can at all), by the forks
/// that leave from it.
pub fn zigzag_fan(a: [f64; 2], l: f64, jag: f64, forks: bool, depth: f64) -> Extent {
    let devs = zigzag_devs(l, jag);
    let (c, s) = trig_range(a);
    let mut e = Extent::ZERO;
    for j in 0..SLICES {
        let (u0, u1) = (j as f64 / SLICES as f64, (j + 1) as f64 / SLICES as f64);
        let mut m = slice_dev(&devs, u0, u1);
        if forks && depth < 2.0 {
            m += zigzag_far(0.55 * (1.0 - u0) * l, jag * 1.1, forks, depth + 1.0);
        }
        let d = [u0 * l, u1 * l];
        let (x, y) = (times(c, d), times(s, d));
        e = e.union(Extent::new(-x[0], -y[0], x[1], y[1]).grow(m));
    }
    e
}

/// The box of `zigzag(x0, y0, x1, y1, jag, forks, _, depth)`: each slice of the chord strays by `dev` either way, and
/// its forks (which leave forward, within a quarter turn of the chord) reach `far` from where they leave it in the
/// half plane ahead.
pub fn zigzag_reach(x0: f64, y0: f64, x1: f64, y1: f64, jag: f64, forks: bool, depth: f64) -> Extent {
    let l = js::hypot(x1 - x0, y1 - y0);
    let a = js::atan2(y1 - y0, x1 - x0);
    let (cx, sy) = trig_range([a - PI / 2.0, a + PI / 2.0]);
    let devs = zigzag_devs(l, jag);
    let at = |u: f64| [x0 + (x1 - x0) * u, y0 + (y1 - y0) * u];
    let mut e = Extent::point(x0, y0).union(Extent::point(x1, y1));
    for j in 0..SLICES {
        let (u0, u1) = (j as f64 / SLICES as f64, (j + 1) as f64 / SLICES as f64);
        let dev = slice_dev(&devs, u0, u1);
        let (p, q) = (at(u0), at(u1));
        e = e.union(Extent::new(-p[0].min(q[0]), -p[1].min(q[1]), p[0].max(q[0]), p[1].max(q[1])).grow(dev));
        if forks && depth < 2.0 {
            let far = zigzag_far(0.55 * (1.0 - u0) * l, jag * 1.1, forks, depth + 1.0);
            for c in [p, q] {
                e = e.union(Extent::new(-(c[0] + far * cx[0]), -(c[1] + far * sy[0]), c[0] + far * cx[1], c[1] + far * sy[1]).grow(dev));
            }
        }
    }
    e
}

/// The box of `bowed(x0, y0, x1, y1, bow, jag, forks)`: its middle sits `bow` off the chord and 2 px either side.
#[allow(clippy::too_many_arguments)]
pub fn bowed_reach(x0: f64, y0: f64, x1: f64, y1: f64, bow: f64, jag: f64, forks: bool) -> Extent {
    let l = js::hypot(x1 - x0, y1 - y0).max(1.0);
    let mx = (x0 + x1) / 2.0 - (y1 - y0) / l * bow;
    let my = (y0 + y1) / 2.0 + (x1 - x0) / l * bow;
    let mut e = Extent::point(x0, y0).union(Extent::point(x1, y1));
    for dx in [-2.0, 2.0] {
        e = e.union(zigzag_reach(x0, y0, mx + dx, my, jag, forks, 0.0)).union(zigzag_reach(mx + dx, my, x1, y1, jag, forks, 0.0));
    }
    e
}

/// How far `stroke` (scale `s`, glow strength `light`, thicker `core` radius or 0) paints from the bolt's points.
pub fn stroke_margin(s: f64, light: f64, core: f64) -> f64 {
    let glow = if light > 0.004 { 14.0 * s * (1.0 - (0.004 / light).sqrt()) } else { 0.0 };
    (2.1 * s).max(core).max(glow) + 1.0
}

/// How far `crackle` with glow strength `glow_k` paints from the bolt's points: the halo marks, or its glow.
pub fn crackle_margin(glow_k: f64) -> f64 {
    let glow = if glow_k > 0.004 { 9.0 * (1.0 - (0.004 / glow_k).sqrt()) } else { 0.0 };
    2.5f64.max(glow + 1.0)
}

/// How far `spark` (and a simulated spark) draws from its head: the line trails up to 9 behind it.
pub const SPARK_TRAIL: f64 = 10.0;

/// How far a puff of `size` reaches (its discs end at `1.5 size`, one sits 5% of a radius off).
pub fn puff_margin(size: f64) -> f64 {
    size * 1.5 * 1.05 + 0.5
}

/// The box `scorch(cx, 0, rx, ..)` paints: the ellipse (flat on the floor, `ry` at least 2.5) and its glows.
pub fn scorch_reach(cx: f64, rx: f64) -> Extent {
    let ry = js::max(2.5, rx * 0.12);
    Extent::new(rx + 1.0 - cx, 1.0, rx + 1.0 + cx, ry + 1.0).grow(6.0 * (1.0 - (0.004f64 / 0.225).sqrt()))
}

/// The box bodies fly in under `ax`, `ay` (px/s², each a range) and drag `kx`, `ky` (1/s), by the sim's Euler steps
/// (`bounds` keeps this to itself).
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

/// Embers (`P::EMBER`): drag 1.6, a rise of 10..50 and a sway of 45; a pixel and a glow of `3 + size`.
pub fn ember(f: &Fly, size: f64) -> Extent {
    drift(f, [-45.0, 45.0], [-50.0, -10.0], 1.6, 1.6).grow(3.0 + size + 0.5)
}

/// Where a `flight` launched anywhere in `f`'s start and speed ranges is within `f.life` seconds: free flight under
/// the options' gravity and drag, which a floor can only shorten (it stops it at the floor, a bounce loses speed).
pub fn flight_reach(f: &Fly, o: &FlightOpts) -> Extent {
    let e = drift(f, [0.0; 2], [GRAVITY * o.g; 2], o.drag, o.drag);
    let floor = js::max(f.y[1], o.floor);
    Extent::new(e.l, e.t, e.r, e.b.min(floor))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw() -> Vec<u32> {
        let mut f = create_frame(96, 96, -48, -48);
        let mut p = Painter::new(&mut f);
        let b = zigzag(&Rng::new(7.0), -30.0, -30.0, 30.0, 30.0, 6.0, 2.0, 1.0, 2.0);
        let c = [0x101010, 0x202020, 0x303030, 0x404040, 0x505050, 0x606060, 0x707070, 0xffffff];
        stroke(&mut p, &b, 1.0, &c, 1.0, &StrokeOpts::default());
        crackle(&mut p, &b, 1.0, &c, 0.5, 1.0);
        f.color
    }

    #[test]
    fn a_draw_after_an_interrupted_one_matches_a_fresh_thread() {
        let fresh = std::thread::spawn(draw).join().unwrap();
        GRID.with_borrow_mut(|g| {
            for (x, y) in [(0.0, 0.0), (5.0, -3.0), (-20.0, 12.0), (100.0, 100.0)] {
                g.mark(x, y, 4);
            }
        });
        assert_eq!(draw(), fresh);
    }
}
