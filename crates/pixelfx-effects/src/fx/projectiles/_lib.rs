//! Shared by the projectile effects (port of `projectiles/_lib.js`): a steady emitter for loops, motion in a
//! projectile's own frame, soft smoke puffs, speed-stretched sparks, muzzle-flash lobes, brass casings that
//! bounce, and outlined pixel shapes. The smoke puff, spark streak, flash lobe and casing recipes are adapted
//! from Sprite Fusion's open-source muzzle-flash and explosion (https://www.spritefusion.com/pixel-art-vfx/muzzle-flash),
//! MIT License, Copyright (c) 2026 Hugo Duprez.

#![allow(dead_code)]

use pixelfx::core::js;
use pixelfx::core::*;
use pixelfx::core::bounds::{ray_reach, rect, trig_range};

/// Like cycle(), but particle i is born exactly at i * period / n: an emitter with a steady beat.
/// `f(age, life, r, i)`, r the same rng every period.
pub fn beat(t: f64, period: f64, n: usize, seed: f64, life: impl LifeArg, mut f: impl FnMut(f64, f64, &Rng, usize)) {
    for i in 0..n {
        let l = life.life(&rng!(seed, i, 911));
        let mut age = wrap(t - (i as f64 * period) / n as f64 + 1e-7, period);
        while age < l {
            f(age, l, &rng!(seed, i), i);
            age += period;
        }
    }
}

/// Where something is after `age` seconds in the frame of a projectile that flies right at V px/s:
/// [x, y, vx, vy] (screen motion). JS default g = 0.
#[allow(clippy::too_many_arguments)]
pub fn wake(x: f64, y: f64, vx: f64, vy: f64, age: f64, v: f64, k: f64, g: f64) -> [f64; 4] {
    let e = js::exp(-k * age);
    let f = (1.0 - e) / k;
    let vt = g / k;
    [x + vx * f - v * age, y + vt * age + (vy - vt) * f, vx * e - v, vt + (vy - vt) * e]
}

/// A soft smoke puff: a body, a denser core sitting low, a lit cap on top while it's young (cap 0..1), and
/// light from a fire on one side (warm 0..1 of color wc, coming from angle wa).
/// JS defaults: cap 1, warm 0, wc 0, wa 0.
#[allow(clippy::too_many_arguments)]
pub fn puff(p: &mut Painter, x: f64, y: f64, r: f64, a: f64, c: u32, cap: f64, warm: f64, wc: u32, wa: f64) {
    if a <= 0.01 || r < 0.5 {
        return;
    }
    let was = p.layer();
    p.on(Layer::Front);
    p.disc(x, y, r, c, a * 0.45);
    p.disc(x + r * 0.05, y + r * 0.06, r * 0.74, c, a * 0.62);
    if cap > 0.02 {
        p.disc(x - r * 0.22, y - r * 0.3, r * 0.5, mix(c, WHITE, 0.14), a * 0.42 * cap);
    }
    if warm > 0.02 {
        p.disc(x + js::cos(wa) * r * 0.32, y + js::sin(wa) * r * 0.32, r * 0.55, wc, a * 0.7 * warm);
    }
    p.on(was);
}

/// One puff of a cloud: `{ x, y, r, a, b (brightness 0..1), w (fire light 0..1) }`.
#[derive(Clone, Copy, Debug)]
pub struct CloudPuff {
    pub x: f64,
    pub y: f64,
    pub r: f64,
    pub a: f64,
    pub b: f64,
    pub w: f64,
}

/// `cloud()` options. JS defaults: dens 1.5, max 0.86, clip none, lit 1.
pub struct CloudOpts<'a> {
    pub dens: f64,
    pub max: f64,
    pub clip: Option<&'a dyn Fn(f64, f64) -> bool>,
    pub lit: f64,
}
impl Default for CloudOpts<'_> {
    fn default() -> Self {
        CloudOpts { dens: 1.5, max: 0.86, clip: None, lit: 1.0 }
    }
}

/// Puffs merged into one translucent volume, lit on top and shaded underneath. R: smoke ramp, dark to bright;
/// WR: the same smoke lit by fire (a ramp as long as R).
pub fn cloud(p: &mut Painter, list: &[CloudPuff], r: &[u32], wr: &[u32], o: CloudOpts) {
    if list.is_empty() {
        return;
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for q in list {
        x0 = js::min(x0, (q.x - q.r).floor());
        x1 = js::max(x1, (q.x + q.r).ceil());
        y0 = js::min(y0, (q.y - q.r).floor());
        y1 = js::max(y1, (q.y + q.r).ceil());
    }
    let w = (x1 - x0 + 3.0) as usize;
    let h = (y1 - y0 + 3.0) as usize;
    let (mut dd, mut ll, mut ff) = (vec![0f32; w * h], vec![0f32; w * h], vec![0f32; w * h]);
    x0 -= 1.0;
    y0 -= 1.0;
    let wf = w as f64;
    for q in list {
        let r = q.r;
        let r2 = r * r;
        let mut y = (q.y - r).floor();
        while y <= (q.y + r).ceil() {
            let dy = y + 0.5 - q.y;
            let mut x = (q.x - r).floor();
            while x <= (q.x + r).ceil() {
                let dx = x + 0.5 - q.x;
                let d2 = (dx * dx + dy * dy) / r2;
                if d2 < 1.0 {
                    // a ball's thickness: flat in the middle, steep at the rim
                    let k = (1.0 - d2).sqrt() * q.a;
                    let i = ((y - y0) * wf + (x - x0)) as usize;
                    dd[i] = (dd[i] as f64 + k) as f32;
                    ll[i] = (ll[i] as f64 + k * q.b) as f32;
                    ff[i] = (ff[i] as f64 + k * q.w * (0.5 + 0.5 * clamp01(0.5 + dx / r))) as f32;
                }
                x += 1.0;
            }
            y += 1.0;
        }
    }
    // light the merged surface: where density climbs downward the cloud faces up and catches the light
    let was = p.layer();
    p.on(Layer::Front);
    let b = blur(&blur(&dd, w, h, 1, 2), w, h, w, 2);
    let n = r.len();
    let (wi, hi) = (w as f64, h as f64);
    p.each(x0 + 1.0, y0 + 1.0, x1 + 1.0, y1 + 1.0, |p, lx, ly, sx, sy| {
        let cx = lx.floor() - x0;
        let cy = ly.floor() - y0;
        if cx < 1.0 || cy < 1.0 || cx >= wi - 1.0 || cy >= hi - 1.0 {
            return;
        }
        let i = (cy * wi + cx) as usize;
        let d = dd[i] as f64;
        if d < CLOUD_MIN || o.clip.is_some_and(|c| !c(lx, ly)) {
            return;
        }
        let a = js::min(o.max, ((1.0 - js::exp(-d * o.dens)) * 6.0).ceil() / 6.0);
        if a < 0.15 {
            return;
        }
        let bi = |j: usize| b[j] as f64;
        let gy = bi(i + w) - bi(i - w);
        let gx = bi(i + 1) - bi(i - 1);
        let up = clamp01(0.5 + js::atan((gy * 0.9 + gx * 0.35) / (bi(i) * 0.16 + 0.03)) * 0.42 * o.lit);
        let wv = ff[i] as f64 / d;
        let j = clamp(js::round((ll[i] as f64 / d) * (0.3 + 0.7 * up) * (n as f64 - 1.0) + 0.25 + wv * 1.5), 0.0, n as f64 - 1.0) as usize;
        p.blend_px(sx, sy, if wv > 0.03 { mix(r[j], wr[j], js::min(0.9, (wv * 10.0).ceil() / 10.0)) } else { r[j] }, a);
    });
    p.on(was);
}

/// One smoke puff of a `Smoke`. Build with `SmokeAdd { x, y, r0, r1, life, .., ..SmokeAdd::DEFAULT }`.
#[derive(Clone, Copy, Debug)]
pub struct SmokeAdd {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub r0: f64,
    pub r1: f64,
    pub life: f64,
    pub drag: f64,
    pub rise: f64,
    pub grow: f64,
    pub curl: f64,
    pub a: f64,
    pub b: f64,
    pub warm: f64,
    pub delay: f64,
}
impl SmokeAdd {
    /// The JS defaults (x, y, r0, r1, life have none: NaN like JS undefined).
    pub const DEFAULT: SmokeAdd = SmokeAdd {
        x: f64::NAN,
        y: f64::NAN,
        vx: 0.0,
        vy: 0.0,
        r0: f64::NAN,
        r1: f64::NAN,
        life: f64::NAN,
        drag: 2.5,
        rise: 12.0,
        grow: 2.0,
        curl: 0.0,
        a: 0.6,
        b: 0.85,
        warm: 0.0,
        delay: 0.0,
    };
}
#[derive(Clone, Copy, Debug)]
pub struct SmokeQ {
    pub q: SmokeAdd,
    pub age: f64,
    pub seed: f64,
}

/// Simulated smoke for one-shots, drawn with cloud().
pub struct Smoke {
    pub r: Rng,
    pub list: Vec<SmokeQ>,
    pub t: f64,
}
impl Smoke {
    /// `new Smoke(rng)` (pass `R.clone()` to share).
    pub fn new(r: Rng) -> Smoke {
        Smoke { r, list: Vec::new(), t: 0.0 }
    }
    pub fn add(&mut self, q: SmokeAdd) {
        let seed = self.r.next() * 100.0;
        self.list.push(SmokeQ { q, age: 0.0, seed });
    }
    pub fn count(&self) -> usize {
        self.list.len()
    }
    pub fn update(&mut self, dt: f64) {
        self.t += dt;
        let mut i = self.list.len();
        while i > 0 {
            i -= 1;
            let s = &mut self.list[i];
            let q = &mut s.q;
            if q.delay > 0.0 {
                q.delay -= dt;
                continue;
            }
            s.age += dt;
            if s.age >= q.life {
                self.list.remove(i);
                continue;
            }
            advance(q, dt, js::sin(self.t * 1.3 + s.seed));
        }
    }
    /// The live puffs, for cloud().
    pub fn puffs(&self) -> Vec<CloudPuff> {
        let mut out = Vec::new();
        for s in &self.list {
            let q = &s.q;
            if q.delay > 0.0 {
                continue;
            }
            let k = s.age / q.life;
            out.push(CloudPuff {
                x: q.x,
                y: q.y,
                r: q.r0 + (q.r1 - q.r0) * (1.0 - js::exp(-q.grow * s.age)),
                a: q.a * js::min(1.0, s.age * 30.0) * js::pow(1.0 - k, PUFF_FADE),
                b: q.b * (1.0 - k * 0.5),
                w: q.warm * js::exp(-s.age * 5.0),
            });
        }
        out
    }
}

// a box blur of radius r along one axis of a w x h field (step 1 for rows, w for columns)
fn blur(src: &[f32], w: usize, h: usize, step: usize, r: i64) -> Vec<f32> {
    let mut out = vec![0f32; src.len()];
    let (n, lines) = if step == 1 { (w as i64, h) } else { (h as i64, w) };
    let k = 1.0 / (2.0 * r as f64 + 1.0);
    for l in 0..lines {
        let base = if step == 1 { l * w } else { l };
        let at = |j: i64| src[base + j as usize * step] as f64;
        let mut acc = 0.0;
        for j in -r..=r {
            acc += if j >= 0 && j < n { at(j) } else { 0.0 };
        }
        for j in 0..n {
            out[base + j as usize * step] = (acc * k) as f32;
            let a = j - r;
            let b = j + r + 1;
            if a >= 0 {
                acc -= at(a);
            }
            if b < n {
                acc += at(b);
            }
        }
    }
    out
}

/// A spark: a two-tone streak stretched along its screen velocity, its head cooling down S (hot, warm, cool,
/// tail colors) as k falls; inside a `glowing` scope it lights what is round it, fading with k. JS defaults: stretch 0.022, max 9.
#[allow(clippy::too_many_arguments)]
pub fn spark(p: &mut Painter, x: f64, y: f64, vx: f64, vy: f64, k: f64, s: &[u32], stretch: f64, max: f64) {
    let was = p.layer();
    p.on(Layer::Front);
    let h = js::hypot(vx, vy);
    let sp = if h == 0.0 || h.is_nan() { 1.0 } else { h };
    let ux = vx / sp;
    let uy = vy / sp;
    let len = js::min(max, 1.0 + sp * stretch);
    let head = if k > 0.6 { s[0] } else if k > 0.3 { s[1] } else { s[2] };
    p.glowing(k, |p| {
        p.line(x - ux * len, y - uy * len, x - ux * len * 0.4, y - uy * len * 0.4, if k > 0.5 { head } else { s[3] }, 1.0);
        p.line(x - ux * len * 0.45, y - uy * len * 0.45, x, y, head, 1.0);
    });
    p.on(was);
}

/// One lobe of a muzzle flash.
#[derive(Clone, Copy, Debug)]
pub struct Lobe {
    pub off: f64,
    pub a: f64,
    pub len: f64,
    pub wid: f64,
    pub core: f64,
}

/// `flashShape()` options. JS defaults: size 1, spike [12, 20], diag [5, 10], cross [3, 6], back [2, 4.5],
/// core 0.7.
#[derive(Clone, Copy, Debug)]
pub struct FlashShapeOpts {
    pub size: f64,
    pub spike: [f64; 2],
    pub diag: [f64; 2],
    pub cross: [f64; 2],
    pub back: [f64; 2],
    pub core: f64,
}
impl Default for FlashShapeOpts {
    fn default() -> Self {
        FlashShapeOpts { size: 1.0, spike: [12.0, 20.0], diag: [5.0, 10.0], cross: [3.0, 6.0], back: [2.0, 4.5], core: 0.7 }
    }
}

/// The lobes of one muzzle flash, drawn from rng r. Frame f 2 is the same shape cooled.
pub fn flash_shape(r: &Rng, f: f64, o: FlashShapeOpts) -> Vec<Lobe> {
    let k = if f == 1.0 { 1.0 } else { 0.6 };
    let w = if f == 1.0 { 1.0 } else { 0.72 };
    let s = o.size;
    let mut l = Vec::new();
    let a = r.range(-MAIN_TILT, MAIN_TILT);
    let len = r.range(MAIN_LEN[0], MAIN_LEN[1]) * s * k;
    let wid = r.range(MAIN_WID[0], MAIN_WID[1]) * s * w;
    l.push(Lobe { off: MAIN_OFF, a, len, wid, core: 0.5 * o.core });
    let a = r.range(-SPIKE_TILT, SPIKE_TILT);
    let len = r.range(o.spike[0], o.spike[1]) * s * k;
    let wid = r.range(SPIKE_WID[0], SPIKE_WID[1]) * s * w;
    l.push(Lobe { off: SPIKE_OFF, a, len, wid, core: 0.35 * o.core });
    let ray = |l: &mut Vec<Lobe>, a: f64, len: f64, wid: f64, on: bool| {
        if on {
            let off = r.range(RAY_OFF[0], RAY_OFF[1]);
            l.push(Lobe { off, a, len: len * s * k, wid: wid * s * w, core: 0.25 * o.core });
        }
    };
    for sg in [-1.0, 1.0] {
        let (a, len, wid, on) = (sg * r.range(DIAG_A[0], DIAG_A[1]), r.range(o.diag[0], o.diag[1]), r.range(DIAG_WID[0], DIAG_WID[1]), r.chance(0.85));
        ray(&mut l, a, len, wid, on);
        let (a, len, wid, on) = (sg * r.range(CROSS_A[0], CROSS_A[1]), r.range(o.cross[0], o.cross[1]), r.range(CROSS_WID[0], CROSS_WID[1]), r.chance(0.6));
        ray(&mut l, a, len, wid, on);
        let (a, len, on) = (sg * r.range(BACK_A[0], BACK_A[1]), r.range(o.back[0], o.back[1]), r.chance(0.7) && f == 1.0);
        ray(&mut l, a, len, BACK_WID, on);
    }
    l
}

// what `flash_shape` draws from: each lobe's offset along the flash, tilt, width, and where the rays point
const MAIN_OFF: f64 = 0.5;
const MAIN_TILT: f64 = 0.08;
const MAIN_LEN: [f64; 2] = [5.5, 8.0];
const MAIN_WID: [f64; 2] = [2.1, 2.6];
const SPIKE_OFF: f64 = 2.0;
const SPIKE_TILT: f64 = 0.07;
const SPIKE_WID: [f64; 2] = [1.0, 1.3];
const RAY_OFF: [f64; 2] = [0.5, 2.0];
const DIAG_A: [f64; 2] = [0.3, 0.8];
const DIAG_WID: [f64; 2] = [1.1, 1.5];
const CROSS_A: [f64; 2] = [1.15, 1.7];
const CROSS_WID: [f64; 2] = [1.0, 1.3];
const BACK_A: [f64; 2] = [2.0, 2.7];
const BACK_WID: f64 = 1.0;
fn profile(l: &Lobe, u: f64) -> f64 {
    let k = u / l.len;
    l.wid * js::pow(js::max(0.0, 1.0 - k), 0.8) * js::min(1.0, 0.45 + k * 3.0)
}

/// Draw flash lobes at (x, y) pointing along angle a. C: [core, inner, body, rim]. seed varies the ragged
/// edge. Returns the flash's reach.
#[allow(clippy::too_many_arguments)]
pub fn flash(p: &mut Painter, x: f64, y: f64, a: f64, l: &[Lobe], c: &[u32], seed: f64) -> f64 {
    let co = js::cos(a);
    let s = js::sin(a);
    let mut ext = 2.0;
    for lb in l {
        ext = js::max(ext, lb.off + lb.len + 2.0);
    }
    p.shade(x - ext, y - ext, x + ext, y + ext, |px, py, _| {
        let dx = px - x;
        let dy = py - y;
        let along = dx * co + dy * s;
        let across = -dx * s + dy * co;
        let mut m = -9.0;
        let mut hot = false;
        let mut warm = false;
        for lb in l {
            let ca = js::cos(lb.a);
            let sa = js::sin(lb.a);
            let lu = (along - lb.off) * ca + across * sa;
            let lv = -(along - lb.off) * sa + across * ca;
            if lu < -1.5 || lu > lb.len + 1.0 {
                continue;
            }
            let r = profile(lb, js::max(0.0, lu));
            let mm = r - lv.abs();
            if mm > m {
                m = mm;
            }
            if lu < lb.len * lb.core && lv.abs() <= r * 0.5 {
                hot = true;
            }
            if mm > r * 0.4 {
                warm = true;
            }
        }
        let dm = 1.6 - js::hypot(along - 0.5, across);
        if dm > m {
            m = dm;
        }
        if dm > 0.6 {
            hot = true;
        }
        m += (rand!(px.floor() * 73.0 + py.floor() * 151.0, seed) - 0.5) * 0.5 * js::min(1.0, ext / 14.0);
        if m < -0.85 {
            return 0;
        }
        if m < 0.0 {
            c[3]
        } else if hot {
            c[0]
        } else if warm {
            c[1]
        } else {
            c[2]
        }
    });
    ext
}

/// Where a casing is: `{ x, y, a (angle), rest, hit (seconds since the last bounce, or -1) }`.
#[derive(Clone, Copy, Debug)]
pub struct Casing {
    pub x: f64,
    pub y: f64,
    pub a: f64,
    pub rest: bool,
    pub hit: f64,
}

/// A brass casing thrown from (x, y) at (vx, vy) with spin va, falling under g onto a floor at y = floor.
/// JS defaults: bounce 0.42, a0 0.
#[allow(clippy::too_many_arguments)]
pub fn casing(mut x: f64, mut y: f64, mut vx: f64, mut vy: f64, mut va: f64, age: f64, g: f64, floor: f64, bounce: f64, a0: f64) -> Casing {
    let mut t0 = 0.0;
    let mut a = a0;
    let mut hit = -1.0;
    for _ in 0..6 {
        // time to reach the floor from (x, y) moving (vx, vy)
        let d = floor - y;
        let tt = (-vy + js::max(0.0, vy * vy + 2.0 * g * d).sqrt()) / g;
        if age - t0 < tt {
            let u = age - t0;
            return Casing { x: x + vx * u, y: y + vy * u + 0.5 * g * u * u, a: a + va * u, rest: false, hit };
        }
        x += vx * tt;
        a += va * tt;
        t0 += tt;
        hit = age - t0;
        let vin = vy + g * tt;
        y = floor;
        if vin * bounce < 45.0 {
            // too slow to hop again: slide to a stop, settling flat
            let u = age - t0;
            let k = 7.0;
            let s = (1.0 - js::exp(-k * u)) / k;
            return Casing { x: x + vx * 0.6 * s, y: floor, a: js::round(a / PI) * PI, rest: true, hit };
        }
        vy = -vin * bounce;
        vx *= 0.55;
        va *= 0.6;
    }
    Casing { x, y: floor, a: js::round(a / PI) * PI, rest: true, hit }
}

/// Draw a casing: a 3 px brass slug turned by its angle, lit on one end; a glint when it has just hit, which lights
/// what is round it inside a `glowing` scope. JS default fade = 1.
pub fn draw_casing(p: &mut Painter, k: &Casing, b: &[u32], fade: f64) {
    let ca = js::cos(k.a);
    let sa = js::sin(k.a);
    let x = k.x;
    let y = k.y - 0.5;
    let glint = k.hit >= 0.0 && k.hit < 0.07;
    p.glowing(if glint { 1.0 - k.hit / 0.07 } else { 0.0 }, |p| {
        p.dot(x - ca, y - sa, b[1], fade);
        p.dot(x, y, b[2], fade);
        p.dot(x + ca, y + sa, b[3], fade);
    });
    if glint {
        p.px(x + ca * 0.5, y - 1.0, WHITE);
    }
}

/// A little sprite turned by ang about its pivot (px, py in sprite pixels) placed at (x, y), sampled
/// nearest-pixel. pal maps characters to colors. JS default a = 1.
#[allow(clippy::too_many_arguments)]
pub fn turn_sprite(p: &mut Painter, rows: &[&str], pal: SpritePal, x: f64, y: f64, ang: f64, px: f64, py: f64, a: f64) {
    let grid: Vec<Vec<char>> = rows.iter().map(|r| r.chars().collect()).collect();
    let hh = grid.len() as f64;
    let ww = grid[0].len() as f64;
    let cs = js::cos(ang);
    let sn = js::sin(ang);
    let rr = js::hypot(js::max(px, ww - px), js::max(py, hh - py)) + 1.0;
    p.shade(x - rr, y - rr, x + rr, y + rr, |lx, ly, out| {
        let dx = lx - x;
        let dy = ly - y;
        let i = (dx * cs + dy * sn + px).floor();
        let j = (-dx * sn + dy * cs + py).floor();
        if i < 0.0 || j < 0.0 || i >= ww || j >= hh {
            return 0;
        }
        let Some(ch) = grid[j as usize].get(i as usize) else { return 0 };
        let c = pal.iter().find(|(k, _)| k == ch).map_or(0, |(_, c)| *c);
        if c == 0 {
            return 0;
        }
        out.c = c;
        out.a = a;
        0
    });
}

/// A pixel shape: `{ rows, x0, y0 }` ready for `p.sprite(&shape.rows(), ..., x0, y0)`.
pub struct PixelShape {
    pub rows: Vec<String>,
    pub x0: f64,
    pub y0: f64,
}
impl PixelShape {
    pub fn rows(&self) -> Vec<&str> {
        self.rows.iter().map(String::as_str).collect()
    }
}

/// A pixel shape from a builder: `build(set)` calls `set(px, py, ch)` for every interior pixel; an outline
/// ('o') is added round it.
pub fn pixel_shape(x0: f64, y0: f64, w: usize, h: usize, build: impl FnOnce(&mut dyn FnMut(f64, f64, char))) -> PixelShape {
    let mut g = vec![vec!['.'; w]; h];
    let mut set = |px: f64, py: f64, ch: char| {
        let i = px - x0;
        let j = py - y0;
        if i >= 0.0 && j >= 0.0 && i < w as f64 && j < h as f64 && i == i.trunc() && j == j.trunc() {
            g[j as usize][i as usize] = ch;
        }
    };
    build(&mut set);
    let solid = |g: &Vec<Vec<char>>, i: i64, j: i64| i >= 0 && j >= 0 && i < w as i64 && j < h as i64 && g[j as usize][i as usize] != '.' && g[j as usize][i as usize] != 'o';
    for j in 0..h as i64 {
        for i in 0..w as i64 {
            if g[j as usize][i as usize] == '.' && (solid(&g, i - 1, j) || solid(&g, i + 1, j) || solid(&g, i, j - 1) || solid(&g, i, j + 1)) {
                g[j as usize][i as usize] = 'o';
            }
        }
    }
    PixelShape { rows: g.iter().map(|r| r.iter().collect()).collect(), x0, y0 }
}

/// One step of a puff, as `Smoke::update` takes it: `sway` is the sine that pushes it sideways.
pub fn advance(q: &mut SmokeAdd, dt: f64, sway: f64) {
    if q.curl != 0.0 && !q.curl.is_nan() {
        let c = js::cos(q.curl * dt);
        let sn = js::sin(q.curl * dt);
        let vx = q.vx;
        q.vx = vx * c - q.vy * sn;
        q.vy = vx * sn + q.vy * c;
    }
    q.vy -= q.rise * dt;
    q.vx += sway * 8.0 * dt;
    q.vx -= q.vx * q.drag * dt;
    q.vy -= q.vy * q.drag * dt;
    q.x += q.vx * dt;
    q.y += q.vy * dt;
}

// ---- how far these helpers draw ----

/// How far past its head a `spark` with streak `max` draws: the streak (its light is `halo_reach`'s).
pub fn spark_r(max: f64) -> f64 {
    max + 1.0
}

/// Where `wake` bodies are over `[0, life]`: they start anywhere in `x` and `y` (each `[lo, hi]`), leave at a speed in
/// `vx` and `vy`, the projectile flying at `v`, drag `k` and gravity `g`. (Before the body's own size.)
#[allow(clippy::too_many_arguments)]
pub fn wake_reach(x: [f64; 2], y: [f64; 2], vx: [f64; 2], vy: [f64; 2], life: f64, v: f64, k: f64, g: f64) -> Extent {
    const N: usize = 256;
    let mut m = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for i in 0..=N {
        let age = life * i as f64 / N as f64;
        for x0 in x {
            for y0 in y {
                for a in vx {
                    for b in vy {
                        let [px, py, _, _] = wake(x0, y0, a, b, age, v, k, g);
                        m = [m[0].min(px), m[1].min(py), m[2].max(px), m[3].max(py)];
                    }
                }
            }
        }
    }
    Extent::new(-m[0], -m[1], m[2], m[3])
}

/// Launch velocities for puffs sent off at an angle in `a` and a speed in `v`: the ends and middle of both.
pub fn fan(a: [f64; 2], v: [f64; 2]) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    for i in 0..=8 {
        let g = a[0] + (a[1] - a[0]) * i as f64 / 8.0;
        for s in v {
            out.push([js::cos(g) * s, js::sin(g) * s]);
        }
    }
    out
}

/// Launch velocities for puffs sent off at a horizontal speed in `vx` and a vertical one in `vy`: the corners.
pub fn corners(vx: [f64; 2], vy: [f64; 2]) -> Vec<[f64; 2]> {
    vx.iter().flat_map(|&x| vy.iter().map(move |&y| [x, y])).collect()
}

/// A group of `Smoke` puffs launched alike: where they start (`x`, `y`), their launch velocities, the ranges of
/// `rise`, `drag` and `curl`, how long they live, their peak alpha `a` (fading out with `PUFF_FADE`) and their size:
/// `r0` growing to `r1` at the fastest `grow`.
pub struct Puffs {
    pub x: [f64; 2],
    pub y: [f64; 2],
    pub launch: Vec<[f64; 2]>,
    pub rise: [f64; 2],
    pub drag: [f64; 2],
    pub curl: [f64; 2],
    pub life: f64,
    pub a: f64,
    pub r: [f64; 3],
}

/// Where the puffs go and how far they cover: `advance` run over the ends of every range at the sim's step, with the
/// sideways push at its most either way (`Smoke` sways by up to 8 px/s²), and at each step the part of the disc `cloud`
/// draws: where a puff's density `a * sqrt(1 - d²)` is at least `CLOUD_MIN`, while the puff is that dense.
pub fn puffs_reach(p: &Puffs) -> Extent {
    let ends = |r: [f64; 2]| if r[0] == r[1] { vec![r[0]] } else { vec![r[0], (r[0] + r[1]) / 2.0, r[1]] };
    let [r0, r1, grow] = p.r;
    let mut m = [-(r0 + 1.0), -(r0 + 1.0), r0 + 1.0, r0 + 1.0];
    let steps = (p.life / SIM_STEP).ceil() as usize;
    for l in &p.launch {
        for rise in [p.rise[0], p.rise[1]] {
            for drag in [p.drag[0], p.drag[1]] {
                for curl in ends(p.curl) {
                    for sway in [-1.0, 0.0, 1.0] {
                        let mut q = SmokeAdd { x: 0.0, y: 0.0, vx: l[0], vy: l[1], rise, drag, curl, ..SmokeAdd::DEFAULT };
                        for step in 1..=steps {
                            advance(&mut q, SIM_STEP, sway);
                            let age = step as f64 * SIM_STEP;
                            let a = p.a * (1.0 - age / p.life).max(0.0).powf(PUFF_FADE);
                            if a < CLOUD_MIN {
                                break;
                            }
                            let r = (r0 + (r1 - r0) * (1.0 - (-grow * age).exp())) * (1.0 - (CLOUD_MIN / a).powi(2)).sqrt() + 1.0;
                            m = [m[0].min(q.x - r), m[1].min(q.y - r), m[2].max(q.x + r), m[3].max(q.y + r)];
                        }
                    }
                }
            }
        }
    }
    Extent::new(-(p.x[0] + m[0]), -(p.y[0] + m[1]), p.x[1] + m[2], p.y[1] + m[3])
}

/// The least density `cloud` draws anything at: a puff fainter than this alone leaves no pixel.
pub const CLOUD_MIN: f64 = 0.05;
/// The power a `Smoke` puff's alpha fades out with over its life.
pub const PUFF_FADE: f64 = 1.3;

/// How long of its `life` a puff of peak alpha `a`, fading out as `(1 - age / life).powf(fade)`, is dense enough for
/// `cloud` to draw. Where it is too faint it only adds to puffs that are already drawn where it lies.
pub fn visible(life: f64, a: f64, fade: f64) -> f64 {
    life * (1.0 - (CLOUD_MIN / a).powf(1.0 / fade)).max(0.0)
}

/// What one lobe of a flash at (`x`, `y`) pointing along an angle in `af` covers: it starts `off` along the flash,
/// points at an angle in `a` from the flash's, and is `len` long and `wid` wide.
pub fn lobe_reach(x: f64, y: f64, af: [f64; 2], off: f64, a: [f64; 2], len: f64, wid: f64) -> Extent {
    let (c, sn) = trig_range(af);
    let start = rect([off * c[0], off * c[1]], [off * sn[0], off * sn[1]]);
    Extent::point(x, y).plus(start).plus(ray_reach(0.0, 0.0, [af[0] + a[0], af[1] + a[1]], len + 1.0, wid + 1.1))
}

/// What a flash of `FlashShapeOpts` `o` at (`x`, `y`) pointing along an angle in `af` covers in its hero frame, at the
/// widest `o.size`: every lobe from the offset it sits at along the flash, out along its own angle, plus the core.
pub fn flash_reach(x: f64, y: f64, af: [f64; 2], o: &FlashShapeOpts) -> Extent {
    let s = o.size;
    let lobe = |off: f64, a: [f64; 2], len: f64, wid: f64| lobe_reach(x, y, af, off, a, len, wid);
    let mut e = lobe(MAIN_OFF, [-MAIN_TILT, MAIN_TILT], MAIN_LEN[1] * s, MAIN_WID[1] * s);
    e = e.union(lobe(SPIKE_OFF, [-SPIKE_TILT, SPIKE_TILT], o.spike[1] * s, SPIKE_WID[1] * s));
    for sg in [-1.0, 1.0] {
        let a = |r: [f64; 2]| if sg < 0.0 { [-r[1], -r[0]] } else { r };
        e = e.union(lobe(RAY_OFF[1], a(DIAG_A), o.diag[1] * s, DIAG_WID[1] * s));
        e = e.union(lobe(RAY_OFF[1], a(CROSS_A), o.cross[1] * s, CROSS_WID[1] * s));
        e = e.union(lobe(RAY_OFF[1], a(BACK_A), o.back[1] * s, BACK_WID * s));
    }
    // the core disc, 1.6 wide and a little over, a half cell along the flash
    e.union(Extent::point(x, y).grow(3.0))
}

/// How far a casing draws past where `casing` puts it: its cells (the glint's light is `halo_reach`'s).
pub fn casing_r() -> f64 {
    2.5
}

/// Where `casing` puts a casing thrown from (`x`, `y`) at a speed in `vx` and `vy` (ranges), under `g`, off a floor
/// at `floor`, over `[0, life]`, with its own draw radius `casing_r`.
#[allow(clippy::too_many_arguments)]
pub fn casing_reach(x: f64, y: f64, vx: [f64; 2], vy: [f64; 2], g: f64, floor: f64, bounce: f64, life: f64) -> Extent {
    let mut m = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for l in corners(vx, vy) {
        let mut age = 0.0;
        while age <= life {
            let k = casing(x, y, l[0], l[1], 0.0, age, g, floor, bounce, 0.0);
            m = [m[0].min(k.x), m[1].min(k.y), m[2].max(k.x), m[3].max(k.y)];
            age += SIM_STEP;
        }
    }
    Extent::new(-m[0], -m[1], m[2], m[3]).grow(casing_r())
}
