//! Drawing into a frame's two buffers, from pixelfx's `src/core/painter.js`: `color` takes opaque
//! pixels (faded with ordered dither) and truly translucent ones (`blend_px`), `light` additive
//! glow. Effects draw around their own origin; the painter places them. Mirroring and rotation are
//! not ported.

use super::math::int32;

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

/// `w` x `h` pixels: `color` and additive `light`, see `composite`.
pub(crate) struct Frame {
    pub(crate) w: i32,
    pub(crate) h: i32,
    pub(crate) color: Vec<u32>,
    pub(crate) light: Vec<u32>,
}

impl Frame {
    pub(crate) fn new(w: i32, h: i32) -> Self {
        let n = (w * h) as usize;
        Self { w, h, color: vec![0; n], light: vec![0; n] }
    }

    pub(crate) fn clear(&mut self) {
        self.color.fill(0);
        self.light.fill(0);
    }

    /// Color, then light added on top, into transparent RGBA bytes (`w * h * 4`): over nothing,
    /// light becomes color with its brightest channel as alpha, which reads as additive over dark
    /// backgrounds.
    pub(crate) fn composite(&self, out: &mut [u8]) {
        for ((&c, &l), px) in self.color.iter().zip(&self.light).zip(out.chunks_exact_mut(4)) {
            if c == 0 && l & 0xff_ffff == 0 {
                px.fill(0);
                continue;
            }
            let (mut r, mut g, mut b) = ((c & 255) as f64, (c >> 8 & 255) as f64, (c >> 16 & 255) as f64);
            let mut a = (c >> 24) as f64;
            if l & 0xff_ffff != 0 {
                let (lr, lg, lb) = ((l & 255) as f64, (l >> 8 & 255) as f64, (l >> 16 & 255) as f64);
                if a < 255.0 {
                    let pa = a / 255.0;
                    let na = pa.max(lr.max(lg).max(lb) / 255.0).min(1.0);
                    r = ((r * pa + lr) / na).min(255.0);
                    g = ((g * pa + lg) / na).min(255.0);
                    b = ((b * pa + lb) / na).min(255.0);
                    a = na * 255.0;
                } else {
                    r = (r + lr).min(255.0);
                    g = (g + lg).min(255.0);
                    b = (b + lb).min(255.0);
                }
            }
            // As a Uint8ClampedArray stores them: rounded to nearest, ties to even.
            px.copy_from_slice(&[r, g, b, a].map(|v| v.round_ties_even() as u8));
        }
    }
}

/// What a `shade` function sets for its pixel: color and alpha, light color (`c` if 0) and amount.
pub(crate) struct Out {
    pub(crate) c: u32,
    pub(crate) a: f64,
    pub(crate) l: u32,
    pub(crate) k: f64,
}

pub(crate) struct Painter<'a> {
    frame: &'a mut Frame,
    /// The effect's origin in the frame.
    tx: f64,
    ty: f64,
    /// Strength of the light drawn.
    pub(crate) light_k: f64,
}

impl<'a> Painter<'a> {
    /// Draws into `frame` with the effect's origin at (`x`, `y`).
    pub(crate) fn new(frame: &'a mut Frame, x: f64, y: f64) -> Self {
        Self { frame, tx: x, ty: y, light_k: 1.0 }
    }

    /// The frame pixel of the local pixel cell holding (`x`, `y`).
    fn cell(&self, x: f64, y: f64) -> (i32, i32) {
        ((self.tx + (x.floor() + 0.5)).floor() as i32, (self.ty + (y.floor() + 0.5)).floor() as i32)
    }

    fn index(&self, sx: i32, sy: i32) -> Option<usize> {
        (sx >= 0 && sy >= 0 && sx < self.frame.w && sy < self.frame.h).then(|| (sy * self.frame.w + sx) as usize)
    }

    /// Opaque pixel at frame pixel (`sx`, `sy`), dithered out below alpha 1. Color 0 draws nothing.
    pub(crate) fn put(&mut self, sx: i32, sy: i32, c: u32, a: f64) {
        if c == 0 || a < 1.0 && a <= BAYER[(((sy & 3) << 2) | (sx & 3)) as usize] {
            return;
        }
        if let Some(i) = self.index(sx, sy) {
            self.frame.color[i] = c;
        }
    }

    /// Adds `k` of light `c` to frame pixel (`sx`, `sy`).
    pub(crate) fn add(&mut self, sx: i32, sy: i32, c: u32, k: f64) {
        let k = k * self.light_k;
        if k <= 0.004 {
            return;
        }
        let Some(i) = self.index(sx, sy) else { return };
        let d = self.frame.light[i];
        let ch = |s: u32| ((((d >> s) & 255) as f64 + ((c >> s) & 255) as f64 * k).min(255.0)) as u32;
        self.frame.light[i] = 0xff00_0000 | ch(16) << 16 | ch(8) << 8 | ch(0);
    }

    /// Blends `c` over frame pixel (`sx`, `sy`) at alpha `a`, keeping the result's own alpha: soft
    /// smoke and dust.
    pub(crate) fn blend_px(&mut self, sx: i32, sy: i32, c: u32, a: f64) {
        if c == 0 || a <= 0.004 {
            return;
        }
        let Some(i) = self.index(sx, sy) else { return };
        let d = self.frame.color[i];
        let da = (d >> 24) as f64 / 255.0;
        let oa = a + da * (1.0 - a);
        let k = a / oa;
        let ch = |s: u32| int32(((c >> s) & 255) as f64 * k + ((d >> s) & 255) as f64 * (1.0 - k)) as u32 & 255;
        self.frame.color[i] = (int32(oa * 255.0) as u32 & 255) << 24 | ch(16) << 16 | ch(8) << 8 | ch(0);
    }

    pub(crate) fn blend(&mut self, x: f64, y: f64, c: u32, a: f64) {
        let (sx, sy) = self.cell(x, y);
        self.blend_px(sx, sy, c, a);
    }

    /// One opaque pixel.
    pub(crate) fn px(&mut self, x: f64, y: f64, c: u32) {
        let (sx, sy) = self.cell(x, y);
        self.put(sx, sy, c, 1.0);
    }

    /// One pixel at alpha `a`, dithered.
    pub(crate) fn dot(&mut self, x: f64, y: f64, c: u32, a: f64) {
        if a > 0.0 {
            let (sx, sy) = self.cell(x, y);
            self.put(sx, sy, c, a);
        }
    }

    /// Calls `f(painter, lx, ly, sx, sy)` for every frame pixel whose center falls in the local box,
    /// with that center in local space. The basis of the filled shapes.
    pub(crate) fn each(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, mut f: impl FnMut(&mut Self, f64, f64, i32, i32)) {
        let sx0 = ((self.tx + x0).floor() as i32).max(0);
        let sx1 = ((self.tx + x1).ceil() as i32).min(self.frame.w - 1);
        let sy0 = ((self.ty + y0).floor() as i32).max(0);
        let sy1 = ((self.ty + y1).ceil() as i32).min(self.frame.h - 1);
        for sy in sy0..=sy1 {
            for sx in sx0..=sx1 {
                let (lx, ly) = (sx as f64 + 0.5 - self.tx, sy as f64 + 0.5 - self.ty);
                f(self, lx, ly, sx, sy);
            }
        }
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
        self.each(cx - r, cy - r, cx + r, cy + r, |p, x, y, sx, sy| {
            let (dx, dy) = (x - cx, y - cy);
            if dx * dx + dy * dy <= r * r {
                p.blend_px(sx, sy, c, a);
            }
        });
    }

    /// 1 px line.
    pub(crate) fn line(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, c: u32) {
        let (mut sx, mut sy) = self.cell(x0, y0);
        let (ex, ey) = self.cell(x1, y1);
        let (dx, dy) = ((ex - sx).abs(), -(ey - sy).abs());
        let (stepx, stepy) = (if sx < ex { 1 } else { -1 }, if sy < ey { 1 } else { -1 });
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
        self.shade(cx - r, cy - r, cx + r, cy + r, |x, y, _| {
            let (dx, dy) = (x - cx, y - cy);
            if dx * dx + dy * dy > r * r { 0 } else { c }
        });
    }

    /// Ring from radius `r - w` to `r`, at alpha `a`.
    pub(crate) fn ring(&mut self, cx: f64, cy: f64, r: f64, w: f64, c: u32, a: f64) {
        let r0 = (r - w).max(0.0);
        self.shade(cx - r, cy - r, cx + r, cy + r, |x, y, o| {
            let (dx, dy) = (x - cx, y - cy);
            let d2 = dx * dx + dy * dy;
            if d2 > r * r || d2 < r0 * r0 {
                return 0;
            }
            o.a = a;
            c
        });
    }

    /// Radial glow into the light buffer: `k` at the center, falling to 0 at radius `r`.
    pub(crate) fn glow(&mut self, x: f64, y: f64, r: f64, c: u32, k: f64) {
        if r < 1.0 || k <= 0.004 {
            return;
        }
        let (cx, cy) = (self.tx + x, self.ty + y);
        for sy in (cy - r).floor() as i32..=(cy + r).ceil() as i32 {
            let dy = (sy as f64 + 0.5 - cy) / r;
            for sx in (cx - r).floor() as i32..=(cx + r).ceil() as i32 {
                let dx = (sx as f64 + 0.5 - cx) / r;
                let d = dx * dx + dy * dy;
                if d < 1.0 {
                    let f = 1.0 - d.sqrt();
                    self.add(sx, sy, c, f * f * k);
                }
            }
        }
    }
}
