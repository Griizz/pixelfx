//! Shared by the ice effects (port of `ice/_lib.js`): panes of ice that tumble and skid, polygon helpers, a
//! character turned to ice, cracks that race through a shape.
//! The crack walk and the faceted crystal shading are adapted from Sprite Fusion's open-source ice
//! (https://www.spritefusion.com/pixel-art-vfx/ice), MIT License, Copyright (c) 2026 Hugo Duprez.

#![allow(dead_code)]

use pixelfx::core::bounds::Fly;
use pixelfx::core::js;
use pixelfx::core::*;

/// Is (x, y) inside the polygon pts? (even-odd rule)
pub fn in_poly(pts: &[[f64; 2]], x: f64, y: f64) -> bool {
    let mut inside = false;
    let n = pts.len();
    let mut j = n.wrapping_sub(1);
    for i in 0..n {
        let [xi, yi] = pts[i];
        let [xj, yj] = pts[j];
        if (yi > y) != (yj > y) && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// A polygon's centroid and area.
#[derive(Clone, Copy, Debug)]
pub struct Centroid {
    pub x: f64,
    pub y: f64,
    pub area: f64,
}

pub fn centroid(pts: &[[f64; 2]]) -> Centroid {
    let (mut a, mut cx, mut cy) = (0.0, 0.0, 0.0);
    let n = pts.len();
    let mut j = n.wrapping_sub(1);
    for i in 0..n {
        let [x0, y0] = pts[j];
        let [x1, y1] = pts[i];
        let k = x0 * y1 - x1 * y0;
        a += k;
        cx += (x0 + x1) * k;
        cy += (y0 + y1) * k;
        j = i;
    }
    if a.abs() < 1e-6 {
        let nf = n as f64;
        let sx = pts.iter().fold(0.0, |s, q| s + q[0]);
        let sy = pts.iter().fold(0.0, |s, q| s + q[1]);
        return Centroid { x: sx / nf, y: sy / nf, area: 0.0 };
    }
    Centroid { x: cx / (3.0 * a), y: cy / (3.0 * a), area: a.abs() / 2.0 }
}

/// Cut a polygon along the line through (x, y) at angle a: the pieces with three corners or more.
pub fn split_poly(pts: &[[f64; 2]], x: f64, y: f64, a: f64) -> Vec<Vec<[f64; 2]>> {
    let nx = -js::sin(a);
    let ny = js::cos(a);
    let side = |q: [f64; 2]| (q[0] - x) * nx + (q[1] - y) * ny;
    let mut l = Vec::new();
    let mut rt = Vec::new();
    for i in 0..pts.len() {
        let p = pts[i];
        let q = pts[(i + 1) % pts.len()];
        let sp = side(p);
        let sq = side(q);
        if sp >= 0.0 { l.push(p) } else { rt.push(p) }
        if (sp >= 0.0) != (sq >= 0.0) {
            let u = sp / (sp - sq);
            let m = [p[0] + (q[0] - p[0]) * u, p[1] + (q[1] - p[1]) * u];
            l.push(m);
            rt.push(m);
        }
    }
    [l, rt].into_iter().filter(|s| s.len() >= 3).collect()
}

/// A color turned to ice: its brightness picks a step of the ice ramp C (dark to bright), never the darkest.
pub fn ice_of(c: u32, cc: &[u32]) -> u32 {
    let n = cc.len() as f64;
    let l = luma(c);
    cc[clamp(js::round(((if l < 0.12 { 2.0 } else { 2.0 + l * 5.2 }) * (n - 1.0)) / 7.0), 1.0, n - 1.0) as usize]
}

/// Fill a polygon with translucent color (true blending, no dither).
pub fn glass_poly(p: &mut Painter, pts: &[[f64; 2]], c: u32, a: f64) {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for &[x, y] in pts {
        x0 = js::min(x0, x);
        x1 = js::max(x1, x);
        y0 = js::min(y0, y);
        y1 = js::max(y1, y);
    }
    let mut y = y0.floor();
    while y <= y1.ceil() {
        let mut x = x0.floor();
        while x <= x1.ceil() {
            if in_poly(pts, x + 0.5, y + 0.5) {
                p.blend(x, y, c, a);
            }
            x += 1.0;
        }
        y += 1.0;
    }
}

/// One pane of ice. `Pane { pts, x, y, ..Pane::DEFAULT }` gives the JS `add` defaults (vx 0, vy 0, a 0, va 0,
/// f 0, vf 0, lit 0.6, g 1, drag 0.3, bounce 0.35, rest false, brittle false, life 1).
/// `brittle`: 0 for false, 1 for true, else the number of hard landings. `crumble`, `tone`, `ridge`: None when
/// undefined.
#[derive(Clone, Debug)]
pub struct Pane {
    pub pts: Vec<[f64; 2]>,
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub a: f64,
    pub va: f64,
    pub f: f64,
    pub vf: f64,
    pub lit: f64,
    pub g: f64,
    pub drag: f64,
    pub bounce: f64,
    pub rest: bool,
    pub brittle: f64,
    pub crumble: Option<f64>,
    pub solid: bool,
    pub tone: Option<f64>,
    pub ridge: Option<f64>,
    pub life: f64,
    pub max: f64,
    pub hits: f64,
    pub rest_t: f64,
}
impl Pane {
    pub const DEFAULT: Pane = Pane {
        pts: Vec::new(),
        x: 0.0,
        y: 0.0,
        vx: 0.0,
        vy: 0.0,
        a: 0.0,
        va: 0.0,
        f: 0.0,
        vf: 0.0,
        lit: 0.6,
        g: 1.0,
        drag: 0.3,
        bounce: 0.35,
        rest: false,
        brittle: 0.0,
        crumble: None,
        solid: false,
        tone: None,
        ridge: None,
        life: 1.0,
        max: 1.0,
        hits: 0.0,
        rest_t: 0.0,
    };
}

/// Panes of ice: flat polygons that fly, spin and tumble end over end, bounce on the floor, skid, settle and
/// fade. JS `onLand`, `onCrumble`, `onSkid` options are the closures passed to `update`.
pub struct Panes {
    pub list: Vec<Pane>,
    pub ground: Box<dyn Fn(f64) -> f64 + Send>,
}

impl Panes {
    /// `new Panes({ ground })` (default ground: Infinity).
    pub fn new(ground: Option<Box<dyn Fn(f64) -> f64 + Send>>) -> Panes {
        Panes { list: Vec::new(), ground: ground.unwrap_or_else(|| Box::new(|_| f64::INFINITY)) }
    }
    pub fn add(&mut self, mut q: Pane) {
        q.max = q.life;
        self.list.push(q);
    }
    pub fn count(&self) -> usize {
        self.list.len()
    }
    /// The pane's corners as drawn: tumbled, turned and placed.
    pub fn corners(q: &Pane) -> Vec<[f64; 2]> {
        let ca = js::cos(q.a);
        let sa = js::sin(q.a);
        let k = js::cos(q.f);
        q.pts
            .iter()
            .map(|&[x, y]| {
                let yy = y * k;
                [q.x + x * ca - yy * sa, q.y + x * sa + yy * ca]
            })
            .collect()
    }
    pub fn seat(q: &Pane) -> f64 {
        let mut low = f64::NEG_INFINITY;
        for c in Panes::corners(q) {
            low = js::max(low, c[1]);
        }
        low
    }
}

/// What happened to a pane during `Panes::update` (the JS onLand / onCrumble / onSkid callbacks).
#[derive(Clone, Copy, Debug)]
pub enum PaneEv {
    Land { x: f64, y: f64, v: f64 },
    Crumble,
    Skid { x: f64, y: f64 },
}

impl Panes {
    /// `update(dt)`. The JS callbacks onLand(q, x, y, speed), onCrumble(q), onSkid(q, x, y) are one closure
    /// `on(q, event)`, called at exactly the JS call sites.
    pub fn update(&mut self, dt: f64, mut on: impl FnMut(&Pane, PaneEv)) {
        let mut i = self.list.len();
        while i > 0 {
            i -= 1;
            self.list[i].life -= dt;
            if self.list[i].life <= 0.0 {
                self.list.remove(i);
                continue;
            }
            let floor = (self.ground)(self.list[i].x) - 0.5;
            let q = &mut self.list[i];
            if q.rest && q.crumble.is_some() && {
                q.rest_t += dt;
                q.rest_t > q.crumble.unwrap()
            } {
                on(&*q, PaneEv::Crumble);
                self.list.remove(i);
                continue;
            }
            if q.rest {
                if q.vx.abs() > 8.0 {
                    on(&*q, PaneEv::Skid { x: q.x, y: floor + 0.5 });
                }
                q.x += q.vx * dt;
                q.vx -= q.vx * 7.0 * dt;
                q.a += q.va * dt;
                q.va -= q.va * 9.0 * dt;
                q.vf -= q.vf * 9.0 * dt;
                q.f += q.vf * dt;
                q.y -= Panes::seat(q) - floor;
                continue;
            }
            q.vy += GRAVITY * q.g * dt;
            q.vx -= q.vx * q.drag * dt;
            q.vy -= q.vy * q.drag * dt;
            q.x += q.vx * dt;
            q.y += q.vy * dt;
            q.a += q.va * dt;
            q.f += q.vf * dt;
            let low = Panes::seat(q);
            if q.g <= 0.0 || low < floor || q.vy <= 0.0 {
                continue;
            }
            q.y -= low - floor;
            if q.vy > 70.0 {
                q.hits += 1.0;
                on(&*q, PaneEv::Land { x: q.x, y: floor + 0.5, v: q.vy });
            }
            if q.brittle != 0.0 && q.vy > 70.0 && q.hits >= q.brittle {
                self.list.remove(i);
                continue;
            }
            if q.vy > 70.0 && q.bounce > 0.0 {
                q.vy = -q.vy * q.bounce;
                q.vx *= 0.75;
                q.va *= 0.6;
                q.vf *= 0.5;
            } else {
                q.rest = true;
                q.vy = 0.0;
            }
        }
    }
    /// `draw(p, C)` with an ice ramp, dark to bright.
    pub fn draw(&self, p: &mut Painter, cc: &[u32]) {
        let n = cc.len();
        for q in &self.list {
            let a = js::min(1.0, q.life / 0.35);
            let pts = Panes::corners(q);
            let k = js::cos(q.f);
            let face = k.abs();
            let lv = q.lit * (0.35 + 0.65 * face);
            let flash = face > 0.97 && !q.rest;
            if face > 0.25 {
                if let Some(tone) = q.tone.filter(|_| q.solid) {
                    let c = if flash { cc[n - 1] } else { cc[clamp(js::round(1.0 + tone * 5.0 * (0.6 + 0.4 * face)), 1.0, n as f64 - 2.0) as usize] };
                    p.poly(&pts, c, a);
                } else if q.solid {
                    let rr = q.ridge.unwrap_or(-PI / 2.0);
                    let cr = js::cos(rr);
                    let sr = js::sin(rr);
                    let ca = js::cos(q.a);
                    let sa = js::sin(q.a);
                    let rx = cr * ca - sr * k * sa;
                    let ry = cr * sa + sr * k * ca;
                    let mut nx = -ry;
                    let mut ny = rx;
                    if nx * -0.55 + ny * -0.84 < 0.0 {
                        nx = -nx;
                        ny = -ny;
                    }
                    let lit = if flash { cc[n - 1] } else { cc[clamp(js::round(3.0 + lv * 3.0), 3.0, n as f64 - 2.0) as usize] };
                    let deep = cc[clamp(js::round(1.0 + lv * 2.0), 1.0, 3.0) as usize];
                    let mid = cc[n - 2];
                    let (qx, qy) = (q.x, q.y);
                    p.poly(
                        &pts,
                        |x: f64, y: f64| {
                            let d = (x - qx) * nx + (y - qy) * ny;
                            if d > 0.6 {
                                lit
                            } else if d > -0.6 {
                                mid
                            } else {
                                deep
                            }
                        },
                        a,
                    );
                } else {
                    let c = if flash { cc[n - 1] } else { cc[clamp(js::round(3.0 + lv * 3.0), 3.0, n as f64 - 2.0) as usize] };
                    glass_poly(p, &pts, c, (0.3 + 0.35 * lv + if flash { 0.3 } else { 0.0 }) * a);
                }
            }
            let (mut cx, mut cy) = (0.0, 0.0);
            let mut top = 0;
            for &[x, y] in &pts {
                cx += x;
                cy += y;
            }
            cx /= pts.len() as f64;
            cy /= pts.len() as f64;
            for i in 0..pts.len() {
                let [x0, y0] = pts[i];
                let [x1, y1] = pts[(i + 1) % pts.len()];
                let mut nx = y1 - y0;
                let mut ny = x0 - x1;
                if nx * ((x0 + x1) / 2.0 - cx) + ny * ((y0 + y1) / 2.0 - cy) < 0.0 {
                    nx = -nx;
                    ny = -ny;
                }
                let h = js::hypot(nx, ny);
                let l = if h != 0.0 && !h.is_nan() { h } else { 1.0 };
                let lit = (-nx * 0.55 - ny * 0.84) / l;
                let c = if face < 0.25 || lit > 0.35 {
                    cc[n - 1]
                } else if lit > -0.25 {
                    cc[n - 2]
                } else if q.solid {
                    cc[1]
                } else {
                    cc[js::max(2.0, n as f64 - 4.0) as usize]
                };
                p.line(x0, y0, x1, y1, c, a);
                if pts[i][1] < pts[top][1] {
                    top = i;
                }
            }
            if face > 0.7 {
                p.dot(pts[top][0], pts[top][1], WHITE, a);
            }
            p.glow(cx, cy, 5.0, cc[n - 3], (if flash { 0.5 } else { 0.14 }) * a);
        }
    }
}

/// `blade()` options (JS defaults: a 1, white false, glint -1, jag -1, dim 0).
#[derive(Clone, Copy, Debug)]
pub struct BladeOpts {
    pub a: f64,
    pub white: bool,
    pub glint: f64,
    pub jag: f64,
    pub dim: f64,
}
impl Default for BladeOpts {
    fn default() -> Self {
        BladeOpts { a: 1.0, white: false, glint: -1.0, jag: -1.0, dim: 0.0 }
    }
}

/// A jagged ice blade standing on its base (bx, by), tip at (tx, ty), w wide at the base, in an ice ramp C.
#[allow(clippy::too_many_arguments)]
pub fn blade(p: &mut Painter, bx: f64, by: f64, tx: f64, ty: f64, w: f64, cc: &[u32], opts: &BladeOpts) {
    let dx = tx - bx;
    let dy = ty - by;
    let l = js::hypot(dx, dy);
    if l < 1.5 || w < 0.5 {
        return;
    }
    let ux = dx / l;
    let uy = dy / l;
    let nx = -uy;
    let ny = ux;
    let (a, dim, jag, glint) = (opts.a, opts.dim, opts.jag, opts.glint);
    let k = |i: f64| cc[clamp(i - dim, 0.0, cc.len() as f64 - 1.0) as usize];
    let hw = w / 2.0;
    let left = |u: f64| hw * (1.0 - u) + 0.35;
    let right = |u: f64| hw * (1.0 - u) * (if jag >= 0.0 && u > jag { 0.55 } else { 1.0 }) + 0.35;
    let ridge = |u: f64| -w * 0.12 * (1.0 - u);
    let pad = hw + 2.0;
    let white = opts.white;
    p.shade(js::min(bx, tx) - pad, js::min(by, ty) - pad, js::max(bx, tx) + pad, js::max(by, ty), |x, y, o| {
        let rx = x - bx;
        let ry = y - by;
        let u = (rx * ux + ry * uy) / l;
        let s = rx * nx + ry * ny;
        if u < 0.0 {
            return 0;
        }
        let lf = left(js::min(u, 1.0));
        let r = right(js::min(u, 1.0));
        if u > 1.0 || s < -lf || s > r {
            let over = if u > 1.0 { (u - 1.0) * l } else { 0.0 };
            let out = js::max(over, if s < -lf { -lf - s } else { s - r });
            if out < 1.0 && u < 1.0 + 1.0 / l {
                o.c = k(0.0);
                o.a = a;
            }
            return 0;
        }
        o.a = a;
        if white {
            o.c = WHITE;
            return WHITE;
        }
        let rd = ridge(u);
        let mut c = if u > 0.88 {
            WHITE
        } else if (s - rd).abs() < 0.55 {
            k(6.0)
        } else if s < rd {
            if s + lf < 1.0 {
                k(6.0)
            } else if (s + lf) / js::max(1.0, rd + lf) > 0.55 {
                k(5.0)
            } else {
                k(4.0)
            }
        } else if r - s < 1.1 {
            k(1.0)
        } else if (s - rd) / js::max(1.0, r - rd) > 0.5 {
            k(2.0)
        } else {
            k(3.0)
        };
        if jag >= 0.0 && (u - jag).abs() * l < 0.8 && s > rd {
            c = k(6.0);
        } else if s < rd && c != k(6.0) && ((js::i32(x.floor() * 73856093.0) ^ js::i32(y.floor() * 19349663.0)) % 997) < 30 {
            c = k(7.0);
        }
        if glint >= 0.0 && s <= rd + 0.6 {
            let g = (u - glint).abs() * l;
            if g < 0.8 {
                c = WHITE;
            } else if g < 1.8 {
                c = k(6.0);
            }
        }
        o.c = c;
        0
    });
}

/// A snowflake design: side branches [where, length], a plate, forked tips.
#[derive(Clone, Debug)]
pub struct FlakeDesign {
    pub branches: Vec<[f64; 2]>,
    pub plate: bool,
    pub fork: bool,
}

pub fn flake_design(r: &Rng) -> FlakeDesign {
    let n = r.int(1.0, 3.0);
    let mut branches = Vec::new();
    let mut i = 0.0;
    while i < n {
        let w = 0.38 + (0.4 * (i + r.range(0.2, 0.8))) / n;
        let l = r.range(0.24, 0.36) * (1.0 - i * 0.15);
        branches.push([w, l]);
        i += 1.0;
    }
    let plate = r.chance(0.45);
    let fork = r.chance(0.45);
    FlakeDesign { branches, plate, fork }
}

/// `snowflake()` options (JS defaults: a 1, hot 0).
#[derive(Clone, Copy, Debug)]
pub struct FlakeOpts {
    pub a: f64,
    pub hot: f64,
}
impl Default for FlakeOpts {
    fn default() -> Self {
        FlakeOpts { a: 1.0, hot: 0.0 }
    }
}

/// A six-armed snowflake of radius r turned by rot.
#[allow(clippy::too_many_arguments)]
pub fn snowflake(p: &mut Painter, x: f64, y: f64, r: f64, rot: f64, d: &FlakeDesign, cc: &[u32], opts: &FlakeOpts) {
    let n = cc.len();
    let (a, hot) = (opts.a, opts.hot);
    let rot = js::round(rot / (PI / 18.0)) * (PI / 18.0);
    if r < 1.2 {
        p.dot(x, y, WHITE, a);
        return;
    }
    if r < 2.6 {
        let pose = ((((rot % (PI / 3.0)) + PI / 3.0) / (PI / 6.0)).floor() % 2.0) != 0.0;
        let pts: [[f64; 2]; 4] = if pose { [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]] } else { [[1.0, 1.0], [-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0]] };
        for [dx, dy] in pts {
            p.dot(x + dx, y + dy, if hot > 0.5 { WHITE } else { cc[n - 3] }, a);
        }
        p.dot(x, y, WHITE, a);
        p.glow(x, y, 4.0, cc[n - 3], 0.2 * a);
        return;
    }
    let arm = if hot > 0.5 { WHITE } else { cc[n - 2] };
    let br = if hot > 0.5 { cc[n - 2] } else { cc[n - 3] };
    let big = r >= 7.0;
    let branches: Vec<[f64; 2]> = if r < 4.0 {
        Vec::new()
    } else if big {
        d.branches.iter().take(2).copied().collect()
    } else {
        vec![[0.58, 0.36]]
    };
    for k in 0..6 {
        let g = rot + (k as f64 * TAU) / 6.0;
        let ca = js::cos(g);
        let sa = js::sin(g);
        p.line(x, y, x + ca * r, y + sa * r, arm, a);
        for &[u, l] in &branches {
            let bx = x + ca * r * u;
            let by = y + sa * r * u;
            let bl = js::max(1.0, r * l);
            for s in [-1.0, 1.0] {
                p.line(bx, by, bx + js::cos(g + (s * PI) / 3.0) * bl, by + js::sin(g + (s * PI) / 3.0) * bl, br, a);
            }
        }
        if d.fork && big && !d.plate {
            for s in [-1.0, 1.0] {
                p.dot(x + ca * r + js::cos(g + s * 0.9) * 1.2, y + sa * r + js::sin(g + s * 0.9) * 1.2, br, a);
            }
        }
        p.dot(x + ca * r, y + sa * r, WHITE, a);
    }
    if d.plate && big {
        let q = r * 0.34;
        for k in 0..6 {
            let g0 = rot + PI / 6.0 + (k as f64 * TAU) / 6.0;
            let g1 = g0 + TAU / 6.0;
            p.line(x + js::cos(g0) * q, y + js::sin(g0) * q, x + js::cos(g1) * q, y + js::sin(g1) * q, cc[n - 3], a);
        }
    }
    p.px(x, y, WHITE);
    p.glow(x, y, 3.0 + r * 1.2, cc[n - 4], (0.14 + 0.35 * hot) * a);
    if hot > 0.3 {
        p.glow(x, y, 2.0 + r * 0.5, WHITE, 0.3 * hot * a);
    }
}

/// Something with a list of lives that `end_by` can trim.
pub trait Lives {
    fn trim(&mut self, left: f64);
}
impl Lives for Particles {
    fn trim(&mut self, left: f64) {
        for q in &mut self.list {
            if q.life > left {
                q.life = left;
            }
        }
    }
}
impl Lives for Bits {
    fn trim(&mut self, left: f64) {
        for q in &mut self.list {
            if q.life > left {
                q.life = left;
            }
        }
    }
}
impl Lives for Panes {
    fn trim(&mut self, left: f64) {
        for q in &mut self.list {
            if q.life > left {
                q.life = left;
            }
        }
    }
}

/// Nothing outlives the effect: trims the life of everything that would last past D.
pub fn end_by(t: f64, d: f64, systems: &mut [&mut dyn Lives]) {
    let left = js::max(0.001, d - 0.05 - t);
    for s in systems.iter_mut() {
        s.trim(left);
    }
}

/// `fractures()` options (JS defaults: step [1.6, 2.6], len 18, fork 0.16, a0 R.range(0, TAU), spread TAU).
#[derive(Clone, Copy, Debug)]
pub struct FracOpts {
    pub step: [f64; 2],
    pub len: f64,
    pub fork: f64,
    pub a0: Option<f64>,
    pub spread: f64,
}
impl Default for FracOpts {
    fn default() -> Self {
        FracOpts { step: [1.6, 2.6], len: 18.0, fork: 0.16, a0: None, spread: TAU }
    }
}

#[allow(clippy::too_many_arguments)]
fn walk(r: &Rng, inside: &dyn Fn(f64, f64) -> bool, o: &FracOpts, out: &mut Vec<Vec<[f64; 3]>>, mut x: f64, mut y: f64, mut d: f64, mut a: f64, len: f64, depth: u32) {
    let mut pts = vec![[x, y, d]];
    let mut s = 0.0;
    while s < len {
        a += r.range(-0.55, 0.55);
        let st = r.range(o.step[0], o.step[1]);
        let nx = x + js::cos(a) * st;
        let ny = y + js::sin(a) * st;
        if !inside(nx, ny) {
            break;
        }
        x = nx;
        y = ny;
        d += st;
        pts.push([x, y, d]);
        if depth < 2 && pts.len() > 2 && r.chance(o.fork) {
            let sg = r.sign();
            let na = a + sg * r.range(0.6, 1.2);
            walk(r, inside, o, out, x, y, d, na, (len * 0.5).ceil(), depth + 1);
        }
        s += 1.0;
    }
    if pts.len() > 1 {
        out.push(pts);
    }
}

/// Cracks racing out from (x, y) through a shape: polylines [[x, y, d], ...].
pub fn fractures(r: &Rng, inside: &dyn Fn(f64, f64) -> bool, x: f64, y: f64, n: usize, opts: FracOpts) -> Vec<Vec<[f64; 3]>> {
    let mut out = Vec::new();
    let a0 = match opts.a0 {
        Some(v) => v,
        None => r.range(0.0, TAU),
    };
    let spread = opts.spread;
    for i in 0..n {
        let a = a0 + (i as f64 / n as f64) * spread + r.range(-0.3, 0.3) * js::min(1.0, spread / TAU);
        walk(r, inside, &opts, &mut out, x, y, 0.0, a, opts.len, 0);
    }
    out
}

/// `drawFractures()` options (JS defaults: ox 0, oy 0, hot true, a 1).
#[derive(Clone, Copy, Debug)]
pub struct DrawFracOpts {
    pub ox: f64,
    pub oy: f64,
    pub hot: bool,
    pub a: f64,
}
impl Default for DrawFracOpts {
    fn default() -> Self {
        DrawFracOpts { ox: 0.0, oy: 0.0, hot: true, a: 1.0 }
    }
}

/// Draw cracks grown out to distance `reach` from their start.
pub fn draw_fractures(p: &mut Painter, cracks: &[Vec<[f64; 3]>], reach: f64, cc: &[u32], opts: &DrawFracOpts) {
    let n = cc.len();
    let (ox, oy, hot, a) = (opts.ox, opts.oy, opts.hot, opts.a);
    let seg = |pts: &[[f64; 3]], i: usize| -> Option<(f64, f64, f64, f64, bool)> {
        let [x0, y0, d0] = pts[i - 1];
        let [x1, y1, d1] = pts[i];
        if d0 >= reach {
            return None;
        }
        let u = js::min(1.0, (reach - d0) / js::max(0.01, d1 - d0));
        Some((x0 + ox, y0 + oy, x0 + ox + (x1 - x0) * u, y0 + oy + (y1 - y0) * u, reach - d1 < 3.0))
    };
    for pts in cracks {
        for i in 1..pts.len() {
            let Some(s) = seg(pts, i) else { break };
            p.line(s.0, s.1 + 1.0, s.2, s.3 + 1.0, cc[2.min(n - 1)], a);
        }
    }
    for pts in cracks {
        for i in 1..pts.len() {
            let Some(s) = seg(pts, i) else { break };
            let tip = hot && s.4;
            p.line(s.0, s.1, s.2, s.3, if tip { WHITE } else { cc[n - 2] }, a);
            if tip {
                p.glow(s.2, s.3, 5.0, cc[n - 3], 0.5 * a);
            } else if i % 2 != 0 {
                p.glow(s.2, s.3, 3.0, cc[n - 3], 0.18 * a);
            }
        }
    }
}

// ---- Geometry: how far the parts of an ice effect reach from its origin. The generic bounds (`Fly`, `reach`, ...)
// live in `pixelfx::core::bounds`; what follows knows the ice shapes.

/// The cells a `shade` or `each` over the local box [`x0`, `x1`] x [`y0`, `y1`] visits (a cell past each edge).
pub fn box_reach(x0: f64, y0: f64, x1: f64, y1: f64) -> Extent {
    Extent::new(1.0 - x0, 1.0 - y0, x1 + 1.0, y1 + 1.0)
}

/// How far `blade` from (`bx`, `by`) to (`tx`, `ty`), `w` wide at its base, reaches: its shade box.
pub fn blade_reach(bx: f64, by: f64, tx: f64, ty: f64, w: f64) -> Extent {
    let pad = w / 2.0 + 2.0;
    box_reach(js::min(bx, tx) - pad, js::min(by, ty) - pad, js::max(bx, tx) + pad, js::max(by, ty))
}

/// How far `snowflake` of radius `r` reaches from its centre: arms, side branches (at most `1.14 r`) and forks lie
/// inside its glow of `3 + 1.2 r` (a flake under 2.6 draws a glow of 4).
pub fn flake_r(r: f64) -> f64 {
    js::max(4.0, 3.0 + 1.2 * r) + 1.0
}

/// Where closed-form `fly` bodies go: they start anywhere in `x` and `y` (`[lo, hi]` each), leave at a speed in `vx`
/// and `vy`, under gravity `g` and `drag`, for `t` seconds.
#[allow(clippy::too_many_arguments)]
pub fn flown(x: [f64; 2], y: [f64; 2], vx: [f64; 2], vy: [f64; 2], g: f64, drag: f64, t: f64) -> Extent {
    let b = fly_box(0.0, 0.0, vx, vy, g, drag, t);
    Extent::new(b.l - x[0], b.t - y[0], b.r + x[1], b.b + y[1])
}

/// How far `sparkle` of arm `arm` reaches from its (floored) centre: the arms, or the glow of `4 + 2 n`.
pub fn sparkle_r(arm: f64) -> f64 {
    let n = js::round(arm);
    js::max(n, 4.0 + 2.0 * n) + 1.0
}

/// Where closed-form `fly` bodies launched as `f` says go, under gravity `g` and `drag`, over `f.life`.
pub fn flight(f: &Fly, g: f64, drag: f64) -> Extent {
    flown(f.x, f.y, f.vx, f.vy, g, drag, f.life)
}

/// The box that holds `b` placed anywhere in `a`.
pub fn plus(a: Extent, b: Extent) -> Extent {
    Extent::new(a.l + b.l, a.t + b.t, a.r + b.r, a.b + b.b)
}

/// Where panes go: launched as `f` says (both ends of its start ranges, a grid over its speeds) under gravity `g` (of
/// `GRAVITY`), `drag` and `bounce`, the ground at `ground`, the engine's own `Panes` bounce and skid them over `f.life`.
/// Returns the box their centres fill, the box they are in when they land hard or crumble (`crumble` seconds after
/// coming to rest), which is where they shed things, and what `shed(vx)` (a box about the event, for a pane moving at
/// `vx` then) adds at each of those events: bits that start from the pane's own speed fly with it, not with the
/// fastest. A pane's corners reach further than its centre, see `centroid_reach`.
pub fn pane_centres(f: &Fly, phys: (f64, f64, f64), ground: f64, crumble: Option<f64>, brittle: f64, shed: impl Fn(f64) -> Extent) -> (Extent, Extent, Extent) {
    let (g, drag, bounce) = phys;
    fn see(b: &mut [f64; 4], x: f64, y: f64) {
        *b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
    }
    let mut panes = Panes::new(Some(Box::new(move |_| ground)));
    let mut seen = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    let mut events = seen;
    let mut sheds = Extent::ZERO;
    let mut done = std::collections::HashSet::new();
    for x in f.x {
        for y in f.y {
            for i in 0..=4 {
                for j in 0..=4 {
                    let (u, w) = (i as f64 / 4.0, j as f64 / 4.0);
                    let vx = f.vx[0] + (f.vx[1] - f.vx[0]) * u;
                    let vy = f.vy[0] + (f.vy[1] - f.vy[0]) * w;
                    panes.add(Pane { pts: vec![[0.0, 0.0]], x, y, vx, vy, g, drag, bounce, brittle, crumble, life: f.life, ..Pane::DEFAULT });
                    see(&mut seen, x, y);
                }
            }
        }
    }
    // a shed is looked at once per pixel of position and 4 px/s of speed (the speed rounded outward)
    let mut at = |x: f64, y: f64, vx: f64, events: &mut [f64; 4]| {
        see(events, x, y);
        let key = (x.round() as i64, y.round() as i64, (vx / 4.0).round() as i64);
        if done.insert(key) {
            let (lo, hi) = (shed(vx - 2.0), shed(vx + 2.0));
            sheds = sheds.union(lo.union(hi).translate(x, y));
        }
    };
    for _ in 0..(f.life / SIM_STEP).ceil() as usize + 1 {
        panes.update(SIM_STEP, |q, ev| match ev {
            PaneEv::Land { x, y, .. } => at(x, y, q.vx, &mut events),
            PaneEv::Crumble => at(q.x, ground, q.vx, &mut events),
            PaneEv::Skid { .. } => {}
        });
        for q in &panes.list {
            see(&mut seen, q.x, q.y);
        }
    }
    let ext = |b: [f64; 4]| if b[0] > b[2] { Extent::ZERO } else { Extent::new(-b[0], -b[1], b[2], b[3]) };
    (ext(seen), ext(events), sheds)
}

/// How far the corners of a convex piece of ice of the given `diameter` reach from its centroid: the centroid
/// splits every chord through it at least 1:2, so at most 2/3 of the diameter.
pub fn centroid_reach(diameter: f64) -> f64 {
    diameter * 2.0 / 3.0
}

/// How far the corners of a piece of ice shaped `poly` reach from its centroid: 2/3 of its diameter if it is convex,
/// else all of it. Cutting a convex polygon keeps its pieces convex.
pub fn piece_reach(poly: &[[f64; 2]]) -> f64 {
    let d = poly.iter().flat_map(|a| poly.iter().map(move |b| js::hypot(a[0] - b[0], a[1] - b[1]))).fold(0.0, f64::max);
    let n = poly.len();
    let turn = |i: usize| {
        let (a, b, c) = (poly[i], poly[(i + 1) % n], poly[(i + 2) % n]);
        (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0])
    };
    if (0..n).all(|i| turn(i) >= 0.0) || (0..n).all(|i| turn(i) <= 0.0) { centroid_reach(d) } else { d }
}
