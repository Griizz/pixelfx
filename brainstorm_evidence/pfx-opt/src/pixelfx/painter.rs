//! Drawing into a frame's two buffers, from pixelfx's `src/core/painter.js`: `color` takes opaque
//! pixels (faded with ordered dither) and truly translucent ones (`blend_px`), `light` additive
//! glow. Effects draw around their own origin; the painter places them. Mirroring and rotation are
//! not ported.
//!
//! Filled shapes walk each row from the shape's left edge to its right edge instead of testing
//! every pixel of the bounding box, and the frame remembers the box it was drawn in, so that
//! clearing and compositing touch only that.

use rayon::prelude::*;

/// A pixel at alpha `a` is drawn when `a` is above its cell's threshold in this 4x4 Bayer matrix.
const BAYER: [f64; 16] = {
    let order = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
    let mut t = [0.0; 16];
    let mut i = 0;
    while i < 16 {
        t[i] = (order[i] as f64 + 0.5) / 16.0;
        i += 1;
    }
    t
};

/// Light weaker than this adds nothing.
const FAINT: f64 = 0.004;

/// A box of pixels, both corners inside; empty when a far corner is before its near one.
#[derive(Clone, Copy)]
struct Rect {
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
}

const EMPTY: Rect = Rect { x0: i32::MAX, y0: i32::MAX, x1: i32::MIN, y1: i32::MIN };

impl Rect {
    fn is_empty(&self) -> bool {
        self.x1 < self.x0 || self.y1 < self.y0
    }

    fn grow(&mut self, o: Rect) {
        if !o.is_empty() {
            *self = Rect { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) };
        }
    }
}

/// `w` x `h` pixels: `color` and additive `light`, see `composite`.
pub(crate) struct Frame {
    pub(crate) w: i32,
    pub(crate) h: i32,
    pub(crate) color: Vec<u32>,
    pub(crate) light: Vec<u32>,
    /// Everything drawn since `clear` lies in here.
    dirty: Rect,
    /// What the last `composite` wrote lies in here.
    shown: Rect,
}

impl Frame {
    pub(crate) fn new(w: i32, h: i32) -> Self {
        let n = (w * h) as usize;
        Self { w, h, color: vec![0; n], light: vec![0; n], dirty: EMPTY, shown: EMPTY }
    }

    pub(crate) fn clear(&mut self) {
        let d = self.dirty;
        if !d.is_empty() {
            for y in d.y0..=d.y1 {
                let (a, b) = ((y * self.w + d.x0) as usize, (y * self.w + d.x1) as usize);
                self.color[a..=b].fill(0);
                self.light[a..=b].fill(0);
            }
        }
        self.dirty = EMPTY;
    }

    /// The frame cut into `n` bands of rows, top to bottom, each to be painted on its own thread:
    /// every effect is painted into every band in the same order, so the picture is the same as
    /// from one thread. Give them back with `done`.
    pub(crate) fn strips(&mut self, n: usize) -> Vec<Strip<'_>> {
        let rows = (self.h as usize).div_ceil(n.max(1)).max(1);
        let w = self.w;
        self.color
            .chunks_mut(rows * w as usize)
            .zip(self.light.chunks_mut(rows * w as usize))
            .enumerate()
            .map(|(i, (color, light))| {
                let top = (i * rows) as i32;
                Strip { w, top, bottom: top + (color.len() / w as usize) as i32 - 1, color, light, dirty: EMPTY }
            })
            .collect()
    }

    /// Notes what was drawn in the bands of `strips`: their `Strip::drawn`.
    pub(crate) fn done(&mut self, drawn: impl IntoIterator<Item = Drawn>) {
        for d in drawn {
            self.dirty.grow(d.0);
        }
    }

    /// Color, then light added on top, into transparent RGBA bytes (`w * h * 4`): over nothing,
    /// light becomes color with its brightest channel as alpha, which reads as additive over dark
    /// backgrounds. `out` must be the buffer the last call wrote, or all zero.
    pub(crate) fn composite(&mut self, out: &mut [u8]) {
        let mut area = self.dirty;
        area.grow(self.shown);
        self.shown = self.dirty;
        if area.is_empty() {
            return;
        }
        // Rows are independent: a band of them per thread.
        let (w, x0, x1) = (self.w as usize, area.x0 as usize, area.x1 as usize);
        let rows = area.y0 as usize * w..(area.y1 as usize + 1) * w;
        let (color, light) = (&self.color[rows.clone()], &self.light[rows.clone()]);
        out[rows.start * 4..rows.end * 4].par_chunks_mut(w * 4).with_min_len(8).enumerate().for_each(|(y, out)| {
            let (a, b) = (y * w + x0, y * w + x1);
            let (color, light, out) = (&color[a..=b], &light[a..=b], &mut out[x0 * 4..(x1 + 1) * 4]);
            for ((&c, &l), px) in color.iter().zip(light).zip(out.chunks_exact_mut(4)) {
                let l = l & 0xff_ffff;
                if l == 0 {
                    // Its bytes in memory are already red, green, blue, alpha.
                    px.copy_from_slice(&c.to_le_bytes());
                } else if c >> 24 == 255 {
                    let ch = |s: u32| ((c >> s & 255) + (l >> s & 255)).min(255);
                    px.copy_from_slice(&(0xff00_0000 | ch(16) << 16 | ch(8) << 8 | ch(0)).to_le_bytes());
                } else {
                    let (mut r, mut g, mut b) = ((c & 255) as f64, (c >> 8 & 255) as f64, (c >> 16 & 255) as f64);
                    let (lr, lg, lb) = ((l & 255) as f64, (l >> 8 & 255) as f64, (l >> 16 & 255) as f64);
                    let pa = (c >> 24) as f64 / 255.0;
                    let na = pa.max(lr.max(lg).max(lb) / 255.0).min(1.0);
                    r = ((r * pa + lr) / na).min(255.0);
                    g = ((g * pa + lg) / na).min(255.0);
                    b = ((b * pa + lb) / na).min(255.0);
                    // As a Uint8ClampedArray stores them: rounded to nearest, ties to even.
                    px.copy_from_slice(&[r, g, b, na * 255.0].map(|v| v.round_ties_even() as u8));
                }
            }
        });
    }
}

/// The box a band was drawn in.
pub(crate) struct Drawn(Rect);

/// Rows `top..=bottom` of a frame, see `Frame::strips`.
pub(crate) struct Strip<'a> {
    w: i32,
    top: i32,
    bottom: i32,
    color: &'a mut [u32],
    light: &'a mut [u32],
    dirty: Rect,
}

impl Strip<'_> {
    pub(crate) fn drawn(&self) -> Drawn {
        Drawn(self.dirty)
    }

    /// Whether any of the rows `y0..=y1` are in it.
    pub(crate) fn reaches(&self, y0: f64, y1: f64) -> bool {
        y1 >= self.top as f64 && y0 <= (self.bottom + 1) as f64
    }

    /// Where row `sy` starts in its buffers.
    fn row(&self, sy: i32) -> usize {
        ((sy - self.top) * self.w) as usize
    }

    /// Notes that the box (`x0`, `y0`)..=(`x1`, `y1`), already inside it, is drawn in.
    fn mark(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        self.dirty.grow(Rect { x0, y0, x1, y1 });
    }
}

/// What a `shade` function sets for its pixel: color and alpha, light color (`c` if 0) and amount.
pub(crate) struct Out {
    pub(crate) c: u32,
    pub(crate) a: f64,
    pub(crate) l: u32,
    pub(crate) k: f64,
}

/// `c` blended over `d` at alpha `a`, keeping the result's own alpha.
#[inline]
fn over(d: u32, c: u32, a: f64) -> u32 {
    if d == 0 {
        // Over nothing: the color itself at its alpha (below, `k` would be exactly 1).
        return ((a * 255.0) as u32 & 255) << 24 | c & 0xff_ffff;
    }
    let da = (d >> 24) as f64 / 255.0;
    let oa = a + da * (1.0 - a);
    let k = a / oa;
    // Channels stay within 0..256, where cutting the fraction off is JavaScript's `| 0`.
    let ch = |s: u32| (((c >> s) & 255) as f64 * k + ((d >> s) & 255) as f64 * (1.0 - k)) as u32 & 255;
    ((oa * 255.0) as u32 & 255) << 24 | ch(16) << 16 | ch(8) << 8 | ch(0)
}

/// Light `d` with `k` of the channels (`r`, `g`, `b`) added.
#[inline]
fn lit(d: u32, (r, g, b): (f64, f64, f64), k: f64) -> u32 {
    let ch = |s: u32, c: f64| (((d >> s) & 255) as f64 + c * k).min(255.0) as u32;
    0xff00_0000 | ch(16, b) << 16 | ch(8, g) << 8 | ch(0, r)
}

fn channels(c: u32) -> (f64, f64, f64) {
    ((c & 255) as f64, (c >> 8 & 255) as f64, (c >> 16 & 255) as f64)
}

pub(crate) struct Painter<'a, 's> {
    frame: &'a mut Strip<'s>,
    /// The effect's origin in the frame.
    tx: f64,
    ty: f64,
    /// Strength of the light drawn.
    pub(crate) light_k: f64,
}

impl<'a, 's> Painter<'a, 's> {
    /// Draws into `frame` with the effect's origin at (`x`, `y`) in the whole frame.
    pub(crate) fn new(frame: &'a mut Strip<'s>, x: f64, y: f64) -> Self {
        Self { frame, tx: x, ty: y, light_k: 1.0 }
    }

    /// The frame pixel of the local pixel cell holding (`x`, `y`).
    fn cell(&self, x: f64, y: f64) -> (i32, i32) {
        ((self.tx + (x.floor() + 0.5)).floor() as i32, (self.ty + (y.floor() + 0.5)).floor() as i32)
    }

    fn index(&self, sx: i32, sy: i32) -> Option<usize> {
        (sx >= 0 && sy >= self.frame.top && sx < self.frame.w && sy <= self.frame.bottom).then(|| self.frame.row(sy) + sx as usize)
    }

    /// The frame pixels of the local box, cut to the frame: columns, then rows, both ends inside.
    fn bounds(&self, x0: f64, y0: f64, x1: f64, y1: f64) -> (i32, i32, i32, i32) {
        (
            ((self.tx + x0).floor() as i32).max(0),
            ((self.tx + x1).ceil() as i32).min(self.frame.w - 1),
            ((self.ty + y0).floor() as i32).max(self.frame.top),
            ((self.ty + y1).ceil() as i32).min(self.frame.bottom),
        )
    }

    /// The pixels of row `sy` between `lo` and `hi` whose centers lie within `r` of the local
    /// point (`cx`, `cy`), exactly those `inside` holds for, which must be true on one stretch
    /// around `cx` only.
    fn span(&self, cx: f64, half: f64, lo: i32, hi: i32, inside: impl Fn(i32) -> bool) -> Option<(i32, i32)> {
        let mid = self.tx + cx - 0.5;
        let (mut a, mut b) = (((mid - half).floor() as i32).max(lo), ((mid + half).ceil() as i32).min(hi));
        while a <= b && !inside(a) {
            a += 1;
        }
        while a <= b && !inside(b) {
            b -= 1;
        }
        if a > b {
            return None;
        }
        while a > lo && inside(a - 1) {
            a -= 1;
        }
        while b < hi && inside(b + 1) {
            b += 1;
        }
        Some((a, b))
    }

    /// Calls `f(row start index, first column, last column)` for every row of the disc of radius
    /// `r` round the local point (`cx`, `cy`), with the columns whose pixel centers are in it.
    fn disc_rows(&mut self, cx: f64, cy: f64, r: f64, mut f: impl FnMut(&mut Strip, usize, i32, i32)) {
        let (sx0, sx1, sy0, sy1) = self.bounds(cx - r, cy - r, cx + r, cy + r);
        if sx0 > sx1 || sy0 > sy1 {
            return;
        }
        let r2 = r * r;
        for sy in sy0..=sy1 {
            let dy = sy as f64 + 0.5 - self.ty - cy;
            let dy2 = dy * dy;
            if dy2 > r2 {
                continue;
            }
            let tx = self.tx;
            let inside = |sx: i32| {
                let dx = sx as f64 + 0.5 - tx - cx;
                dx * dx + dy2 <= r2
            };
            if let Some((a, b)) = self.span(cx, (r2 - dy2).sqrt(), sx0, sx1, inside) {
                f(self.frame, self.frame.row(sy), a, b);
            }
        }
        self.frame.mark(sx0, sy0, sx1, sy1);
    }

    /// Opaque pixel at frame pixel (`sx`, `sy`), dithered out below alpha 1. Color 0 draws nothing.
    /// Outside `each`, mark the frame.
    pub(crate) fn put(&mut self, sx: i32, sy: i32, c: u32, a: f64) {
        if c == 0 || a < 1.0 && a <= BAYER[(((sy & 3) << 2) | (sx & 3)) as usize] {
            return;
        }
        if let Some(i) = self.index(sx, sy) {
            self.frame.color[i] = c;
        }
    }

    /// Adds `k` of light `c` to frame pixel (`sx`, `sy`). Outside `each`, mark the frame.
    pub(crate) fn add(&mut self, sx: i32, sy: i32, c: u32, k: f64) {
        let k = k * self.light_k;
        if k <= FAINT {
            return;
        }
        let Some(i) = self.index(sx, sy) else { return };
        self.frame.light[i] = lit(self.frame.light[i], channels(c), k);
    }

    /// Blends `c` over frame pixel (`sx`, `sy`) at alpha `a`, keeping the result's own alpha: soft
    /// smoke and dust. Outside `each`, mark the frame.
    pub(crate) fn blend_px(&mut self, sx: i32, sy: i32, c: u32, a: f64) {
        if c == 0 || a <= FAINT {
            return;
        }
        let Some(i) = self.index(sx, sy) else { return };
        self.frame.color[i] = over(self.frame.color[i], c, a);
    }

    /// Notes that the local box will be drawn in with `put`, `add` and `blend_px`.
    pub(crate) fn mark_box(&mut self, x0: f64, y0: f64, x1: f64, y1: f64) {
        let (sx0, sx1, sy0, sy1) = self.bounds(x0, y0, x1, y1);
        if sx0 <= sx1 && sy0 <= sy1 {
            self.frame.mark(sx0, sy0, sx1, sy1);
        }
    }

    fn mark_px(&mut self, sx: i32, sy: i32) {
        if self.index(sx, sy).is_some() {
            self.frame.mark(sx, sy, sx, sy);
        }
    }

    pub(crate) fn blend(&mut self, x: f64, y: f64, c: u32, a: f64) {
        let (sx, sy) = self.cell(x, y);
        self.blend_px(sx, sy, c, a);
        self.mark_px(sx, sy);
    }

    /// One opaque pixel.
    pub(crate) fn px(&mut self, x: f64, y: f64, c: u32) {
        let (sx, sy) = self.cell(x, y);
        self.put(sx, sy, c, 1.0);
        self.mark_px(sx, sy);
    }

    /// One pixel at alpha `a`, dithered.
    pub(crate) fn dot(&mut self, x: f64, y: f64, c: u32, a: f64) {
        if a > 0.0 {
            let (sx, sy) = self.cell(x, y);
            self.put(sx, sy, c, a);
            self.mark_px(sx, sy);
        }
    }

    /// Calls `f(painter, lx, ly, sx, sy)` for every frame pixel whose center falls in the local box,
    /// with that center in local space. For shapes with no faster way.
    pub(crate) fn each(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, mut f: impl FnMut(&mut Self, f64, f64, i32, i32)) {
        let (sx0, sx1, sy0, sy1) = self.bounds(x0, y0, x1, y1);
        if sx0 > sx1 || sy0 > sy1 {
            return;
        }
        for sy in sy0..=sy1 {
            for sx in sx0..=sx1 {
                let (lx, ly) = (sx as f64 + 0.5 - self.tx, sy as f64 + 0.5 - self.ty);
                f(self, lx, ly, sx, sy);
            }
        }
        self.frame.mark(sx0, sy0, sx1, sy1);
    }

    /// As `each` over the box round the disc of radius `r` at the origin, but only the pixels whose
    /// centers are within `r` of it.
    pub(crate) fn each_in(&mut self, r: f64, mut f: impl FnMut(&mut Self, f64, f64, i32, i32)) {
        let (sx0, sx1, sy0, sy1) = self.bounds(-r, -r, r, r);
        if sx0 > sx1 || sy0 > sy1 {
            return;
        }
        let r2 = r * r;
        for sy in sy0..=sy1 {
            let ly = sy as f64 + 0.5 - self.ty;
            if ly * ly > r2 {
                continue;
            }
            let tx = self.tx;
            let inside = |sx: i32| {
                let lx = sx as f64 + 0.5 - tx;
                lx * lx + ly * ly <= r2
            };
            let Some((a, b)) = self.span(0.0, (r2 - ly * ly).sqrt(), sx0, sx1, inside) else { continue };
            for sx in a..=b {
                f(self, sx as f64 + 0.5 - self.tx, ly, sx, sy);
            }
        }
        self.frame.mark(sx0, sy0, sx1, sy1);
    }

    /// The frame pixels whose centers are within `r` of the origin, on or off the frame, row by row:
    /// (`sx`, `sy`) and the center in local space.
    pub(crate) fn within(&self, r: f64) -> Vec<(i32, i32, f64, f64)> {
        let mut out = Vec::new();
        for sy in (self.ty - r).floor() as i32..=(self.ty + r).ceil() as i32 {
            let ly = sy as f64 + 0.5 - self.ty;
            for sx in (self.tx - r).floor() as i32..=(self.tx + r).ceil() as i32 {
                let lx = sx as f64 + 0.5 - self.tx;
                if lx * lx + ly * ly <= r * r {
                    out.push((sx, sy, lx, ly));
                }
            }
        }
        out
    }

    /// The first and last row of the band being painted.
    pub(crate) fn rows(&self) -> (i32, i32) {
        (self.frame.top, self.frame.bottom)
    }

    /// A pixel shader over a local box: `f(x, y, out)` returns a color or sets `out`; 0 and nothing
    /// set leave the pixel alone.
    pub(crate) fn shade(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, mut f: impl FnMut(f64, f64, &mut Out) -> u32) {
        self.each(x0, y0, x1, y1, |p, lx, ly, sx, sy| {
            let mut o = Out { c: 0, a: 1.0, l: 0, k: 0.0 };
            let c = match f(lx, ly, &mut o) {
                0 => o.c,
                c => c,
            };
            if c != 0 {
                p.put(sx, sy, c, o.a);
            }
            if o.k > 0.0 {
                p.add(sx, sy, if o.l != 0 { o.l } else { c }, o.k);
            }
        });
    }

    /// A translucent disc: puffs of smoke and dust.
    pub(crate) fn disc(&mut self, cx: f64, cy: f64, r: f64, c: u32, a: f64) {
        if r < 0.5 {
            return self.blend(cx, cy, c, a);
        }
        if c == 0 || a <= FAINT {
            return;
        }
        // Smoke lies on few different colors: remember what each blends to. A slot holds the
        // color under and the result; all start as "over nothing".
        let mut seen = [(0u32, over(0, c, a)); 64];
        self.disc_rows(cx, cy, r, |frame, row, x0, x1| {
            for d in &mut frame.color[row + x0 as usize..=row + x1 as usize] {
                let slot = &mut seen[(d.wrapping_mul(0x9e37_79b1) >> 26) as usize];
                if slot.0 != *d {
                    *slot = (*d, over(*d, c, a));
                }
                *d = slot.1;
            }
        });
    }

    /// 1 px line.
    pub(crate) fn line(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, c: u32) {
        let (mut sx, mut sy) = self.cell(x0, y0);
        let (ex, ey) = self.cell(x1, y1);
        let (dx, dy) = ((ex - sx).abs(), -(ey - sy).abs());
        let (stepx, stepy) = (if sx < ex { 1 } else { -1 }, if sy < ey { 1 } else { -1 });
        let (w, top, bottom) = (self.frame.w - 1, self.frame.top, self.frame.bottom);
        let (bx0, bx1, by0, by1) = (sx.min(ex).max(0), sx.max(ex).min(w), sy.min(ey).max(top), sy.max(ey).min(bottom));
        if bx0 <= bx1 && by0 <= by1 {
            self.frame.mark(bx0, by0, bx1, by1);
        }
        let mut err = dx + dy;
        loop {
            self.put(sx, sy, c, 1.0);
            if sx == ex && sy == ey {
                break;
            }
            let e2 = 2 * err;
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

    /// Filled disc.
    pub(crate) fn circle(&mut self, cx: f64, cy: f64, r: f64, c: u32) {
        if r < 0.6 {
            return self.dot(cx, cy, c, 1.0);
        }
        if c == 0 {
            return;
        }
        self.disc_rows(cx, cy, r, |frame, row, x0, x1| frame.color[row + x0 as usize..=row + x1 as usize].fill(c));
    }

    /// Ring from radius `r - w` to `r`, at alpha `a`.
    pub(crate) fn ring(&mut self, cx: f64, cy: f64, r: f64, w: f64, c: u32, a: f64) {
        if c == 0 {
            return;
        }
        let r0 = (r - w).max(0.0);
        let (r02, tx, ty) = (r0 * r0, self.tx, self.ty);
        let width = self.frame.w as usize;
        self.disc_rows(cx, cy, r, |frame, row, x0, x1| {
            let sy = (row / width) as i32 + frame.top;
            let dy = sy as f64 + 0.5 - ty - cy;
            for sx in x0..=x1 {
                let dx = sx as f64 + 0.5 - tx - cx;
                if dx * dx + dy * dy < r02 || a < 1.0 && a <= BAYER[(((sy & 3) << 2) | (sx & 3)) as usize] {
                    continue;
                }
                frame.color[row + sx as usize] = c;
            }
        });
    }

    /// Radial glow into the light buffer: `k` at the center, falling to 0 at radius `r`.
    pub(crate) fn glow(&mut self, x: f64, y: f64, r: f64, c: u32, k: f64) {
        if r < 1.0 || k <= FAINT {
            return;
        }
        let (cx, cy) = (self.tx + x, self.ty + y);
        let (w, top, bottom) = (self.frame.w, self.frame.top, self.frame.bottom);
        let (sx0, sx1) = (((cx - r).floor() as i32).max(0), ((cx + r).ceil() as i32).min(w - 1));
        let (sy0, sy1) = (((cy - r).floor() as i32).max(top), ((cy + r).ceil() as i32).min(bottom));
        if sx0 > sx1 || sy0 > sy1 {
            return;
        }
        let (rgb, light_k) = (channels(c), self.light_k);
        // The share of `k` a pixel takes, if it is enough to add anything.
        let strength = |sx: i32, dy: f64| {
            let dx = (sx as f64 + 0.5 - cx) / r;
            let d = dx * dx + dy * dy;
            if d >= 1.0 {
                return None;
            }
            let f = 1.0 - d.sqrt();
            let s = f * f * k * light_k;
            (s > FAINT).then_some(s)
        };
        // Beyond this share of the radius the light is too faint to add.
        let reach = 1.0 - (FAINT / (k * light_k)).sqrt().min(1.0);
        for sy in sy0..=sy1 {
            let dy = (sy as f64 + 0.5 - cy) / r;
            let left = reach * reach - dy * dy;
            if left < -1e-9 {
                continue;
            }
            let half = left.max(0.0).sqrt() * r + 1.0;
            let Some((a, b)) = self.span(x, half, sx0, sx1, |sx| strength(sx, dy).is_some()) else { continue };
            let row = self.frame.row(sy);
            for (sx, d) in (a..=b).zip(&mut self.frame.light[row + a as usize..=row + b as usize]) {
                if let Some(s) = strength(sx, dy) {
                    *d = lit(*d, rgb, s);
                }
            }
        }
        self.frame.mark(sx0, sy0, sx1, sy1);
    }
}
