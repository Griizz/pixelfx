//! Shared by the holy effects (port of `holy/_lib.js`): gold, green and ash ramps, the character's silhouette
//! and recolors, floor ovals, feathers of light (drawn, and simulated as they rock and sink) and plus signs.
//! The plus sign's lit and shaded bevel is adapted from Sprite Fusion's open-source heal
//! (https://www.spritefusion.com/pixel-art-vfx/heal), MIT License, Copyright (c) 2026 Hugo Duprez.

#![allow(dead_code)]

use pixelfx::core::bounds::{reach, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

/// Holy gold, dark to bright.
pub const GOLD: &[&str] = &["#3b1d2a", "#7a3a2c", "#c4652e", "#f0a040", "#ffd25e", "#fff0a0", "#fffbe0", "#ffffff"];
/// Healing green, warm.
pub const GREEN: &[&str] = &["#0e2a24", "#14472f", "#1d6e3a", "#2f9a45", "#5cc654", "#a0e46c", "#dcffb4", "#ffffff"];
/// Ash: the colour of the fallen, a cool grey-violet, dark to light.
pub const ASH: &[&str] = &["#16131c", "#26222f", "#3a3546", "#524c5e", "#6e6878", "#8c8796"];

// ---- the character

/// The actor's silhouette as local points: edge (its own rim pixels), out (the 1 px ring just outside it),
/// `at(x, y)` (inside?), top and bottom (y of the first row and one past the last).
pub struct Shape {
    pub x: f64,
    pub y: f64,
    pub edge: Vec<[f64; 2]>,
    pub out: Vec<[f64; 2]>,
    pub top: f64,
    pub bottom: f64,
    mask: std::sync::Arc<Mask>,
}
impl Shape {
    fn inside(&self, i: f64, j: f64) -> bool {
        let m = &*self.mask;
        i >= 0.0 && j >= 0.0 && i < m.w as f64 && j < m.h as f64 && m.data[j as usize * m.w + i as usize] > 0
    }
    /// Is the local point (x, y) inside the silhouette?
    pub fn at(&self, x: f64, y: f64) -> bool {
        self.inside(x.floor() - self.x, y.floor() - self.y)
    }
}

/// `shapeOf(A)` (JS caches it per mask; it is a pure function of the actor).
pub fn shape_of(a: &Actor) -> Shape {
    let mut s = Shape { x: a.x, y: a.y, edge: Vec::new(), out: Vec::new(), top: a.y, bottom: a.y + a.mask.h as f64, mask: a.mask.clone() };
    let (w, h) = (a.mask.w as i64, a.mask.h as i64);
    for j in -1..=h {
        for i in -1..=w {
            let (fi, fj) = (i as f64, j as f64);
            let nb = s.inside(fi - 1.0, fj) as u8 + s.inside(fi + 1.0, fj) as u8 + s.inside(fi, fj - 1.0) as u8 + s.inside(fi, fj + 1.0) as u8;
            if s.inside(fi, fj) {
                if nb < 4 {
                    s.edge.push([a.x + fi, a.y + fj]);
                }
            } else if nb != 0 {
                s.out.push([a.x + fi, a.y + fj]);
            }
        }
    }
    s
}

/// Draw the actor's own pixels recolored: `f(c, x, y)` gives the new color for its pixel c at (x, y), or 0 to
/// leave that pixel alone. a: alpha, or a function of (x, y). (JS default a = 1.)
pub fn recolor(p: &mut Painter, a_: &Actor, f: impl Fn(u32, f64, f64) -> u32, a: impl NumArg2) {
    let m = &*a_.mask;
    let Some(px) = a_.pixels.as_deref() else { return };
    for j in 0..m.h {
        for i in 0..m.w {
            let c = px[j * m.w + i];
            if c == 0 {
                continue;
            }
            let x = a_.x + i as f64;
            let y = a_.y + j as f64;
            let n = f(c, x, y);
            if n != 0 {
                p.dot(x, y, n, a.at(x, y));
            }
        }
    }
}

/// A color mapped onto a ramp by its brightness. (JS default lift = 0.)
pub fn tone_of(r: &[u32], c: u32, lift: f64) -> u32 {
    r[clamp(((luma(c) * 1.1 + lift) * r.len() as f64).floor(), 0.0, r.len() as f64 - 1.0) as usize]
}

// ---- floor and ovals

/// A 1 px oval: centre (cx, cy), radii rx, ry. c and a may be functions of the angle g round it (sin(g) > 0
/// is the near side). keep(g) picks the part to draw (None: all). (JS defaults a = 1, keep = null.)
#[allow(clippy::too_many_arguments)]
pub fn oval(p: &mut Painter, cx: f64, cy: f64, rx: f64, ry: f64, c: impl ColorArg1, a: impl NumArg1, keep: Option<&dyn Fn(f64) -> bool>) {
    if rx < 0.5 {
        return;
    }
    let n = (js::max(rx, ry) * TAU * 1.5).ceil() + 6.0;
    let mut j = 0.0;
    while j < n {
        let g = (j / n) * TAU;
        if keep.is_none_or(|k| k(g)) {
            p.dot(cx + js::cos(g) * rx, cy + js::sin(g) * ry, c.at(g), a.at(g));
        }
        j += 1.0;
    }
}
#[allow(non_snake_case)]
pub fn FAR(g: f64) -> bool {
    js::sin(g) < 0.0
}
#[allow(non_snake_case)]
pub fn NEAR(g: f64) -> bool {
    js::sin(g) >= 0.0
}

// ---- feathers

/// A feather of light from its quill at (x, y) pointing along ang, len px long; the trailing vane, wid px
/// wide, falls on side (1 or -1). R: a ramp, dark to bright (6+ steps). hot 0..1 whitens it.
/// JS defaults: a 1, side 1, hot 0, quill 0.02.
#[allow(clippy::too_many_arguments)]
pub fn feather(p: &mut Painter, x: f64, y: f64, ang: f64, len: f64, wid: f64, r: &[u32], a: f64, side: f64, hot: f64, quill: f64) {
    if len < 1.5 || a <= 0.02 {
        return;
    }
    let n = r.len();
    let ca = js::cos(ang);
    let sa = js::sin(ang);
    let x1 = x + ca * len;
    let y1 = y + sa * len;
    let pad = wid + 1.2;
    let h = hot > 0.5;
    let edge = if h { r[n - 3] } else { r[n - 5] };
    let lead = if h { WHITE } else { r[n - 2] };
    let b = if h { [WHITE, WHITE, r[n - 2]] } else { [r[n - 2], r[n - 3], r[n - 4]] };
    p.each(js::min(x, x1) - pad, js::min(y, y1) - pad, js::max(x, x1) + pad, js::max(y, y1) + pad, |p, px, py, sx, sy| {
        let dx = px - x;
        let dy = py - y;
        let u = (dx * ca + dy * sa) / len;
        if u < 0.0 || u > 1.05 {
            return;
        }
        let v = (-dx * sa + dy * ca) * side;
        let av = v.abs();
        let w = wid * clamp01((u - quill) / 0.22).sqrt() * js::max(0.0, 1.0 - js::pow(js::max(0.0, (u - 0.55) / 0.47), 2.0)).sqrt();
        let lim = if v < 0.0 { w * 0.42 } else { w };
        let fade = if u < 0.72 { 1.0 } else { 1.0 - (u - 0.72) * 1.6 };
        if av < 0.5 && u < 0.9 {
            return p.put(sx, sy, if u < 0.5 { WHITE } else { b[0] }, a);
        }
        if av > lim + 0.05 || w < 0.5 {
            return;
        }
        if lim - av < 1.0 {
            return if v > 0.0 { p.put(sx, sy, if u > 0.85 { b[2] } else { edge }, a * fade) } else { p.put(sx, sy, lead, a) };
        }
        if u < 0.72 {
            return p.put(sx, sy, if u < 0.38 { b[0] } else { b[1] }, a);
        }
        p.blend_px(sx, sy, b[2], a * fade);
    });
}

/// One loose feather.
#[derive(Clone, Copy, Debug)]
pub struct Feather {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub a: f64,
    pub len: f64,
    pub wid: f64,
    pub delay: f64,
    pub back: bool,
    pub side: f64,
    pub ph: f64,
    pub w: f64,
    pub amp: f64,
    pub sink: f64,
    pub va: f64,
    pub tilt: f64,
    pub life: f64,
    pub max: f64,
    pub age: f64,
    pub landed: bool,
}

/// `Feathers.add({...})`: what the caller sets; None takes the default (the rng still draws every random
/// default first, as JS does, whatever the caller overrides).
#[derive(Clone, Copy, Debug, Default)]
pub struct FeatherAdd {
    pub x: f64,
    pub y: f64,
    pub life: f64,
    pub vx: Option<f64>,
    pub vy: Option<f64>,
    pub a: Option<f64>,
    pub len: Option<f64>,
    pub wid: Option<f64>,
    pub delay: Option<f64>,
    pub back: Option<bool>,
    pub side: Option<f64>,
    pub ph: Option<f64>,
    pub w: Option<f64>,
    pub amp: Option<f64>,
    pub sink: Option<f64>,
    pub va: Option<f64>,
    pub tilt: Option<f64>,
}

/// Loose feathers that are thrown, brake hard, then rock like a pendulum as they sink; on the floor they lie
/// flat and fade. add(f); update(dt); draw(p, R, pass).
pub struct Feathers {
    pub r: Rng,
    pub floor: f64,
    pub list: Vec<Feather>,
}
impl Feathers {
    /// `new Feathers(rng, floor)` (pass `R.clone()` to share; JS default floor 0).
    pub fn new(r: Rng, floor: f64) -> Feathers {
        Feathers { r, floor, list: Vec::new() }
    }
    pub fn add(&mut self, f: FeatherAdd) {
        let r = &self.r;
        let side = r.sign();
        let ph = r.range(0.0, TAU);
        let w = r.range(FEATHER_W[0], FEATHER_W[1]);
        let amp = r.range(FEATHER_AMP[0], FEATHER_AMP[1]);
        let sink = r.range(FEATHER_SINK[0], FEATHER_SINK[1]);
        let va = r.range(-9.0, 9.0);
        let tilt = r.range(-0.35, 0.35);
        self.list.push(Feather {
            x: f.x,
            y: f.y,
            vx: f.vx.unwrap_or(0.0),
            vy: f.vy.unwrap_or(0.0),
            a: f.a.unwrap_or(0.0),
            len: f.len.unwrap_or(7.0),
            wid: f.wid.unwrap_or(2.0),
            delay: f.delay.unwrap_or(0.0),
            back: f.back.unwrap_or(false),
            side: f.side.unwrap_or(side),
            ph: f.ph.unwrap_or(ph),
            w: f.w.unwrap_or(w),
            amp: f.amp.unwrap_or(amp),
            sink: f.sink.unwrap_or(sink),
            va: f.va.unwrap_or(va),
            tilt: f.tilt.unwrap_or(tilt),
            life: f.life,
            max: f.life,
            age: 0.0,
            landed: false,
        });
    }
    pub fn count(&self) -> usize {
        self.list.len()
    }
    pub fn update(&mut self, dt: f64) {
        let mut i = self.list.len();
        while i > 0 {
            i -= 1;
            let f = &mut self.list[i];
            if f.delay > 0.0 {
                f.delay -= dt;
                continue;
            }
            f.life -= dt;
            if f.life <= 0.0 {
                self.list.remove(i);
                continue;
            }
            f.age += dt;
            if f.landed {
                f.a += (js::round(f.a / PI) * PI - f.a) * js::min(1.0, dt * 10.0);
                continue;
            }
            // the throw: drag kills it fast while it spins
            f.vx -= f.vx * FEATHER_DRAG * dt;
            f.vy -= f.vy * FEATHER_DRAG * dt;
            let s = smooth(0.1, 0.6, f.age);
            let ph = f.age * f.w + f.ph;
            let c = js::cos(ph);
            // the flutter: a swing across, a sink that's fastest through the bottom of each swing
            f.x += (f.vx + js::sin(ph) * f.amp * s * FLUTTER) * dt;
            f.y += (f.vy + f.sink * s * (c * c * 1.5 - 0.2)) * dt;
            // it lies along its swing, tipping up at each end
            let rest = js::round(f.a / PI) * PI + f.tilt + js::sin(ph) * 0.6;
            f.a += f.va * dt * (1.0 - s) + (rest - f.a) * js::min(1.0, dt * 5.0 * s);
            if f.y >= self.floor - 0.5 {
                f.y = self.floor - 0.5;
                f.landed = true;
                f.life = js::min(f.life, 0.6);
            }
        }
    }
    pub fn draw(&self, p: &mut Painter, r: &[u32], pass: Option<Pass>) {
        for f in &self.list {
            if f.delay > 0.0 {
                continue;
            }
            if let Some(l) = pass {
                if (if f.back { Pass::Back } else { Pass::Front }) != l {
                    continue;
                }
            }
            let k = f.life / f.max;
            let a = js::min_n(&[1.0, f.life / 0.45, f.age / 0.06]);
            let ca = js::cos(f.a);
            let sa = js::sin(f.a);
            feather(p, f.x - (ca * f.len) / 2.0, f.y - (sa * f.len) / 2.0, f.a, f.len, f.wid, r, a, f.side, if f.age < 0.06 { 1.0 } else { 0.0 }, 0.2);
            p.glow(f.x, f.y, 4.0 + f.len * 0.5, r[r.len() - 3], 0.22 * a * (0.4 + 0.6 * k));
        }
    }
}

// ---- plus signs

/// A plus sign of light centred on (x, y): arm length L (1..4) and thickness th (1 or 3). R: a ramp, dark to
/// bright. JS defaults: a 1, glint false.
#[allow(clippy::too_many_arguments)]
pub fn plus(p: &mut Painter, x: f64, y: f64, l: f64, th: f64, r: &[u32], a: f64, glint: bool) {
    let n = r.len();
    let bx = js::round(x);
    let by = js::round(y);
    let w = if th > 1.0 { 1.0 } else { 0.0 };
    let ins = |i: f64, j: f64| (i.abs() <= w && j.abs() <= l) || (j.abs() <= w && i.abs() <= l);
    let mut j = -l - 1.0;
    while j <= l + 1.0 {
        let mut i = -l - 1.0;
        while i <= l + 1.0 {
            if !ins(i, j) {
                if w != 0.0 && (ins(i - 1.0, j) || ins(i + 1.0, j) || ins(i, j - 1.0) || ins(i, j + 1.0)) {
                    p.dot(bx + i, by + j, r[n.saturating_sub(6)], a * 0.9);
                }
                i += 1.0;
                continue;
            }
            let mut c = if w == 0.0 {
                if i == 0.0 && j == 0.0 {
                    WHITE
                } else if i.abs() + j.abs() >= l {
                    r[n - 3]
                } else {
                    r[n - 2]
                }
            } else if i == 0.0 && j == 0.0 {
                WHITE
            } else if i == 0.0 || j == 0.0 {
                if i.abs() + j.abs() < l {
                    r[n - 2]
                } else {
                    r[n - 3]
                }
            } else if i < 0.0 || j < 0.0 {
                r[n - 3]
            } else {
                r[n - 5]
            };
            if glint && ((i == 0.0 && j == -l) || (i == -l && j == 0.0)) {
                c = WHITE;
            }
            p.dot(bx + i, by + j, c, a);
            i += 1.0;
        }
        j += 1.0;
    }
}

// ---- geometry: how far the holy effects reach from their origin. The generic bounds live in `pixelfx::core::bounds`.

/// A thrown feather brakes at `FEATHER_DRAG`, rocks across at `FLUTTER` of its swing `amp` and sinks.
pub const FEATHER_DRAG: f64 = 3.4;
pub const FLUTTER: f64 = 0.9;
/// The rocking rate, swing and sink a feather draws when the caller sets none.
pub const FEATHER_W: [f64; 2] = [3.2, 4.6];
pub const FEATHER_AMP: [f64; 2] = [6.0, 11.0];
pub const FEATHER_SINK: [f64; 2] = [14.0, 24.0];

/// The box of an actor's mask with a cell of outline round it.
pub fn actor_box(a: &Actor) -> Extent {
    Extent::new(1.0 - a.x, 1.0 - a.y, a.x + a.w + 1.0, a.y + a.h + 1.0)
}

/// The cells a sparkle of `arm` reaches: its glow of `4 + 2 round(arm)`.
pub fn sparkle_reach(x: f64, y: f64, arm: f64) -> Extent {
    reach(x, y, 4.0 + 2.0 * js::round(arm))
}

/// The box a body flies in under `ax`, `ay` (px/s², each a range) and drag `kx`, `ky` (1/s): `sim_span` axis by axis,
/// the start ranges of `f` added. Generic (`bounds` keeps its own copy private).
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

/// Embers (`P::EMBER`) of `size`: drag 1.6, a rise of 10 to 50 and a sway of 45, a glow of `3 + size`.
pub fn ember(f: &Fly, size: f64) -> Extent {
    drift(f, [-45.0, 45.0], [-50.0, -10.0], 1.6, 1.6).grow(3.0 + size + 0.5)
}

/// A streak (`P::STREAK`) that runs from (`x0`, `y0`) to (`x1`, `y1`): its trail is up to 7 long, its glow 4.
pub fn streak(x0: f64, y0: f64, x1: f64, y1: f64) -> Extent {
    reach(x0, y0, 7.5).union(reach(x1, y1, 7.5))
}

/// Where the centre of a loose feather (`Feathers`) goes when thrown as `f` says, with a sink in `sink` and a swing in
/// `amp`: the throw brakes at `FEATHER_DRAG` while the rocking and the sink add up in step with it. The rocking
/// phase and rate are scanned and the box is the one the whole path stays in, a pixel more.
pub fn feather_path(f: &Fly, sink: [f64; 2], amp: [f64; 2]) -> Extent {
    const DT: f64 = 0.004;
    let steps = (f.life / DT) as usize;
    let carry: Vec<f64> = (1..=steps).map(|n| (1.0 - js::exp(-FEATHER_DRAG * n as f64 * DT)) / FEATHER_DRAG).collect();
    let mut m = [0.0f64; 4];
    for wi in 0..=8 {
        let w = FEATHER_W[0] + (FEATHER_W[1] - FEATHER_W[0]) * wi as f64 / 8.0;
        for pi in 0..32 {
            let ph0 = TAU * pi as f64 / 32.0;
            let (mut swing, mut fall) = (0.0, 0.0);
            for (n, lv) in carry.iter().enumerate() {
                let age = (n + 1) as f64 * DT;
                let (s, ph) = (smooth(0.1, 0.6, age), age * w + ph0);
                let c = js::cos(ph);
                swing += js::sin(ph) * s * FLUTTER * DT;
                fall += s * (c * c * 1.5 - 0.2) * DT;
                for v in f.vx {
                    for a in amp {
                        let x = v * lv + a * swing;
                        m[0] = m[0].min(x);
                        m[1] = m[1].max(x);
                    }
                }
                for v in f.vy {
                    for k in sink {
                        let y = v * lv + k * fall;
                        m[2] = m[2].min(y);
                        m[3] = m[3].max(y);
                    }
                }
            }
        }
    }
    Extent::new(-(f.x[0] + m[0]) + 1.0, -(f.y[0] + m[2]) + 1.0, f.x[1] + m[1] + 1.0, f.y[1] + m[3] + 1.0)
}

/// A loose feather of length `len` over its path: its glow of `4 + len / 2` is wider than the vane.
pub fn loose_feather(f: &Fly, sink: [f64; 2], amp: [f64; 2], len: f64) -> Extent {
    feather_path(f, sink, amp).grow(4.0 + len / 2.0 + 0.5)
}

/// What `a` reaches when every point of it is the start of `b`.
pub fn plus_box(a: Extent, b: Extent) -> Extent {
    Extent::new(a.l + b.l, a.t + b.t, a.r + b.r, a.b + b.b)
}

/// How far the least and greatest `ease::out_back_s(_, s)` overshoots 1.
pub fn back_peak(s: f64) -> f64 {
    1.0 + 4.0 * s * s * s / (27.0 * (s + 1.0) * (s + 1.0))
}

/// How far a `bolt` of `jag` and `depth` from a chord `l` long strays from it: each level shifts its new points by
/// at most `jag` of the segment it halves, and a segment is at most `hypot(1/2, jag)` of the one before.
pub fn bolt_dev(l: f64, jag: f64, depth: f64) -> f64 {
    let q = js::hypot(0.5, jag);
    (0..depth as usize).map(|k| jag * l * js::pow(q, k as f64)).sum()
}
