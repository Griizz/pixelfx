//! The painter (port of `painter.js`): draws into a frame's two buffers, `color` (opaque pixels, faded with
//! ordered dither, never blended) and `light` (additive glow). Effects draw in local coordinates around their
//! origin; the painter places, mirrors and rotates them.
//!
//! JS "number or function" arguments are traits here: a plain `u32` / `f64` or a closure
//! (`ColorArg1`/`NumArg1` take one coordinate, `ColorArg2`/`NumArg2` two). JS default arguments must be
//! passed explicitly (`p.dot(x, y, c, 1.0)`).

use super::color::hex;
use super::font::{font, raster_text, text_width};
use super::fx::Frame;
use super::js;
use super::math::clamp01;

// 4x4 ordered (Bayer) thresholds: a pixel at alpha a is drawn when a is above its cell's threshold.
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

/// A color that may be a function of one coordinate (`line`'s u).
pub trait ColorArg1 {
    fn at(&self, u: f64) -> u32;
    /// The color when it is the same everywhere (not a function).
    fn constant(&self) -> Option<u32>;
}
impl ColorArg1 for u32 {
    #[inline]
    fn at(&self, _: f64) -> u32 {
        *self
    }
    #[inline]
    fn constant(&self) -> Option<u32> {
        Some(*self)
    }
}
impl<F: Fn(f64) -> u32> ColorArg1 for F {
    #[inline]
    fn at(&self, u: f64) -> u32 {
        self(u)
    }
    #[inline]
    fn constant(&self) -> Option<u32> {
        None
    }
}
/// A number (alpha, width) that may be a function of one coordinate.
pub trait NumArg1 {
    fn at(&self, u: f64) -> f64;
    fn is_fn(&self) -> bool;
    /// The number when it is the same everywhere (not a function).
    fn constant(&self) -> Option<f64>;
}
impl NumArg1 for f64 {
    #[inline]
    fn at(&self, _: f64) -> f64 {
        *self
    }
    fn is_fn(&self) -> bool {
        false
    }
    #[inline]
    fn constant(&self) -> Option<f64> {
        Some(*self)
    }
}
impl<F: Fn(f64) -> f64> NumArg1 for F {
    #[inline]
    fn at(&self, u: f64) -> f64 {
        self(u)
    }
    fn is_fn(&self) -> bool {
        true
    }
    #[inline]
    fn constant(&self) -> Option<f64> {
        None
    }
}
/// A color that may be a function of two coordinates (d and angle, u and v, x and y...).
pub trait ColorArg2 {
    fn at(&self, a: f64, b: f64) -> u32;
    /// The color when it is the same everywhere (not a function).
    fn constant(&self) -> Option<u32>;
}
impl ColorArg2 for u32 {
    #[inline]
    fn at(&self, _: f64, _: f64) -> u32 {
        *self
    }
    #[inline]
    fn constant(&self) -> Option<u32> {
        Some(*self)
    }
}
impl<F: Fn(f64, f64) -> u32> ColorArg2 for F {
    #[inline]
    fn at(&self, a: f64, b: f64) -> u32 {
        self(a, b)
    }
    #[inline]
    fn constant(&self) -> Option<u32> {
        None
    }
}
/// A number (alpha) that may be a function of two coordinates.
pub trait NumArg2 {
    fn at(&self, a: f64, b: f64) -> f64;
    /// The number when it is the same everywhere (not a function).
    fn constant(&self) -> Option<f64>;
}
impl NumArg2 for f64 {
    #[inline]
    fn at(&self, _: f64, _: f64) -> f64 {
        *self
    }
    #[inline]
    fn constant(&self) -> Option<f64> {
        Some(*self)
    }
}
impl<F: Fn(f64, f64) -> f64> NumArg2 for F {
    #[inline]
    fn at(&self, a: f64, b: f64) -> f64 {
        self(a, b)
    }
    #[inline]
    fn constant(&self) -> Option<f64> {
        None
    }
}

/// `c` blended over `d` at alpha `a` (0..1), keeping the result's own alpha.
#[inline]
fn over(d: u32, c: u32, a: f64) -> u32 {
    let da = (d >> 24) as f64 / 255.0;
    let oa = a + da * (1.0 - a);
    let k = a / oa;
    let ch = |s: u32| -> u32 { (js::i32(((c >> s) & 255) as f64 * k + ((d >> s) & 255) as f64 * (1.0 - k)) & 255) as u32 };
    (((js::i32(oa * 255.0) & 255) as u32) << 24) | (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

/// Light `d` with `k` of light `c` added (JS: `Math.min(255, d + c * k) | 0` per channel).
#[inline]
fn lit(d: u32, c: u32, k: f64) -> u32 {
    let ch = |s: u32| -> u32 { js::i32(js::min(255.0, ((d >> s) & 255) as f64 + ((c >> s) & 255) as f64 * k)) as u32 };
    0xff00_0000 | (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

/// `lit` for a finite `k` > 0, where every sum is finite and not negative: the same pixel without the JS NaN and
/// wrap-around cases.
#[inline]
fn lit_finite(d: u32, c: u32, k: f64) -> u32 {
    let ch = |s: u32| -> u32 { (((d >> s) & 255) as f64 + ((c >> s) & 255) as f64 * k).min(255.0) as u32 };
    0xff00_0000 | (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

/// The dither threshold of screen pixel (sx, sy) (JS: `BAYER[((sy & 3) << 2) | (sx & 3)]`).
#[inline]
fn bayer(sx: i64, sy: i64) -> f64 {
    BAYER[(((sy & 3) << 2) | (sx & 3)) as usize]
}

/// Cut `lo..=hi` down to its first and last columns where `inside` holds; None when it holds nowhere. When every
/// column `inside` holds for lies in `lo..=hi`, the result spans exactly those.
#[inline]
fn run(mut lo: i64, mut hi: i64, inside: impl Fn(i64) -> bool) -> Option<(i64, i64)> {
    while lo <= hi && !inside(lo) {
        lo += 1;
    }
    while lo <= hi && !inside(hi) {
        hi -= 1;
    }
    (lo <= hi).then_some((lo, hi))
}

/// The columns whose centers lie in the screen x range `a..=b` (either order), widened by a pixel each side for
/// rounding and cut to `c0..=c1`.
#[inline]
fn cols(a: f64, b: f64, c0: i64, c1: i64) -> (i64, i64) {
    let (a, b) = if a <= b { (a, b) } else { (b, a) };
    (((a - 0.5).ceil() as i64).saturating_sub(1).max(c0), ((b - 0.5).floor() as i64).saturating_add(1).min(c1))
}

/// `run` over the columns `cols(a, b, c0, c1)`, where `inside` holds on one run of them, which usually is exactly
/// the columns whose centers lie in `a..=b`: those four edge columns are tested together, and the search runs
/// only when one of them is not as expected.
#[inline]
fn run_near(a: f64, b: f64, c0: i64, c1: i64, inside: impl Fn(i64) -> bool) -> Option<(i64, i64)> {
    let (lo, hi) = cols(a, b, c0, c1);
    let (x0, x1) = (lo + 1, hi - 1);
    // Not short-circuited: the four tests are independent.
    if x0 <= x1 && !inside(lo) & inside(x0) & inside(x1) & !inside(hi) {
        return Some((x0, x1));
    }
    run(lo, hi, inside)
}

/// What a `shade` callback may set besides returning a color: c (color), a (alpha), l (light color,
/// defaults to the color), k (light amount). Reset to `{ c: 0, a: 1, l: 0, k: 0 }` for every pixel.
#[derive(Clone, Copy, Debug)]
pub struct Out {
    pub c: u32,
    pub a: f64,
    pub l: u32,
    pub k: f64,
}

/// Which pass a painter is drawing: behind a character or in front of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pass {
    Back,
    Front,
}

/// Where in a game's draw order what is painted belongs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    /// Behind the game's own things: scorch, cracks, stains, pools.
    Back,
    /// The effect itself, over the game's things.
    Base,
    /// Over every effect's base: smoke, dust, haze, sparks.
    Front,
    /// Additive glow, drawn last.
    Light,
}
impl Layer {
    pub const ALL: [Layer; 4] = [Layer::Back, Layer::Base, Layer::Front, Layer::Light];
    /// The layers painted as colour, in draw order.
    pub const COLORS: [Layer; 3] = [Layer::Back, Layer::Base, Layer::Front];
    /// "back" | "base" | "front" | "light"
    pub fn name(self) -> &'static str {
        match self {
            Layer::Back => "back",
            Layer::Base => "base",
            Layer::Front => "front",
            Layer::Light => "light",
        }
    }
}

/// A mask: `{ w, h, data }`, data non-zero where it's set.
#[derive(Clone, Debug)]
pub struct Mask {
    pub w: usize,
    pub h: usize,
    pub data: Vec<u8>,
}

/// `sprite()` options: `{ scale, a, flip, flipY, tint }`.
#[derive(Clone, Copy, Debug)]
pub struct SpriteOpts {
    pub scale: f64,
    pub a: f64,
    pub flip: bool,
    pub flip_y: bool,
    /// `tint`: every pixel in one color (`Some(0)` draws nothing, like JS).
    pub tint: Option<u32>,
}
impl Default for SpriteOpts {
    fn default() -> Self {
        SpriteOpts { scale: 1.0, a: 1.0, flip: false, flip_y: false, tint: None }
    }
}

/// Text alignment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

/// `text()` / `measure()` options: `{ font, scale, align, outline, shadow, a }`.
#[derive(Clone, Copy, Debug)]
pub struct TextOpts {
    pub font: &'static str,
    pub scale: f64,
    pub align: Align,
    pub outline: Option<u32>,
    pub shadow: Option<u32>,
    pub a: f64,
}
impl Default for TextOpts {
    fn default() -> Self {
        TextOpts { font: "mini", scale: 1.0, align: Align::Left, outline: None, shadow: None, a: 1.0 }
    }
}

/// A sprite palette: characters to colors (`{ "#": "#222034", o: 0xff... }` → `&[('#', hex("#222034")), ...]`).
pub type SpritePal<'p> = &'p [(char, u32)];

pub struct Painter<'a> {
    pub frame: &'a mut Frame,
    pub w: f64,
    pub h: f64,
    pub ox: f64,
    pub oy: f64,
    pub tx: f64,
    pub ty: f64,
    pub fx: f64,
    pub cs: f64,
    pub sn: f64,
    pub fade: f64,
    pub light_k: f64,
    pub pass: Pass,
    /// Raw writes outside the local box [0, w) x [0, h) (tested at the pixel's center) are dropped.
    pub clip: Option<(f64, f64)>,
}

impl<'a> Painter<'a> {
    /// `new Painter(frame)` / `painterFor(frame)`: a fresh, reset painter over the frame.
    pub fn new(frame: &'a mut Frame) -> Painter<'a> {
        let mut p = Painter {
            w: 0.0,
            h: 0.0,
            ox: 0.0,
            oy: 0.0,
            frame,
            tx: 0.0,
            ty: 0.0,
            fx: 1.0,
            cs: 1.0,
            sn: 0.0,
            fade: 1.0,
            light_k: 1.0,
            pass: Pass::Front,
            clip: None,
        };
        p.reset();
        p
    }

    /// Re-read the frame and clear placement, fade and light strength.
    pub fn reset(&mut self) -> &mut Self {
        self.w = self.frame.w as f64;
        self.h = self.frame.h as f64;
        self.ox = self.frame.ox as f64;
        self.oy = self.frame.oy as f64;
        self.tx = 0.0;
        self.ty = 0.0;
        self.fx = 1.0;
        self.cs = 1.0;
        self.sn = 0.0;
        self.fade = 1.0;
        self.light_k = 1.0;
        self.pass = Pass::Front;
        self.clip = None;
        self
    }

    /// Put the effect's origin at (x, y) in frame space, mirrored if flip, rotated by angle (radians).
    pub fn place(&mut self, x: f64, y: f64, flip: bool, angle: f64) -> &mut Self {
        self.tx = x;
        self.ty = y;
        self.fx = if flip { -1.0 } else { 1.0 };
        self.cs = js::cos(angle);
        self.sn = js::sin(angle);
        self
    }
    /// Paint what follows on `layer`, until the next `on`. Glow and light go to the light whatever the layer.
    /// Does nothing in a frame that isn't split.
    pub fn on(&mut self, layer: Layer) -> &mut Self {
        self.frame.on(layer);
        self
    }
    /// The colour layer being painted (Base in a frame that isn't split).
    pub fn layer(&self) -> Layer {
        self.frame.layer()
    }

    // ---- transforms: local (effect) space <-> screen (frame) space
    #[inline]
    pub fn to_x(&self, x: f64, y: f64) -> f64 {
        self.tx + x * self.fx * self.cs - y * self.sn
    }
    #[inline]
    pub fn to_y(&self, x: f64, y: f64) -> f64 {
        self.ty + x * self.fx * self.sn + y * self.cs
    }
    #[inline]
    pub fn from_x(&self, sx: f64, sy: f64) -> f64 {
        let dx = sx - self.tx;
        let dy = sy - self.ty;
        (dx * self.cs + dy * self.sn) * self.fx
    }
    #[inline]
    pub fn from_y(&self, sx: f64, sy: f64) -> f64 {
        let dx = sx - self.tx;
        let dy = sy - self.ty;
        -dx * self.sn + dy * self.cs
    }
    /// The screen pixel of the local pixel cell holding (x, y).
    #[inline]
    pub fn cell_x(&self, x: f64, y: f64) -> f64 {
        self.to_x(x.floor() + 0.5, y.floor() + 0.5).floor()
    }
    #[inline]
    pub fn cell_y(&self, x: f64, y: f64) -> f64 {
        self.to_y(x.floor() + 0.5, y.floor() + 0.5).floor()
    }

    /// The buffer index of screen pixel (sx, sy) with the pixel's column and row in the frame, or None where a JS
    /// typed-array write would be dropped (outside the frame, NaN, or a non-integer index).
    #[inline]
    fn index(&self, sx: f64, sy: f64) -> Option<(usize, i32, i32)> {
        let x = sx - self.ox;
        let y = sy - self.oy;
        if !(x >= 0.0 && y >= 0.0 && x < self.w && y < self.h) {
            return None;
        }
        // In range, so finite and not negative: a round trip through an integer tests wholeness without `trunc`,
        // a libm call on the base x86-64 target.
        let i = y * self.w + x;
        let iu = i as usize;
        if iu as f64 != i {
            return None;
        }
        let (xi, yi) = (x as usize, y as usize);
        if xi as f64 == x && yi as f64 == y {
            Some((iu, xi as i32, yi as i32))
        } else {
            // A fractional pair that still makes a whole index: JS writes the pixel that index names.
            let w = self.w as usize;
            Some((iu, (iu % w) as i32, (iu / w) as i32))
        }
    }

    /// `index`, after the clip box: where a raw write lands.
    #[inline]
    fn write_index(&self, sx: f64, sy: f64) -> Option<(usize, i32, i32)> {
        if let Some((cw, ch)) = self.clip {
            let lx = self.from_x(sx + 0.5, sy + 0.5);
            let ly = self.from_y(sx + 0.5, sy + 0.5);
            if !(lx >= 0.0 && ly >= 0.0 && lx < cw && ly < ch) {
                return None;
            }
        }
        self.index(sx, sy)
    }
    // ---- raw writes, screen space, whole pixels. Color 0 means "nothing": it never erases what's there.
    /// `put(sx, sy, c, a = 1)`
    pub fn put(&mut self, sx: f64, sy: f64, c: u32, a: f64) {
        if c == 0 {
            return;
        }
        let a = a * self.fade;
        if a < 1.0 && a <= BAYER[(((js::i32(sy) & 3) << 2) | (js::i32(sx) & 3)) as usize] {
            return;
        }
        if let Some((i, x, y)) = self.write_index(sx, sy) {
            self.frame.color[i] = c;
            self.frame.mark_color(x, y, x, y);
        }
    }
    /// `add(sx, sy, c, k = 1)`: add light.
    pub fn add(&mut self, sx: f64, sy: f64, c: u32, k: f64) {
        let k = k * (self.fade * self.light_k);
        if k <= 0.004 {
            return;
        }
        let Some((i, x, y)) = self.write_index(sx, sy) else { return };
        self.frame.light[i] = lit(self.frame.light[i], c, k);
        self.frame.mark_light(x, y, x, y);
    }
    /// Blend a color over what's there at alpha a (0..1), keeping the result's own alpha.
    pub fn blend_px(&mut self, sx: f64, sy: f64, c: u32, a: f64) {
        let a = a * self.fade;
        if c == 0 || a <= 0.004 {
            return;
        }
        let Some((i, x, y)) = self.write_index(sx, sy) else { return };
        self.frame.color[i] = over(self.frame.color[i], c, a);
        self.frame.mark_color(x, y, x, y);
    }
    /// Translucent pixel at a local point.
    pub fn blend(&mut self, x: f64, y: f64, c: u32, a: f64) {
        let sx = self.cell_x(x, y);
        let sy = self.cell_y(x, y);
        self.blend_px(sx, sy, c, a);
    }

    // ---- fast paths. Shapes with constant colors and alphas under a placement that only moves and mirrors fill
    // whole runs of a row; glow skips the rows and columns too faint to add light. They visit the same pixels with
    // the same tests as the per-pixel code, in whole numbers.
    /// Whether the placement only moves and mirrors: local rows are then screen rows.
    #[inline]
    fn axis_aligned(&self) -> bool {
        self.sn == 0.0 && (self.cs == 1.0 || self.cs == -1.0)
    }
    /// The painter's numbers the fast paths use.
    #[inline]
    fn fast(&self) -> Fast {
        Fast { ox: self.ox as i64, oy: self.oy as i64, w: self.w as usize, tx: self.tx, ty: self.ty, e: self.cs * self.fx, cs: self.cs, clip: self.clip }
    }
    /// Whether whole screen pixel (sx, sy) passes the clip box, under any placement (`write_index`'s test).
    #[inline]
    fn clip_ok(&self, sx: i64, sy: i64) -> bool {
        let Some((cw, ch)) = self.clip else { return true };
        let (px, py) = (sx as f64 + 0.5, sy as f64 + 0.5);
        let lx = self.from_x(px, py);
        let ly = self.from_y(px, py);
        lx >= 0.0 && ly >= 0.0 && lx < cw && ly < ch
    }
    /// The columns of row sy in `lo..=hi` that pass the clip box (a run, the clip box being convex).
    #[inline]
    fn clip_run(&self, sy: i64, lo: i64, hi: i64) -> Option<(i64, i64)> {
        if self.clip.is_none() {
            return (lo <= hi).then_some((lo, hi));
        }
        run(lo, hi, |sx| self.clip_ok(sx, sy))
    }
    /// The screen columns sx0..=sx1 and rows sy0..=sy1 `each` visits for a local box, inside the frame.
    fn grid(&self, x0: f64, y0: f64, x1: f64, y1: f64) -> (f64, f64, f64, f64) {
        let mut ax = f64::INFINITY;
        let mut bx = f64::NEG_INFINITY;
        let mut ay = f64::INFINITY;
        let mut by = f64::NEG_INFINITY;
        for k in 0..4 {
            let x = if k & 1 != 0 { x1 } else { x0 };
            let y = if k & 2 != 0 { y1 } else { y0 };
            let sx = self.to_x(x, y);
            let sy = self.to_y(x, y);
            if sx < ax {
                ax = sx;
            }
            if sx > bx {
                bx = sx;
            }
            if sy < ay {
                ay = sy;
            }
            if sy > by {
                by = sy;
            }
        }
        let sx0 = js::max(ax.floor(), self.ox);
        let sx1 = js::min(bx.ceil(), self.ox + self.w - 1.0);
        let sy0 = js::max(ay.floor(), self.oy);
        let sy1 = js::min(by.ceil(), self.oy + self.h - 1.0);
        (sx0, sx1, sy0, sy1)
    }
    /// `grid` in whole numbers; None when it is empty.
    fn grid_i(&self, x0: f64, y0: f64, x1: f64, y1: f64) -> Option<(i64, i64, i64, i64)> {
        let (sx0, sx1, sy0, sy1) = self.grid(x0, y0, x1, y1);
        (sx0 <= sx1 && sy0 <= sy1).then_some((sx0 as i64, sx1 as i64, sy0 as i64, sy1 as i64))
    }
    /// Screen columns x0..=x1 and rows y0..=y1 (whole numbers, as f64) cut to the frame; None when nothing is left.
    fn in_frame(&self, x0: f64, x1: f64, y0: f64, y1: f64) -> Option<(i64, i64, i64, i64)> {
        let (sx0, sx1) = (js::max(x0, self.ox), js::min(x1, self.ox + self.w - 1.0));
        let (sy0, sy1) = (js::max(y0, self.oy), js::min(y1, self.oy + self.h - 1.0));
        (sx0 <= sx1 && sy0 <= sy1).then_some((sx0 as i64, sx1 as i64, sy0 as i64, sy1 as i64))
    }
    /// `put` of c at faded alpha a on a run, inside the frame and the clip box.
    #[inline]
    fn put_run(&mut self, r: Run, c: u32, a: f64) {
        let buf = &mut self.frame.color[r.i0..=r.i0 + r.n];
        if !(a < 1.0) {
            buf.fill(c);
            self.frame.mark_color(r.fx0, r.y, r.fx0 + r.n as i32, r.y);
            return;
        }
        let (mut lo, mut hi) = (i64::MAX, i64::MIN);
        for (sx, d) in (r.x0..=r.x1).zip(buf) {
            if a > bayer(sx, r.sy) {
                *d = c;
                lo = lo.min(sx);
                hi = sx;
            }
        }
        if lo <= hi {
            self.frame.mark_color(r.fx0 + (lo - r.x0) as i32, r.y, r.fx0 + (hi - r.x0) as i32, r.y);
        }
    }
    /// Under `axis_aligned`: for every row of the disc of radius r round local (cx, cy), the run of columns whose
    /// centers are in it (`d2 <= r * r`, as the per-pixel shapes test) and pass the clip box.
    fn disc_rows(&mut self, cx: f64, cy: f64, r: f64, mut f: impl FnMut(&mut Self, Run)) {
        let Some((c0, c1, r0, r1)) = self.grid_i(cx - r, cy - r, cx + r, cy + r) else { return };
        let g = self.fast();
        let r2 = r * r;
        let mid = g.sx(cx);
        for sy in r0..=r1 {
            let ly = g.ly(sy);
            let dy = ly - cy;
            if dy * dy > r2 || !g.clip_y(ly) {
                continue;
            }
            let half = (r2 - dy * dy).sqrt();
            let inside = |sx: i64| {
                let lx = g.lx(sx);
                let dx = lx - cx;
                !(dx * dx + dy * dy > r2) && g.clip_x(lx)
            };
            if let Some((x0, x1)) = run_near(mid - half, mid + half, c0, c1, inside) {
                f(self, g.run(sy, x0, x1));
            }
        }
    }
    /// `disc` with a constant color and alpha under `axis_aligned`: each color under is blended once (smoke lies
    /// on few colors).
    fn disc_runs(&mut self, cx: f64, cy: f64, r: f64, c: u32, a: f64) {
        let a = a * self.fade;
        if c == 0 || a <= 0.004 {
            return;
        }
        // A slot holds a color under and what it blends to; all start as "over nothing". At alpha 1 every color
        // blends to the same.
        let mut seen = [(0u32, over(0, c, a)); 64];
        let solid = a == 1.0;
        self.disc_rows(cx, cy, r, |p, run| {
            let buf = &mut p.frame.color[run.i0..=run.i0 + run.n];
            if solid {
                buf.fill(seen[0].1);
            } else {
                for d in buf {
                    let slot = &mut seen[(d.wrapping_mul(0x9e37_79b1) >> 26) as usize];
                    if slot.0 != *d {
                        *slot = (*d, over(*d, c, a));
                    }
                    *d = slot.1;
                }
            }
            p.frame.mark_color(run.fx0, run.y, run.fx0 + run.n as i32, run.y);
        });
    }
    /// A translucent disc. c and a may be functions of (d: 0 center..1 rim, angle).
    pub fn disc(&mut self, cx: f64, cy: f64, r: f64, c: impl ColorArg2, a: impl NumArg2) {
        if r < 0.5 {
            return self.blend(cx, cy, c.at(0.0, 0.0), a.at(0.0, 0.0));
        }
        if let (Some(c), Some(a)) = (c.constant(), a.constant()) {
            if self.axis_aligned() {
                return self.disc_runs(cx, cy, r, c, a);
            }
        }
        self.each(cx - r, cy - r, cx + r, cy + r, |p, x, y, sx, sy| {
            let dx = x - cx;
            let dy = y - cy;
            let d2 = dx * dx + dy * dy;
            if d2 > r * r {
                return;
            }
            let d = d2.sqrt() / r;
            let ang = js::atan2(dy, dx);
            p.blend_px(sx, sy, c.at(d, ang), a.at(d, ang));
        });
    }
    /// Read back the color under a local point (0 if empty).
    pub fn get(&self, x: f64, y: f64) -> u32 {
        let sx = self.cell_x(x, y) - self.ox;
        let sy = self.cell_y(x, y) - self.oy;
        if sx < 0.0 || sy < 0.0 || sx >= self.w || sy >= self.h {
            return 0;
        }
        let i = sy * self.w + sx;
        if i != i.trunc() {
            return 0;
        }
        self.frame.color[i as usize]
    }

    // ---- pixels
    /// One opaque pixel.
    pub fn px(&mut self, x: f64, y: f64, c: u32) {
        let sx = self.cell_x(x, y);
        let sy = self.cell_y(x, y);
        self.put(sx, sy, c, 1.0);
    }
    /// One pixel at alpha a (0..1), faded by ordered dither.
    pub fn dot(&mut self, x: f64, y: f64, c: u32, a: f64) {
        if a > 0.0 {
            let sx = self.cell_x(x, y);
            let sy = self.cell_y(x, y);
            self.put(sx, sy, c, a);
        }
    }
    /// Add light to one pixel.
    pub fn light(&mut self, x: f64, y: f64, c: u32, k: f64) {
        let sx = self.cell_x(x, y);
        let sy = self.cell_y(x, y);
        self.add(sx, sy, c, k);
    }

    /// Visit every screen pixel whose center falls in the local box [x0, x1] x [y0, y1], with that center in
    /// local space: `f(p, lx, ly, sx, sy)` (the painter is handed to the callback so it can draw).
    pub fn each(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, mut f: impl FnMut(&mut Self, f64, f64, f64, f64)) {
        let (sx0, sx1, sy0, sy1) = self.grid(x0, y0, x1, y1);
        let mut sy = sy0;
        while sy <= sy1 {
            let mut sx = sx0;
            while sx <= sx1 {
                let cx = sx + 0.5;
                let cy = sy + 0.5;
                let lx = self.from_x(cx, cy);
                let ly = self.from_y(cx, cy);
                f(self, lx, ly, sx, sy);
                sx += 1.0;
            }
            sy += 1.0;
        }
    }

    /// A pixel shader over a local box. `f(x, y, out)` returns a color (0 = use `out.c`), and may set
    /// out.a (alpha), out.l (light color, defaults to the color) and out.k (light amount).
    /// Return 0 and leave out.c at 0 to leave the pixel alone.
    pub fn shade(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, mut f: impl FnMut(f64, f64, &mut Out) -> u32) {
        self.each(x0, y0, x1, y1, |p, lx, ly, sx, sy| {
            let mut o = Out { c: 0, a: 1.0, l: 0, k: 0.0 };
            let r = f(lx, ly, &mut o);
            let c = if r != 0 { r } else { o.c };
            if c != 0 {
                p.put(sx, sy, c, o.a);
            }
            if o.k > 0.0 {
                p.add(sx, sy, if o.l != 0 { o.l } else { c }, o.k);
            }
        });
    }

    // ---- shapes. Colors (c) and alphas (a) can be numbers or functions of the shape's own coordinates.
    /// 1 px line. c and a may be functions of u (0 at the start, 1 at the end).
    pub fn line(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, c: impl ColorArg1, a: impl NumArg1) {
        let mut sx = self.cell_x(x0, y0);
        let mut sy = self.cell_y(x0, y0);
        let ex = self.cell_x(x1, y1);
        let ey = self.cell_y(x1, y1);
        if let (Some(c), Some(a)) = (c.constant(), a.constant()) {
            const BIG: f64 = (1u64 << 40) as f64;
            if self.axis_aligned() && [sx, sy, ex, ey].iter().all(|v| v.abs() < BIG) {
                return self.line_ints(sx as i64, sy as i64, ex as i64, ey as i64, c, a);
            }
        }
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
    /// `line` with a constant color and alpha between whole screen pixels: the same steps in whole numbers.
    fn line_ints(&mut self, mut sx: i64, mut sy: i64, ex: i64, ey: i64, c: u32, a: f64) {
        if c == 0 {
            return;
        }
        let a = a * self.fade;
        let (w, h, ox, oy) = (self.w as i64, self.h as i64, self.ox as i64, self.oy as i64);
        let dx = (ex - sx).abs();
        let dy = -(ey - sy).abs();
        let stepx = if sx < ex { 1 } else { -1 };
        let stepy = if sy < ey { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            let (x, y) = (sx - ox, sy - oy);
            if (!(a < 1.0) || a > bayer(sx, sy)) && x >= 0 && y >= 0 && x < w && y < h && self.clip_ok(sx, sy) {
                self.frame.color[(y * w + x) as usize] = c;
                self.frame.mark_color(x as i32, y as i32, x as i32, y as i32);
            }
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
    /// Lines through a list of points.
    pub fn polyline(&mut self, pts: &[[f64; 2]], c: impl ColorArg1 + Copy, a: impl NumArg1 + Copy) {
        for i in 1..pts.len() {
            self.line(pts[i - 1][0], pts[i - 1][1], pts[i][0], pts[i][1], c, a);
        }
    }
    /// Thick segment with round ends. c and a may be functions of (u along, v across: 0 center, 1 edge).
    #[allow(clippy::too_many_arguments)] // public API used by the effects: two points, width, colour, alpha
    pub fn beam(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, width: f64, c: impl ColorArg2, a: impl NumArg2) {
        let r = width / 2.0;
        let dx = x1 - x0;
        let dy = y1 - y0;
        let l2 = dx * dx + dy * dy;
        let l2 = if l2 == 0.0 || l2.is_nan() { 1e-9 } else { l2 };
        self.shade(
            js::min(x0, x1) - r,
            js::min(y0, y1) - r,
            js::max(x0, x1) + r,
            js::max(y0, y1) + r,
            |x, y, o| {
                let u = clamp01(((x - x0) * dx + (y - y0) * dy) / l2);
                let px = x0 + dx * u - x;
                let py = y0 + dy * u - y;
                let d2 = px * px + py * py;
                if d2 > r * r {
                    return 0;
                }
                let v = d2.sqrt() / r;
                o.c = c.at(u, v);
                o.a = a.at(u, v);
                0
            },
        );
    }
    /// Filled disc. c and a may be functions of (d: 0 center to 1 rim, angle).
    pub fn circle(&mut self, cx: f64, cy: f64, r: f64, c: impl ColorArg2, a: impl NumArg2) {
        if r < 0.6 {
            return self.dot(cx, cy, c.at(0.0, 0.0), a.at(0.0, 0.0));
        }
        if let (Some(c), Some(a)) = (c.constant(), a.constant()) {
            if self.axis_aligned() {
                if c != 0 {
                    let a = a * self.fade;
                    self.disc_rows(cx, cy, r, |p, run| p.put_run(run, c, a));
                }
                return;
            }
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
    /// Ellipse. c and a may be functions of (d: 0 center to 1 rim, angle).
    pub fn ellipse(&mut self, cx: f64, cy: f64, rx: f64, ry: f64, c: impl ColorArg2, a: impl NumArg2) {
        if rx <= 0.0 || ry <= 0.0 {
            return;
        }
        self.shade(cx - rx, cy - ry, cx + rx, cy + ry, |x, y, o| {
            let dx = (x - cx) / rx;
            let dy = (y - cy) / ry;
            let d2 = dx * dx + dy * dy;
            if d2 > 1.0 {
                return 0;
            }
            let d = d2.sqrt();
            let ang = js::atan2(dy, dx);
            o.c = c.at(d, ang);
            o.a = a.at(d, ang);
            0
        });
    }
    /// Ring from radius r - w to r. c and a may be functions of (v: 0 inner to 1 outer, angle).
    pub fn ring(&mut self, cx: f64, cy: f64, r: f64, w: f64, c: impl ColorArg2, a: impl NumArg2) {
        let r0 = js::max(0.0, r - w);
        if let (Some(c), Some(a)) = (c.constant(), a.constant()) {
            if self.axis_aligned() {
                return self.ring_runs(cx, cy, r, r0, c, a);
            }
        }
        self.shade(cx - r, cy - r, cx + r, cy + r, |x, y, o| {
            let dx = x - cx;
            let dy = y - cy;
            let d2 = dx * dx + dy * dy;
            if d2 > r * r || d2 < r0 * r0 {
                return 0;
            }
            let v = if w > 0.0 {
                let den = r - r0;
                (d2.sqrt() - r0) / (if den == 0.0 || den.is_nan() { 1.0 } else { den })
            } else {
                1.0
            };
            let ang = js::atan2(dy, dx);
            o.c = c.at(v, ang);
            o.a = a.at(v, ang);
            0
        });
    }
    /// `ring` with a constant color and alpha under `axis_aligned`: per row, the run left of the center and the
    /// run right of it (`r0 * r0 <= d2 <= r * r`, as the per-pixel ring tests).
    fn ring_runs(&mut self, cx: f64, cy: f64, r: f64, r0: f64, c: u32, a: f64) {
        if c == 0 {
            return;
        }
        let a = a * self.fade;
        let Some((c0, c1, y0, y1)) = self.grid_i(cx - r, cy - r, cx + r, cy + r) else { return };
        let g = self.fast();
        let (r2, r02) = (r * r, r0 * r0);
        for sy in y0..=y1 {
            let ly = g.ly(sy);
            let dy = ly - cy;
            if dy * dy > r2 || !g.clip_y(ly) {
                continue;
            }
            let outer = (r2 - dy * dy).sqrt();
            let inner = (r02 - dy * dy).max(0.0).sqrt();
            for left in [true, false] {
                let (p, q) = if left { (cx - outer, cx - inner) } else { (cx + inner, cx + outer) };
                let inside = |sx: i64| {
                    let lx = g.lx(sx);
                    let dx = lx - cx;
                    let d2 = dx * dx + dy * dy;
                    !(d2 > r2 || d2 < r02) && (dx <= 0.0) == left && g.clip_x(lx)
                };
                if let Some((x0, x1)) = run_near(g.sx(p), g.sx(q), c0, c1, inside) {
                    self.put_run(g.run(sy, x0, x1), c, a);
                }
            }
        }
    }
    /// Band of a ring from angle a0 to a1, radius r - w to r. c and a may be functions of (u: 0 at a0 to
    /// 1 at a1, v: 0 inner to 1 outer); w may be a function of u.
    #[allow(clippy::too_many_arguments)]
    pub fn arc(&mut self, cx: f64, cy: f64, r: f64, w: impl NumArg1, a0: f64, a1: f64, c: impl ColorArg2, a: impl NumArg2) {
        let span = a1 - a0;
        let tau = std::f64::consts::PI * 2.0;
        self.shade(cx - r, cy - r, cx + r, cy + r, |x, y, o| {
            let dx = x - cx;
            let dy = y - cy;
            let d = (dx * dx + dy * dy).sqrt();
            if d > r {
                return 0;
            }
            let mut ang = js::atan2(dy, dx) - a0;
            ang -= (ang / tau).floor() * std::f64::consts::PI * 2.0;
            if ang > span {
                return 0;
            }
            let u = ang / span;
            let ww = w.at(u);
            if ww <= 0.0 || d < r - ww {
                return 0;
            }
            let v = (d - (r - ww)) / ww;
            o.c = c.at(u, v);
            o.a = a.at(u, v);
            0
        });
    }
    /// Filled rectangle.
    pub fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, c: u32, a: f64) {
        if self.sn == 0.0 {
            let x0 = js::round(x);
            let y0 = js::round(y);
            let x1 = js::round(x + w);
            let y1 = js::round(y + h);
            let mut yy = y0;
            while yy < y1 {
                let mut xx = x0;
                while xx < x1 {
                    let sx = self.cell_x(xx, yy);
                    let sy = self.cell_y(xx, yy);
                    self.put(sx, sy, c, a);
                    xx += 1.0;
                }
                yy += 1.0;
            }
            return;
        }
        self.shade(x, y, x + w, y + h, |lx, ly, o| {
            if lx < x || ly < y || lx >= x + w || ly >= y + h {
                return 0;
            }
            o.c = c;
            o.a = a;
            0
        });
    }
    /// Filled polygon from points (even-odd rule). c and a may be functions of (x, y).
    pub fn poly(&mut self, pts: &[[f64; 2]], c: impl ColorArg2, a: impl NumArg2) {
        let mut x0 = f64::INFINITY;
        let mut y0 = f64::INFINITY;
        let mut x1 = f64::NEG_INFINITY;
        let mut y1 = f64::NEG_INFINITY;
        for &[x, y] in pts {
            if x < x0 {
                x0 = x;
            }
            if x > x1 {
                x1 = x;
            }
            if y < y0 {
                y0 = y;
            }
            if y > y1 {
                y1 = y;
            }
        }
        let n = pts.len();
        if let (Some(c), Some(a)) = (c.constant(), a.constant()) {
            if self.axis_aligned() && n <= 32 && pts.iter().all(|p| p[0].abs() < 1e15 && p[1].abs() < 1e15) {
                return self.poly_runs(pts, x0, y0, x1, y1, c, a);
            }
        }
        self.shade(x0, y0, x1, y1, |x, y, o| {
            let mut inside = false;
            let mut j = n.wrapping_sub(1);
            for i in 0..n {
                let [xi, yi] = pts[i];
                let [xj, yj] = pts[j];
                if (yi > y) != (yj > y) && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi {
                    inside = !inside;
                }
                j = i;
            }
            if !inside {
                return 0;
            }
            o.c = c.at(x, y);
            o.a = a.at(x, y);
            0
        });
    }
    /// `poly` with a constant color and alpha under `axis_aligned`, at most 32 points: per row, the runs between
    /// pairs of edge crossings.
    #[allow(clippy::too_many_arguments)]
    fn poly_runs(&mut self, pts: &[[f64; 2]], x0: f64, y0: f64, x1: f64, y1: f64, c: u32, a: f64) {
        if c == 0 {
            return;
        }
        let a = a * self.fade;
        let Some((c0, c1, r0, r1)) = self.grid_i(x0, y0, x1, y1) else { return };
        let n = pts.len();
        let g = self.fast();
        let mut xs = [0.0f64; 32];
        for sy in r0..=r1 {
            let y = g.ly(sy);
            if !g.clip_y(y) {
                continue;
            }
            // The row's edge crossings, as the even-odd test computes them.
            let mut k = 0;
            let mut j = n.wrapping_sub(1);
            for i in 0..n {
                let [xi, yi] = pts[i];
                let [xj, yj] = pts[j];
                if (yi > y) != (yj > y) {
                    xs[k] = ((xj - xi) * (y - yi)) / (yj - yi) + xi;
                    k += 1;
                }
                j = i;
            }
            let xs = &mut xs[..k];
            xs.sort_unstable_by(f64::total_cmp);
            // x is inside when an odd number of crossings lie right of it: from crossing q - 1 up to crossing q,
            // for k - q odd.
            let mut q = (k + 1) % 2;
            while q < k {
                let lo = if q == 0 { f64::NEG_INFINITY } else { xs[q - 1] };
                let hi = xs[q];
                q += 2;
                if !(lo < hi) {
                    continue;
                }
                let inside = |sx: i64| {
                    let lx = g.lx(sx);
                    lo <= lx && lx < hi && g.clip_x(lx)
                };
                if let Some((s0, s1)) = run_near(g.sx(lo), g.sx(hi), c0, c1, inside) {
                    self.put_run(g.run(sy, s0, s1), c, a);
                }
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn tri(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, x2: f64, y2: f64, c: impl ColorArg2, a: impl NumArg2) {
        self.poly(&[[x0, y0], [x1, y1], [x2, y2]], c, a);
    }

    // ---- light
    /// Radial glow into the light buffer: k at the center, falling to 0 at radius r. (JS default k = 0.5.)
    pub fn glow(&mut self, x: f64, y: f64, r: f64, c: u32, k: f64) {
        if r < 1.0 || k <= 0.004 {
            return;
        }
        let cx = self.to_x(x, y);
        let cy = self.to_y(x, y);
        let x0 = (cx - r).floor();
        let x1 = (cx + r).ceil();
        let y0 = (cy - r).floor();
        let y1 = (cy + r).ceil();
        let fl = self.fade * self.light_k;
        if cx.is_finite() && cy.is_finite() && r.is_finite() && k.is_finite() && fl.is_finite() {
            return self.glow_runs(cx, cy, r, c, k, fl, (x0, x1, y0, y1));
        }
        let mut sy = y0;
        while sy <= y1 {
            let dy = (sy + 0.5 - cy) / r;
            let mut sx = x0;
            while sx <= x1 {
                let dx = (sx + 0.5 - cx) / r;
                let d = dx * dx + dy * dy;
                if d < 1.0 {
                    let f = 1.0 - d.sqrt();
                    self.add(sx, sy, c, f * f * k);
                }
                sx += 1.0;
            }
            sy += 1.0;
        }
    }
    /// Glow around a segment (a soft beam of light). (JS default k = 0.5.)
    #[allow(clippy::too_many_arguments)]
    pub fn glow_line(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, r: f64, c: u32, k: f64) {
        if r < 1.0 || k <= 0.004 {
            return;
        }
        let ax = self.to_x(x0, y0);
        let ay = self.to_y(x0, y0);
        let bx = self.to_x(x1, y1);
        let by = self.to_y(x1, y1);
        let dx = bx - ax;
        let dy = by - ay;
        let l2 = dx * dx + dy * dy;
        let l2 = if l2 == 0.0 || l2.is_nan() { 1e-9 } else { l2 };
        let xa = (js::min(ax, bx) - r).floor();
        let xb = (js::max(ax, bx) + r).ceil();
        let ya = (js::min(ay, by) - r).floor();
        let yb = (js::max(ay, by) + r).ceil();
        let fl = self.fade * self.light_k;
        if [ax, ay, bx, by, r, k, fl].iter().all(|v| v.is_finite()) {
            return self.glow_line_runs([ax, ay, dx, dy, l2], r, c, k, fl, (xa, xb, ya, yb));
        }
        let mut sy = ya;
        while sy <= yb {
            let mut sx = xa;
            while sx <= xb {
                let px = sx + 0.5;
                let py = sy + 0.5;
                let u = clamp01(((px - ax) * dx + (py - ay) * dy) / l2);
                let ex = ax + dx * u - px;
                let ey = ay + dy * u - py;
                let d = (ex * ex + ey * ey).sqrt() / r;
                if d < 1.0 {
                    let f = 1.0 - d;
                    self.add(sx, sy, c, f * f * k);
                }
                sx += 1.0;
            }
            sy += 1.0;
        }
    }
    /// Glow hugging a circle of radius R, falling off over width r. (JS default k = 0.5.)
    #[allow(clippy::too_many_arguments)]
    pub fn glow_ring(&mut self, x: f64, y: f64, big_r: f64, r: f64, c: u32, k: f64) {
        if r < 1.0 || k <= 0.004 {
            return;
        }
        let cx = self.to_x(x, y);
        let cy = self.to_y(x, y);
        let e = big_r + r;
        let fl = self.fade * self.light_k;
        if [cx, cy, big_r, r, k, fl].iter().all(|v| v.is_finite()) && big_r >= 0.0 {
            let bounds = ((cx - e).floor(), (cx + e).ceil(), (cy - e).floor(), (cy + e).ceil());
            return self.glow_ring_runs(cx, cy, big_r, r, c, k, fl, bounds);
        }
        let mut sy = (cy - e).floor();
        while sy <= (cy + e).ceil() {
            let mut sx = (cx - e).floor();
            while sx <= (cx + e).ceil() {
                let d = (js::hypot(sx + 0.5 - cx, sy + 0.5 - cy) - big_r).abs() / r;
                if d < 1.0 {
                    let f = 1.0 - d;
                    self.add(sx, sy, c, f * f * k);
                }
                sx += 1.0;
            }
            sy += 1.0;
        }
    }
    /// How far out a glow of strength k at light strength fl (`fade * light_k`) still adds light, as a share of its
    /// falloff width: `add` drops a pixel's `f * f * k * fl` at 0.004 or less. None when no pixel adds any.
    fn glow_reach(k: f64, fl: f64) -> Option<f64> {
        let kf = k * fl;
        // f <= 1, so no pixel's share is over k * fl.
        (kf > 0.004).then(|| 1.0 - (0.004 / kf).sqrt())
    }
    /// Adds the light `s_at(sx)` > 0.004 of the columns of row sy found in `lo..=hi`: the run where it is, inside
    /// the clip box.
    fn light_run(&mut self, sy: i64, lo: i64, hi: i64, c: u32, s_at: impl Fn(i64) -> f64, side: impl Fn(i64) -> bool) {
        let Some((lo, hi)) = self.clip_run(sy, lo, hi) else { return };
        let Some((a, b)) = run(lo, hi, |sx| side(sx) && s_at(sx) > 0.004) else { return };
        let r = self.fast().run(sy, a, b);
        for (sx, d) in (a..=b).zip(&mut self.frame.light[r.i0..=r.i0 + r.n]) {
            let s = s_at(sx);
            if s > 0.004 {
                *d = lit_finite(*d, c, s);
            }
        }
        self.frame.mark_light(r.fx0, r.y, r.fx0 + r.n as i32, r.y);
    }
    /// `glow` with finite numbers: only the rows and columns bright enough to add light.
    #[allow(clippy::too_many_arguments)]
    fn glow_runs(&mut self, cx: f64, cy: f64, r: f64, c: u32, k: f64, fl: f64, (x0, x1, y0, y1): (f64, f64, f64, f64)) {
        let Some(reach) = Self::glow_reach(k, fl) else { return };
        let Some((c0, c1, r0, r1)) = self.in_frame(x0, x1, y0, y1) else { return };
        for sy in r0..=r1 {
            let dy = (sy as f64 + 0.5 - cy) / r;
            if dy.abs() > reach + 1e-6 {
                continue;
            }
            let half = (reach * reach - dy * dy).max(0.0).sqrt() * r;
            let (lo, hi) = cols(cx - half, cx + half, c0, c1);
            let s_at = |sx: i64| {
                let dx = (sx as f64 + 0.5 - cx) / r;
                let d = dx * dx + dy * dy;
                if d < 1.0 {
                    let f = 1.0 - d.sqrt();
                    f * f * k * fl
                } else {
                    0.0
                }
            };
            self.light_run(sy, lo, hi, c, s_at, |_| true);
        }
    }
    /// `glow_line` with finite numbers (`seg` = ax, ay, dx, dy, l2 in screen space): per row, only the columns near
    /// enough to the segment to add light.
    #[allow(clippy::too_many_arguments)]
    fn glow_line_runs(&mut self, seg: [f64; 5], r: f64, c: u32, k: f64, fl: f64, (x0, x1, y0, y1): (f64, f64, f64, f64)) {
        let [ax, ay, dx, dy, l2] = seg;
        let Some(reach) = Self::glow_reach(k, fl) else { return };
        let Some((c0, c1, r0, r1)) = self.in_frame(x0, x1, y0, y1) else { return };
        // Light reaches less than reach * r from the segment; a pixel's nearest point of it is then within that
        // across and along. A pixel's slack for rounding.
        let rho = reach * r + 1.0;
        for sy in r0..=r1 {
            let py = sy as f64 + 0.5;
            // The part of the segment (by its parameter) within rho of the row.
            let (t0, t1) = if dy == 0.0 {
                if (ay - py).abs() > rho {
                    continue;
                }
                (0.0, 1.0)
            } else {
                let p = (py - rho - ay) / dy;
                let q = (py + rho - ay) / dy;
                (p.min(q).max(0.0), p.max(q).min(1.0))
            };
            if t0 > t1 {
                continue;
            }
            let (xa, xb) = (ax + dx * t0, ax + dx * t1);
            let (lo, hi) = cols(xa.min(xb) - rho, xa.max(xb) + rho, c0, c1);
            let s_at = |sx: i64| {
                let px = sx as f64 + 0.5;
                let u = clamp01(((px - ax) * dx + (py - ay) * dy) / l2);
                let ex = ax + dx * u - px;
                let ey = ay + dy * u - py;
                let d = (ex * ex + ey * ey).sqrt() / r;
                if d < 1.0 {
                    let f = 1.0 - d;
                    f * f * k * fl
                } else {
                    0.0
                }
            };
            self.light_run(sy, lo, hi, c, s_at, |_| true);
        }
    }
    /// `glow_ring` with finite numbers and big_r >= 0: per row, only the columns of the band bright enough to add
    /// light, left of the center and right of it.
    #[allow(clippy::too_many_arguments)]
    fn glow_ring_runs(&mut self, cx: f64, cy: f64, big_r: f64, r: f64, c: u32, k: f64, fl: f64, (x0, x1, y0, y1): (f64, f64, f64, f64)) {
        let Some(reach) = Self::glow_reach(k, fl) else { return };
        let Some((c0, c1, r0, r1)) = self.in_frame(x0, x1, y0, y1) else { return };
        let band = reach * r;
        let (outer, inner) = (big_r + band, big_r - band);
        for sy in r0..=r1 {
            let dy = sy as f64 + 0.5 - cy;
            if dy.abs() > outer + 1.0 {
                continue;
            }
            let ho = (outer * outer - dy * dy).max(0.0).sqrt();
            let hi = if inner > 0.0 { (inner * inner - dy * dy).max(0.0).sqrt() } else { 0.0 };
            let s_at = |sx: i64| {
                let d = (js::hypot(sx as f64 + 0.5 - cx, dy) - big_r).abs() / r;
                if d < 1.0 {
                    let f = 1.0 - d;
                    f * f * k * fl
                } else {
                    0.0
                }
            };
            let (lo, hi_l) = cols(cx - ho, cx - hi, c0, c1);
            self.light_run(sy, lo, hi_l, c, s_at, |sx| sx as f64 + 0.5 - cx <= 0.0);
            let (lo, hi_r) = cols(cx + hi, cx + ho, c0, c1);
            self.light_run(sy, lo, hi_r, c, s_at, |sx| sx as f64 + 0.5 - cx > 0.0);
        }
    }

    // ---- sprites, text, masks
    /// A little sprite from strings: rows like `["..##..", ".#oo#."]`, pal maps characters to colors;
    /// "." and " " are empty, characters missing from pal draw nothing. Top-left at (x, y).
    pub fn sprite(&mut self, rows: &[&str], pal: SpritePal, x: f64, y: f64, opts: &SpriteOpts) {
        let k = opts.scale;
        let a = opts.a;
        let w = rows.first().map_or(0, |r| r.chars().count()) as f64;
        let n = rows.len() as f64;
        for (r, row) in rows.iter().enumerate() {
            for (q, ch) in row.chars().enumerate() {
                if ch == '.' || ch == ' ' {
                    continue;
                }
                let c = match opts.tint {
                    Some(t) => t,
                    None => pal.iter().find(|(k, _)| *k == ch).map_or(0, |(_, c)| *c),
                };
                if c == 0 {
                    continue;
                }
                let col = if opts.flip { w - 1.0 - q as f64 } else { q as f64 };
                let row = if opts.flip_y { n - 1.0 - r as f64 } else { r as f64 };
                if k == 1.0 {
                    self.dot(x + col, y + row, c, a);
                } else {
                    self.rect(x + col * k, y + row * k, k, k, c, a);
                }
            }
        }
    }
    /// Pixel text. (x, y) is the top of the text, at the left, center or right. c may be a function of the
    /// font pixel (gx, gy).
    pub fn text(&mut self, s: &str, x: f64, y: f64, c: impl ColorArg2, opts: &TextOpts) {
        let k = opts.scale;
        let a = opts.a;
        let w = text_width(s, opts.font) * k;
        let left = js::round(match opts.align {
            Align::Center => x - w / 2.0,
            Align::Right => x - w,
            Align::Left => x,
        });
        let top = js::round(y);
        if let Some(ol) = opts.outline {
            raster_text(s, opts.font, |gx, gy| self.rect(left + gx * k - 1.0, top + gy * k - 1.0, k + 2.0, k + 2.0, ol, a));
        }
        if let Some(sh) = opts.shadow {
            raster_text(s, opts.font, |gx, gy| self.rect(left + gx * k + 1.0, top + gy * k + 1.0, k, k, sh, a));
        }
        raster_text(s, opts.font, |gx, gy| self.rect(left + gx * k, top + gy * k, k, k, c.at(gx, gy), a));
    }
    /// Size of text in pixels: [w, h].
    pub fn measure(&self, s: &str, opts: &TextOpts) -> [f64; 2] {
        let k = opts.scale;
        [text_width(s, opts.font) * k, font(opts.font).h as f64 * k]
    }
    /// Fill a mask with its top-left at (x, y). c and a may be functions of (mx, my).
    pub fn mask(&mut self, m: &Mask, x: f64, y: f64, c: impl ColorArg2, a: impl NumArg2) {
        for my in 0..m.h {
            for mx in 0..m.w {
                if m.data[my * m.w + mx] != 0 {
                    let (fx, fy) = (mx as f64, my as f64);
                    self.dot(x + fx, y + fy, c.at(fx, fy), a.at(fx, fy));
                }
            }
        }
    }
    /// The 1 px outline just outside a mask.
    pub fn outline(&mut self, m: &Mask, x: f64, y: f64, c: impl ColorArg2, a: impl NumArg2) {
        let at = |mx: i64, my: i64| mx >= 0 && my >= 0 && mx < m.w as i64 && my < m.h as i64 && m.data[my as usize * m.w + mx as usize] != 0;
        for my in -1..=m.h as i64 {
            for mx in -1..=m.w as i64 {
                if !at(mx, my) && (at(mx - 1, my) || at(mx + 1, my) || at(mx, my - 1) || at(mx, my + 1)) {
                    let (fx, fy) = (mx as f64, my as f64);
                    self.dot(x + fx, y + fy, c.at(fx, fy), a.at(fx, fy));
                }
            }
        }
    }
}

/// A painter's numbers as the fast paths use them: its frame's origin and width in whole numbers, its placement
/// (under `axis_aligned` only: `e` = cs * fx, ±1) and its clip box.
#[derive(Clone, Copy)]
struct Fast {
    ox: i64,
    oy: i64,
    w: usize,
    tx: f64,
    ty: f64,
    e: f64,
    cs: f64,
    clip: Option<(f64, f64)>,
}

impl Fast {
    /// The local x of column sx's pixel center: `from_x`'s value (a product with ±1 is exact in any order).
    #[inline]
    fn lx(&self, sx: i64) -> f64 {
        (sx as f64 + 0.5 - self.tx) * self.e
    }
    /// The local y of row sy's pixel center: `from_y`'s value.
    #[inline]
    fn ly(&self, sy: i64) -> f64 {
        (sy as f64 + 0.5 - self.ty) * self.cs
    }
    /// The screen x of local x.
    #[inline]
    fn sx(&self, lx: f64) -> f64 {
        self.tx + lx * self.e
    }
    /// Whether a local x / y passes the clip box.
    #[inline]
    fn clip_x(&self, lx: f64) -> bool {
        self.clip.is_none_or(|(cw, _)| lx >= 0.0 && lx < cw)
    }
    #[inline]
    fn clip_y(&self, ly: f64) -> bool {
        self.clip.is_none_or(|(_, ch)| ly >= 0.0 && ly < ch)
    }
    /// Columns x0..=x1 of row sy, all inside the frame.
    #[inline]
    fn run(&self, sy: i64, x0: i64, x1: i64) -> Run {
        let (fx0, y) = (x0 - self.ox, sy - self.oy);
        Run { sy, x0, x1, i0: y as usize * self.w + fx0 as usize, n: (x1 - x0) as usize, fx0: fx0 as i32, y: y as i32 }
    }
}

/// Screen columns x0..=x1 of row sy: buffer indices i0..=i0 + n, frame columns fx0..=fx0 + n of frame row y.
#[derive(Clone, Copy)]
struct Run {
    sy: i64,
    x0: i64,
    x1: i64,
    i0: usize,
    n: usize,
    fx0: i32,
    y: i32,
}

/// `hex()` for sprite palettes written with strings: `pal(&[('#', "#222034"), ...])`.
pub fn pal(entries: &[(char, &str)]) -> Vec<(char, u32)> {
    entries.iter().map(|&(c, h)| (c, hex(h))).collect()
}
