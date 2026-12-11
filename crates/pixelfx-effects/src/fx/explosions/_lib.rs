//! Shared by the explosions (port of `explosions/_lib.js`). The fire balls, rocks and scorch are adapted from
//! Sprite Fusion's open-source explosion (https://www.spritefusion.com/pixel-art-vfx/explosion), MIT License,
//! Copyright (c) 2026 Hugo Duprez.

#![allow(dead_code)]

use pixelfx::core::bounds::{self, drift, glow_radius, sweep, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

pub fn outline() -> u32 {
    hex("#1a1422")
}
pub fn soot() -> u32 {
    hex("#0d0a12")
}
pub fn soot2() -> u32 {
    hex("#17121d")
}

/// Stone colors from one body color: a lit face, the body, a shaded face, and the dust it makes.
#[derive(Clone, Copy, Debug)]
pub struct Stone {
    pub light: u32,
    pub body: u32,
    pub shade: u32,
    pub dust: u32,
}
pub fn stone(c: u32) -> Stone {
    Stone { light: mix(scale(c, 1.35), WHITE, 0.08), body: c, shade: scale(c, 0.64), dust: mix(scale(c, 1.2), rgb(150.0, 140.0, 150.0), 0.3) }
}

/// A 9-step fire ramp, white-hot down to smouldering, from an 8-step palette (dark to bright).
pub fn fire_ramp(f: &[u32]) -> Vec<u32> {
    vec![f[7], f[6], f[5], f[4], f[3], f[2], f[1], mix(f[1], f[0], 0.5), f[0]]
}

/// One FIRE particle drawn in the fire ramp FR: a darker rim, a lit core, a tongue on top, a hot heart.
pub fn fire_ball(p: &mut Painter, q: &Particle, fr: &[u32]) {
    let k = q.life / q.max;
    let age = 1.0 - k;
    let n = fr.len() as f64;
    let (x, y) = (q.x, q.y);
    let heat = js::min(0.999, js::pow(age, 0.62) + (q.seed % 1.0) * 0.1);
    let idx = js::min(n - 2.0, (heat * (n - 1.0)).floor());
    let r = q.size * (0.55 + 0.45 * js::min(1.0, age * 7.0)) * (1.0 - age * 0.55);
    let c = fr[idx as usize];
    if idx >= n - 2.0 {
        p.disc(x, y, r, c, js::min(1.0, k * 3.0) * 0.85);
        return;
    }
    // the hottest puffs get a rim a step darker still, so a mass of them reads as separate balls
    p.circle(x, y, r, fr[js::min(n - 1.0, idx + if idx <= 2.0 { 3.0 } else { 2.0 }) as usize], 1.0);
    p.circle(x - r * 0.16, y - r * 0.22, r * 0.78, c, 1.0);
    if r > 1.6 {
        p.circle(x, y - r * 0.9, r * 0.42, c, 1.0);
    }
    if idx <= 3.0 && r > 1.8 {
        p.circle(x - r * 0.28, y - r * 0.34, r * 0.36, fr[js::max(0.0, idx - 1.0) as usize], 1.0);
    }
    if idx < 6.0 {
        p.glow(x, y, r * 2.4 + 2.0, c, 0.18 * k);
    }
}

/// A particle system's pass with its FIRE puffs in the fire ramp FR, so a palette recolors them.
pub fn draw_ps(p: &mut Painter, ps: &mut Particles, pass: Pass, fr: &[u32]) {
    let was = p.layer();
    p.on(Layer::Base);
    let all = std::mem::take(&mut ps.list);
    let back = pass == Pass::Back;
    if !back {
        for q in &all {
            if q.k == P::FIRE && q.delay <= 0.0 && q.flag & PF::BACK == 0 {
                fire_ball(p, q, fr);
            }
        }
    }
    ps.list = all.iter().filter(|q| q.k != P::FIRE).copied().collect();
    ps.draw(p, Some(pass));
    ps.list = all;
    if back {
        for q in &ps.list {
            if q.k == P::FIRE && q.delay <= 0.0 && q.flag & PF::BACK != 0 {
                fire_ball(p, q, fr);
            }
        }
    }
    p.on(was);
}

fn lifts(k: u8) -> bool {
    k == P::SMOKE || k == P::DUST || k == P::FIRE || k == P::EMBER || k == P::VAPOUR
}

/// `draft()` options. JS defaults: x 0, top -Infinity, w 12, up 150, squeeze 4, pull 0, low 10, reach 100, k 1.
#[derive(Clone, Copy, Debug)]
pub struct DraftOpts {
    pub x: f64,
    pub top: f64,
    pub w: f64,
    pub up: f64,
    pub squeeze: f64,
    pub pull: f64,
    pub low: f64,
    pub reach: f64,
    pub k: f64,
}
impl DraftOpts {
    pub const DEFAULT: DraftOpts = DraftOpts { x: 0.0, top: f64::NEG_INFINITY, w: 12.0, up: 150.0, squeeze: 4.0, pull: 0.0, low: 10.0, reach: 100.0, k: 1.0 };
}

/// An updraft column at x: smoke, dust, fire and embers below `top` and within w of the axis are carried up and
/// squeezed toward it; near the floor they're drawn in from as far as `reach`.
pub fn draft(ps: &mut Particles, dt: f64, o: DraftOpts) {
    if o.k <= 0.0 {
        return;
    }
    for q in ps.list.iter_mut() {
        if q.delay > 0.0 || !lifts(q.k) || q.y < o.top {
            continue;
        }
        let dx = q.x - o.x;
        let ax = dx.abs();
        let u = ax / o.w;
        if u < 1.0 {
            let f = (1.0 - u * u) * o.k;
            q.vy -= o.up * f * dt;
            q.vx -= dx * o.squeeze * f * dt;
        }
        if o.pull != 0.0 && !o.pull.is_nan() && q.y > -o.low && ax > o.w * 0.4 && ax < o.reach {
            q.vx -= js::sign(dx) * o.pull * o.k * (1.0 - ax / o.reach) * dt;
        }
    }
}

/// Drop particles that leave the box (local px), so nothing is drawn past the canvas.
pub fn cull(ps: &mut Particles, x0: f64, y0: f64, x1: f64, y1: f64) {
    let l = &mut ps.list;
    let mut i = l.len();
    while i > 0 {
        i -= 1;
        let q = &l[i];
        if q.x < x0 || q.x > x1 || q.y < y0 || q.y > y1 {
            l.remove(i);
        }
    }
}

fn soft(k: u8) -> bool {
    k == P::SMOKE || k == P::DUST || k == P::VAPOUR
}

/// Soft particles fade out over w px as they near the sides x0, x1 and go before they reach them; y1 a bottom
/// edge with a thin w of 6. JS defaults: w 30, y1 Infinity.
pub fn fade_edges(ps: &mut Particles, x0: f64, x1: f64, w: f64, y1: f64) {
    let l = &mut ps.list;
    let mut i = l.len();
    while i > 0 {
        i -= 1;
        let q = &mut l[i];
        if !soft(q.k) {
            continue;
        }
        let r = q.size * FADE_R;
        let e = js::min((js::min(q.x - x0, x1 - q.x) - r) / w, (y1 - q.y - r) / 6.0);
        if e <= 0.0 {
            l.remove(i);
        } else if e < 1.0 {
            q.life = js::min(q.life, q.max * 0.42 * e);
        }
    }
}

/// A soft pool of light, an ellipse rx by ry at (x, y).
#[allow(clippy::too_many_arguments)]
pub fn pool(p: &mut Painter, x: f64, y: f64, rx: f64, ry: f64, c: u32, k: f64) {
    if k <= 0.004 || rx < 1.0 || ry < 0.5 {
        return;
    }
    p.shade(x - rx, y - ry, x + rx, y + ry, |px, py, out| {
        let dx = (px - x) / rx;
        let dy = (py - y) / ry;
        let d = dx * dx + dy * dy;
        if d >= 1.0 {
            return 0;
        }
        let f = 1.0 - d.sqrt();
        out.l = c;
        out.k = f * f * k;
        0
    });
}

/// A translucent ellipse (blended, never dithered): c and a are functions of d (0 centre .. 1 rim).
#[allow(clippy::too_many_arguments)]
pub fn haze(p: &mut Painter, x: f64, y: f64, rx: f64, ry: f64, c: impl Fn(f64) -> u32, a: impl Fn(f64) -> f64) {
    if rx < 0.5 || ry < 0.5 {
        return;
    }
    p.each(x - rx, y - ry, x + rx, y + ry, |p, lx, ly, sx, sy| {
        let dx = (lx - x) / rx;
        let dy = (ly - y) / ry;
        let d2 = dx * dx + dy * dy;
        if d2 > 1.0 {
            return;
        }
        let d = d2.sqrt();
        p.blend_px(sx, sy, c(d), a(d));
    });
}

/// Heat for a scorch, from a fire ramp (bright to dark) down to cinders.
pub fn heat_ramp(fr: &[u32]) -> Vec<u32> {
    let mut v = fr[..8].to_vec();
    v.push(mix(fr[8], soot(), 0.3));
    v.push(mix(fr[8], soot(), 0.65));
    v
}

/// The floor under a blast: a burn that spreads out in a blink, glows white-hot and cools through the heat ramp
/// HR to soot over `cool` seconds; a few cracks hold their glow twice as long. JS default rows = 3.
#[allow(clippy::too_many_arguments)]
pub fn scorch(p: &mut Painter, hr: &[u32], t: f64, rx0: f64, cool: f64, fade: f64, rows: f64) {
    if fade <= 0.0 {
        return;
    }
    let was = p.layer();
    p.on(Layer::Back);
    let (s1, s2) = (soot(), soot2());
    let rx = rx0 * js::min(1.0, t / 0.08);
    let ry = rows + 1.5;
    let n = hr.len() as f64;
    let mut y = 0.0;
    while y < rows {
        let mut x = (-rx).floor();
        while x <= rx.ceil() {
            let dx = (x + 0.5) / rx;
            let dy = (y + 0.5) / ry;
            let d = (dx * dx + dy * dy).sqrt();
            if d > 1.0 {
                x += 1.0;
                continue;
            }
            let k = rand!(x * 31.0 + y, 3);
            let tt = js::pow(clamp01(1.0 - t / cool), 1.4) * (1.25 - d) - k * 0.35;
            let crack = if k > 0.88 && d < 0.85 { js::pow(clamp01(1.0 - t / (cool * 2.0)), 1.2) * (1.15 - d) * 0.8 } else { 0.0 };
            let h = js::max(tt, crack);
            if h > 0.06 {
                let c = hr[js::min(n - 1.0, ((1.0 - js::min(1.0, h)) * (n - 1.0)).floor()) as usize];
                p.dot(x, y, c, fade);
                if (js::i32(x) & 3) == 0 || crack > tt {
                    p.glow(x + 0.5, y, 6.0, c, 0.18 * h * fade);
                }
            } else {
                p.dot(x, y, if d < 0.5 { s1 } else { s2 }, (if d < 0.95 - k * 0.3 { 1.0 } else { 1.0 - d }) * fade);
            }
            x += 1.0;
        }
        y += 1.0;
    }
    p.on(was);
}

/// A point of a burning thing's trail: `{ x, y, t }`.
#[derive(Clone, Copy, Debug)]
pub struct TrailPt {
    pub x: f64,
    pub y: f64,
    pub t: f64,
}

/// A Bits entry with the extra fields the explosions hang on it (JS adds them to the Bits object freely):
/// heat (`b.heat ?? 0`), pvy, dusted, thud, pts.
#[derive(Clone, Debug)]
pub struct Rock {
    pub b: Bit,
    pub heat: f64,
    pub pvy: f64,
    pub dusted: bool,
    pub thud: bool,
    pub pts: Option<Vec<TrailPt>>,
}
impl Rock {
    pub fn new(b: Bit, heat: f64) -> Rock {
        Rock { b, heat, pvy: f64::NAN, dusted: false, thud: false, pts: None }
    }
}

/// The toolkit's Bits (same update) over `Rock`s, so the extra fields travel with each entry.
pub struct Rocks {
    pub list: Vec<Rock>,
    pub ground: Box<dyn Fn(f64) -> f64 + Send>,
}
impl Rocks {
    pub fn new(ground: Box<dyn Fn(f64) -> f64 + Send>) -> Rocks {
        Rocks { list: Vec::new(), ground }
    }
    pub fn add(&mut self, mut r: Rock) {
        r.b.max = r.b.life;
        self.list.push(r);
    }
    pub fn update(&mut self, dt: f64) {
        let mut i = self.list.len();
        while i > 0 {
            i -= 1;
            let b = &mut self.list[i].b;
            b.life -= dt;
            if b.life <= 0.0 {
                self.list.remove(i);
                continue;
            }
            if b.rest {
                continue;
            }
            b.vy += GRAVITY * b.g * dt;
            b.vx -= b.vx * b.drag * dt;
            b.vy -= b.vy * b.drag * dt;
            b.x += b.vx * dt;
            b.y += b.vy * dt;
            b.a += b.va * dt;
            let floor = (self.ground)(b.x);
            let sp = b.vy;
            if b.g <= 0.0 || b.y < floor || sp <= 0.0 {
                continue;
            }
            b.y = floor - 0.01;
            if b.kind == B::DRIP {
                b.life = 0.0;
            } else if b.bounce > 0.0 && sp > 70.0 {
                b.vy = -sp * b.bounce;
                b.vx *= 0.7;
                b.va *= 0.6;
            } else {
                b.rest = true;
                b.vx = 0.0;
                b.vy = 0.0;
            }
        }
    }
}

/// A rock: a lit side, a shaded side and an outline, turning as it spins. heat (0..1) makes it molten.
pub fn rock(p: &mut Painter, b: &Bit, heat: f64, st: &Stone, fr: &[u32]) {
    let ol = outline();
    let r = 0.6 + b.s * 0.75;
    let fade = js::min(1.0, b.life / 0.5);
    let lx = js::cos(b.a) * r * 0.4;
    let ly = js::sin(b.a) * r * 0.4;
    let (bx, by) = (b.x, b.y);
    p.shade(bx - r - 1.0, by - r - 1.0, bx + r + 1.0, by + r + 1.0, |x, y, out| {
        let dx = x - bx;
        let dy = y - by;
        let d = js::hypot(dx * 1.15, dy);
        if d > r + 0.9 {
            return 0;
        }
        out.a = fade;
        if d > r {
            return ol;
        }
        let lit = dx * lx + dy * ly;
        if heat > 0.08 {
            let g = heat * (1.1 - d / (r + 0.5)) + if lit > 0.3 { heat * 0.45 } else { 0.0 };
            if g > 0.5 {
                return fr[if g > 1.0 { 1 } else if g > 0.8 { 2 } else if g > 0.62 { 3 } else { 4 }];
            }
            if g > 0.32 {
                return fr[5];
            }
        }
        if lit < -0.4 {
            st.light
        } else if lit > 0.6 {
            st.shade
        } else {
            st.body
        }
    });
    if heat > 0.05 {
        p.glow(bx, by, r * 2.0 + 3.0, fr[3], 0.32 * heat * fade);
    }
}

pub const NO_BOX: [f64; 4] = [f64::NEG_INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::INFINITY];

/// Light hugging the upper half of a circle of radius R at (x, y), falling off over width w. box (local)
/// keeps it inside a canvas (JS default: `NO_BOX`).
#[allow(clippy::too_many_arguments)]
pub fn glow_dome(p: &mut Painter, x: f64, y: f64, big_r: f64, w: f64, c: u32, k: f64, bx: [f64; 4]) {
    if k <= 0.004 || w < 1.0 {
        return;
    }
    p.shade(js::max(bx[0], x - big_r - w), js::max(bx[1], y - big_r - w), js::min(bx[2], x + big_r + w), js::min(bx[3], y + 0.5), |px, py, out| {
        let d = (js::hypot(px - x, py - y) - big_r).abs() / w;
        if d >= 1.0 {
            return 0;
        }
        out.l = c;
        out.k = (1.0 - d) * (1.0 - d) * k;
        0
    });
}

/// A burning thing's trail: pts (oldest first) at time t, fire near the head, thin smoke behind.
/// JS defaults: life 0.5, w 1, heat 1.
#[allow(clippy::too_many_arguments)]
pub fn trail(p: &mut Painter, pts: &[TrailPt], t: f64, fr: &[u32], sm: &[u32], life: f64, w: f64, heat: f64) {
    let was = p.layer();
    let mut lx = f64::NAN;
    let mut ly = f64::NAN;
    for q in pts.iter().rev() {
        let age = (t - q.t) / life;
        if age >= 1.0 {
            break;
        }
        if js::hypot(q.x - lx, q.y - ly) < 1.6 {
            continue;
        }
        lx = q.x;
        ly = q.y;
        let r = w * (0.7 + age * 2.6);
        if age < 0.12 * heat {
            p.on(Layer::Base);
            p.circle(q.x, q.y - age * 6.0, r * 0.8, fr[if age < 0.05 { 3 } else { 5 }], 1.0);
        } else {
            p.on(Layer::Front);
            p.disc(q.x, q.y - age * 6.0, r, sm[js::min(sm.len() as f64 - 1.0, 1.0 + (age * 3.0).floor()) as usize], 0.55 * (1.0 - age));
        }
    }
    p.on(was);
}

/// Draw a particle system's GRIT as dirt in flight: fast bits stretch into short streaks, slow ones are chips.
pub fn draw_dirt(p: &mut Painter, ps: &mut Particles, pass: Pass) {
    let was = p.layer();
    p.on(Layer::Base);
    let all = std::mem::take(&mut ps.list);
    ps.list = all.iter().filter(|q| q.k != P::GRIT).copied().collect();
    ps.draw(p, Some(pass));
    ps.list = all;
    if pass == Pass::Back {
        p.on(was);
        return;
    }
    for q in &ps.list {
        if q.k != P::GRIT || q.delay > 0.0 {
            continue;
        }
        let k = q.life / q.max;
        let sp = js::hypot(q.vx, q.vy);
        if k < 0.25 && k * 4.0 < 0.5 {
            continue;
        }
        if sp > 140.0 {
            let l = js::min(5.0, sp * 0.012);
            let ux = q.vx / sp;
            let uy = q.vy / sp;
            let col = q.col;
            p.line(q.x - ux * l, q.y - uy * l, q.x, q.y, |u: f64| if u < 0.5 { scale(col, 0.7) } else { col }, 1.0);
        } else {
            p.px(q.x, q.y, q.col);
            if q.size >= 2.0 {
                p.px(q.x + 1.0, q.y, q.col);
                p.px(q.x, q.y + 1.0, scale(q.col, 0.8));
                p.px(q.x + 1.0, q.y + 1.0, scale(q.col, 0.7));
            }
        }
    }
    p.on(was);
}

/// A crater in the floor at x: a dark pit with its far wall lit, a lip of dirt, loose earth. JS default a = 1.
pub fn crater(p: &mut Painter, e: &[u32], x: f64, r: f64, k: f64, a: f64) {
    if k <= 0.0 || a <= 0.0 {
        return;
    }
    let was = p.layer();
    p.on(Layer::Back);
    let n = e.len();
    let rx = r * k;
    let ry = js::max(1.5, r * 0.17 * k);
    let mut py = -1.0;
    while py <= ry.ceil() + 1.0 {
        let mut px = (-rx - 1.0).floor();
        while px <= (rx + 1.0).ceil() {
            let dx = (px + 0.5) / rx;
            let dy = (py + 0.5 - ry * 0.35) / ry;
            let d = (dx * dx + dy * dy).sqrt();
            if d <= 1.08 {
                // the pit: darkest at its far side under the lit rim, the near wall a step lighter
                let c = if d > 0.92 {
                    if dy < 0.0 { e[n - 2] } else { e[2] }
                } else if dy < -0.2 {
                    e[0]
                } else if dy < 0.35 {
                    e[1]
                } else {
                    e[2]
                };
                p.dot(x + px, py, c, a);
            }
            px += 1.0;
        }
        py += 1.0;
    }
    // the lip: dirt heaped up either side, lit on top, and a scatter of loose earth
    for s in [-1.0, 1.0] {
        for i in 0..9 {
            let i = i as f64;
            let u = i / 8.0;
            let h = js::round(js::sin(PI * u) * 2.2 * k + (if rand!(i, if s > 0.0 { 3 } else { 4 }) < 0.4 { 1.0 } else { 0.0 }) * k);
            let hx = x + s * (rx * 0.82 + u * r * 0.55);
            let mut j = 0.0;
            while j <= h {
                p.dot(hx, -j, if j == h { e[n - 2] } else if j == h - 1.0 { e[3] } else { e[2] }, a);
                j += 1.0;
            }
        }
    }
    for i in 0..26 {
        let i = i as f64;
        let s = if rand!(i, 7) < 0.5 { -1.0 } else { 1.0 };
        let d = rx * (1.05 + rand!(i, 8) * 1.4);
        let y = js::round(rand!(i, 9) * 3.0) - 1.0;
        if rand!(i, 10) < k {
            p.dot(x + s * d, y, if rand!(i, 11) < 0.5 { e[3] } else { e[2] }, a);
        }
    }
    p.on(was);
}

/// A hemisphere of white-hot air on the floor at x, radius r; k 1 → 0 as it dies.
pub fn dome(p: &mut Painter, f: &[u32], x: f64, r: f64, k: f64) {
    let e = 1.4 / r;
    p.shade(x - r - 1.5, -r - 1.5, x + r + 1.5, 0.5, |px, py, _| {
        let d = js::hypot(px - x, py) / r;
        if d > 1.0 + e {
            return 0;
        }
        if d > 1.0 {
            f[2]
        } else if d > 0.8 {
            if k > 0.45 { f[6] } else { f[5] }
        } else if d > 0.5 {
            if k > 0.45 { WHITE } else { f[6] }
        } else if k > 0.2 {
            WHITE
        } else {
            f[6]
        }
    });
}

/// A lobe of a billowing cloud, shaded like a ball (see the JS doc). JS defaults: z 0, dark 0, style 0.
#[allow(clippy::too_many_arguments)]
pub fn lobe(p: &mut Painter, x: f64, y: f64, r: f64, fr: &[u32], sm: &[u32], fire: f64, glow: f64, a: f64, z: f64, dark: f64, style: f64) {
    if r < 0.7 || a <= 0.01 {
        return;
    }
    let n = fr.len() as f64;
    let m = sm.len() as f64;
    let back = if z < -0.35 { 1.0 } else { 0.0 };
    let rim = 1.0 - js::min(0.35, 1.6 / r);
    let seam = 1.0 - js::min(0.3, 1.3 / r);
    // the soft edge: a step more see-through than the body, less of a step as the whole lobe thins
    let dd = |i: f64| sm[js::min(m - 1.0, i + back + dark) as usize];
    let soft = 0.55 + 0.4 * (1.0 - js::min(1.0, a));
    let px = |p: &mut Painter, lx: f64, ly: f64, sx: f64, sy: f64| {
        let dx = (lx - x) / r;
        let dy = (ly - y) / r;
        let d2 = dx * dx + dy * dy;
        if d2 > 1.0 {
            return;
        }
        let d = d2.sqrt();
        let nz = (1.0 - d2).sqrt();
        let sky = -0.5 * dx - 0.66 * dy + 0.56 * nz;
        let v = fire * (1.32 - 0.78 * d) + 0.14 * sky * fire;
        let c;
        let mut k = 0.0;
        let mut solid = false;
        if v > 0.44 {
            let mut i = js::min(n - 3.0, js::max(0.0, ((1.3 - v) * (n - 1.0) * 0.78).floor()));
            if d > seam {
                i = js::min(6.0, js::max(4.0, i + 2.0));
            } else if d > seam - 0.22 {
                i = js::min(n - 3.0, i + 1.0);
            }
            c = fr[i as usize];
            k = 0.05 * fire;
            solid = true;
        } else if style != 0.0 && !style.is_nan() {
            let lam = -0.42 * dx - 0.78 * dy + 0.46 * nz;
            if lam > 0.66 && d > 0.4 {
                c = dd(0.0);
            } else if lam > 0.16 {
                c = dd(1.0);
            } else if lam > -0.3 {
                c = dd(2.0);
            } else {
                let c0 = dd(if lam < -0.64 { 4.0 } else { 3.0 });
                let g = glow * (0.6 + 0.4 * dy);
                if g > 0.55 {
                    c = fr[if g > 0.8 { 5 } else { 6 }];
                    k = 0.08 * g;
                } else if g > 0.34 {
                    c = mix(c0, fr[6], 0.6);
                } else if g > 0.16 {
                    c = mix(c0, fr[7], 0.45);
                } else {
                    c = c0;
                }
            }
        } else {
            let g = glow * (0.82 * dy + 0.3 * nz);
            if g > 0.45 {
                c = fr[if g > 0.66 { 4 } else { 5 }];
                k = 0.1 * glow;
            } else if g > 0.3 {
                c = fr[6];
            } else if g > 0.2 {
                c = fr[7];
            } else {
                let s = sky * 0.5 + 0.5;
                c = dd(if s > 0.8 {
                    0.0
                } else if s > 0.62 {
                    1.0
                } else if s > 0.42 {
                    2.0
                } else if s > 0.22 {
                    3.0
                } else {
                    4.0
                });
            }
        }
        p.blend_px(sx, sy, c, if solid || d <= rim { a } else { a * soft });
        if k > 0.0 {
            p.add(sx, sy, c, k);
        }
    };
    if p.sn != 0.0 || p.cs != 1.0 {
        p.each(x - r, y - r, x + r, y + r, px);
        return;
    }
    // unrotated (the usual case): walk the screen pixels directly
    let ax = p.tx + (x - r) * p.fx;
    let bx = p.tx + (x + r) * p.fx;
    let sx0 = js::max(p.ox, js::min(ax, bx).floor());
    let sx1 = js::min(p.ox + p.w - 1.0, js::max(ax, bx).ceil());
    let sy0 = js::max(p.oy, (p.ty + y - r).floor());
    let sy1 = js::min(p.oy + p.h - 1.0, (p.ty + y + r).ceil());
    let mut sy = sy0;
    while sy <= sy1 {
        let ly = sy + 0.5 - p.ty;
        let q = (ly - y) / r;
        if q * q >= 1.0 {
            sy += 1.0;
            continue;
        }
        // only the span of this row inside the circle
        let hw = r * (1.0 - q * q).sqrt();
        let cx = p.tx + x * p.fx;
        let mut sx = js::max(sx0, (cx - hw - 0.5).floor());
        let e = js::min(sx1, (cx + hw).ceil());
        while sx <= e {
            let lx = (sx + 0.5 - p.tx) * p.fx;
            px(p, lx, ly, sx, sy);
            sx += 1.0;
        }
        sy += 1.0;
    }
}

/// `new Plume(R, o)` options with the JS defaults (`PlumeOpts::DEFAULT`). fray: `[t0, rate, t1]` (t1 ?? Infinity:
/// pass `f64::INFINITY`).
#[derive(Clone, Copy, Debug)]
pub struct PlumeOpts {
    pub x: f64,
    pub y: f64,
    pub rise: f64,
    pub tau: f64,
    pub drift: f64,
    pub tube: [f64; 2],
    pub ring: [f64; 2],
    pub grow: f64,
    pub n: f64,
    pub size: [f64; 2],
    pub swell: f64,
    pub spin: f64,
    pub spin_tau: f64,
    pub heat: f64,
    pub cool: f64,
    pub under: f64,
    pub tilt: f64,
    pub squash: f64,
    pub fade: [f64; 2],
    pub glow: f64,
    pub spread: f64,
    pub style: f64,
    pub inner: bool,
    pub hollow: bool,
    pub fray: Option<[f64; 3]>,
}
impl PlumeOpts {
    pub const DEFAULT: PlumeOpts = PlumeOpts {
        x: 0.0,
        y: -20.0,
        rise: 100.0,
        tau: 1.2,
        drift: 4.0,
        tube: [8.0, 20.0],
        ring: [1.0, 18.0],
        grow: 0.9,
        n: 40.0,
        size: [5.0, 10.0],
        swell: 0.5,
        spin: 2.4,
        spin_tau: 1.6,
        heat: 1.15,
        cool: 0.45,
        under: 0.5,
        tilt: 0.2,
        squash: 0.7,
        fade: [4.0, 6.0],
        glow: 1.0,
        spread: 10.0,
        style: 0.0,
        inner: false,
        hollow: false,
        fray: None,
    };
}

#[derive(Clone, Copy, Debug)]
pub struct PlumeLobe {
    pub th: f64,
    pub ph: f64,
    pub j: f64,
    pub s: f64,
    pub h: f64,
    pub dx: f64,
    pub dy: f64,
    pub f: f64,
    pub gv: f64,
}

/// `shape()`: its centre and radii.
#[derive(Clone, Copy, Debug)]
pub struct PlumeShape {
    pub x: f64,
    pub y: f64,
    pub tube: f64,
    pub ring: f64,
    pub g: f64,
}

/// One lobe where it is at a time (`lobesAt`).
#[derive(Clone, Copy, Debug)]
pub struct LobeAt {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub up: f64,
    pub out: f64,
    pub heat: f64,
    pub gv: f64,
    pub fade: f64,
    pub r: f64,
    pub d: f64,
    pub c: f64,
}

/// A rolling fireball (see the JS doc). `update(dt, on_fray)` takes the JS `onFray` hook.
pub struct Plume {
    pub o: PlumeOpts,
    pub r: Rng,
    pub t: f64,
    pub roll: f64,
    pub lobes: Vec<PlumeLobe>,
}
impl Plume {
    pub fn new(r: Rng, o: PlumeOpts) -> Plume {
        // spread over the ring evenly: the roll angle on a golden-ratio walk, the turn round the axis in order
        let lobes = (0..o.n as usize)
            .map(|i| {
                let i = i as f64;
                let th = TAU * ((i * 0.618034 + r.range(-0.08, 0.08)) % 1.0);
                let ph = (TAU * (i + r.range(-0.35, 0.35))) / o.n;
                let j = r.range(PLUME_J[0], PLUME_J[1]);
                let s = r.range(o.size[0], o.size[1]);
                let h = r.range(-0.22, 0.08);
                let dx = r.range(PLUME_DX[0], PLUME_DX[1]);
                let dy = r.range(PLUME_DY[0], PLUME_DY[1]);
                let f = r.range(-0.9, 0.5);
                let gv = r.range(0.55, 1.15);
                PlumeLobe { th, ph, j, s, h, dx, dy, f, gv }
            })
            .collect();
        Plume { o, r, t: 0.0, roll: 0.0, lobes }
    }
    pub fn shape_at(&self, t: f64) -> PlumeShape {
        let o = &self.o;
        let u = js::max(0.0, t);
        let g = 1.0 - js::exp(-u / o.grow);
        PlumeShape {
            x: o.x,
            y: o.y - o.rise * (1.0 - js::exp(-u / o.tau)) - o.drift * u,
            tube: o.tube[0] + (o.tube[1] - o.tube[0]) * g,
            ring: o.ring[0] + (o.ring[1] - o.ring[0]) * g,
            g,
        }
    }
    pub fn shape(&self) -> PlumeShape {
        self.shape_at(self.t)
    }
    pub fn hot_at(&self, t: f64) -> f64 {
        clamp01(self.o.heat - self.o.cool * t + 0.3)
    }
    pub fn hot(&self) -> f64 {
        self.hot_at(self.t)
    }
    /// How strongly the inside still glows (0..1), lingering well after the fire has gone.
    pub fn ember_at(&self, t: f64) -> f64 {
        clamp01((self.o.heat - self.o.cool * t + 1.0) / 1.1)
    }
    pub fn ember(&self) -> f64 {
        self.ember_at(self.t)
    }
    fn span(s: &PlumeShape) -> f64 {
        let v = s.ring + s.tube;
        if v == 0.0 || v.is_nan() { 1.0 } else { v }
    }
    /// where every lobe is at time t
    pub fn lobes_at(&self, t: f64) -> Vec<LobeAt> {
        let o = &self.o;
        let s = self.shape_at(t);
        let base = o.heat - o.cool * t;
        let span = Self::span(&s);
        let mut list = Vec::with_capacity(self.lobes.len());
        for q in &self.lobes {
            let fade = 1.0 - smooth(o.fade[0] + q.f, o.fade[1] + q.f * 0.5, t);
            let loose = js::pow(smooth(o.fade[0] - 1.8 + q.f, o.fade[1], t), 1.5) * o.spread;
            if fade <= 0.0 {
                continue;
            }
            let th = q.th - self.roll;
            let rt = s.tube * (1.0 + q.j);
            let rho = s.ring + rt * js::cos(th);
            let up = js::sin(th);
            let xx = rho * js::cos(q.ph);
            let zz = rho * js::sin(q.ph);
            // the outside cools first; the underside keeps its heat, fed from below
            let heat = base + q.h - 0.18 * js::max(0.0, js::cos(th)) * clamp01(t * 2.0) + o.under * js::max(0.0, -up) * clamp01(base + 0.6);
            let r = q.s * (0.5 + 0.5 * s.g) * (1.0 + o.swell * clamp01(1.0 - heat)) * (1.0 + PLUME_RAGGED * (1.0 - fade));
            list.push(LobeAt {
                x: s.x + xx + q.dx * loose,
                y: s.y - rt * up * o.squash + zz * o.tilt + q.dy * loose,
                z: zz / span,
                up,
                out: js::cos(th),
                heat,
                gv: q.gv,
                fade,
                r,
                d: js::hypot(xx, zz) / span,
                c: 1.0 - js::min(1.0, xx.abs() / span),
            });
        }
        list.sort_by(|a, b| (a.z - b.z).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
        list
    }
    /// `update(dt)`; on_fray is the JS `onFray(x, y, r, ux, uy)` (null → None).
    pub fn update(&mut self, dt: f64, on_fray: Option<&mut dyn FnMut(f64, f64, f64, f64, f64)>) {
        self.t += dt;
        let o = self.o;
        self.roll += o.spin * (0.12 + 0.88 * js::exp(-self.t / o.spin_tau)) * dt;
        // late on, the rim frays: lobes on the outside shed small puffs that drift off and thin
        if let (Some(fray), Some(on_fray)) = (o.fray, on_fray) {
            if self.t > fray[0] && self.t < fray[2] {
                let s = self.shape();
                let k = fray[1] * dt * smooth(fray[0], fray[0] + 1.0, self.t);
                for e in self.lobes_at(self.t) {
                    if e.out < 0.2 || !self.r.chance(k * e.fade) {
                        continue;
                    }
                    let ux = e.x - s.x;
                    let uy = e.y - s.y;
                    let h = js::hypot(ux, uy);
                    let l = if h == 0.0 || h.is_nan() { 1.0 } else { h };
                    on_fray(e.x + (ux / l) * e.r * 0.6, e.y + (uy / l) * e.r * 0.6, e.r, ux / l, uy / l);
                }
            }
        }
    }
    /// `draw(p, FR, SM, { mid })`; mid is drawn between the far and near lobes.
    pub fn draw(&self, p: &mut Painter, fr: &[u32], sm: &[u32], mut mid: Option<&mut dyn FnMut(&mut Painter)>) {
        let o = &self.o;
        let t = self.t;
        if t >= o.fade[1] + 0.5 {
            return;
        }
        let s = self.shape_at(t);
        let base = o.heat - o.cool * t;
        let span = Self::span(&s);
        let list = self.lobes_at(t);
        let age = clamp01(t / o.fade[1]);
        let ee = self.ember_at(t);
        let reach = 0.3 + 1.15 * ee;
        let mut drawn = false;
        for e in &list {
            if !drawn && e.z >= 0.0 {
                if let Some(m) = mid.as_mut() {
                    drawn = true;
                    m(p);
                }
            }
            let h = e.heat;
            let fade = e.fade;
            let fire = clamp01((h - 0.2) / 0.75);
            let glow = if o.inner {
                ee * clamp01((reach - e.d) / 0.45) * (0.45 + 0.55 * js::max(0.0, -e.up)) * e.gv * o.glow
            } else {
                clamp01((base + 0.45) / 0.85) * o.glow * (0.4 + 0.35 * js::max(0.0, -e.up) + 0.4 * e.c) * e.gv
            };
            let dark = (if age > 0.72 { 1.0 } else { 0.0 }) + (if o.hollow && e.up < -0.35 { 1.0 } else { 0.0 });
            lobe(p, e.x, e.y, e.r, fr, sm, fire, glow, fade * (0.82 + 0.18 * fire), e.z, dark, o.style);
            if fire > 0.25 {
                p.glow(e.x, e.y, e.r * PLUME_LOBE_GLOW[0] + PLUME_LOBE_GLOW[1], fr[2], PLUME_LOBE_GLOW[2] * fire);
            }
        }
        if !drawn {
            if let Some(m) = mid.as_mut() {
                m(p);
            }
        }
        let hot = self.hot_at(t);
        if hot > 0.0 {
            p.glow(s.x, s.y, span * PLUME_HEAT_GLOW[0] + PLUME_HEAT_GLOW[1], fr[3], PLUME_HEAT_GLOW[2] * hot * o.glow);
        }
        if o.inner && ee > 0.05 {
            p.glow(s.x, s.y + s.tube * PLUME_INNER_DROP, span * (PLUME_INNER_GLOW[0] + PLUME_INNER_GLOW[1] * ee) + PLUME_INNER_GLOW[2], fr[4], PLUME_INNER_GLOW[3] * ee * ee);
        }
    }
}

/// `new Column(R, o)` options. JS defaults: w 7, foot 16, speed 70, size [5, 8], n 18, sway 2.5, fade 0.5, style 0.
#[derive(Clone, Copy, Debug)]
pub struct ColumnOpts {
    pub w: f64,
    pub foot: f64,
    pub speed: f64,
    pub size: [f64; 2],
    pub n: f64,
    pub sway: f64,
    pub fade: f64,
    pub style: f64,
}
impl ColumnOpts {
    pub const DEFAULT: ColumnOpts = ColumnOpts { w: 7.0, foot: 16.0, speed: 70.0, size: [5.0, 8.0], n: 18.0, sway: 2.5, fade: 0.5, style: 0.0 };
}

#[derive(Clone, Copy, Debug)]
pub struct ColumnLobe {
    pub y: f64,
    pub x: f64,
    pub s: f64,
    pub ph: f64,
    pub a: f64,
    pub v: f64,
}

/// A rising column: lobes boil up a stem from the floor into whatever sits on top.
pub struct Column {
    pub r: Rng,
    pub o: ColumnOpts,
    pub t: f64,
    pub lobes: Vec<ColumnLobe>,
    pub acc: f64,
}
impl Column {
    pub fn new(r: Rng, o: ColumnOpts) -> Column {
        Column { r, o, t: 0.0, lobes: Vec::new(), acc: 0.0 }
    }
    pub fn spawn(&mut self, y: f64) {
        let r = &self.r;
        let o = &self.o;
        let x = r.range(COLUMN_X[0], COLUMN_X[1]);
        let s = r.range(o.size[0], o.size[1]);
        let ph = r.range(0.0, TAU);
        let v = r.range(0.8, 1.2);
        self.lobes.push(ColumnLobe { y, x, s, ph, a: 0.0, v });
    }
    pub fn update(&mut self, dt: f64, top: f64, feed: f64) {
        let o = self.o;
        let l = js::max(10.0, -top);
        self.t += dt;
        if feed > 0.0 {
            self.acc += dt * feed * o.n * (o.speed / l);
            while self.acc > 1.0 {
                self.spawn(-1.0);
                self.acc -= 1.0;
            }
        }
        let mut i = self.lobes.len();
        while i > 0 {
            i -= 1;
            let b = &mut self.lobes[i];
            let u = clamp01(-b.y / l);
            b.y -= o.speed * b.v * (0.45 + 0.55 * js::min(1.0, -b.y / 24.0)) * dt;
            b.a = js::min(1.0, b.a + dt * 4.0);
            if b.y < top || (feed <= 0.0 && {
                b.a -= dt * (2.0 - u);
                b.a <= 0.0
            }) {
                self.lobes.remove(i);
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, p: &mut Painter, top: f64, fr: &[u32], sm: &[u32], fire: f64, glow: f64) {
        let o = &self.o;
        let l = js::max(10.0, -top);
        // draw from the top down so the foot sits in front
        let mut list = self.lobes.clone();
        list.sort_by(|a, b| (a.y - b.y).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
        for b in &list {
            let u = clamp01(-b.y / l);
            let foot = js::pow(1.0 - u, 4.0);
            let w = o.w + o.foot * foot;
            let x = b.x * w * COLUMN_FILL + js::sin(self.t * 1.7 + b.ph + u * 3.0) * o.sway * u;
            let r = b.s * (COLUMN_R[0] + COLUMN_R[1] * foot + COLUMN_R[2] * u) * js::min(1.0, b.a * 1.5);
            let end = 1.0 - smooth(0.85, 1.0, u);
            lobe(
                p,
                x,
                b.y - r * 0.3 * foot,
                r,
                fr,
                sm,
                clamp01(fire * (1.1 - u * 0.9)),
                glow * smooth(0.55, 1.0, u),
                js::min(1.0, b.a) * end * 0.9,
                0.0,
                if u > 0.5 { 0.0 } else { 1.0 },
                o.style,
            );
        }
    }
}

// ---- reach: how far what the helpers above draw can go, for the effects' `geometry` fns. The numbers mirror the
// engine's (`Particles::update_with`, `Particles::draw`) and the drawing's own.

/// A disc of `FADE_R` times a soft particle's size must fit inside the edges `fade_edges` clears.
pub const FADE_R: f64 = 1.65;
/// What `Particles::update_with` does to a FIRE puff: a sway of up to 30 px/s², a rise of 95, drag 5 and 3.2.
pub const FIRE_SWAY: f64 = 30.0;
pub const FIRE_RISE: f64 = 95.0;
pub const FIRE_DRAG: [f64; 2] = [5.0, 3.2];
/// A SMOKES puff burns out into smoke at this share of its speed, rising 6, at this share of its size.
pub const FIRE_SMOKE_SPEED: f64 = 0.6;
pub const FIRE_SMOKE_RISE: f64 = 6.0;
pub const FIRE_SMOKE_SIZE: [f64; 2] = [0.7, 0.85];
/// Its life, plain and big.
pub const FIRE_SMOKE_LIFE: [[f64; 2]; 2] = [[0.8, 1.4], [1.3, 2.3]];
/// `Particles::draw` of a SPARK: a line 9 cells behind its head and a glow of 3.
pub const SPARK_R: f64 = 9.5;
/// A BRAND: a ring of 1.6 and a glow of 7 at 0.45; it falls at 0.8 of gravity with drag 0.9 along x.
pub const BRAND_R: f64 = 1.6;
pub const BRAND_GLOW: [f64; 2] = [7.0, 0.45];
pub const BRAND_FALL: f64 = 0.8;
pub const BRAND_DRAG: f64 = 0.9;
/// A BRAND sheds FIRE puffs (size up to 1.7 * 1.1) that leave at a tenth of its speed, rising 10 and sideways 7;
/// they live 0.32 s, and 40% of them burn out into smoke.
pub const BRAND_TRAIL: [f64; 2] = [0.1, 10.0];
pub const BRAND_TRAIL_SIDE: f64 = 7.0;
pub const BRAND_TRAIL_LIFE: f64 = 0.32;
pub const BRAND_TRAIL_SIZE: f64 = 1.7 * 1.1;
/// A `Blazes` fire: its puffs (size up to 2.8 of its power, 30% smoke, one in 17 an ember) rise off the floor.
pub const BLAZE_GLOW: [f64; 3] = [6.0, 5.0, 0.3];
pub const BLAZE_PUFF: f64 = 2.8;
pub const BLAZE_PUFF_V: [[f64; 2]; 2] = [[-6.0, 6.0], [-30.0, -12.0]];
pub const BLAZE_PUFF_LIFE: f64 = 0.6;
pub const BLAZE_EMBER_V: [[f64; 2]; 2] = [[-15.0, 15.0], [-45.0, -15.0]];
pub const BLAZE_EMBER_LIFE: f64 = 1.4;
/// A rock (`rock`): a box of its radius `0.6 + 0.75 s` and a cell, a glow of `2r + 3` at 0.32 when molten.
pub const ROCK_R: [f64; 2] = [0.6, 0.75];
pub const ROCK_GLOW: [f64; 3] = [2.0, 3.0, 0.32];
/// How far a rock's own drawing reaches past its centre: the box of radius `r + 1` and its glow.
pub fn rock_over(s: f64, molten: bool) -> f64 {
    let r = ROCK_R[0] + ROCK_R[1] * s;
    let body = r + 1.5;
    if molten { js::max(body, glow_radius(ROCK_GLOW[0] * r + ROCK_GLOW[1], ROCK_GLOW[2]) + 0.5) } else { body }
}

/// What `cull` (and then `fade_edges`) keeps of a particle system: the box of the cull, as an `Extent`.
#[derive(Clone, Copy, Debug)]
pub struct Pen {
    bx: Extent,
    fade: bool,
}
impl Pen {
    /// `cull(ps, x0, y0, x1, y1)`.
    pub fn cull(x0: f64, y0: f64, x1: f64, y1: f64) -> Pen {
        Pen { bx: Extent::new(-x0, -y0, x1, y1), fade: false }
    }
    /// `cull` and then `fade_edges(ps, x0, x1, _, y1)`: soft particles go before they reach the sides or the bottom.
    pub fn fade(x0: f64, y0: f64, x1: f64, y1: f64) -> Pen {
        Pen { bx: Extent::new(-x0, -y0, x1, y1), fade: true }
    }
    /// A loop that drops bodies whose x is within `m` of `x0` or `x1` (nothing is cut above or below).
    pub fn sides(self, m: f64) -> Pen {
        Pen { bx: Extent::new(self.bx.l - m, f64::INFINITY, self.bx.r - m, f64::INFINITY), fade: false }
    }
    /// What bodies whose centres reach `e` draw, each reaching `over` past its centre.
    pub fn keep(&self, e: Extent, over: f64) -> Extent {
        e.intersect(self.bx).grow(over)
    }
    /// The same for soft bodies (smoke, dust, vapour) of `size`: with `fade_edges`, a disc of `FADE_R * size` fits.
    pub fn soft(&self, e: Extent, size: f64, over: f64) -> Extent {
        if !self.fade {
            return self.keep(e, over);
        }
        let r = FADE_R * size;
        e.intersect(Extent::new(self.bx.l - r, self.bx.t, self.bx.r - r, self.bx.b - r)).grow(over)
    }
    /// `keep` for the box a `bounds` helper returned already grown by `over`.
    pub fn clip(&self, drawn: Extent, over: f64) -> Extent {
        self.keep(drawn.grow(-over), over)
    }
    /// `soft` for such a box.
    pub fn clip_soft(&self, drawn: Extent, size: f64, over: f64) -> Extent {
        self.soft(drawn.grow(-over), size, over)
    }
}

/// FIRE puff centres: `lift` is what a `draft` adds to the rise.
pub fn fire(f: &Fly, lift: f64) -> Extent {
    drift(f, [-FIRE_SWAY, FIRE_SWAY], [-FIRE_RISE - lift, -FIRE_RISE], FIRE_DRAG[0], FIRE_DRAG[1])
}
/// How far a FIRE puff of `size` draws past its centre: its tongue (1.32 r) or its glow (`2.4 r + 2` at 0.18).
pub fn fire_over(size: f64) -> f64 {
    js::max(1.32 * size + 0.5, glow_radius(2.4 * size + 2.0, 0.18) + 0.5)
}
/// Where the SMOKES puffs of `f` (FIRE puff centres `fire`) leave smoke, bounded by their speed, and where it goes
/// in `life`: its centres. `lift` as for `fire`.
pub fn fire_smoke(f: &Fly, fire: Extent, lift: f64, big: bool) -> Extent {
    let vx = [js::min(f.vx[0], -FIRE_SWAY / FIRE_DRAG[0]), js::max(f.vx[1], FIRE_SWAY / FIRE_DRAG[0])];
    let vy = [js::min(f.vy[0], -(FIRE_RISE + lift) / FIRE_DRAG[1]), js::max(f.vy[1], -FIRE_RISE / FIRE_DRAG[1])];
    let life = FIRE_SMOKE_LIFE[big as usize][1];
    let s = Fly::over(
        [-fire.l, fire.r],
        [-fire.t, fire.b],
        [FIRE_SMOKE_SPEED * vx[0], FIRE_SMOKE_SPEED * vx[1]],
        [FIRE_SMOKE_SPEED * vy[0] - FIRE_SMOKE_RISE, FIRE_SMOKE_SPEED * vy[1] - FIRE_SMOKE_RISE],
        life,
    );
    drift(&s, [-8.0, 8.0], [-(if big { 23.0 } else { 16.0 }); 2], 1.6, 1.2)
}
/// How far smoke of `size` draws past its centre.
pub fn smoke_over(size: f64, big: bool) -> f64 {
    size * (if big { 1.6 } else { 1.5 }) * 1.05 + 0.5
}
/// The size of the smoke a SMOKES puff of `size` leaves.
pub fn fire_smoke_size(size: f64, big: bool) -> f64 {
    size * FIRE_SMOKE_SIZE[big as usize]
}
/// What a group of FIRE puffs of up to `size` (the `f` flight; `smoky` the share that burns out into smoke, as
/// plain or big smoke) draws inside `pen`.
pub fn fire_group(pen: &Pen, f: &Fly, size: f64, lift: f64, smoky: Option<bool>) -> Extent {
    let c = fire(f, lift);
    let mut e = pen.keep(c, fire_over(size));
    if let Some(big) = smoky {
        let s = fire_smoke_size(size, big);
        e = e.union(pen.soft(fire_smoke(f, c, lift, big), s, smoke_over(s, big)));
    }
    e
}

/// BRAND centres: it falls at 0.8 of gravity with drag 0.9 along x only, and is gone when it reaches the floor.
pub fn brand(f: &Fly, floor: f64) -> Extent {
    let e = drift(f, [0.0; 2], [BRAND_FALL * GRAVITY; 2], BRAND_DRAG, 0.0);
    Extent::new(e.l, e.t, e.r, js::min(e.b, floor))
}
/// How far a BRAND's own drawing reaches past its centre.
pub fn brand_over() -> f64 {
    js::max(BRAND_R + 1.5, glow_radius(BRAND_GLOW[0], BRAND_GLOW[1]) + 0.5)
}
/// The fire and smoke a BRAND sheds, as the box they stray from it, for a brand that leaves at `vx` and `vy`.
pub fn brand_trail(vx: [f64; 2], vy: [f64; 2]) -> (Extent, Extent) {
    let k = BRAND_TRAIL[0];
    let f = Fly::at(0.0, 0.0, BRAND_TRAIL_LIFE).speed([k * vx[0] - BRAND_TRAIL_SIDE, k * vx[1] + BRAND_TRAIL_SIDE], [k * vy[0] - BRAND_TRAIL[1], k * vy[1] - BRAND_TRAIL[1]]);
    let fire_box = fire(&f, 0.0);
    (fire_box, fire_smoke(&f, fire_box, 0.0, false))
}
/// What BRANDs launched as `f` draw inside `pen`, trail of fire and smoke and the fires they start on landing
/// (`power` the strongest of those).
pub fn brands(pen: &Pen, f: &Fly, power: f64) -> Extent {
    let c = brand(f, 0.0);
    let (fire_pad, smoke_pad) = brand_trail(f.vx, f.vy);
    let s = BRAND_TRAIL_SIZE;
    let ss = fire_smoke_size(s, false);
    let landed = pen.keep(c, 0.0);
    pen.keep(c, brand_over())
        .union(pen.keep(c.plus(fire_pad), fire_over(s)))
        .union(pen.soft(c.plus(smoke_pad), ss, smoke_over(ss, false)))
        .union(blazes(pen, [-landed.l, landed.r], power))
}
/// BRANDs thrown from (0, `y`) along a polar angle in `a` at a speed in `sp`, for at most `life`: a slice of the fan
/// that is thrown up less lands sooner (it is gone on the floor, at most one frame of `dt` late), so each slice flies
/// only until it lands.
pub fn brands_fan(pen: &Pen, y: f64, a: [f64; 2], sp: [f64; 2], life: f64, dt: f64, power: f64) -> Extent {
    let g = BRAND_FALL * GRAVITY;
    slices(a, 16, |a| {
        let (_, s) = bounds::trig_range(a);
        let up = js::max(0.0, -s[0]) * sp[1];
        let h = js::max(0.0, -y);
        let land = (up + (up * up + 2.0 * g * h).sqrt()) / g + dt;
        brands(pen, &Fly::at(0.0, y, js::min(life, land)).polar(a, sp), power)
    })
}
/// The little fires a landing starts at x in `xs` (at most `power`): their glow and the puffs, smoke and embers they feed.
pub fn blazes(pen: &Pen, xs: [f64; 2], power: f64) -> Extent {
    let y = -0.25;
    let glow = bounds::glow_reach(0.0, y, BLAZE_GLOW[0] + BLAZE_GLOW[1] * power, BLAZE_GLOW[2] * power);
    let size = BLAZE_PUFF * power;
    let puffs = Fly::over([xs[0] - 1.5, xs[1] + 1.5], [y - 0.6 * size, y], BLAZE_PUFF_V[0], BLAZE_PUFF_V[1], BLAZE_PUFF_LIFE);
    let ember = Fly::over(xs, [y - 1.5; 2], BLAZE_EMBER_V[0], BLAZE_EMBER_V[1], BLAZE_EMBER_LIFE);
    sweep(glow, xs, [0.0; 2])
        .union(fire_group(pen, &puffs, size, 0.0, Some(false)))
        .union(pen.clip(bounds::ember(&ember, 1.0), 4.5))
}

/// Where the floor under a blast burns (`scorch`): rows of cells out to `rx0`, a glow of 6 at up to 0.18 * 1.25.
pub fn scorch_reach(rx0: f64, rows: f64) -> Extent {
    sweep(bounds::glow_reach(0.0, 0.0, 6.0, 0.18 * 1.25), [-rx0 - 1.0, rx0 + 1.0], [0.0, rows - 1.0])
}
/// A `crater` of radius `r` (rim to rim: `r`, lip and loose earth to 2.45 of it).
pub fn crater_reach(r: f64) -> Extent {
    let w = 2.45 * r + 1.0;
    Extent::new(w, 3.5, w, js::max(1.5, 0.17 * r).ceil() + 2.0)
}
/// A `dome` of radius `r` on the floor at x.
pub fn dome_reach(r: f64) -> Extent {
    bounds::box_reach(-r - 1.5, -r - 1.5, r + 1.5, 0.5)
}

/// The shape of a `Plume` the lobes sit on: they roll between 0.55 below and 0.12 over the tube, jitter about
/// `spread` by `dx`, `dy` and grow by a third when ragged.
pub const PLUME_J: [f64; 2] = [-0.55, 0.12];
pub const PLUME_DX: [f64; 2] = [-1.0, 1.0];
pub const PLUME_DY: [f64; 2] = [-1.0, 0.4];
pub const PLUME_RAGGED: f64 = 0.35;
/// Glows: round each lobe (`1.25 r + 2` at 0.07), over the whole (`1.8 span + 14` at 0.32) and inside (up to
/// `1.2 span + 8` at 0.22, from 0.3 tube down).
pub const PLUME_LOBE_GLOW: [f64; 3] = [1.25, 2.0, 0.07];
pub const PLUME_HEAT_GLOW: [f64; 3] = [1.8, 14.0, 0.32];
pub const PLUME_INNER_GLOW: [f64; 4] = [0.5, 0.7, 8.0, 0.22];
pub const PLUME_INNER_DROP: f64 = 0.3;

/// The box of a `Plume` drawn from 0 to `tmax` s: where its lobes can be at any time (they sit within the ring
/// and the tube round the shape, loosening by `spread`), with their radius and glows, and the glows of the whole.
pub fn plume_reach(o: &PlumeOpts, tmax: f64) -> Extent {
    let probe = Plume::new(Rng::new(1.0), PlumeOpts { n: 0.0, ..*o });
    let t1 = js::min(o.fade[1] + 0.5, tmax);
    let mut e = Extent::ZERO;
    for i in 0..=1024 {
        let s = probe.shape_at(t1 * i as f64 / 1024.0);
        let rho = s.ring + (1.0 + PLUME_J[1]) * s.tube;
        let r = o.size[1] * (0.5 + 0.5 * s.g) * (1.0 + o.swell) * (1.0 + PLUME_RAGGED);
        let over = js::max(r + 0.5, glow_radius(PLUME_LOBE_GLOW[0] * r + PLUME_LOBE_GLOW[1], PLUME_LOBE_GLOW[2]) + 0.5);
        let (dx, dy) = (rho + o.spread * PLUME_DX[1] + over, (1.0 + PLUME_J[1]) * s.tube * o.squash + rho * o.tilt.abs() + over);
        e = e.union(Extent::new(dx - s.x, dy - o.spread * PLUME_DY[0] - s.y, dx + s.x, dy + o.spread * PLUME_DY[1] + s.y));
        let span = s.ring + s.tube;
        e = e.union(bounds::glow_reach(s.x, s.y, PLUME_HEAT_GLOW[0] * span + PLUME_HEAT_GLOW[1], PLUME_HEAT_GLOW[2] * o.glow));
        if o.inner {
            e = e.union(bounds::glow_reach(s.x, s.y + s.tube * PLUME_INNER_DROP, span * (PLUME_INNER_GLOW[0] + PLUME_INNER_GLOW[1]) + PLUME_INNER_GLOW[2], PLUME_INNER_GLOW[3]));
        }
    }
    e.grow(1.0)
}
/// The highest `s.y + s.tube * k` a `Plume` reaches over `tmax` s (the stem and the draft stop below it), as a y.
pub fn plume_top(o: &PlumeOpts, tmax: f64, k: f64) -> f64 {
    let probe = Plume::new(Rng::new(1.0), PlumeOpts { n: 0.0, ..*o });
    let mut y = 0.0;
    for i in 0..=1024 {
        let s = probe.shape_at(js::min(o.fade[1] + 0.5, tmax) * i as f64 / 1024.0);
        y = js::min(y, s.y + s.tube * k);
    }
    y
}

/// A `Column`'s lobes: spread by `COLUMN_FILL` of the width, a radius of `COLUMN_R` (foot, taper) of their size.
pub const COLUMN_FILL: f64 = 0.45;
pub const COLUMN_X: [f64; 2] = [-1.0, 1.0];
pub const COLUMN_R: [f64; 3] = [0.75, 0.5, 0.35];
/// A lobe rises at up to `1.2 * speed`; it is gone once above the top.
pub const COLUMN_RISE: f64 = 1.2;
/// Where a `Column` draws: its lobes from the floor up to `top` (a y).
pub fn column_reach(o: &ColumnOpts, top: f64) -> Extent {
    let r = o.size[1] * js::max(COLUMN_R[0] + COLUMN_R[1], COLUMN_R[0] + COLUMN_R[2]) + 0.5;
    let x = COLUMN_X[1] * COLUMN_FILL * (o.w + o.foot) + o.sway + r;
    Extent::new(x, -top + r + COLUMN_RISE * o.speed * SIM_STEP, x, r - 1.0)
}

/// `r.roll([lo, hi])` is `r.range(lo, hi)`: the ranges the effects roll are named consts their `geometry` reads too.
pub trait Roll {
    fn roll(&self, v: [f64; 2]) -> f64;
}
impl Roll for Rng {
    fn roll(&self, v: [f64; 2]) -> f64 {
        self.range(v[0], v[1])
    }
}

/// What `f` reaches over `u` (a range) cut into `n` equal slices, for a launch whose angle and speed both follow
/// `u` (a fan thrown at `-PI / 2 + u * k` slower to the sides): the union of what each slice reaches.
pub fn slices(u: [f64; 2], n: usize, f: impl Fn([f64; 2]) -> Extent) -> Extent {
    (0..n).fold(Extent::ZERO, |e, i| e.union(f([u[0] + (u[1] - u[0]) * i as f64 / n as f64, u[0] + (u[1] - u[0]) * (i + 1) as f64 / n as f64])))
}

/// Bodies thrown from (`at`) plus up to `d` along an angle in `a`, that leave along it at a speed in `sp`: the run
/// along y scaled by `flat` and moved by `lift`. Ranges only (no scan of the launches).
pub fn fan(at: [f64; 2], a: [f64; 2], d: [f64; 2], sp: [f64; 2], flat: f64, lift: f64, life: f64) -> Fly {
    let (c, s) = bounds::trig_range(a);
    let (x, y, vx, vy) = (bounds::times(c, d), bounds::times(s, d), bounds::times(c, sp), bounds::times(s, sp));
    Fly::over([at[0] + x[0], at[0] + x[1]], [at[1] + y[0], at[1] + y[1]], vx, [vy[0] * flat + lift, vy[1] * flat + lift], life)
}

/// The box the heart of a `Plume` fills over `tmax` s (its centre, the ring and the tube round it): where embers and
/// flakes it sheds start.
pub fn plume_core(o: &PlumeOpts, tmax: f64) -> Extent {
    let probe = Plume::new(Rng::new(1.0), PlumeOpts { n: 0.0, ..*o });
    let t1 = js::min(o.fade[1] + 0.5, tmax);
    let mut e = Extent::ZERO;
    for i in 0..=1024 {
        let s = probe.shape_at(t1 * i as f64 / 1024.0);
        let span = s.ring + s.tube;
        e = e.union(bounds::box_reach(s.x - span, s.y - s.tube, s.x + span, s.y + s.tube));
    }
    e
}
