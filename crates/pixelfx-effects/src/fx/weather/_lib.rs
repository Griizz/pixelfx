#![allow(dead_code)]
//! Helpers shared by the weather loops (port of `weather/_lib.js`). Weather fills its whole canvas edge to
//! edge, so: `clip()` keeps every pixel and every bit of light inside the canvas; `pass()` is a fast per-pixel
//! shader over the canvas; `field()` bakes a tiling noise that scrolls a whole tile a loop; `trips()` rains
//! particles that fall a whole number of times a loop, somewhere new each time; `tree()` is a branching
//! lightning path. All of it is a pure function of t.
//! The noise bake and the branching bolt are adapted from Sprite Fusion's open-source fog and lightning
//! (https://www.spritefusion.com/pixel-art-vfx/fog), MIT License, Copyright (c) 2026 Hugo Duprez.

use pixelfx::core::fx::Geometry;
use pixelfx::core::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

const BAYER: [f64; 16] = {
    let v = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
    let mut out = [0.0; 16];
    let mut i = 0;
    while i < 16 {
        out[i] = (v[i] as f64 + 0.5) / 16.0;
        i += 1;
    }
    out
};

/// The canvas in local coordinates: x0 <= x < x1, y0 <= y < y1.
#[derive(Clone, Copy, Debug)]
pub struct Bx {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
    pub w: f64,
    pub h: f64,
}

/// `box(meta)`: the screen of a weather effect. Weather effects are screen effects (`meta.screen`), whose
/// canvas is the same for every option, so the empty options give it.
pub fn box_(meta: &Meta) -> Bx {
    debug_assert!(meta.screen, "{} is not a screen effect", meta.name);
    let Geometry { size: [w, h], origin: [ox, oy] } = meta.canvas.geometry(&Opts::new());
    Bx { x0: -ox, y0: -oy, x1: w - ox, y1: h - oy, w, h }
}

#[derive(Clone, Copy)]
enum Ok_ {
    Rect(f64, f64, f64, f64),
    Rot(Bx),
}

impl Ok_ {
    #[inline]
    fn ok(&self, p: &Painter, sx: f64, sy: f64) -> bool {
        match *self {
            Ok_::Rect(sx0, sx1, sy0, sy1) => sx >= sx0 && sx < sx1 && sy >= sy0 && sy < sy1,
            Ok_::Rot(b) => {
                let lx = p.from_x(sx + 0.5, sy + 0.5);
                let ly = p.from_y(sx + 0.5, sy + 0.5);
                lx >= b.x0 && lx < b.x1 && ly >= b.y0 && ly < b.y1
            }
        }
    }
}

/// A painter that draws only inside the effect's canvas (`clip(p, meta)`): the same API, with color, blends
/// and light outside it dropped. Only the painter methods the weather effects call on it are here; the
/// underlying painter is `q.p`.
pub struct Clip<'q, 'a> {
    pub p: &'q mut Painter<'a>,
    pub b: Bx,
    ok: Ok_,
}

/// `clip(p, meta)`
pub fn clip<'q, 'a>(p: &'q mut Painter<'a>, meta: &Meta) -> Clip<'q, 'a> {
    let b = box_(meta);
    let ok = if p.sn == 0.0 {
        let a = p.to_x(b.x0, 0.0);
        let bb = p.to_x(b.x1, 0.0);
        let sx0 = js::round(js::min(a, bb));
        let sx1 = js::round(js::max(a, bb));
        let sy0 = js::round(p.to_y(0.0, b.y0));
        let sy1 = js::round(p.to_y(0.0, b.y1));
        Ok_::Rect(sx0, sx1, sy0, sy1)
    } else {
        Ok_::Rot(b)
    };
    Clip { p, b, ok }
}

impl<'q, 'a> Clip<'q, 'a> {
    /// `put(sx, sy, c, a)`
    pub fn put(&mut self, sx: f64, sy: f64, c: u32, a: f64) {
        if self.ok.ok(self.p, sx, sy) {
            self.p.put(sx, sy, c, a);
        }
    }
    /// `add(sx, sy, c, k)`
    pub fn add(&mut self, sx: f64, sy: f64, c: u32, k: f64) {
        if self.ok.ok(self.p, sx, sy) {
            self.p.add(sx, sy, c, k);
        }
    }
    /// `blendPx(sx, sy, c, a)`
    pub fn blend_px(&mut self, sx: f64, sy: f64, c: u32, a: f64) {
        if self.ok.ok(self.p, sx, sy) {
            self.p.blend_px(sx, sy, c, a);
        }
    }
    /// `blend(x, y, c, a)`
    pub fn blend(&mut self, x: f64, y: f64, c: u32, a: f64) {
        let sx = self.p.cell_x(x, y);
        let sy = self.p.cell_y(x, y);
        self.blend_px(sx, sy, c, a);
    }
    /// `px(x, y, c)`
    pub fn px(&mut self, x: f64, y: f64, c: u32) {
        let sx = self.p.cell_x(x, y);
        let sy = self.p.cell_y(x, y);
        self.put(sx, sy, c, 1.0);
    }
    /// `dot(x, y, c, a = 1)`
    pub fn dot(&mut self, x: f64, y: f64, c: u32, a: f64) {
        if a > 0.0 {
            let sx = self.p.cell_x(x, y);
            let sy = self.p.cell_y(x, y);
            self.put(sx, sy, c, a);
        }
    }
    /// `light(x, y, c, k = 1)`
    pub fn light(&mut self, x: f64, y: f64, c: u32, k: f64) {
        let sx = self.p.cell_x(x, y);
        let sy = self.p.cell_y(x, y);
        self.add(sx, sy, c, k);
    }
    /// Run `f` on the clipped painter with what it draws throwing light at strength `k` (see `Painter::glowing`).
    pub fn glowing(&mut self, k: f64, f: impl FnOnce(&mut Clip<'_, 'a>)) {
        let (b, ok) = (self.b, self.ok);
        self.p.glowing(k, |p| f(&mut Clip { p, b, ok }));
    }
    /// `glow(x, y, r, c, k = 0.5)`: the painter's glow, with its box cut to the canvas first, in local pixels.
    pub fn glow(&mut self, x: f64, y: f64, r: f64, c: u32, k: f64) {
        if r < 1.0 || k <= 0.004 {
            return;
        }
        let b = self.b;
        let x0 = js::max(b.x0, (x - r).floor());
        let x1 = js::min(b.x1 - 1.0, (x + r).ceil());
        let y0 = js::max(b.y0, (y - r).floor());
        let y1 = js::min(b.y1 - 1.0, (y + r).ceil());
        let mut py = y0;
        while py <= y1 {
            let dy = (py + 0.5 - y) / r;
            let mut px = x0;
            while px <= x1 {
                let dx = (px + 0.5 - x) / r;
                let d = dx * dx + dy * dy;
                if d < 1.0 {
                    let f = 1.0 - d.sqrt();
                    self.light(px, py, c, f * f * k);
                }
                px += 1.0;
            }
            py += 1.0;
        }
    }
    /// `disc(cx, cy, r, c, a)`: a translucent disc with the clipped blends.
    pub fn disc(&mut self, cx: f64, cy: f64, r: f64, c: impl ColorArg2, a: impl NumArg2) {
        if r < 0.5 {
            return self.blend(cx, cy, c.at(0.0, 0.0), a.at(0.0, 0.0));
        }
        let ok = self.ok;
        self.p.each(cx - r, cy - r, cx + r, cy + r, |p, x, y, sx, sy| {
            let dx = x - cx;
            let dy = y - cy;
            let d2 = dx * dx + dy * dy;
            if d2 > r * r {
                return;
            }
            let d = d2.sqrt() / r;
            let ang = js::atan2(dy, dx);
            let (cc, aa) = (c.at(d, ang), a.at(d, ang));
            if ok.ok(p, sx, sy) {
                p.blend_px(sx, sy, cc, aa);
            }
        });
    }
    /// `shade(x0, y0, x1, y1, fn)` with the clipped writes.
    pub fn shade(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, mut f: impl FnMut(f64, f64, &mut Out) -> u32) {
        let ok = self.ok;
        self.p.each(x0, y0, x1, y1, |p, lx, ly, sx, sy| {
            let mut o = Out { c: 0, a: 1.0, l: 0, k: 0.0 };
            let r = f(lx, ly, &mut o);
            let c = if r != 0 { r } else { o.c };
            if c != 0 && ok.ok(p, sx, sy) {
                p.put(sx, sy, c, o.a);
            }
            if o.k > 0.0 && ok.ok(p, sx, sy) {
                p.add(sx, sy, if o.l != 0 { o.l } else { c }, o.k);
            }
        });
    }
    /// `line(x0, y0, x1, y1, c, a = 1)`
    pub fn line(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, c: impl ColorArg1, a: impl NumArg1) {
        let mut sx = self.p.cell_x(x0, y0);
        let mut sy = self.p.cell_y(x0, y0);
        let ex = self.p.cell_x(x1, y1);
        let ey = self.p.cell_y(x1, y1);
        let dx = (ex - sx).abs();
        let dy = -(ey - sy).abs();
        let stepx = if sx < ex { 1.0 } else { -1.0 };
        let stepy = if sy < ey { 1.0 } else { -1.0 };
        let m = js::max(dx, -dy);
        let n = if m == 0.0 || m.is_nan() { 1.0 } else { m };
        let mut err = dx + dy;
        let mut i = 0.0;
        loop {
            let u = i / n;
            i += 1.0;
            self.put(sx, sy, c.at(u), a.at(u));
            if sx == ex && sy == ey {
                break;
            }
            let e2 = 2.0 * err;
            if e2 >= dy {
                err += dy;
                sx += stepx;
            }
            if e2 <= dx {
                err += dx;
                sy += stepy;
            }
        }
    }
    /// `polyline(pts, c, a = 1)`
    pub fn polyline(&mut self, pts: &[[f64; 2]], c: impl ColorArg1 + Copy, a: impl NumArg1 + Copy) {
        for i in 1..pts.len() {
            self.line(pts[i - 1][0], pts[i - 1][1], pts[i][0], pts[i][1], c, a);
        }
    }
    /// `circle(cx, cy, r, c, a = 1)`
    pub fn circle(&mut self, cx: f64, cy: f64, r: f64, c: impl ColorArg2, a: impl NumArg2) {
        if r < 0.6 {
            return self.dot(cx, cy, c.at(0.0, 0.0), a.at(0.0, 0.0));
        }
        self.shade(cx - r, cy - r, cx + r, cy + r, |x, y, o| {
            let dx = x - cx;
            let dy = y - cy;
            let d2 = dx * dx + dy * dy;
            if d2 > r * r {
                return 0;
            }
            let d = d2.sqrt() / r;
            let ang = js::atan2(dy, dx);
            o.c = c.at(d, ang);
            o.a = a.at(d, ang);
            0
        });
    }
}

/// What a `pass` callback sets: c (color), a (alpha), b (true: blend, false: dither), l / k (light color and
/// amount). Reset to `{ c: 0, a: 1, b: false, l: 0, k: 0 }` for every pixel.
#[derive(Clone, Copy, Debug)]
pub struct PassOut {
    pub c: u32,
    pub a: f64,
    pub b: bool,
    pub l: u32,
    pub k: f64,
}

#[inline]
fn light_px(l: &mut [u32], i: usize, c: u32, k: f64) {
    let d = l[i];
    let ch = |s: u32| -> u32 { js::i32(js::min(255.0, ((d >> s) & 255) as f64 + ((c >> s) & 255) as f64 * k)) as u32 };
    let r = ch(0);
    let g = ch(8);
    let b = ch(16);
    l[i] = 0xff00_0000 | (b << 16) | (g << 8) | r;
}

#[inline]
fn blend_buf(col: &mut [u32], i: usize, c: u32, a: f64) {
    let d = col[i];
    let da = (d >> 24) as f64 / 255.0;
    let oa = a + da * (1.0 - a);
    let k = a / oa;
    let j = 1.0 - k;
    let ch = |s: u32| -> u32 { (js::i32(((c >> s) & 255) as f64 * k + ((d >> s) & 255) as f64 * j) & 255) as u32 };
    let r = ch(0);
    let g = ch(8);
    let b = ch(16);
    col[i] = (((js::i32(oa * 255.0) & 255) as u32) << 24) | (b << 16) | (g << 8) | r;
}

/// A per-pixel shader over the canvas rows y0..y1 (`pass(p, meta, y0, y1, fn)`): fn(x, y, out) with x, y the
/// pixel centers. Falls back to the clipped painter when rotated.
pub fn pass(p: &mut Painter, meta: &Meta, y0: f64, y1: f64, mut f: impl FnMut(f64, f64, &mut PassOut)) {
    p.frame.mark_all();
    let b = box_(meta);
    let y0 = js::max(b.y0, y0.floor());
    let y1 = js::min(b.y1 - 1.0, y1.ceil());
    if y0 > y1 {
        return;
    }
    let fresh = PassOut { c: 0, a: 1.0, b: false, l: 0, k: 0.0 };
    if p.sn != 0.0 {
        let mut q = clip(p, meta);
        let mut y = y0;
        while y <= y1 {
            let mut x = b.x0;
            while x < b.x1 {
                let mut o = fresh;
                f(x + 0.5, y + 0.5, &mut o);
                if o.c != 0 {
                    if o.b {
                        q.blend(x, y, o.c, o.a)
                    } else {
                        q.dot(x, y, o.c, o.a)
                    }
                }
                if o.k > 0.0 {
                    q.light(x, y, if o.l != 0 { o.l } else { o.c }, o.k);
                }
                x += 1.0;
            }
            y += 1.0;
        }
        return;
    }
    let (w, fade, fx, tx) = (p.w, p.fade, p.fx, p.tx);
    let lk = p.light_k * fade;
    let es = p.emit_strength();
    let mut y = y0;
    while y <= y1 {
        let sy = (p.ty + y + 0.5).floor();
        let ry = sy - p.oy;
        if ry < 0.0 || ry >= p.h {
            y += 1.0;
            continue;
        }
        let row = ry * w;
        let by = (js::i32(sy) & 3) << 2;
        let mut sxf = tx + (b.x0 + 0.5) * fx;
        let mut x = b.x0;
        while x < b.x1 {
            let sx = sxf.floor();
            let rx = sx - p.ox;
            if !(rx < 0.0 || rx >= w) {
                let mut o = fresh;
                f(x + 0.5, y + 0.5, &mut o);
                let i = (row + rx) as usize;
                if o.c != 0 {
                    let a = o.a * fade;
                    if o.b {
                        if a > 0.004 {
                            blend_buf(&mut p.frame.color, i, o.c, a);
                            p.frame.emit_blend(i, es, a as f32);
                        }
                    } else if a >= 1.0 || a > BAYER[(by | (js::i32(sx) & 3)) as usize] {
                        p.frame.color[i] = o.c;
                        p.frame.emit_put(i, es);
                    }
                }
                if o.k > 0.0 {
                    let k = o.k * lk;
                    if k > 0.004 {
                        light_px(&mut p.frame.light, i, if o.l != 0 { o.l } else { o.c }, k);
                    }
                }
            }
            x += 1.0;
            sxf += fx;
        }
        y += 1.0;
    }
}

/// One canvas row for `rows()`: c (color, 0 for none), a (alpha, default 1), b (1: blend, 0: dither), l / k
/// (light color and amount), by column i = x - box.x0. JS typed arrays: a and k are Float32Array (store
/// `as f32`), and l is never reset between rows or calls (it keeps whatever was written last).
pub struct RowBuf {
    pub w: usize,
    pub c: Vec<u32>,
    pub a: Vec<f32>,
    pub b: Vec<u8>,
    pub l: Vec<u32>,
    pub k: Vec<f32>,
}

thread_local! {
    static ROW: RefCell<RowBuf> = const { RefCell::new(RowBuf { w: 0, c: Vec::new(), a: Vec::new(), b: Vec::new(), l: Vec::new(), k: Vec::new() }) };
}

/// The fastest whole-sky shader (`rows(p, meta, y0, y1, fn)`): fn(y, R) fills one canvas row at a time (y the
/// row's pixel center).
pub fn rows(p: &mut Painter, meta: &Meta, y0: f64, y1: f64, mut f: impl FnMut(f64, &mut RowBuf)) {
    p.frame.mark_all();
    let b = box_(meta);
    let w = b.w as usize;
    ROW.with(|cell| {
        let mut rb = cell.borrow_mut();
        let r = &mut *rb;
        if r.w != w {
            *r = RowBuf { w, c: vec![0; w], a: vec![0.0; w], b: vec![0; w], l: vec![0; w], k: vec![0.0; w] };
        }
        let y0 = js::max(b.y0, y0.floor());
        let y1 = js::min(b.y1 - 1.0, y1.ceil());
        let rot = p.sn != 0.0;
        let (pw, fade, fx) = (p.w, p.fade, p.fx);
        let lk = p.light_k * fade;
        let es = p.emit_strength();
        let mut y = y0;
        while y <= y1 {
            r.c.fill(0);
            r.k.fill(0.0);
            r.a.fill(1.0);
            r.b.fill(0);
            f(y + 0.5, r);
            if rot {
                let mut q = clip(p, meta);
                for i in 0..w {
                    let x = b.x0 + i as f64;
                    if r.c[i] != 0 {
                        if r.b[i] != 0 {
                            q.blend(x, y, r.c[i], r.a[i] as f64)
                        } else {
                            q.dot(x, y, r.c[i], r.a[i] as f64)
                        }
                    }
                    if r.k[i] > 0.0 {
                        q.light(x, y, if r.l[i] != 0 { r.l[i] } else { r.c[i] }, r.k[i] as f64);
                    }
                }
                y += 1.0;
                continue;
            }
            let sy = (p.ty + y + 0.5).floor();
            let ry = sy - p.oy;
            if ry < 0.0 || ry >= p.h {
                y += 1.0;
                continue;
            }
            let row = ry * pw;
            let by = (js::i32(sy) & 3) << 2;
            let mut sxf = p.tx + (b.x0 + 0.5) * fx;
            for i in 0..w {
                let c = r.c[i];
                let kk = r.k[i];
                if c != 0 || kk > 0.0 {
                    let sx = sxf.floor();
                    let rx = sx - p.ox;
                    if !(rx < 0.0 || rx >= pw) {
                        let j = (row + rx) as usize;
                        if c != 0 {
                            let a = r.a[i] as f64 * fade;
                            if r.b[i] != 0 {
                                if a > 0.004 {
                                    blend_buf(&mut p.frame.color, j, c, a);
                                    p.frame.emit_blend(j, es, a as f32);
                                }
                            } else if a >= 1.0 || a > BAYER[(by | (js::i32(sx) & 3)) as usize] {
                                p.frame.color[j] = c;
                                p.frame.emit_put(j, es);
                            }
                        }
                        if kk > 0.0 {
                            let k = kk as f64 * lk;
                            if k > 0.004 {
                                light_px(&mut p.frame.light, j, if r.l[i] != 0 { r.l[i] } else { c }, k);
                            }
                        }
                    }
                }
                sxf += fx;
            }
            y += 1.0;
        }
    });
}

/// Ordered-dither threshold of a local pixel (0..1): `a > bayer(x, y)` draws it.
#[inline]
pub fn bayer(x: f64, y: f64) -> f64 {
    BAYER[(((js::i32(y.floor()) & 3) << 2) | (js::i32(x.floor()) & 3)) as usize]
}

/// A baked tiling fractal noise (`field()`): w x h cells, values 0..1 (Float32Array in JS).
pub struct Field {
    pub w: usize,
    pub h: usize,
    pub d: Vec<f32>,
}

thread_local! {
    #[allow(clippy::type_complexity)]
    static FIELDS: RefCell<HashMap<(u64, usize, usize, Vec<u32>), Arc<Field>>> = RefCell::new(HashMap::new());
}

/// `field(seed, w = 256, h = 128, cells = [4, 8, 16, 32])` (cached like JS: a pure function of its key).
pub fn field(seed: f64, w: usize, h: usize, cells: &[u32]) -> Arc<Field> {
    let key = (seed.to_bits(), w, h, cells.to_vec());
    if let Some(f) = FIELDS.with(|m| m.borrow().get(&key).cloned()) {
        return f;
    }
    let mut d = vec![0.0f32; w * h];
    let mut amp = 0.5;
    let mut total = 0.0;
    let (wf, hf) = (w as f64, h as f64);
    for &n in cells {
        let n = n as f64;
        let cs = wf / n;
        let rows = js::max(1.0, js::round(hf / cs));
        let at = |a: f64, b: f64| rand!(wrap(a, n), wrap(b, rows), seed, n);
        for y in 0..h {
            for x in 0..w {
                let gx = x as f64 / cs;
                let gy = (y as f64 / hf) * rows;
                let ix = gx.floor();
                let iy = gy.floor();
                let u = gx - ix;
                let v = gy - iy;
                let su = u * u * (3.0 - 2.0 * u);
                let sv = v * v * (3.0 - 2.0 * v);
                let top = at(ix, iy) + (at(ix + 1.0, iy) - at(ix, iy)) * su;
                let bot = at(ix, iy + 1.0) + (at(ix + 1.0, iy + 1.0) - at(ix, iy + 1.0)) * su;
                let i = y * w + x;
                d[i] = (d[i] as f64 + (top + (bot - top) * sv) * amp) as f32;
            }
        }
        total += amp;
        amp *= 0.5;
    }
    for v in d.iter_mut() {
        *v = (*v as f64 / total) as f32;
    }
    let f = Arc::new(Field { w, h, d });
    FIELDS.with(|m| {
        let mut m = m.borrow_mut();
        if m.len() > 32 {
            m.clear();
        }
        m.insert(key, f.clone());
    });
    f
}

/// A field at (u, v) in its own cells, wrapping, smooth between cells.
#[inline]
pub fn sample(f: &Field, u: f64, v: f64) -> f64 {
    let x = u.floor();
    let y = v.floor();
    let fx = u - x;
    let fy = v - y;
    let m = f.w as i32 - 1;
    let n = f.h as i32 - 1;
    let xi = js::i32(x);
    let yi = js::i32(y);
    let x0 = (xi & m) as usize;
    let x1 = (xi.wrapping_add(1) & m) as usize;
    let y0 = (yi & n) as usize * f.w;
    let y1 = (yi.wrapping_add(1) & n) as usize * f.w;
    let dd = &f.d;
    let a = dd[y0 + x0] as f64;
    let b = dd[y0 + x1] as f64;
    let c = dd[y1 + x0] as f64;
    let e = dd[y1 + x1] as f64;
    a + (b - a) * fx + (c - a + (a - b - c + e) * fx) * fy
}

/// Falling particles for a loop of D seconds (`trips(t, D, n, seed, m0, m1, fn)`): fn(u, k, m, i).
pub fn trips(t: f64, d: f64, n: usize, seed: f64, m0: f64, m1: f64, mut f: impl FnMut(f64, f64, f64, usize)) {
    for i in 0..n {
        let m = m0 + (rand!(seed, i, 72) * (m1 - m0 + 1.0)).floor();
        let s = (t / d) * m + rand!(seed, i, 71);
        let k = s.floor();
        f(s - k, k, m, i);
    }
}

/// One path of a `tree()`: its points, width (trunk 1, forks thinner) and fork depth.
#[derive(Clone, Debug)]
pub struct Branch {
    pub pts: Vec<[f64; 2]>,
    pub w: f64,
    pub depth: f64,
}

/// A branching lightning path (`tree(R, x0, y0, x1, y1, jag = 0.3, forks = 0.4, w = 1, depth = 0)`).
#[allow(clippy::too_many_arguments)]
pub fn tree(r: &Rng, x0: f64, y0: f64, x1: f64, y1: f64, jag: f64, forks: f64, w: f64, depth: f64) -> Vec<Branch> {
    let mut out = Vec::new();
    let l = js::hypot(x1 - x0, y1 - y0);
    let mut pts: Vec<[f64; 2]> = vec![[x0, y0], [x1, y1]];
    let mut off = l * jag;
    while (pts.len() as f64) < 2.0 + l / 3.0 {
        let mut nxt = vec![pts[0]];
        for i in 0..pts.len() - 1 {
            let [ax, ay] = pts[i];
            let [bx, by] = pts[i + 1];
            let h = js::hypot(bx - ax, by - ay);
            let ll = if h == 0.0 || h.is_nan() { 1.0 } else { h };
            let o = r.range(-off, off);
            nxt.push([(ax + bx) / 2.0 + (-(by - ay) / ll) * o, (ay + by) / 2.0 + ((bx - ax) / ll) * o]);
            nxt.push([bx, by]);
        }
        pts = nxt;
        off *= 0.52;
    }
    let n = pts.len();
    out.push(Branch { pts: pts.clone(), w, depth });
    if depth < 2.0 {
        let mut i = 2;
        while (i as f64) < n as f64 - 3.0 {
            if r.chance(forks / (1.0 + depth) / js::max(4.0, n as f64 / 6.0)) {
                let [ax, ay] = pts[i];
                let [bx, by] = pts[js::min(n as f64 - 1.0, i as f64 + 3.0) as usize];
                let a = js::atan2(by - ay, bx - ax) + r.sign() * r.range(0.35, 0.95);
                let len = (l - (i as f64 / n as f64) * l) * r.range(0.25, 0.55);
                out.extend(tree(r, ax, ay, ax + js::cos(a) * len, ay + js::sin(a) * len, jag * 1.1, forks, w * 0.55, depth + 1.0));
            }
            i += 1;
        }
    }
    out
}

const CROSS: [[f64; 2]; 4] = [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]];
const DIAG: [[f64; 2]; 4] = [[1.0, 1.0], [1.0, -1.0], [-1.0, 1.0], [-1.0, -1.0]];
/// Core `sparkle(q, x, y, arm, c, tip = c)` drawn through the clipped painter (JS passes `q`), without its glow:
/// callers draw it inside the `glowing` scope of the group it belongs to.
pub fn sparkle_q(q: &mut Clip, x: f64, y: f64, arm: f64, c: u32, tip: u32) {
    let n = js::round(arm);
    if n < 1.0 {
        return;
    }
    let bx = x.floor();
    let by = y.floor();
    let mut d = 1.0;
    while d <= n {
        let cc = if d > n * 0.6 { tip } else { c };
        for [dx, dy] in CROSS {
            q.px(bx + dx * d, by + dy * d, cc);
        }
        d += 1.0;
    }
    if n >= 3.0 {
        for [dx, dy] in DIAG {
            q.px(bx + dx, by + dy, c);
        }
    }
    if n >= 6.0 {
        for [dx, dy] in DIAG {
            q.px(bx + dx * 2.0, by + dy * 2.0, tip);
        }
    }
    q.px(bx, by, WHITE);
}

/// Whole cycles per loop: a sine with c full turns in D seconds, phase ph (`wave(t, D, c, ph = 0)`).
#[inline]
pub fn wave(t: f64, d: f64, c: f64, ph: f64) -> f64 {
    js::sin((TAU * c * t) / d + ph)
}

/// Splash colors: `{ hot, cool, white }` (white only for `crown`).
#[derive(Clone, Copy, Debug)]
pub struct SplashCol {
    pub hot: u32,
    pub cool: u32,
    pub white: u32,
}

/// A raindrop's splash on the floor, age seconds after it lands at (x, z).
pub fn splash(q: &mut Clip, x: f64, z: f64, age: f64, size: f64, c: SplashCol, h: f64) {
    let l = 0.3 + 0.12 * size;
    let u = age / l;
    if u >= 1.0 {
        return;
    }
    if age < 0.07 {
        q.px(x, z - 1.0, c.hot);
        if size > 0.3 {
            q.px(x - 1.0, z - 1.0 - (if age > 0.035 { 1.0 } else { 0.0 }), c.hot);
            q.px(x + 1.0, z - 1.0 - (if age > 0.035 { 1.0 } else { 0.0 }), c.hot);
        }
        if size > 0.65 && age > 0.03 {
            q.px(x - 2.0, z - 2.0, c.cool);
            q.px(x + 2.0, z - 2.0, c.cool);
        }
    }
    let rx = 1.0 + (1.2 + 3.6 * size) * u.sqrt();
    let ry = js::max(0.5, rx * 0.26);
    let n = (rx * 6.5).ceil();
    let mut j = 0.0;
    while j < n {
        let a = (j / n) * TAU;
        let s = js::sin(a);
        j += 1.0;
        if s < -0.25 {
            continue;
        }
        let col = if u < 0.3 && s > 0.0 { c.hot } else { c.cool };
        let al = if u < 0.45 { if s > 0.2 { 1.0 } else { 0.7 } } else { (1.0 - u) * 1.6 * (if s > 0.2 { 1.0 } else { 0.6 }) };
        q.dot(x + js::cos(a) * rx, z + s * ry, col, al);
    }
    let nd = if size > 0.55 { 3 } else { 2 };
    let hh = (h * 1e6).floor();
    for d in 0..nd {
        let vx = (rand!(hh, d, 1) - 0.5) * 2.0 * (25.0 + 35.0 * size);
        let vy = -(55.0 + rand!(hh, d, 2) * 70.0 * (0.5 + size));
        let y = z - 1.0 + vy * age + 475.0 * age * age;
        if y > z - 0.5 || age > 0.34 {
            continue;
        }
        let xx = x + vx * age;
        q.px(xx, y, if age < 0.12 { c.hot } else { c.cool });
        if vy + 950.0 * age < -40.0 {
            q.dot(xx - vx * 0.012, y + 1.0, c.cool, 0.7);
        }
    }
}

/// A crisp splash on a floor line, age seconds after a drop lands at (x, z). Returns false once it's over.
pub fn crown(q: &mut Clip, x: f64, z: f64, age: f64, size: f64, c: SplashCol, h: f64) -> bool {
    let l = 0.22 + 0.14 * size;
    let u = age / l;
    let xr = js::round(x);
    let zr = js::round(z);
    if u >= 1.0 {
        return false;
    }
    if age < 0.1 {
        let up = if age < 0.033 { 1.0 } else if age < 0.067 { 2.0 } else { 2.0 + (if size > 0.5 { 1.0 } else { 0.0 }) };
        q.px(xr, zr - 1.0, if age < 0.05 { c.white } else { c.hot });
        let lim = js::min(up, if size > 0.5 { 3.0 } else { 1.0 });
        let mut d = 1.0;
        while d <= lim {
            let yy = zr - 1.0 - (if d > 1.0 { d - 1.0 } else { 0.0 });
            let col = if d == 1.0 { c.hot } else { c.cool };
            q.px(xr - d, yy, col);
            q.px(xr + d, yy, col);
            d += 1.0;
        }
    }
    if u > 0.15 {
        let w = js::round(1.0 + (1.5 + 3.5 * size) * u.sqrt());
        let gap = if u > 0.55 { js::max(0.0, w - 2.0) } else { -1.0 };
        let mut d = -w;
        while d <= w {
            if d.abs() > gap {
                q.px(xr + d, zr, if d.abs() >= w - 1.0 && u < 0.6 { c.hot } else { c.cool });
            }
            d += 1.0;
        }
    }
    let nd = if size > 0.5 { 2 } else { 1 };
    let hh = (h * 1e6).floor();
    for d in 0..nd {
        let vx = (rand!(hh, d, 1) - 0.5) * 2.0 * (20.0 + 30.0 * size);
        let vy = -(50.0 + rand!(hh, d, 2) * 60.0 * (0.4 + size));
        let y = zr - 1.0 + vy * age + 475.0 * age * age;
        if y < zr - 0.5 && age < 0.3 {
            q.px(x + vx * age, y, if age < 0.1 { c.white } else { c.hot });
        }
    }
    true
}
