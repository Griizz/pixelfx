//! Shared by the melee effects (port of `melee/_lib.js`): swings on a tilted circle (the smear, its dotted
//! trace), floor cracks, rocks.
//! The crescent and trace recipe is adapted from Sprite Fusion's open-source slash
//! (https://www.spritefusion.com/pixel-art-vfx/slash), MIT License, Copyright (c) 2026 Hugo Duprez.

#![allow(dead_code)]

use pixelfx::core::js;
use pixelfx::core::*;
use std::sync::LazyLock;

/// A swing: a circle of radius R around (cx, cy), squashed to sy across its plane and turned by rot, swept from
/// angle a0 in direction dir; k lifts the band into a shallow cone. The slash fields (span, W, t0, sweep, hold,
/// trail, ramp, hot, lens) are only read by `slash`/`slash_end`/`shavings`.
/// `Swing { .., ..Swing::DEFAULT }` is JS `swing({ .. })` (cx 0, cy 0, R 30, sy 1, rot 0, a0 0, dir 1, k 0).
#[derive(Clone, Debug)]
pub struct Swing {
    pub cx: f64,
    pub cy: f64,
    pub r: f64,
    pub sy: f64,
    pub rot: f64,
    pub a0: f64,
    pub dir: f64,
    pub k: f64,
    pub span: f64,
    pub w: f64,
    pub t0: f64,
    pub sweep: f64,
    pub hold: f64,
    pub trail: f64,
    pub ramp: Vec<u32>,
    /// `s.hot ?? 0`
    pub hot: f64,
    pub lens: bool,
}
impl Swing {
    pub const DEFAULT: Swing = Swing {
        cx: 0.0,
        cy: 0.0,
        r: 30.0,
        sy: 1.0,
        rot: 0.0,
        a0: 0.0,
        dir: 1.0,
        k: 0.0,
        span: f64::NAN,
        w: f64::NAN,
        t0: f64::NAN,
        sweep: f64::NAN,
        hold: f64::NAN,
        trail: f64::NAN,
        ramp: Vec::new(),
        hot: 0.0,
        lens: false,
    };
}

/// A swing on radius R whose arc passes through (x, y) heading along angle th, that point `at` of the way along
/// span (JS default at 0.55). JS `extra` → struct update on the result.
#[allow(clippy::too_many_arguments)]
pub fn through(x: f64, y: f64, th: f64, dir: f64, r: f64, span: f64, at: f64) -> Swing {
    let a = th - (dir * PI) / 2.0;
    Swing { cx: x - js::cos(a) * r, cy: y - js::sin(a) * r, r, sy: 1.0, rot: 0.0, a0: a - dir * span * at, dir, span, ..Swing::DEFAULT }
}

/// The screen point at plane radius r, u radians along the swing.
pub fn on_swing(s: &Swing, r: f64, u: f64) -> [f64; 2] {
    let a = s.a0 + s.dir * u;
    let lx = js::cos(a) * r;
    let ly = js::sin(a) * r * s.sy - s.k * (s.r - r);
    let c = js::cos(s.rot);
    let n = js::sin(s.rot);
    [s.cx + lx * c - ly * n, s.cy + lx * n + ly * c]
}

/// `travel()` result.
#[derive(Clone, Copy, Debug)]
pub struct Travel {
    pub x: f64,
    pub y: f64,
    pub dx: f64,
    pub dy: f64,
    pub a: f64,
}

/// The on-screen unit direction the swing travels at u, and the in-plane angle there.
pub fn travel(s: &Swing, u: f64) -> Travel {
    let [x0, y0] = on_swing(s, s.r, u);
    let [x1, y1] = on_swing(s, s.r, u + 0.01);
    let h = js::hypot(x1 - x0, y1 - y0);
    let l = if h == 0.0 || h.is_nan() { 1.0 } else { h };
    Travel { x: x0, y: y0, dx: (x1 - x0) / l, dy: (y1 - y0) / l, a: s.a0 + s.dir * u }
}

/// The plane radius and angle under a screen point (inverts on_swing, cone included).
pub fn plane(s: &Swing, x: f64, y: f64) -> [f64; 2] {
    let c = js::cos(s.rot);
    let n = js::sin(s.rot);
    let dx = x - s.cx;
    let dy = y - s.cy;
    let lx = dx * c + dy * n;
    let ly = -dx * n + dy * c;
    if s.k == 0.0 || s.k.is_nan() {
        return [js::hypot(lx, ly / s.sy), js::atan2(ly / s.sy, lx)];
    }
    let m = ly + s.k * s.r;
    let a = s.sy * s.sy - s.k * s.k;
    let b = 2.0 * m * s.k;
    let cc = lx * lx * s.sy * s.sy + m * m;
    let r = (-b + (b * b + 4.0 * a * cc).sqrt()) / (2.0 * a);
    [r, js::atan2((m - s.k * r) / s.sy, lx)]
}

#[inline]
fn side_ok(g: f64, half: f64) -> bool {
    half == 0.0 || (if js::sin(g) < 0.0 { -1.0 } else { 1.0 }) == half
}

/// Shade a swing's band from u0 to u1, plane radius R + pad down to R - wMax - 1. `f(u, r, out, a)` shades each
/// pixel (returns a color or 0). half: 0 whole band, -1 far half, 1 near half. JS defaults: half 0, pad 1.
#[allow(clippy::too_many_arguments)]
pub fn smear(p: &mut Painter, s: &Swing, u0: f64, u1: f64, w_max: f64, mut f: impl FnMut(f64, f64, &mut Out, f64) -> u32, half: f64, pad: f64) {
    if u1 - u0 < 0.005 {
        return;
    }
    let c = js::cos(s.rot);
    let n = js::sin(s.rot);
    let a = s.r + pad + 1.0;
    let bn = a * s.sy + s.k * (w_max + 2.0);
    let hx = js::hypot(a * c, bn * n) + 1.0;
    let hy = js::hypot(a * n, bn * c) + 1.0;
    let r_in = s.r - w_max - 1.0;
    let over = n.abs() * a + s.k * (w_max + 2.0) + 2.0;
    let y0 = if half > 0.0 { s.cy - over } else { s.cy - hy };
    let y1 = if half < 0.0 { s.cy + over } else { s.cy + hy };
    p.shade(s.cx - hx, y0, s.cx + hx, y1, |x, y, out| {
        let [r, a] = plane(s, x, y);
        if r > s.r + pad || r < r_in {
            return 0;
        }
        if half != 0.0 && (if js::sin(a) < 0.0 { -1.0 } else { 1.0 }) != half {
            return 0;
        }
        let mut u = (s.dir * (a - s.a0)) % TAU;
        if u < 0.0 {
            u += TAU;
        }
        while u < u0 {
            u += TAU;
        }
        if u > u1 {
            return 0;
        }
        f(u, r, out, a)
    });
}

/// Dots along a swing at plane radius r from u0 to u1, every `step` px, alpha a(u). JS defaults: half 0, step 0.6.
#[allow(clippy::too_many_arguments)]
pub fn trace(p: &mut Painter, s: &Swing, r: f64, u0: f64, u1: f64, c: impl ColorArg1, a: impl NumArg1, half: f64, step: f64) {
    let du = step / js::max(4.0, r);
    let mut u = u0;
    while u <= u1 {
        let g = s.a0 + s.dir * u;
        if side_ok(g, half) {
            let [x, y] = on_swing(s, r, u);
            let k = a.at(u);
            if k > 0.0 {
                p.dot(x, y, c.at(u), k);
            }
        }
        u += du;
    }
}

/// Glow riding a swing from u0 to u1. JS defaults: half 0, step 0.35.
#[allow(clippy::too_many_arguments)]
pub fn glow_along(p: &mut Painter, s: &Swing, r: f64, u0: f64, u1: f64, rad: f64, c: u32, k: impl NumArg1, half: f64, step: f64) {
    let mut u = u0;
    while u <= u1 {
        let g = s.a0 + s.dir * u;
        if side_ok(g, half) {
            let [x, y] = on_swing(s, r, u);
            let kk = k.at(u);
            if kk > 0.004 {
                p.glow(x, y, rad, c, kk);
            }
        }
        u += step;
    }
}

/// A slash crescent along swing s (Sprite Fusion's recipe). JS default half 0.
pub fn slash(p: &mut Painter, s: &Swing, t: f64, half: f64) {
    let u = t - s.t0;
    if u < 0.0 {
        return;
    }
    let rr = &s.ramp;
    let n = rr.len();
    let nf = n as f64;
    let life = s.sweep + s.hold + s.trail;
    let hot = s.hot;
    let head = ease::out_expo(clamp01(u / s.sweep));
    let tail = smooth(s.sweep + s.hold, life, u);
    let age = clamp01(u / life);
    let uu_ = s.span * head;
    let tt_ = s.span * tail;
    let w_ = s.w * (1.0 - tail * 0.55);
    if tail < 1.0 && uu_ - tt_ > 0.01 {
        smear(
            p,
            s,
            tt_,
            uu_,
            w_,
            |uu, r, out, _| {
                let v = (uu - tt_) / (uu_ - tt_);
                let w = w_ * js::pow(js::sin(PI * js::pow(v, if s.lens { 1.0 } else { 2.2 })), if s.lens { 0.75 } else { 0.6 });
                if w < 0.35 {
                    return 0;
                }
                let q = (s.r - r) / w;
                if q < 0.0 || q > 1.0 {
                    return 0;
                }
                let ci = if (q < 0.22 && age < 0.5) || q < hot * 0.7 {
                    0.0
                } else {
                    js::round(q * (nf - 1.0) * 0.75 + age * 2.4 - v * 0.8 + 0.4 - hot * 3.0)
                };
                out.c = rr[n - 1 - clamp(ci, 0.0, nf - 1.0) as usize];
                out.a = js::min(1.0, v / (if s.lens { 0.1 } else { 0.4 }));
                0
            },
            half,
            1.0,
        );
        glow_along(p, s, s.r - w_ * 0.4, tt_, uu_, 5.0 + w_, rr[n - 3], |uu: f64| (0.22 + hot * 0.3) * (1.0 - age) * ((uu - tt_) / (uu_ - tt_)), half, 0.3);
    }
    let th = 0.7 * (1.0 - clamp01((u - s.sweep - s.hold) / (s.trail + 0.2)));
    if tail > 0.02 && th > 0.0 {
        trace(p, s, s.r - 0.5, 0.0, tt_, rr[2], |uu: f64| th * (0.4 + 0.6 * uu / s.span), half, 0.6);
    }
}

/// Where a slash's edge ends up, and which way it's travelling there.
pub fn slash_end(s: &Swing) -> Travel {
    let mut e = s.clone();
    e.r = s.r - s.w * 0.3;
    travel(&e, s.span)
}

/// Shavings flung off a slash's edge, outward from its circle. JS default from 0.3.
pub fn shavings(ps: &mut Particles, r: &Rng, s: &Swing, n: usize, colors: &[u32], from: f64) {
    for _ in 0..n {
        let [x, y] = on_swing(s, s.r, s.span * r.range(from, 1.0));
        let ox = x - s.cx;
        let oy = y - s.cy;
        let h = js::hypot(ox, oy);
        let l = if h == 0.0 || h.is_nan() { 1.0 } else { h };
        let sp = r.range(30.0, 100.0);
        let life = r.range(0.25, 0.55);
        let col = r.pick(colors);
        ps.spawn(P::MOTE, x, y, (ox / l) * sp, js::min(25.0, (oy / l) * sp) - 10.0, life, col, 0.6, 0.0, 0);
    }
}

/// Stone shades for rocks, grit and dust from one body color.
#[derive(Clone, Copy, Debug)]
pub struct Stone {
    pub light: u32,
    pub body: u32,
    pub shade: u32,
    pub dust: u32,
    pub dark: u32,
}
/// `stone(c)` (c already a color: `o.color("stone")`).
pub fn stone(c: u32) -> Stone {
    Stone { light: mix(scale(c, 1.35), WHITE, 0.08), body: c, shade: scale(c, 0.64), dust: mix(scale(c, 1.2), rgb(150.0, 140.0, 150.0), 0.3), dark: scale(c, 0.42) }
}

static OUTLINE: LazyLock<u32> = LazyLock::new(|| hex("#1a1422"));

/// A tumbling rock (a Bits CHUNK): a lit side, a shaded side, an outline, fading at the end of its life.
pub fn rock(p: &mut Painter, b: &Bit, st: &Stone) {
    let r = 0.6 + b.s * 0.75;
    let fade = js::min(1.0, b.life / 0.5);
    let lx = js::cos(b.a) * r * 0.4;
    let ly = js::sin(b.a) * r * 0.4;
    let outline = *OUTLINE;
    p.shade(b.x - r - 1.0, b.y - r - 1.0, b.x + r + 1.0, b.y + r + 1.0, |x, y, out| {
        let dx = x - b.x;
        let dy = y - b.y;
        let d = js::hypot(dx * 1.15, dy);
        if d > r + 0.9 {
            return 0;
        }
        let lit = dx * lx + dy * ly;
        out.c = if d > r {
            outline
        } else if lit < -0.4 {
            st.light
        } else if lit > 0.6 {
            st.shade
        } else {
            st.body
        };
        out.a = fade;
        0
    });
}

/// A floor crack: its points, how far out it starts (0..1), whether it's a fork.
#[derive(Clone, Debug)]
pub struct Crack {
    pub pts: Vec<[f64; 2]>,
    pub at: f64,
    pub fork: bool,
}

/// Jagged cracks splitting the floor from x0. JS defaults: depth 7, bias 0.3.
pub fn cracks(r: &Rng, x0: f64, n: usize, reach: f64, depth: f64, bias: f64) -> Vec<Crack> {
    let mut out = Vec::new();
    for i in 0..n {
        let side = if r.chance(0.5 + bias * 0.5) { 1.0 } else { -1.0 };
        let l = reach * r.range(0.45, 1.0) * (if i < 2 { 1.0 } else { 0.7 });
        let mut pts = vec![[x0 + side * r.range(0.0, 1.5), 0.0]];
        let mut x = pts[0][0];
        let mut y = 0.0;
        while (x - x0).abs() < l && y < depth {
            x += side * r.range(1.5, 3.5);
            y = js::min(depth, js::max(0.0, y + r.range(-0.6, 1.6) * (if (x - x0).abs() > 3.0 { 1.0 } else { 0.3 })));
            pts.push([js::round(x), js::round(y)]);
            if r.chance(0.18) && pts.len() > 3 && y < depth - 2.0 {
                let mut f = vec![[js::round(x), js::round(y)]];
                let mut fx = x;
                let mut fy = y;
                let mut j = r.int(1.0, 3.0);
                while j > 0.0 {
                    fx += side * r.range(1.0, 3.0);
                    fy += r.range(0.8, 2.0);
                    f.push([js::round(fx), js::round(js::min(depth + 1.0, fy))]);
                    j -= 1.0;
                }
                out.push(Crack { pts: f, at: (x - x0).abs() / reach, fork: true });
            }
        }
        out.push(Crack { pts, at: 0.0, fork: false });
    }
    out
}

/// A tapered spike of an impact star.
#[derive(Clone, Copy, Debug)]
pub struct Spike {
    pub a: f64,
    pub len: f64,
    pub w: f64,
}

/// An impact star: tapered spikes around (x, y), drawn in three passes (rim, body, core) with a hot disc.
#[allow(clippy::too_many_arguments)]
pub fn star(p: &mut Painter, x: f64, y: f64, spikes: &[Spike], sc: f64, th: f64, core: u32, body: u32, inner: u32, rim: u32) {
    for pass in 0..3 {
        for s in spikes {
            let c = js::cos(s.a);
            let sn = js::sin(s.a);
            let l = s.len * sc;
            let mut d = 0.0;
            while d <= l {
                let hw0 = s.w * th * (1.0 - d / l) * js::min(1.0, 0.5 + d / 3.0);
                let hw = if pass == 0 { hw0 + 0.8 } else if pass == 1 { hw0 } else { hw0 * 0.45 };
                if pass == 2 && d > l * 0.55 {
                    break;
                }
                let col = if pass == 0 {
                    rim
                } else if pass == 1 {
                    if d < l * 0.35 {
                        inner
                    } else {
                        body
                    }
                } else {
                    core
                };
                let mut o = -hw;
                while o <= hw {
                    p.px(x + c * d - sn * o, y + sn * d + c * o, col);
                    o += 0.5;
                }
                d += 0.5;
            }
        }
    }
    let r = 2.4 * sc * th.sqrt();
    p.circle(x, y, r + 0.8, inner, 1.0);
    p.circle(x, y, r, core, 1.0);
}

/// A thin arc flying out from (x, y): a sliver at radius r around angle a, arc radians long, dithered by k.
#[allow(clippy::too_many_arguments)]
pub fn sliver(p: &mut Painter, x: f64, y: f64, a: f64, r: f64, arc: f64, c: u32, k: f64) {
    let n = (r * arc * 2.2).ceil();
    let mut j = 0.0;
    while j <= n {
        let u = j / n - 0.5;
        let th = a + u * arc;
        let w = 1.4 * (1.0 - u.abs() * 2.0);
        let mut o = -w * 0.5;
        while o <= w * 0.5 + 0.01 {
            p.dot(x + js::cos(th) * (r + o), y + js::sin(th) * (r + o), c, k);
            o += 0.5;
        }
        j += 1.0;
    }
}

/// Part of a polyline: the first `len` px of it. Calls f(x0, y0, x1, y1, d) for each piece.
pub fn along(pts: &[[f64; 2]], len: f64, mut f: impl FnMut(f64, f64, f64, f64, f64)) {
    let mut d = 0.0;
    let mut i = 1;
    while i < pts.len() && d < len {
        let [x0, y0] = pts[i - 1];
        let [x1, y1] = pts[i];
        let l = js::hypot(x1 - x0, y1 - y0);
        let fr = js::min(1.0, (len - d) / l);
        f(x0, y0, x0 + (x1 - x0) * fr, y0 + (y1 - y0) * fr, d);
        d += l;
        i += 1;
    }
}
