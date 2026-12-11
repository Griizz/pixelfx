//! The critters' kit (port of `critters/_lib.js`). A creature is built in a small offscreen grid from shaded
//! parts, given a 1 px outline (picked per side, so it can be darker in shadow and break into a highlight), then
//! put on the painter, opaque or translucent. Pure loops also get loop-safe noise, springs, closed-form flight
//! with a floor, and the toolkit's own particle looks for particles whose state is a function of time.
//! The flame tongue and fire puff recipes are adapted from Sprite Fusion's open-source fire
//! (https://www.spritefusion.com/pixel-art-vfx/fire), and the bubble from its open-source bubbles
//! (https://www.spritefusion.com/pixel-art-vfx/bubbles), MIT License, Copyright (c) 2026 Hugo Duprez.

#![allow(dead_code)]

use pixelfx::core::js;
use pixelfx::core::*;

/// The loop time for this critter: seeds other than 1 start it at a different point in its loop.
/// JS default seed = 1.
pub fn shift(t: f64, d: f64, seed: f64) -> f64 {
    wrap(t + (seed - 1.0) * 0.618 * d, d)
}

/// A curve through keyframes [[x, value], ...] that doesn't wrap: held flat before the first and after the last.
pub fn curve(x: f64, list: &[[f64; 2]]) -> f64 {
    if x <= list[0][0] {
        return list[0][1];
    }
    for i in 1..list.len() {
        let [x0, v0] = list[i - 1];
        let [x1, v1] = list[i];
        if x <= x1 {
            let dd = x1 - x0;
            let u = (x - x0) / (if dd != 0.0 && !dd.is_nan() { dd } else { 1.0 });
            return v0 + (v1 - v0) * u * u * (3.0 - 2.0 * u);
        }
    }
    list[list.len() - 1][1]
}

/// Smooth noise in -1..1 that repeats every D seconds. JS defaults: off 0, seed 0.
pub fn lnoise(t: f64, d: f64, f: f64, off: f64, seed: f64) -> f64 {
    tile_noise((t / d) * f + off, 0.5, f, 0.0, seed)
}

/// A damped spring's swing after a kick: 1 at age 0, ringing at hz, dying at rate damp.
pub fn spring(age: f64, hz: f64, damp: f64) -> f64 {
    if age < 0.0 {
        0.0
    } else {
        js::exp(-age * damp) * js::cos(age * hz * TAU)
    }
}

/// `toss()`'s result: `{ x, y, vx, vy, landed, at, lx }`.
#[derive(Clone, Copy, Debug)]
pub struct Toss {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub landed: bool,
    pub at: f64,
    pub lx: f64,
}

/// A ballistic body thrown from (x, y) at (vx, vy) px/s under gravity g, stopping on the floor y = floor.
/// JS default floor = 0.
#[allow(clippy::too_many_arguments)]
pub fn toss(x: f64, y: f64, vx: f64, vy: f64, age: f64, g: f64, floor: f64) -> Toss {
    let tl = if g > 0.0 { (-vy + js::max(0.0, vy * vy + 2.0 * g * (floor - y)).sqrt()) / g } else { f64::INFINITY };
    if age < tl {
        return Toss { x: x + vx * age, y: y + vy * age + 0.5 * g * age * age, vx, vy: vy + g * age, landed: false, at: tl, lx: x + vx * tl };
    }
    Toss { x: x + vx * tl, y: floor, vx: 0.0, vy: 0.0, landed: true, at: tl, lx: x + vx * tl }
}

/// What a `Grid::shade` callback may set besides returning a color: a (alpha) and t (tag).
#[derive(Clone, Copy, Debug)]
pub struct GOut {
    pub a: f64,
    pub t: f64,
}

/// An outline color: a plain color or `fn(x, y, nx, ny)`.
pub trait OutlineColor {
    fn at(&self, x: f64, y: f64, nx: f64, ny: f64) -> u32;
}
impl OutlineColor for u32 {
    fn at(&self, _: f64, _: f64, _: f64, _: f64) -> u32 {
        *self
    }
}
impl<F: Fn(f64, f64, f64, f64) -> u32> OutlineColor for F {
    fn at(&self, x: f64, y: f64, nx: f64, ny: f64) -> u32 {
        self(x, y, nx, ny)
    }
}

/// `Grid.sprite` options: `{ ax = 0, ay = 0, sx = 1, sy = 1, rot = 0, flip = false }`.
#[derive(Clone, Copy, Debug)]
pub struct GridSpriteOpts {
    pub ax: f64,
    pub ay: f64,
    pub sx: f64,
    pub sy: f64,
    pub rot: f64,
    pub flip: bool,
}
impl Default for GridSpriteOpts {
    fn default() -> Self {
        GridSpriteOpts { ax: 0.0, ay: 0.0, sx: 1.0, sy: 1.0, rot: 0.0, flip: false }
    }
}

/// A creature-sized canvas in local coordinates: cells [x0, x0 + w) x [y0, y0 + h), each a color and an alpha.
pub struct Grid {
    pub x0: f64,
    pub y0: f64,
    pub w: usize,
    pub h: usize,
    pub c: Vec<u32>,
    /// Float32Array in JS: every store rounds to f32.
    pub a: Vec<f32>,
    pub tag: Vec<u8>,
    pub d: Option<Vec<u8>>,
}

impl Grid {
    pub fn new(x0: f64, y0: f64, w: usize, h: usize) -> Grid {
        Grid { x0: x0.floor(), y0: y0.floor(), w, h, c: vec![0; w * h], a: vec![0.0; w * h], tag: vec![0; w * h], d: None }
    }
    pub fn idx(&self, x: f64, y: f64) -> Option<usize> {
        let ix = x.floor() - self.x0;
        let iy = y.floor() - self.y0;
        if ix >= 0.0 && iy >= 0.0 && ix < self.w as f64 && iy < self.h as f64 {
            Some(iy as usize * self.w + ix as usize)
        } else {
            None
        }
    }
    /// Paint a cell: color c, alpha a, tag. JS defaults: a 1, tag 0.
    pub fn set(&mut self, x: f64, y: f64, c: u32, a: f64, tag: f64) {
        if let Some(i) = self.idx(x, y) {
            if c != 0 {
                self.c[i] = c;
                self.a[i] = a as f32;
                self.tag[i] = js::i32(tag) as u8;
            }
        }
    }
    pub fn get(&self, x: f64, y: f64) -> u32 {
        match self.idx(x, y) {
            Some(i) => self.c[i],
            None => 0,
        }
    }
    pub fn tag_at(&self, x: f64, y: f64) -> u8 {
        match self.idx(x, y) {
            Some(i) => self.tag[i],
            None => 0,
        }
    }
    pub fn erase(&mut self, x: f64, y: f64) {
        if let Some(i) = self.idx(x, y) {
            self.c[i] = 0;
        }
    }
    /// fn(x, y, out) at each cell center in the box returns a color (0 to leave it); it may set out.a and out.t.
    pub fn shade(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, mut f: impl FnMut(f64, f64, &mut GOut) -> u32) {
        let mut o = GOut { a: 1.0, t: 0.0 };
        let (yb, xb) = (y1.floor(), x1.floor());
        let mut y = y0.floor();
        while y <= yb {
            let mut x = x0.floor();
            while x <= xb {
                o.a = 1.0;
                o.t = 0.0;
                let c = f(x + 0.5, y + 0.5, &mut o);
                if c != 0 {
                    self.set(x, y, c, o.a, o.t);
                }
                x += 1.0;
            }
            y += 1.0;
        }
    }
    /// Filled ellipse; c may be fn(nx, ny). JS default a = 1.
    pub fn ellipse(&mut self, cx: f64, cy: f64, rx: f64, ry: f64, c: impl ColorArg2, a: f64) {
        if rx <= 0.0 || ry <= 0.0 {
            return;
        }
        self.shade(cx - rx, cy - ry, cx + rx, cy + ry, |x, y, o| {
            let nx = (x - cx) / rx;
            let ny = (y - cy) / ry;
            if nx * nx + ny * ny > 1.0 {
                return 0;
            }
            o.a = a;
            c.at(nx, ny)
        });
    }
    /// 1 px line; c may be fn(u). JS default a = 1.
    pub fn line(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, c: impl ColorArg1, a: f64) {
        let n = js::max(1.0, js::max((x1 - x0).abs(), (y1 - y0).abs()).ceil());
        let mut i = 0.0;
        while i <= n {
            self.set(x0 + ((x1 - x0) * i) / n, y0 + ((y1 - y0) * i) / n, c.at(i / n), a, 0.0);
            i += 1.0;
        }
    }
    /// A line of discs, r may be fn(u); c may be fn(u, v). JS default a = 1.
    pub fn tube(&mut self, pts: &[[f64; 2]], r: impl NumArg1, c: impl ColorArg2, a: f64) {
        let n1 = (pts.len() - 1) as f64;
        for k in 1..pts.len() {
            let [ax, ay] = pts[k - 1];
            let [bx, by] = pts[k];
            let l = js::max(1.0, js::hypot(bx - ax, by - ay));
            let mut s = 0.0;
            while s <= l {
                let u = ((k - 1) as f64 + s / l) / n1;
                let rr = r.at(u);
                let x = ax + ((bx - ax) * s) / l;
                let y = ay + ((by - ay) * s) / l;
                if rr < 0.75 {
                    self.set(x, y, c.at(u, 0.0), a, 0.0);
                    s += 0.5;
                    continue;
                }
                self.shade(x - rr, y - rr, x + rr, y + rr, |px, py, o| {
                    let d = js::hypot(px - x, py - y) / rr;
                    o.a = a;
                    if d > 1.0 {
                        0
                    } else {
                        c.at(u, d)
                    }
                });
                s += 0.5;
            }
        }
    }
    /// Filled polygon (even-odd); c may be fn(x, y). JS default a = 1.
    pub fn poly(&mut self, pts: &[[f64; 2]], c: impl ColorArg2, a: f64) {
        let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for &[x, y] in pts {
            x0 = js::min(x0, x);
            x1 = js::max(x1, x);
            y0 = js::min(y0, y);
            y1 = js::max(y1, y);
        }
        let n = pts.len();
        self.shade(x0, y0, x1, y1, |x, y, o| {
            let mut inside = false;
            let mut j = n - 1;
            for i in 0..n {
                let [xi, yi] = pts[i];
                let [xj, yj] = pts[j];
                if (yi > y) != (yj > y) && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi {
                    inside = !inside;
                }
                j = i;
            }
            o.a = a;
            if inside {
                c.at(x, y)
            } else {
                0
            }
        });
    }
    /// A sprite from strings, its pixel (ax, ay) placed at (X, Y).
    pub fn sprite(&mut self, rows: &[&str], pal: &[(char, u32)], bx: f64, by: f64, o: &GridSpriteOpts) {
        let rows: Vec<Vec<char>> = rows.iter().map(|r| r.chars().collect()).collect();
        let hh = rows.len();
        let ww = rows[0].len();
        let col = |ch: char| pal.iter().find(|e| e.0 == ch).map(|e| e.1).unwrap_or(0);
        let GridSpriteOpts { ax, ay, sx, sy, rot, flip } = *o;
        if sx == 1.0 && sy == 1.0 && rot == 0.0 {
            for (r, row) in rows.iter().enumerate() {
                for q in 0..ww {
                    let ch = row[if flip { ww - 1 - q } else { q }];
                    if ch == '.' || ch == ' ' {
                        continue;
                    }
                    let c = col(ch);
                    if c != 0 {
                        let fx = if flip { (ww - 1) as f64 - ax } else { ax };
                        self.set(js::round(bx - fx) + q as f64, js::round(by - ay) + r as f64, c, 1.0, 0.0);
                    }
                }
            }
            return;
        }
        let cs = js::cos(rot);
        let sn = js::sin(rot);
        let rr = js::hypot(js::max(ax, ww as f64 - ax) * sx.abs(), js::max(ay, hh as f64 - ay) * sy.abs()) + 1.0;
        self.shade(bx - rr, by - rr, bx + rr, by + rr, |x, y, _| {
            let dx = x - bx;
            let dy = y - by;
            let u = (dx * cs + dy * sn) / sx;
            let v = (-dx * sn + dy * cs) / sy;
            let mut q = (ax + u).floor();
            let r = (ay + v).floor();
            if q < 0.0 || r < 0.0 || q >= ww as f64 || r >= hh as f64 {
                return 0;
            }
            if flip {
                q = (ww - 1) as f64 - q;
            }
            let ch = rows[r as usize][q as usize];
            if ch == '.' || ch == ' ' {
                0
            } else {
                col(ch)
            }
        });
    }
    /// How deep each filled cell sits: 1 on the edge (4-neighbour), 2 one in, ... up to max. JS default max = 4.
    pub fn depths(&mut self, max: u8) {
        let (w, h) = (self.w, self.h);
        let n = w * h;
        let c = &self.c;
        let mut d = vec![0u8; n];
        let mut q: Vec<usize> = Vec::new();
        for i in 0..n {
            if c[i] == 0 {
                continue;
            }
            let x = i % w;
            let y = i / w;
            if x == 0 || y == 0 || x == w - 1 || y == h - 1 || c[i - 1] == 0 || c[i + 1] == 0 || c[i - w] == 0 || c[i + w] == 0 {
                d[i] = 1;
                q.push(i);
            }
        }
        let mut k = 0;
        while k < q.len() {
            let i = q[k];
            let v = d[i];
            k += 1;
            if v >= max {
                continue;
            }
            for j in [i as i64 - 1, i as i64 + 1, i as i64 - w as i64, (i + w) as i64] {
                if j >= 0 && (j as usize) < n {
                    let j = j as usize;
                    if c[j] != 0 && d[j] == 0 {
                        d[j] = v + 1;
                        q.push(j);
                    }
                }
            }
        }
        for i in 0..n {
            if c[i] != 0 && d[i] == 0 {
                d[i] = max;
            }
        }
        self.d = Some(d);
    }
    pub fn depth(&self, x: f64, y: f64) -> u8 {
        match (self.idx(x, y), &self.d) {
            (Some(i), Some(d)) => d[i],
            _ => 0,
        }
    }
    /// Wrap everything drawn so far in a 1 px outline (4-neighbour); c a color or fn(x, y, nx, ny), 0 leaves a
    /// gap. JS default a = 1.
    pub fn outline(&mut self, c: impl OutlineColor, a: f64) {
        let src = self.c.clone();
        let (w, h) = (self.w, self.h);
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                if src[i] != 0 {
                    continue;
                }
                let l = x > 0 && src[i - 1] != 0;
                let r = x < w - 1 && src[i + 1] != 0;
                let u = y > 0 && src[i - w] != 0;
                let d = y < h - 1 && src[i + w] != 0;
                if !(l || r || u || d) {
                    continue;
                }
                let col = c.at(self.x0 + x as f64, self.y0 + y as f64, l as i32 as f64 - r as i32 as f64, u as i32 as f64 - d as i32 as f64);
                if col != 0 {
                    self.c[i] = col;
                    self.a[i] = a as f32;
                    self.tag[i] = 255;
                }
            }
        }
    }
    /// Rework every filled cell: fn(x, y, color, alpha, tag) returns its new color (0 erases it).
    pub fn recolor(&mut self, mut f: impl FnMut(f64, f64, u32, f64, u8) -> u32) {
        let w = self.w;
        for i in 0..w * self.h {
            if self.c[i] == 0 {
                continue;
            }
            self.c[i] = f(self.x0 + (i % w) as f64, self.y0 + (i / w) as f64, self.c[i], self.a[i] as f64, self.tag[i]);
        }
    }
    /// Put the grid on the painter, moved by (dx, dy). JS defaults: fade 1, dx 0, dy 0.
    pub fn draw(&self, p: &mut Painter, fade: f64, dx: f64, dy: f64) {
        let bx = self.x0 + js::round(dx);
        let by = self.y0 + js::round(dy);
        for y in 0..self.h {
            for x in 0..self.w {
                let i = y * self.w + x;
                let c = self.c[i];
                if c == 0 {
                    continue;
                }
                let a = self.a[i] as f64;
                if a >= 0.999 {
                    p.dot(bx + x as f64, by + y as f64, c, fade);
                } else {
                    p.blend(bx + x as f64, by + y as f64, c, a * fade);
                }
            }
        }
    }
    pub fn clear(&mut self) -> &mut Self {
        self.c.fill(0);
        self.tag.fill(0);
        self.d = None;
        self
    }
}

/// The toolkit's particle looks for particles whose state is a function of time (pure loops).
pub struct Swarm {
    pub ps: Particles,
}
impl Default for Swarm {
    fn default() -> Self {
        Swarm::new()
    }
}
impl Swarm {
    pub fn new() -> Swarm {
        Swarm { ps: Particles::new(ParticlesOpts { rng: Some(Rng::new(1.0)), ..Default::default() }) }
    }
    pub fn begin(&mut self, t: f64) -> &mut Self {
        self.ps.list.clear();
        self.ps.t = t;
        self
    }
    /// JS defaults: col WHITE, size 1, flag 0, seed 0.
    #[allow(clippy::too_many_arguments)]
    pub fn add(&mut self, k: u8, x: f64, y: f64, vx: f64, vy: f64, age: f64, life: f64, col: u32, size: f64, flag: u32, seed: f64) {
        if age < 0.0 || age >= life {
            return;
        }
        self.ps.list.push(Particle { k, x, y, vx, vy, life: life - age, max: life, col, size, seed, delay: 0.0, flag });
    }
    pub fn draw(&self, p: &mut Painter, pass: Option<Pass>) {
        self.ps.draw(p, pass);
    }
}

// Hugo's flame layers: [width, height, ramp step]
const LAYERS: [[f64; 3]; 4] = [[1.0, 1.0, 6.0], [0.76, 0.86, 4.0], [0.54, 0.68, 2.0], [0.3, 0.42, 0.0]];

/// A tongue of flame standing on (x, y), h tall, w half-wide at its root. JS default only = -1.
#[allow(clippy::too_many_arguments)]
pub fn tongue(p: &mut Painter, x: f64, y: f64, h: f64, w: f64, sx: f64, t: f64, d: f64, n: f64, heat: &[u32], only: f64) {
    if h < 1.0 {
        return;
    }
    let f1 = js::max(1.0, js::round(9.0 * d));
    let f2 = js::max(1.0, js::round(4.0 * d));
    for (li, &[lw, lh, ri]) in LAYERS.iter().enumerate() {
        if only >= 0.0 && li as f64 != only {
            continue;
        }
        let hh = h * lh;
        let col = heat[ri as usize];
        let mut r = 0.0;
        while r <= hh {
            let u = r / js::max(1.0, hh);
            let half = w * lw * js::pow(1.0 - u, 0.85) * js::min(1.0, (r + 1.5) / 3.5) + lnoise(t, d, f1, r * 0.45, n) * 0.5;
            let cx = x + sx * u * u * lh + lnoise(t, d, f2, r * 0.2, n + 7.0) * u * 1.1;
            if half < 0.3 {
                r += 1.0;
                continue;
            }
            let mut px = js::round(cx - half);
            let pe = js::round(cx + half);
            while px <= pe {
                p.px(px, js::round(y - r), col);
                px += 1.0;
            }
            r += 1.0;
        }
    }
}

/// A puff of flame k of its life left (1 new .. 0 gone), size px, cooling down heat (bright-first, 9 steps).
#[allow(clippy::too_many_arguments)]
pub fn fire_puff(p: &mut Painter, x: f64, y: f64, k: f64, size: f64, seed: f64, heat: &[u32]) {
    let age = 1.0 - k;
    let n = heat.len() as f64;
    let hot = js::min(0.999, js::pow(age, 0.62) + (seed % 1.0) * 0.1);
    let idx = js::min(n - 2.0, (hot * (n - 1.0)).floor());
    let r = size * (0.55 + 0.45 * js::min(1.0, age * 7.0)) * (1.0 - age * 0.55);
    let c = heat[idx as usize];
    if idx >= n - 2.0 {
        return p.disc(x, y, r, c, js::min(1.0, k * 3.0) * 0.85);
    }
    p.circle(x, y, r, heat[js::min(n - 1.0, idx + 2.0) as usize], 1.0);
    p.circle(x - r * 0.16, y - r * 0.22, r * 0.78, c, 1.0);
    if r > 1.6 {
        p.circle(x, y - r * 0.9, r * 0.42, c, 1.0);
    }
    if idx <= 3.0 && r > 1.8 {
        p.circle(x - r * 0.28, y - r * 0.34, r * 0.36, heat[js::max(0.0, idx - 1.0) as usize], 1.0);
    }
    if idx < 6.0 {
        p.glow(x, y, r * 2.4 + 2.0, c, 0.18 * k);
    }
}

/// A bubble of radius r; cols: [highlight, lit, rim, shade]. JS defaults: a 1, wob 0.
#[allow(clippy::too_many_arguments)]
pub fn bubble(p: &mut Painter, cx: f64, cy: f64, r: f64, cols: [u32; 4], a: f64, wob: f64) {
    let [hi, lit, rim, shade] = cols;
    if r < 0.9 {
        return p.dot(cx, cy, if r < 0.7 { rim } else { lit }, a);
    }
    if r < 1.5 {
        let px = cx.floor();
        let py = cy.floor();
        p.dot(px, py, hi, a);
        p.dot(px + 1.0, py, lit, a);
        p.dot(px, py + 1.0, rim, a);
        p.dot(px + 1.0, py + 1.0, shade, a);
        p.glow(cx + 0.5, cy + 0.5, 3.0, lit, 0.12 * a);
        return;
    }
    let rx = r * (1.0 + wob);
    let ry = r * (1.0 - wob);
    let mut y = (cy - ry - 1.0).floor();
    let ye = (cy + ry + 1.0).ceil();
    while y <= ye {
        let mut x = (cx - rx - 1.0).floor();
        let xe = (cx + rx + 1.0).ceil();
        while x <= xe {
            let dx = (x + 0.5 - cx) / rx;
            let dy = (y + 0.5 - cy) / ry;
            let d = (dx * dx + dy * dy).sqrt() * r;
            if d > r + 0.5 {
                x += 1.0;
                continue;
            }
            let l = (-dx - dy) / std::f64::consts::SQRT_2 / js::max(0.01, d / r);
            if d > r - 0.6 {
                p.dot(x, y, if l > 0.45 { lit } else if l < -0.55 { shade } else { rim }, a);
            }
            x += 1.0;
        }
        y += 1.0;
    }
    let hx = js::round(cx - rx * 0.45);
    let hy = js::round(cy - ry * 0.45);
    p.dot(hx, hy, hi, a);
    if r >= 2.5 {
        p.dot(hx + 1.0, hy, lit, a);
        p.dot(hx, hy + 1.0, lit, a);
    }
    if r >= 2.0 {
        p.dot(js::round(cx + rx * 0.5), js::round(cy + ry * 0.5), lit, a);
    }
    p.glow(cx, cy, r * 2.4 + 2.0, rim, 0.14 * a);
}

/// A soft shadow: an ellipse blended over what's there, a alpha at the center fading to nothing at the rim.
#[allow(clippy::too_many_arguments)]
pub fn shadow(p: &mut Painter, cx: f64, cy: f64, rx: f64, ry: f64, c: u32, a: f64) {
    if rx <= 0.0 || ry <= 0.0 || a <= 0.0 {
        return;
    }
    let mut y = (cy - ry).floor();
    let ye = (cy + ry).ceil();
    while y <= ye {
        let mut x = (cx - rx).floor();
        let xe = (cx + rx).ceil();
        while x <= xe {
            let d = js::pow((x + 0.5 - cx) / rx, 2.0) + js::pow((y + 0.5 - cy) / ry, 2.0);
            if d < 1.0 {
                p.blend(x, y, c, a * js::pow(1.0 - d, 0.7));
            }
            x += 1.0;
        }
        y += 1.0;
    }
}

/// `bounce()`'s result: `{ x, y, vx, vy, hops, rest }`.
#[derive(Clone, Copy, Debug)]
pub struct Bounce {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub hops: u32,
    pub rest: bool,
}

/// A ballistic body that bounces on the floor y = floor, keeping e of its speed each bounce, until it rests.
/// JS defaults: floor 0, e 0.45.
#[allow(clippy::too_many_arguments)]
pub fn bounce(mut x: f64, mut y: f64, mut vx: f64, mut vy: f64, mut age: f64, g: f64, floor: f64, e: f64) -> Bounce {
    let mut hops = 0;
    while hops < 6 {
        let f = toss(x, y, vx, vy, age, g, floor);
        if !f.landed {
            return Bounce { x: f.x, y: f.y, vx: f.vx, vy: f.vy, hops, rest: false };
        }
        let vl = vy + g * f.at;
        age -= f.at;
        x = f.lx;
        y = floor - 0.01;
        vx *= 0.7;
        vy = -vl * e;
        if vy.abs() < 25.0 {
            break;
        }
        hops += 1;
    }
    Bounce { x, y: floor - 0.25, vx: 0.0, vy: 0.0, hops, rest: true }
}

// ---- Geometry: how far a critter reaches from its origin. The disc, ray and flight reach (`reach`, `Fly`, ...) lives
// in `pixelfx::core::bounds`; what follows is the critters' own grids and the offsets they are drawn at.

/// The extent of the box `x` by `y` (each `[lo, hi]`, in cells from the origin).
pub fn rect(x: [f64; 2], y: [f64; 2]) -> Extent {
    Extent::new(-x[0], -y[0], x[1], y[1])
}

/// What `e` covers when it is moved by any offset in `x` and `y` (each `[lo, hi]`).
pub fn sweep(e: Extent, x: [f64; 2], y: [f64; 2]) -> Extent {
    Extent::new(e.l - x[0], e.t - y[0], e.r + x[1], e.b + y[1])
}

/// The cells of a `Grid`, as one const shared by the drawing and its geometry.
#[derive(Clone, Copy, Debug)]
pub struct Cells {
    pub x0: f64,
    pub y0: f64,
    pub w: usize,
    pub h: usize,
}

impl Cells {
    pub const fn new(x0: f64, y0: f64, w: usize, h: usize) -> Cells {
        Cells { x0, y0, w, h }
    }
    pub fn grid(&self) -> Grid {
        Grid::new(self.x0, self.y0, self.w, self.h)
    }
    /// The cells it covers when drawn at offset 0: nothing a grid draws lies outside them.
    pub fn extent(&self) -> Extent {
        rect([self.x0, self.x0 + self.w as f64], [self.y0, self.y0 + self.h as f64])
    }
}

/// Where a body launched by `fly(x, y, vx, vy, t, g, drag)` from anywhere in `x` by `y` at any speed in `vx` and `vy`
/// (each `[lo, hi]`) can be over `[0, t]` seconds: the cells of its flight, before the body's own radius.
#[allow(clippy::too_many_arguments)]
pub fn flight(x: [f64; 2], y: [f64; 2], vx: [f64; 2], vy: [f64; 2], g: f64, drag: f64, t: f64) -> Extent {
    fly_box(x[0], y[0], vx, vy, g, drag, t).union(fly_box(x[1], y[1], vx, vy, g, drag, t))
}

/// What `tongue` of height up to `h` and half-width `w` standing on (`x`, `y`) fills when its tip leans up to `sx`:
/// its rows rise `h` from the root, bend by `sx` (and a noise of 1.1) and are `w + 0.5` wide either side.
pub fn tongue_reach(x: f64, y: f64, h: f64, w: f64, sx: f64) -> Extent {
    let d = w + sx.abs() + 3.1;
    rect([x - d, x + d], [y - h - 0.5, y + 1.5])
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

/// How far a glow of radius `r` and strength at most `k` adds light: `Painter::add` drops a pixel's `f * f * k` at
/// 0.004 or less, so it reaches `r * (1 - sqrt(0.004 / k))`.
pub fn glow_radius(r: f64, k: f64) -> f64 {
    if k > 0.004 {
        r * (1.0 - (0.004 / k).sqrt())
    } else {
        0.0
    }
}
