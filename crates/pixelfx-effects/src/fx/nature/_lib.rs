//! Shared by the nature effects (port of `nature/_lib.js`): faceted stones that tumble and break, the stone
//! spike they break from, leaves, droplets, bubbles and gas. The gas (puffs that drift off their push, rise,
//! swell and thin, a lit cap) is adapted from Sprite Fusion's open-source poison
//! (https://www.spritefusion.com/pixel-art-vfx/poison), MIT License, Copyright (c) 2026 Hugo Duprez.

#![allow(dead_code)]
#![allow(clippy::too_many_arguments)]

use pixelfx::core::bounds::glow_reach;
use pixelfx::core::js;
use pixelfx::core::*;

/// How far a stone's corners are from its centre, in units of its size.
pub const STONE_R: [f64; 2] = [0.72, 1.12];

/// How far a stone of size `s` reaches from its centre in `reach` terms (a cell past its corners).
pub fn rock_r(s: f64) -> f64 {
    STONE_R[1] * s + 1.0
}

/// Corners of an irregular stone, unit size, in angular order. JS default n = R.int(5, 7) (pass None).
pub fn stone_shape(r: &Rng, n: Option<f64>) -> Vec<[f64; 2]> {
    let n = match n {
        Some(n) => n,
        None => r.int(5.0, 7.0),
    };
    let mut pts = Vec::new();
    let a0 = r.range(0.0, TAU);
    let squash = r.range(0.7, 1.0);
    let mut i = 0.0;
    while i < n {
        let a = a0 + ((i + r.range(-0.28, 0.28)) * TAU) / n;
        let rr = r.range(STONE_R[0], STONE_R[1]);
        pts.push([js::cos(a) * rr, js::sin(a) * rr * squash]);
        i += 1.0;
    }
    pts
}

const LX: f64 = -0.6;
const LY: f64 = -0.8;
fn in_poly(v: &[[f64; 2]], x: f64, y: f64) -> bool {
    let mut inside = false;
    let mut j = v.len() - 1;
    for i in 0..v.len() {
        let [xi, yi] = v[i];
        let [xj, yj] = v[j];
        if (yi > y) != (yj > y) && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}
const ROWS: f64 = 400.0;

/// A faceted stone at (x, y): corners pts scaled by s and turned by a. S: stone ramp, dark to bright.
/// JS defaults: alpha = 1, white = false.
pub fn draw_rock(p: &mut Painter, x: f64, y: f64, s: f64, a: f64, pts: &[[f64; 2]], st: &[u32], alpha: f64, white: bool) {
    let n = st.len();
    let top = n - 2;
    let ca = js::cos(a);
    let sa = js::sin(a);
    if s < 1.4 {
        p.dot(x, y, st[top - 1], alpha);
        p.dot(x + 1.0, y, st[top - 3], alpha);
        return;
    }
    let v: Vec<[f64; 2]> = pts.iter().map(|&[u, w]| [(u * ca - w * sa) * s, (u * sa + w * ca) * s]).collect();
    let ang: Vec<f64> = v.iter().map(|&[vx, vy]| js::atan2(vy, vx)).collect();
    // each facet's light: its edge's outward normal against the light
    let lit: Vec<f64> = v
        .iter()
        .enumerate()
        .map(|(i, &[ax, ay])| {
            let [bx, by] = v[(i + 1) % v.len()];
            let ex = bx - ax;
            let ey = by - ay;
            let l = js::hypot(ex, ey);
            let l = if l != 0.0 && !l.is_nan() { l } else { 1.0 };
            let mut nx = ey / l;
            let mut ny = -ex / l;
            if nx * (ax + bx) + ny * (ay + by) < 0.0 {
                nx = -nx;
                ny = -ny;
            }
            nx * LX + ny * LY
        })
        .collect();
    let x0 = x.floor() - (s * 1.25).ceil() - 1.0;
    let y0 = y.floor() - (s * 1.25).ceil() - 1.0;
    let nn = js::min(62.0, 2.0 * (s * 1.25).ceil() + 3.0);
    let nu = nn as usize;
    let mut mask = [0u8; 64 * 64];
    let mut face = [0usize; 64 * 64];
    for j in 0..nu {
        for i in 0..nu {
            let dx = x0 + i as f64 + 0.5 - x;
            let dy = y0 + j as f64 + 0.5 - y;
            let k = j * 64 + i;
            mask[k] = if in_poly(&v, dx, dy) { 1 } else { 0 };
            if mask[k] == 0 {
                continue;
            }
            let g = js::atan2(dy, dx);
            let mut f = 0;
            for q in 0..ang.len() {
                let a0 = ang[q];
                let a1 = ang[(q + 1) % ang.len()];
                let mut d = (g - a0) % TAU;
                let mut span = (a1 - a0) % TAU;
                if d < 0.0 {
                    d += TAU;
                }
                if span < 0.0 {
                    span += TAU;
                }
                if d <= span {
                    f = q;
                    break;
                }
            }
            face[k] = f;
        }
    }
    let at = |i: i64, j: i64| i >= 0 && j >= 0 && (i as f64) < nn && (j as f64) < nn && mask[(j * 64 + i) as usize] == 1;
    let ni = nu as i64;
    for j in -1..=ni {
        for i in -1..=ni {
            let xx = x0 + i as f64;
            let yy = y0 + j as f64;
            if !at(i, j) {
                if at(i - 1, j) || at(i + 1, j) || at(i, j - 1) || at(i, j + 1) {
                    p.dot(xx, yy, st[0], alpha);
                }
                continue;
            }
            if white {
                p.dot(xx, yy, WHITE, alpha);
                continue;
            }
            let l = lit[face[(j * 64 + i) as usize]];
            let edge = !at(i - 1, j) || !at(i + 1, j) || !at(i, j - 1) || !at(i, j + 1);
            let mut c = if l > 0.55 {
                st[top]
            } else if l > 0.15 {
                st[top - 1]
            } else if l > -0.3 {
                st[top - 2]
            } else {
                st[top - 3]
            };
            if edge {
                c = if l > 0.3 {
                    st[top + 1]
                } else if l < -0.2 {
                    st[js::max(1.0, top as f64 - 4.0) as usize]
                } else {
                    c
                };
            }
            p.dot(xx, yy, c, alpha);
        }
    }
}

/// A notch chipped out of a spike's edge: `{ u, side, d }`.
#[derive(Clone, Copy, Debug)]
pub struct Notch {
    pub u: f64,
    pub side: f64,
    pub d: f64,
}

/// The random look of one spike (`spikeLook(R)`): `{ notches, strata, slope, seed }`.
#[derive(Clone, Debug)]
pub struct SpikeLook {
    pub notches: Vec<Notch>,
    pub strata: Vec<f64>,
    pub slope: f64,
    pub seed: f64,
}

/// `drawSpike` opts: `{ a = 1, white, glint = -1, clip = 1, half = 0, floor = Infinity, cracks, crack, heat = 0, glowRamp }`.
pub struct SpikeOpts<'a> {
    pub a: f64,
    pub white: bool,
    pub glint: f64,
    pub clip: f64,
    pub half: f64,
    pub floor: f64,
    pub cracks: Option<&'a [Vec<[f64; 2]>]>,
    /// `opts.crack` (undefined → NaN: no cracks drawn)
    pub crack: f64,
    pub heat: f64,
    pub glow_ramp: Option<&'a [u32]>,
}
impl Default for SpikeOpts<'_> {
    fn default() -> Self {
        SpikeOpts { a: 1.0, white: false, glint: -1.0, clip: 1.0, half: 0.0, floor: f64::INFINITY, cracks: None, crack: f64::NAN, heat: 0.0, glow_ramp: None }
    }
}

/// A faceted stone spike standing on (x, base): h tall, w wide at the base, its tip `lean` px over.
pub fn draw_spike(p: &mut Painter, x: f64, base: f64, h: f64, w: f64, lean: f64, sp: &SpikeLook, st: &[u32], opts: &SpikeOpts) {
    if h < 1.5 {
        return;
    }
    let (a, white, glint, clip, floor_y) = (opts.a, opts.white, opts.glint, opts.clip, opts.floor);
    let hw = |u: f64, side: f64| -> f64 {
        let mut v = (w / 2.0) * js::pow(js::max(0.0, 1.0 - u), 0.85) + 0.3;
        for n in &sp.notches {
            if n.side == side && u > n.u && u < n.u + 0.07 {
                v -= n.d * (1.0 - u * 0.5);
            }
        }
        js::max(0.0, v)
    };
    let half = opts.half;
    let y0 = (base - h).floor() - 2.0;
    let nr = js::min(ROWS, base.ceil() - y0 + 2.0);
    let nru = if nr > 0.0 { nr as usize } else { 0 };
    // each row's edges, once (JS Float32Arrays)
    let mut rl = vec![0f32; nru];
    let mut rr = vec![0f32; nru];
    let mut ru = vec![0f32; nru];
    for k in 0..nru {
        let u = (base - (y0 + k as f64 + 0.5)) / h;
        ru[k] = u as f32;
        if u < 0.0 || u > 1.0 || y0 + k as f64 + 0.5 > floor_y {
            rl[k] = f32::INFINITY;
            rr[k] = f32::NEG_INFINITY;
        } else {
            rl[k] = (x + lean * u - hw(u, -1.0)) as f32;
            rr[k] = (x + lean * u + hw(u, 1.0)) as f32;
        }
    }
    let inside = |px: f64, py: f64| -> bool {
        let k = py - y0;
        let fx = px + 0.5;
        if k < 0.0 || k >= nr {
            return false;
        }
        let ki = k as usize;
        let (l, r) = (rl[ki] as f64, rr[ki] as f64);
        if fx < l || fx > r {
            return false;
        }
        if clip < 1.0 && ru[ki] as f64 > clip + (rand!(px, 77) - 0.5) * 0.07 {
            return false;
        }
        if half == 0.0 || half.is_nan() {
            return true;
        }
        let q = ((fx - l) / js::max(0.5, r - l)) * 2.0 - 1.0;
        if half < 0.0 {
            q < -0.18
        } else {
            q >= -0.18
        }
    };
    let x0 = (x - w / 2.0 - lean.abs() - 2.0).floor();
    let x1 = (x + w / 2.0 + lean.abs() + 2.0).ceil();
    let mut py = (base - h).floor() - 1.0;
    while py < base.ceil() {
        let mut px = x0;
        while px <= x1 {
            if !inside(px, py) {
                if py + 0.5 <= floor_y && (inside(px - 1.0, py) || inside(px + 1.0, py) || inside(px, py + 1.0) || (inside(px, py - 1.0) && py < base - 1.0)) {
                    p.dot(px, py, st[0], a);
                }
                px += 1.0;
                continue;
            }
            if white {
                p.dot(px, py, WHITE, a);
                px += 1.0;
                continue;
            }
            let k0 = (py - y0) as usize;
            let u = ru[k0] as f64;
            let c = x + lean * u;
            let l = rl[k0] as f64;
            let r = rr[k0] as f64;
            let fx = px + 0.5;
            // which stratum this row sits in: facets jog sideways at each bedding plane, like stacked rock
            let mut band = 0.0;
            let mut stb = false;
            for s in &sp.strata {
                let d = u * h - s * h - sp.slope * (fx - c);
                if d > 0.0 {
                    band += 1.0;
                }
                if d.abs() < 0.5 {
                    stb = true;
                }
            }
            let jog = (rand!(band, sp.seed) - 0.5) * 0.3;
            let q = ((fx - l) / js::max(0.5, r - l)) * 2.0 - 1.0;
            let qr = -0.18 + jog;
            let mut i: f64 = if u > 0.93 {
                if q < qr + 0.3 {
                    7.0
                } else {
                    5.0
                }
            } else if (q - qr).abs() < js::max(0.09, 0.55 / js::max(1.0, r - l)) {
                7.0
            } else if q < qr {
                if fx - l < 1.0 {
                    7.0
                } else if q < -0.5 + jog {
                    6.0
                } else {
                    5.0
                }
            } else if r - fx < 1.0 {
                3.0
            } else if q < 0.38 + jog {
                4.0
            } else {
                2.0
            };
            if stb && i < 7.0 {
                i -= 1.0;
            }
            let fleck = rand!(px * 7.0 + 3.0, py * 13.0 + 5.0);
            if fleck < 0.035 {
                i = if q < qr { 7.0 } else { i - 1.0 };
            } else if fleck > 0.965 {
                i -= 1.0;
            }
            if glint >= 0.0 && q < qr + 0.1 {
                let g = (u - glint).abs();
                if g < 0.035 {
                    i = 8.0;
                } else if g < 0.07 {
                    i = js::max(i, 7.0);
                }
            }
            p.dot(px, py, if i >= 8.0 { WHITE } else { st[clamp(i, 0.0, st.len() as f64 - 1.0) as usize] }, a);
            px += 1.0;
        }
        py += 1.0;
    }
    // cracks spreading over it, a lit lip on one side of each
    if let Some(cracks) = opts.cracks {
        if opts.crack > 0.0 {
            for path in cracks {
                let m = js::max(1.0, (path.len() as f64 * opts.crack).floor());
                let mut k = 1usize;
                while (k as f64) < m {
                    let [u0, v0] = path[k - 1];
                    let [u1, v1] = path[k];
                    let pt = |u: f64, v: f64| [x + lean * u + v * hw(u, if v < 0.0 { -1.0 } else { 1.0 }), base - u * h];
                    let [ax, ay] = pt(u0, v0);
                    let [bx, by] = pt(u1, v1);
                    if u1 > clip {
                        break;
                    }
                    if !inside(ax.floor(), ay.floor()) || !inside(bx.floor(), by.floor()) {
                        k += 1;
                        continue;
                    }
                    let hot = opts.heat;
                    match opts.glow_ramp {
                        Some(gl) if hot > 0.05 => {
                            // a seam of light inside the crack, a dark lip below it
                            p.line(ax + 1.0, ay, bx + 1.0, by, st[0], a);
                            p.line(ax, ay, bx, by, if hot > 0.7 { gl[4] } else if hot > 0.4 { gl[3] } else if hot > 0.2 { gl[2] } else { gl[1] }, a);
                            if k.is_multiple_of(2) {
                                p.glow(bx, by, SPIKE_CRACK_GLOW[0], gl[2], SPIKE_CRACK_GLOW[1] * hot);
                            }
                        }
                        _ => {
                            p.line(ax, ay, bx, by, st[0], a);
                            p.dot(bx + 1.0, by - 1.0, st[6], a * 0.7);
                        }
                    }
                    k += 1;
                }
            }
        }
    }
}

/// The random look of one spike: notches on its edges, strata across it.
pub fn spike_look(r: &Rng) -> SpikeLook {
    let mut notches = Vec::new();
    let mut strata = Vec::new();
    let n = r.int(3.0, 5.0);
    let mut i = 0.0;
    while i < n {
        let u = r.range(0.1, 0.8);
        let side = r.sign();
        let d = r.range(0.8, 1.8);
        notches.push(Notch { u, side, d });
        i += 1.0;
    }
    let n = r.int(2.0, 4.0);
    let mut i = 0.0;
    while i < n {
        strata.push(r.range(0.12, 0.8));
        i += 1.0;
    }
    let slope = r.range(-0.25, 0.25);
    let seed = r.int(1.0, 9999.0);
    SpikeLook { notches, strata, slope, seed }
}

/// A crack that branches up a spike: points [u (height 0..1), v (-1 left edge..1 right edge)].
pub fn spike_crack(r: &Rng, u0: f64, v0: f64, dir: f64) -> Vec<[f64; 2]> {
    let mut pts = vec![[u0, v0]];
    let mut u = u0;
    let mut v = v0;
    for _ in 0..9 {
        u += r.range(0.03, 0.08);
        v += dir * r.range(0.05, 0.28) + r.range(-0.12, 0.12);
        if u > 0.95 || v.abs() > 1.0 {
            break;
        }
        pts.push([u, v]);
    }
    pts
}

/// How far a floor crack steps along each time.
pub const FLOOR_STEP: [f64; 2] = [2.0, 5.0];
pub const FLOOR_DEPTH: f64 = 2.0;

/// A lit crack in a spike: the radius and strength of the glow at each of its joints.
pub const SPIKE_CRACK_GLOW: [f64; 2] = [7.0, 0.35];

/// A jagged floor crack from x = 0 out to side * len: points [x, y], y 0..3 into the floor.
pub fn floor_crack(r: &Rng, side: f64, len: f64) -> Vec<[f64; 2]> {
    let mut pts = vec![[0.0, 0.0]];
    let mut x: f64 = 0.0;
    while x.abs() < len {
        x += side * r.range(FLOOR_STEP[0], FLOOR_STEP[1]);
        pts.push([x, r.int(0.0, FLOOR_DEPTH)]);
    }
    pts
}

/// A leaf len px long and wid px across at its widest, centered on (x, y), turned by ang and flipping about
/// its midrib by fl. pal: [dark, shade, body, light]. JS default alpha = 1.
pub fn draw_leaf(p: &mut Painter, x: f64, y: f64, len: f64, wid: f64, ang: f64, fl: f64, pal: &[u32], alpha: f64) {
    let ca = js::cos(ang);
    let sa = js::sin(ang);
    let sq = js::cos(fl);
    let w = js::max(0.55, sq.abs() * wid);
    let under = sq < 0.0;
    let r = (len / 2.0 + 2.0).ceil();
    let xx = js::round(x);
    let yy = js::round(y);
    let inside = |i: f64, j: f64| -> u8 {
        let u = (i + 0.5) * ca + (j + 0.5) * sa + len / 2.0;
        let v = -(i + 0.5) * sa + (j + 0.5) * ca;
        if u < 0.0 || u > len {
            return 0;
        }
        let half = w * js::pow(js::sin((PI * u) / len), 0.75);
        if v.abs() <= half {
            if v < 0.0 {
                1
            } else {
                2
            }
        } else {
            0
        }
    };
    let mut j = -r;
    while j <= r {
        let mut i = -r;
        while i <= r {
            let s = inside(i, j);
            if s == 0 {
                if inside(i - 1.0, j) != 0 || inside(i + 1.0, j) != 0 || inside(i, j - 1.0) != 0 || inside(i, j + 1.0) != 0 {
                    p.dot(xx + i, yy + j, pal[0], alpha);
                }
                i += 1.0;
                continue;
            }
            let u = (i + 0.5) * ca + (j + 0.5) * sa + len / 2.0;
            let v = -(i + 0.5) * sa + (j + 0.5) * ca;
            let rib = v.abs() < 0.5 && u > len * 0.12 && u < len * 0.88 && w > 1.2;
            p.dot(xx + i, yy + j, if rib { pal[1] } else if (s == 1) != under { pal[3] } else { pal[2] }, alpha);
            i += 1.0;
        }
        j += 1.0;
    }
    // the stem trails off the base
    p.dot(xx - ca * (len / 2.0 + 1.0), yy - sa * (len / 2.0 + 1.0), pal[1], alpha);
}

/// How far `draw_leaf` of length `len` reaches from its centre, in any direction.
pub fn leaf_reach(len: f64) -> f64 {
    (len / 2.0 + 2.0).ceil() + 1.0
}

/// One droplet: `{ x, y, vx, vy, s, delay }`.
#[derive(Clone, Copy, Debug)]
pub struct Drop {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub s: f64,
    pub delay: f64,
}

/// Droplets of liquid: arc under gravity with a little drag, land on the floor (on_land(d, y) in update).
pub struct Drops {
    pub list: Vec<Drop>,
    pub ground: Box<dyn Fn(f64) -> f64 + Send>,
}

impl Drops {
    /// `new Drops(ground = () => 0)`
    pub fn new(ground: Option<Box<dyn Fn(f64) -> f64 + Send>>) -> Drops {
        Drops { list: Vec::new(), ground: ground.unwrap_or_else(|| Box::new(|_| 0.0)) }
    }
    /// `add(x, y, vx, vy, s = 1, delay = 0)`
    pub fn add(&mut self, x: f64, y: f64, vx: f64, vy: f64, s: f64, delay: f64) {
        self.list.push(Drop { x, y, vx, vy, s, delay });
    }
    pub fn update(&mut self, dt: f64, mut on_land: impl FnMut(&Drop, f64)) {
        let mut i = self.list.len();
        while i > 0 {
            i -= 1;
            let d = &mut self.list[i];
            if d.delay > 0.0 {
                d.delay -= dt;
                continue;
            }
            let drag = 0.6 / d.s;
            let py = d.y;
            d.vy += GRAVITY * dt;
            d.vx -= d.vx * drag * dt;
            d.vy -= d.vy * drag * 0.5 * dt;
            d.x += d.vx * dt;
            d.y += d.vy * dt;
            let g = (self.ground)(d.x);
            if d.vy > 0.0 && py <= g && d.y >= g {
                let dd = *d;
                on_land(&dd, g);
                self.list.remove(i);
            }
        }
    }
    /// C: the liquid's ramp, dark to bright (5+ steps).
    pub fn draw(&self, p: &mut Painter, c: &[u32]) {
        let n = c.len();
        for d in &self.list {
            if d.delay > 0.0 {
                continue;
            }
            let sp = js::hypot(d.vx, d.vy);
            let sp = if sp != 0.0 && !sp.is_nan() { sp } else { 1.0 };
            let ux = d.vx / sp;
            let uy = d.vy / sp;
            let len = js::min(5.0, 0.5 + sp * 0.012);
            p.line(d.x - ux * len, d.y - uy * len, d.x - ux, d.y - uy, c[n - 4], 1.0);
            p.px(d.x, d.y, c[n - 1]);
            if d.s > 1.0 {
                p.px(d.x - ux, d.y - uy, c[n - 2]);
                p.px(d.x + 1.0, d.y, c[n - 3]);
            }
            p.glow(d.x, d.y, 3.0 + d.s * 1.5, c[n - 2], 0.3);
        }
    }
}

/// How far a drawn drop reaches from its centre: the glow of a size-2 drop (3 + 1.5 s, strength 0.3) or its
/// 5-cell streak, whichever is more.
pub const DROP_R: f64 = 6.5;

/// The launches `[vx, vy]` of bodies that leave at an angle in `a` and a speed in `v`: the angles scanned at the
/// ends and the middle of the speeds.
pub fn polar_launches(a: [f64; 2], v: [f64; 2]) -> Vec<[f64; 2]> {
    const STEPS: usize = 48;
    let mut out = Vec::new();
    for i in 0..=STEPS {
        let g = a[0] + (a[1] - a[0]) * i as f64 / STEPS as f64;
        for s in [v[0], (v[0] + v[1]) / 2.0, v[1]] {
            out.push([js::cos(g) * s, js::sin(g) * s]);
        }
    }
    out
}

/// The launches `[vx, vy]` over a box of speeds (`[lo, hi]` each): a 5 by 5 grid.
pub fn grid_launches(vx: [f64; 2], vy: [f64; 2]) -> Vec<[f64; 2]> {
    let at = |r: [f64; 2], i: usize| r[0] + (r[1] - r[0]) * i as f64 / 4.0;
    (0..5).flat_map(|i| (0..5).map(move |j| (i, j))).map(|(i, j)| [at(vx, i), at(vy, j)]).collect()
}

/// Where `Drops` fly: each launch of `launches` from each corner of the start box (`x` and `y`, each `[lo, hi]`), at
/// each of `sizes`, stepped at the sim's finest step until it lands on a floor at `floor`; the cells they and
/// their glow cover.
pub fn drops_reach(x: [f64; 2], y: [f64; 2], launches: &[[f64; 2]], sizes: &[f64], floor: f64) -> Extent {
    let mut ds = Drops::new(Some(Box::new(move |_| floor)));
    for sx in x {
        for sy in y {
            for &[vx, vy] in launches {
                for &s in sizes {
                    ds.add(sx, sy, vx, vy, s, 0.0);
                }
            }
        }
    }
    let mut seen = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    let mut see = |x: f64, y: f64| seen = [seen[0].min(x), seen[1].min(y), seen[2].max(x), seen[3].max(y)];
    for d in &ds.list {
        see(d.x, d.y);
    }
    for _ in 0..4096 {
        if ds.list.is_empty() {
            break;
        }
        ds.update(SIM_STEP, |d, _| see(d.x, d.y));
        for d in &ds.list {
            see(d.x, d.y);
        }
    }
    Extent::new(-seen[0], -seen[1], seen[2], seen[3]).grow(DROP_R)
}

/// A puff of gas: a darker belly hanging low, a body, a denser core, a lit cap up and to the left (hi: a rim).
/// JS default hi = 0.
pub fn gas_puff(p: &mut Painter, x: f64, y: f64, r: f64, a: f64, belly: u32, body: u32, cap: u32, hi: u32) {
    if a < 0.02 || r < 0.6 {
        return;
    }
    p.disc(x + r * GAS_BELLY[0], y + r * GAS_BELLY[1], r * GAS_BELLY[2], belly, a * 0.55);
    p.disc(x, y, r, body, a * 0.45);
    p.disc(x + r * 0.03, y - r * 0.02, r * 0.76, body, a * 0.5);
    p.disc(x - r * 0.2, y - r * 0.34, r * 0.52, cap, a * 0.45);
    if hi != 0 {
        p.disc(x - r * 0.3, y - r * 0.55, r * 0.26, hi, a * 0.32);
    }
}

/// A bubble of radius r centered at (x, y). JS defaults: a = 1, dome = false.
pub fn bubble(p: &mut Painter, x: f64, y: f64, r: f64, c1: u32, c2: u32, fill: u32, a: f64, dome: bool) {
    let rr = r.ceil() + 1.0;
    let xx = js::round(x);
    let yy = js::round(y);
    let j1 = if dome { 0.0 } else { rr };
    let mut j = -rr;
    while j <= j1 {
        let mut i = -rr;
        while i <= rr {
            let d = js::hypot(i, j);
            if d <= r + 0.45 {
                if d > r - 0.6 {
                    p.dot(xx + i, yy + j, if i < 0.0 && j < -r * 0.2 { c1 } else { c2 }, a);
                } else {
                    p.blend(xx + i, yy + j, fill, 0.3 * a);
                }
            }
            i += 1.0;
        }
        j += 1.0;
    }
    if r >= 1.5 {
        p.dot(xx - js::round(r * 0.45), yy - js::round(r * 0.5), WHITE, a);
    }
}

/// One puff of gas.
#[derive(Clone, Copy, Debug)]
pub struct GasPuff {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub r0: f64,
    pub r1: f64,
    pub t0: f64,
    pub end: f64,
    pub rise: f64,
    pub seed: f64,
}

/// Where a gas puff is at a time: `{ x, y, r, a, u }`.
#[derive(Clone, Copy, Debug)]
pub struct GasAt {
    pub x: f64,
    pub y: f64,
    pub r: f64,
    pub a: f64,
    pub u: f64,
}

/// Puffs of gas with their own clock.
#[derive(Default)]
pub struct Gas {
    pub list: Vec<GasPuff>,
    pub n: f64,
}

impl Gas {
    pub fn new() -> Gas {
        Gas::default()
    }
    /// `add(t, x, y, vx, vy, r0, r1, end, rise = 0)`
    pub fn add(&mut self, t: f64, x: f64, y: f64, vx: f64, vy: f64, r0: f64, r1: f64, end: f64, rise: f64) {
        let seed = (self.n * 37.7) % 100.0;
        self.n += 1.0;
        self.list.push(GasPuff { x, y, vx, vy, r0, r1, t0: t, end, rise, seed });
    }
    pub fn prune(&mut self, t: f64) {
        let mut i = self.list.len();
        while i > 0 {
            i -= 1;
            if t > self.list[i].end {
                self.list.remove(i);
            }
        }
    }
    pub fn at(&self, q: &GasPuff, t: f64) -> GasAt {
        let age = t - q.t0;
        let e = 1.0 - js::exp(-age * GAS_DRAG);
        let sw = js::min(1.0, age);
        let x = q.x + (q.vx / GAS_DRAG) * e + js::sin(t * 1.7 + q.seed) * GAS_SWAY[0] * sw;
        let y = q.y + (q.vy / GAS_DRAG) * e - q.rise * age + js::sin(t * 1.3 + q.seed * 2.0) * GAS_SWAY[1] * sw;
        let u = clamp01(age / js::max(0.01, q.end - q.t0));
        let r = q.r0 + (q.r1 - q.r0) * (1.0 - js::pow(1.0 - js::min(1.0, age / GAS_SWELL), 3.0));
        GasAt { x, y, r, a: clamp01(age / 0.15) * (1.0 - clamp01((u - 0.4) / 0.6)), u }
    }
    /// `draw(p, t, belly, body, cap, hi = 0, k = 1, glow = 0)`
    pub fn draw(&self, p: &mut Painter, t: f64, belly: u32, body: u32, cap: u32, hi: u32, k: f64, glow: u32) {
        for q in &self.list {
            let g = self.at(q, t);
            if g.a <= 0.02 {
                continue;
            }
            gas_puff(p, g.x, g.y, g.r, g.a * k, belly, body, cap, if g.u < 0.5 { hi } else { 0 });
            if glow != 0 && g.r > 4.0 {
                p.glow(g.x, g.y, g.r * 1.6, glow, 0.07 * g.a * k);
            }
        }
    }
}

/// How hard the air drags a gas puff's push (1/s), how far it sways sideways and up (px), and how long it takes to
/// swell to its full radius (s): `Gas::at`.
pub const GAS_DRAG: f64 = 2.2;
pub const GAS_SWAY: [f64; 2] = [2.5, 1.5];
pub const GAS_SWELL: f64 = 1.2;
/// A puff's belly disc: how far it sits off the middle (across, down) and its radius, as a share of the puff's.
pub const GAS_BELLY: [f64; 3] = [0.06, 0.28, 0.9];

/// What puffs launched alike cover, drawn by `Gas::draw`: they start anywhere in `x` and `y` (each `[lo, hi]`), are
/// pushed at `vx` and `vy` (px/s) and lifted by `rise` (px/s), live `life` seconds and never swell past radius `r`.
/// `glow` is `Gas::draw`'s glow strength (the `k` passed), 0 without one.
#[allow(clippy::too_many_arguments)]
pub fn gas_reach(x: [f64; 2], y: [f64; 2], vx: [f64; 2], vy: [f64; 2], rise: [f64; 2], r: f64, life: f64, glow: f64) -> Extent {
    // the push is spent as `1 - exp(-age drag)`, which only grows: its far end is that of the whole life
    let far = (1.0 - js::exp(-life * GAS_DRAG)) / GAS_DRAG;
    let cx = [x[0] + js::min(0.0, vx[0] * far) - GAS_SWAY[0], x[1] + js::max(0.0, vx[1] * far) + GAS_SWAY[0]];
    // up and down the push and the rise pull on each other, so look along the whole life at the four corners
    let mut cy = [f64::MAX, f64::MIN];
    for i in 0..=400 {
        let age = life * i as f64 / 400.0;
        let s = (1.0 - js::exp(-age * GAS_DRAG)) / GAS_DRAG;
        for v in vy {
            for l in rise {
                let d = v * s - l * age;
                cy = [cy[0].min(y[0] + d - GAS_SWAY[1]), cy[1].max(y[1] + d + GAS_SWAY[1])];
            }
        }
    }
    let centre = Extent::new(-cx[0], -cy[0], cx[1], cy[1]);
    // discs reach the radius and half a cell; the belly hangs lowest
    let disc = Extent::new(r + 0.5, r + 0.5, r + 0.5, r * (GAS_BELLY[1] + GAS_BELLY[2]) + 0.5);
    let mut e = centre.plus(disc);
    if glow > 0.0 {
        e = e.union(centre.plus(glow_reach(0.0, 0.0, r * 1.6, 0.07 * glow)));
    }
    e
}
