//! Shared by the impacts (port of `impacts/_lib.js`): the hit star, a ring that breaks into flying arcs, floor
//! cracks that glow and cool, standing shock fronts, soft lumpy dust rings, faceted tumbling rocks, and the
//! stone colors they share. The star and flying-arc recipes are adapted from Sprite Fusion's open-source impact
//! (https://www.spritefusion.com/pixel-art-vfx/impact), and the stone colors from its explosion
//! (https://www.spritefusion.com/pixel-art-vfx/explosion), MIT License, Copyright (c) 2026 Hugo Duprez.

#![allow(dead_code)]

use pixelfx::core::bounds::{bits, ellipse_reach, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

/// `SOOT = hex("#0d0a12")`
pub const SOOT: u32 = 0xff12_0a0d;
/// `OUTLINE = hex("#1a1422")`
pub const OUTLINE: u32 = 0xff22_141a;

/// Stone colors from one body color: light, body, shade, dust (lighter and greyer), lip (a lit broken edge).
#[derive(Clone, Copy, Debug)]
pub struct Stone {
    pub light: u32,
    pub body: u32,
    pub shade: u32,
    pub dust: u32,
    pub lip: u32,
}

/// `stone(c)` (pass `o.color(..)` for `hex(c)`).
pub fn stone(c: u32) -> Stone {
    Stone {
        light: mix(scale(c, 1.35), WHITE, 0.08),
        body: c,
        shade: scale(c, 0.64),
        dust: mix(scale(c, 1.2), rgb(150.0, 140.0, 150.0), 0.3),
        lip: mix(scale(c, 1.55), WHITE, 0.12),
    }
}

/// One spike of a hit star.
#[derive(Clone, Copy, Debug)]
pub struct Spike {
    pub a: f64,
    pub len: f64,
    pub w: f64,
}

/// `spikes()` options. JS defaults: len [7, 10], w [1.5, 2.1], fwd 1.8, back 0.6, jag 1, jit 0.18.
#[derive(Clone, Copy, Debug)]
pub struct SpikeOpts {
    pub len: [f64; 2],
    pub w: [f64; 2],
    pub fwd: f64,
    pub back: f64,
    pub jag: f64,
    pub jit: f64,
}
impl Default for SpikeOpts {
    fn default() -> Self {
        SpikeOpts { len: [7.0, 10.0], w: [1.5, 2.1], fwd: 1.8, back: 0.6, jag: 1.0, jit: 0.18 }
    }
}

/// Spikes for a hit star: n of them round the circle, longer towards aim (fwd) and a little behind it (back).
pub fn spikes(r: &Rng, n: usize, aim: f64, o: SpikeOpts) -> Vec<Spike> {
    (0..n)
        .map(|i| {
            let a = aim + (i as f64 / n as f64) * TAU + r.range(-o.jit, o.jit);
            let cb = js::cos(a - aim);
            let len = r.range(o.len[0], o.len[1]) * (1.0 + o.fwd * js::pow(js::max(0.0, cb), 3.0) + o.back * js::pow(js::max(0.0, -cb), 3.0)) * (if i % 2 == 1 { o.jag } else { 1.0 });
            let w = r.range(o.w[0], o.w[1]) * (if i % 2 == 1 { o.jag.sqrt() } else { 1.0 });
            Spike { a, len, w }
        })
        .collect()
}

/// A hit star: tapered spikes in three passes round a hot heart. cols [rim, body, inner, core].
/// JS defaults: a 1, heart 2.4.
#[allow(clippy::too_many_arguments)]
pub fn star(p: &mut Painter, x: f64, y: f64, list: &[Spike], sc: f64, th: f64, cols: [u32; 4], a: f64, heart: f64) {
    let [rim, body, inner, core] = cols;
    for pass in 0..3 {
        for s in list {
            let c = js::cos(s.a);
            let sn = js::sin(s.a);
            let l = s.len * sc;
            let mut d = 0.0;
            while d <= l {
                if pass == 2 && d > l * 0.55 {
                    break;
                }
                let hw0 = s.w * th * (1.0 - d / l) * js::min(1.0, 0.5 + d / 3.0);
                let hw = if pass == 0 { hw0 + 0.8 } else if pass == 1 { hw0 } else { hw0 * 0.45 };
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
                    p.dot(x + c * d - sn * o, y + sn * d + c * o, col, a);
                    o += 0.5;
                }
                d += 0.5;
            }
        }
    }
    let r = heart * sc * th.sqrt();
    p.circle(x, y, r + 0.8, inner, a);
    p.circle(x, y, r, core, a);
}

/// One arc of a broken ring: `{ a, gap, dr, w }` (JS `w` missing → 1).
#[derive(Clone, Copy, Debug)]
pub struct RingSeg {
    pub a: f64,
    pub gap: f64,
    pub dr: f64,
    pub w: f64,
}

/// A ring that breaks into arcs. JS defaults: c2 = c, k 1, sy 1, maxY Infinity.
#[allow(clippy::too_many_arguments)]
pub fn broken_ring(p: &mut Painter, x: f64, y: f64, r: f64, th: f64, segs: &[RingSeg], brk: f64, c: u32, c2: u32, k: f64, sy: f64, max_y: f64) {
    if r <= 0.0 || k <= 0.0 {
        return;
    }
    let full = TAU / segs.len() as f64;
    for s in segs {
        let span = full * (1.0 - s.gap * brk) + 0.02;
        let rr = r * (1.0 + s.dr * brk);
        let m = js::max(4.0, (rr * span * 1.8).ceil());
        let mut j = 0.0;
        while j <= m {
            let u = j / m;
            let ang = s.a + (u - 0.5) * span;
            let w = js::max(0.5, th * s.w * (1.0 - brk * js::pow((2.0 * u - 1.0).abs(), 1.6)));
            let ca = js::cos(ang);
            let sa = js::sin(ang);
            let mut o = -w / 2.0;
            while o <= w / 2.0 + 0.01 {
                if y + sa * (rr + o) * sy < max_y {
                    p.dot(x + ca * (rr + o), y + sa * (rr + o) * sy, if o > -0.26 { c } else { c2 }, k);
                }
                o += 0.5;
            }
            j += 1.0;
        }
    }
}

/// `walk()` options. JS defaults: jit 0.55, steer 0.45, step [2, 4], maxY Infinity, d0 0.
#[derive(Clone, Copy, Debug)]
struct WalkOpts {
    jit: f64,
    steer: f64,
    step: [f64; 2],
    max_y: f64,
    d0: f64,
}
impl Default for WalkOpts {
    fn default() -> Self {
        WalkOpts { jit: 0.55, steer: 0.45, step: [2.0, 4.0], max_y: f64::INFINITY, d0: 0.0 }
    }
}

// a jagged walk from (x, y) heading a for L px; each point is [x, y, distance along]
fn walk(r: &Rng, mut x: f64, mut y: f64, a: f64, l: f64, o: WalkOpts) -> Vec<[f64; 3]> {
    let mut pts = vec![[x, y, o.d0]];
    let mut d = 0.0;
    let mut cur = a;
    while d < l - 0.01 {
        let s = js::min(l - d, r.range(o.step[0], o.step[1]));
        cur += r.range(-o.jit, o.jit) + (a - cur) * o.steer;
        x += js::cos(cur) * s;
        y = clamp(y + js::sin(cur) * s, 0.5, o.max_y);
        d += s;
        pts.push([x, y, o.d0 + d]);
    }
    pts
}

/// One crack: its path, length, start delay and forks.
#[derive(Clone, Debug)]
pub struct Crack {
    pub pts: Vec<[f64; 3]>,
    pub len: f64,
    pub t0: f64,
    pub kids: Vec<Vec<[f64; 3]>>,
}

/// `makeCracks()` options. JS defaults: len [14, 40], dive 0.85, maxY 22, forks 0.5, x0 [1, 5].
#[derive(Clone, Copy, Debug)]
pub struct CrackOpts {
    pub len: [f64; 2],
    pub dive: f64,
    pub max_y: f64,
    pub forks: f64,
    pub x0: [f64; 2],
}
impl Default for CrackOpts {
    fn default() -> Self {
        CrackOpts { len: [14.0, 40.0], dive: 0.85, max_y: 22.0, forks: 0.5, x0: [1.0, 5.0] }
    }
}

/// Cracks in the floor face below (0, 0): n jagged lines, alternately left and right.
pub fn make_cracks(r: &Rng, n: usize, o: CrackOpts) -> Vec<Crack> {
    let mut out = Vec::new();
    for i in 0..n {
        let side = if i % 2 == 1 { 1.0 } else { -1.0 };
        let dip = 0.06 + js::pow(r.next(), 1.7) * o.dive;
        let l = r.range(o.len[0], o.len[1]) * (1.0 - (0.5 * dip) / (o.dive + 0.06));
        let a = if side > 0.0 { dip } else { PI - dip };
        let sx = side * r.range(o.x0[0], o.x0[1]);
        let sy = r.range(0.5, 1.5);
        let pts = walk(r, sx, sy, a, l, WalkOpts { max_y: o.max_y, ..WalkOpts::default() });
        let t0 = r.range(0.0, 0.035);
        let mut c = Crack { pts, len: l, t0, kids: Vec::new() };
        let np = c.pts.len();
        let mut j = 2;
        while j + 1 < np {
            if r.chance(o.forks * 0.4) {
                let [fx, fy, fd] = c.pts[j];
                let ka = a + r.sign() * r.range(0.45, 1.0);
                let kl = r.range(3.0, 9.0) * (1.0 - (0.5 * j as f64) / np as f64);
                c.kids.push(walk(r, fx, fy, ka, kl, WalkOpts { max_y: o.max_y, d0: fd, jit: 0.7, step: [1.5, 3.0], ..WalkOpts::default() }));
            }
            j += 1;
        }
        out.push(c);
    }
    out
}

/// Draw cracks grown to g(c) px of their length. heat(d) 0..1; hot ramp (bright to dark); lip the lit lower
/// edge; k dithers them out. JS default k = 1.
#[allow(clippy::too_many_arguments)]
pub fn draw_cracks(p: &mut Painter, cracks: &[Crack], g: impl Fn(&Crack) -> f64, heat: impl Fn(f64) -> f64, hot: [u32; 4], dark: u32, lip: u32, k: f64) {
    if k <= 0.0 {
        return;
    }
    let col = |d: f64| {
        let h = heat(d);
        if h > 0.75 {
            hot[0]
        } else if h > 0.5 {
            hot[1]
        } else if h > 0.3 {
            hot[2]
        } else if h > 0.12 {
            hot[3]
        } else {
            dark
        }
    };
    for c in cracks {
        let gg = g(c);
        if gg <= 0.0 {
            continue;
        }
        for path in std::iter::once(&c.pts).chain(c.kids.iter()) {
            for i in 1..path.len() {
                let [x0, y0, d0] = path[i - 1];
                let [x1, y1, d1] = path[i];
                if d0 >= gg {
                    break;
                }
                let f = if d1 > gg { (gg - d0) / (d1 - d0) } else { 1.0 };
                let ex = x0 + (x1 - x0) * f;
                let ey = y0 + (y1 - y0) * f;
                p.line(x0, y0 + 1.0, ex, ey + 1.0, lip, |u: f64| if rand!(js::round(x0 + (ex - x0) * u), js::round(y0 + (ey - y0) * u), 5) < 0.3 { k * 0.8 } else { 0.0 });
                p.line(x0, y0, ex, ey, |u: f64| col(d0 + (d1 - d0) * f * u), k);
                let h = heat(d0);
                if h > 0.12 {
                    p.glow((x0 + ex) / 2.0, (y0 + ey) / 2.0, 4.0 + h * 4.0, hot[2], 0.22 * h * k);
                }
            }
        }
    }
}

/// A standing crescent shock front on the floor (y = 0). cols [edge, body, back]. JS default k = 1.
pub fn front_crescent(p: &mut Painter, x: f64, dir: f64, h: f64, w: f64, cols: [u32; 3], k: f64) {
    if h < 1.0 || w < 0.3 || k <= 0.0 {
        return;
    }
    let ry = h * 0.8;
    let cy = -h * 0.2;
    let rx = js::max(2.0, h * 0.55);
    let x0 = if dir > 0.0 { x - rx - w - 1.0 } else { x - 1.0 };
    let x1 = if dir > 0.0 { x + 1.0 } else { x + rx + w + 1.0 };
    p.shade(x0, -h - 1.0, x1, 0.0, |px, py, out| {
        if py > 0.0 {
            return 0;
        }
        let ey = (py - cy) / ry;
        if ey <= -1.0 || ey >= 1.0 {
            return 0;
        }
        let e2 = 1.0 - ey * ey;
        let edge = rx * e2.sqrt() - rx;
        let wt = w * js::pow(e2, 0.45);
        let q = (edge - (px - x) * dir) / js::max(0.5, wt);
        if q < 0.0 || q > 1.0 {
            return 0;
        }
        out.c = if q < 0.28 { cols[0] } else if q < 0.62 { cols[1] } else { cols[2] };
        out.a = k * (if ey < -0.8 { 0.7 } else { 1.0 }) * (if q > 0.7 { 1.25 - q * 0.8 } else { 1.0 });
        0
    });
}

/// `dustRing()` options. JS defaults: sy 1, ph 0, brk 0, lit 0.35, maxY Infinity, half 0.
#[derive(Clone, Copy, Debug)]
pub struct DustRingOpts {
    pub sy: f64,
    pub ph: f64,
    pub brk: f64,
    pub lit: f64,
    pub max_y: f64,
    pub half: f64,
}
impl Default for DustRingOpts {
    fn default() -> Self {
        DustRingOpts { sy: 1.0, ph: 0.0, brk: 0.0, lit: 0.35, max_y: f64::INFINITY, half: 0.0 }
    }
}

/// A soft, lumpy ring of dust round (cx, cy).
#[allow(clippy::too_many_arguments)]
pub fn dust_ring(p: &mut Painter, cx: f64, cy: f64, r: f64, w: f64, k: f64, c: u32, o: DustRingOpts) {
    if k <= 0.01 || r <= 0.0 {
        return;
    }
    let (sy, ph, brk, half) = (o.sy, o.ph, o.brk, o.half);
    let ww = w * 1.6;
    let lite = mix(c, WHITE, o.lit);
    let mut y = (cy - (r + ww) * sy).floor() - 1.0;
    while y <= js::min(o.max_y - 1.0, (cy + (r + ww) * sy).ceil() + 1.0) {
        let mut x = (cx - r - ww).floor() - 1.0;
        while x <= (cx + r + ww).ceil() + 1.0 {
            let dx = x + 0.5 - cx;
            let dy = (y + 0.5 - cy) / sy;
            let d = js::hypot(dx, dy);
            let g = js::atan2(dy, dx);
            let skip = (half < 0.0 && dy >= 0.0) || (half > 0.0 && dy < 0.0);
            if !skip {
                let lumpy = 0.6 + 0.3 * js::sin(5.0 * g + ph) + 0.18 * js::sin(11.0 * g + ph * 2.1) + 0.12 * js::sin(17.0 * g + ph * 0.7);
                let wt = w * lumpy;
                let off = (d - r - w * 0.25 * js::sin(7.0 * g + ph)).abs();
                if off < wt {
                    let tear = if brk > 0.0 { clamp01((0.55 + 0.45 * js::sin(6.0 * g + ph * 1.7) - brk) / 0.25) } else { 1.0 };
                    let a = k * (1.0 - js::pow(off / wt, 2.0)) * tear;
                    if a > 0.01 {
                        p.blend(x, y, if dy < 0.0 && d > r - wt * 0.3 { lite } else { c }, a);
                    }
                }
            }
            x += 1.0;
        }
        y += 1.0;
    }
}

/// A rock's outline: n vertex radii round its centre. JS default n = 6.
pub fn rock_shape(r: &Rng, n: usize) -> Vec<f64> {
    (0..n).map(|_| r.range(0.7, 1.12)).collect()
}

/// How far a rock of size `s` reaches from its centre, before `ROCK_PAD`.
pub fn rock_r(s: f64) -> f64 {
    0.75 + s * 0.8
}
/// The shade box of a rock is this much wider than `rock_r`.
pub const ROCK_PAD: f64 = 2.0;

/// A faceted rock tumbling at angle b.a: b is the debris (x, y, a, s, life), pts its `rockShape`, st: stone().
pub fn rock(p: &mut Painter, b: &Bit, pts: &[f64], st: &Stone) {
    let light = js::atan2(-1.0, -1.0); // light comes from the top left
    let r = rock_r(b.s);
    let n = pts.len();
    let nf = n as f64;
    let fade = js::min(1.0, b.life / 0.5);
    let ca = js::cos(b.a);
    let sa = js::sin(b.a);
    let (bx, by, ba) = (b.x, b.y, b.a);
    p.shade(bx - r - ROCK_PAD, by - r - ROCK_PAD, bx + r + ROCK_PAD, by + r + ROCK_PAD, |x, y, out| {
        let dx = x - bx;
        let dy = y - by;
        let u = dx * ca + dy * sa;
        let v = -dx * sa + dy * ca;
        let d = js::hypot(u, v);
        let mut ang = js::atan2(v, u);
        if ang < 0.0 {
            ang += TAU;
        }
        let f = (ang / TAU) * nf;
        let i = f.floor() % nf;
        let w = f - f.floor();
        let iu = i as usize;
        let edge = r * (pts[iu] * (1.0 - w) + pts[(iu + 1) % n] * w);
        if d > edge + 0.85 {
            return 0;
        }
        out.a = fade;
        if d > edge {
            return OUTLINE;
        }
        let lit = js::cos(((i + 0.5) / nf) * TAU + ba - light);
        if d < edge * 0.42 {
            return if lit > 0.55 { st.light } else { st.body };
        }
        if lit > 0.35 {
            st.light
        } else if lit < -0.4 {
            st.shade
        } else {
            st.body
        }
    });
}

/// Debris with a rock shape: keeps `pts` (and JS `pvy`, the vy before the last update) in step with a
/// `Bits` list. Call `bits_update` instead of `bits.update(dt)`; it returns nothing and keeps `extra` aligned.
pub struct RockExtra {
    pub pts: Vec<f64>,
    pub pvy: f64,
}

/// `for (b of bits.list) b.pvy = b.vy; bits.update(dt);` keeping `extra` aligned with `bits.list`.
pub fn bits_update(bits: &mut Bits, extra: &mut Vec<RockExtra>, dt: f64) {
    for (b, e) in bits.list.iter().zip(extra.iter_mut()) {
        e.pvy = b.vy;
    }
    // Bits.update drops exactly the pieces whose life - dt <= 0
    let mut i = 0;
    extra.retain(|_| {
        let keep = bits.list[i].life - dt > 0.0;
        i += 1;
        keep
    });
    bits.update(dt);
}

// ---- Geometry: how far the parts of an impact reach from its origin. The generic bounds (`Fly`, `spark`, `dust`,
// `reach`, ...) live in `pixelfx::core::bounds`; what follows knows the impacts' own shapes.

/// Rocks (`B::CHUNK`) of size `s` that start moving as `f` says, under gravity `g`, drag, `bounce`.
pub fn chunk(f: &Fly, g: f64, drag: f64, bounce: f64, s: f64) -> Extent {
    bits(B::CHUNK, f, g, drag, bounce, s, rock_r(s) + ROCK_PAD + 1.0)
}

/// The longest spike `spikes` makes: the longest `len`, stretched forward or back, and jagged-long on odd ones.
pub fn spike_len(o: &SpikeOpts) -> f64 {
    o.len[1] * (1.0 + js::max(o.fwd, o.back)) * js::max(1.0, o.jag)
}

/// How far a `star` of spikes up to `len` long and `w` wide reaches at scale `sc` and thickness `th`: every dot
/// lies within `hypot(len, half-width)` of the heart; the heart itself is `heart * sc * sqrt(th) + 0.8`.
pub fn star_r(len: f64, w: f64, sc: f64, th: f64, heart: f64) -> f64 {
    let l = len * sc;
    let hw = w * th + 0.8;
    js::max(js::hypot(l, hw), heart * sc * th.sqrt() + 0.8) + 0.5
}

/// How far `broken_ring` reaches: a ring of radius `r` that spreads by `dr`, `th` thick over a segment of `w`.
pub fn ring_r(r: f64, dr: f64, th: f64, w: f64) -> f64 {
    r * (1.0 + dr) + th * w / 2.0 + 0.5
}

/// How far `dust_ring` reaches along the floor: radius `r` and the widest lump, `w * 1.45`; and up, that times `sy`.
pub fn dust_ring_reach(cx: f64, cy: f64, r: f64, w: f64, sy: f64) -> Extent {
    let out = r + w * 1.45;
    ellipse_reach(cx, cy, out, out * sy)
}

/// How far `make_cracks` and `draw_cracks` reach under (0, 0): the start `x0`, a path of at most `len` and a fork
/// of at most 9 more, down to `max_y` and a cell of lip under it, with a glow of `glow` where the cracks are hot.
pub fn crack_reach(len: f64, x0: f64, max_y: f64, glow: f64) -> Extent {
    let x = x0 + len + 9.0 + glow + 0.5;
    Extent::new(x, glow + 0.5, x, max_y + 1.0 + glow + 0.5)
}
