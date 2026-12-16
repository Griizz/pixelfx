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

/// The dither threshold of the cell (cx, cy) counted from the dither phase (the effect's origin cell).
#[inline]
fn bayer(cx: i64, cy: i64) -> f64 {
    BAYER[(((cy & 3) << 2) | (cx & 3)) as usize]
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
    /// The strength pixels drawn now emit light at (inside `glowing`); 0 outside.
    pub(crate) emit: f64,
    emit_depth: u32,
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
            emit: 0.0,
            emit_depth: 0,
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
        self.emit = 0.0;
        self.emit_depth = 0;
        self
    }

    /// Run `f`; the pixels it paints emit light at strength `k` (0 is none): each colour pixel's emission strength
    /// (`Frame::emission`) is what `k` was when it was drawn, times the effect's `light` option. Scopes nest and their
    /// strengths multiply. A pixel drawn outside a scope, or over one drawn inside, emits what its own drawing says: an
    /// opaque write replaces the emission, a blend mixes it by the same alpha as the colour.
    pub fn glowing<R>(&mut self, k: f64, f: impl FnOnce(&mut Painter<'a>) -> R) -> R {
        let saved = self.emit;
        let k = k.max(0.0);
        self.emit = if self.emit_depth == 0 { k } else { saved * k };
        self.emit_depth += 1;
        let r = f(self);
        self.emit = saved;
        self.emit_depth -= 1;
        r
    }
    /// The emission strength of what is drawn now: the scopes' times the effect's light strength; 0 outside a scope.
    /// Code that writes `Frame::color` itself passes it to `Frame::emit_put` and `emit_blend`.
    #[inline]
    pub fn emit_strength(&self) -> f32 {
        (self.emit * self.light_k).max(0.0) as f32
    }
    /// Whether a `glowing` scope is open: what is drawn now emits light, so a raw glow beside it would double it.
    pub fn emitting(&self) -> bool {
        self.emit_depth > 0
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
    /// The cell of the effect's origin (the placement, floored): the ordered dither counts its pixels from it, so a
    /// dithered drawing keeps its pattern wherever the origin sits in the frame. A painter nobody placed has it at
    /// the frame's (0, 0). Each instance draws with a painter of its own, so every one dithers from its own origin.
    #[inline]
    pub(crate) fn phase(&self) -> (i64, i64) {
        (self.tx.floor() as i64, self.ty.floor() as i64)
    }
    /// The dither threshold of screen pixel (sx, sy), counted from the effect's origin cell.
    #[inline]
    fn threshold(&self, sx: i64, sy: i64) -> f64 {
        let (px, py) = self.phase();
        bayer(sx.wrapping_sub(px), sy.wrapping_sub(py))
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
    /// Where local (x, y) sits from the placement's origin, in screen pixels: `to_x` without the origin, so it
    /// does not depend on where the frame's origin is.
    #[inline]
    pub fn offset_x(&self, x: f64, y: f64) -> f64 {
        let (cs, sn) = self.snapped();
        x * self.fx * cs - y * sn
    }
    /// `offset_x` for y.
    #[inline]
    pub fn offset_y(&self, x: f64, y: f64) -> f64 {
        let (cs, sn) = self.snapped();
        x * self.fx * sn + y * cs
    }
    /// The placement's cosine and sine with the rounding noise of a quarter or half turn (cos(PI / 2) is 6e-17, not
    /// 0) taken out: left in, it would push a box edge lying on a pixel line a whole pixel out of its cell.
    #[inline]
    fn snapped(&self) -> (f64, f64) {
        let snap = |v: f64| if v.abs() < 1e-15 { 0.0 } else { v };
        (snap(self.cs), snap(self.sn))
    }
    #[inline]
    pub fn from_x(&self, sx: f64, sy: f64) -> f64 {
        self.xform().x(sx, sy)
    }
    #[inline]
    pub fn from_y(&self, sx: f64, sy: f64) -> f64 {
        self.xform().y(sx, sy)
    }
    /// The placement as a value, for closures that cannot borrow the painter.
    #[inline]
    fn xform(&self) -> Xform {
        Xform { tx: self.tx, ty: self.ty, fx: self.fx, cs: self.cs, sn: self.sn }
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
    pub(crate) fn write_index(&self, sx: f64, sy: f64) -> Option<(usize, i32, i32)> {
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
        if a < 1.0 && a <= self.threshold(js::i32(sx) as i64, js::i32(sy) as i64) {
            return;
        }
        if let Some((i, x, y)) = self.write_index(sx, sy) {
            self.frame.color[i] = c;
            self.frame.mark_color(x, y, x, y);
            self.frame.emit_put(i, self.emit_strength());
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
        self.frame.emit_blend(i, self.emit_strength(), a as f32);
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
            let sx = self.offset_x(x, y);
            let sy = self.offset_y(x, y);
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
        // Measured from the placement's whole pixel, so a whole origin cannot move an edge across a pixel.
        let (wx, wy) = (self.tx.floor(), self.ty.floor());
        let (fx, fy) = (self.tx - wx, self.ty - wy);
        let sx0 = js::max(wx + (ax + fx).floor(), self.ox);
        let sx1 = js::min(wx + (bx + fx).ceil(), self.ox + self.w - 1.0);
        let sy0 = js::max(wy + (ay + fy).floor(), self.oy);
        let sy1 = js::min(wy + (by + fy).ceil(), self.oy + self.h - 1.0);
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
            self.frame.emit_fill(r.i0, r.i0 + r.n, self.emit_strength());
            return;
        }
        let (mut lo, mut hi) = (i64::MAX, i64::MIN);
        let (px, py) = (self.tx.floor() as i64, self.ty.floor() as i64);
        for (sx, d) in (r.x0..=r.x1).zip(buf) {
            if a > bayer(sx.wrapping_sub(px), r.sy.wrapping_sub(py)) {
                *d = c;
                lo = lo.min(sx);
                hi = sx;
            }
        }
        if lo <= hi {
            self.frame.mark_color(r.fx0 + (lo - r.x0) as i32, r.y, r.fx0 + (hi - r.x0) as i32, r.y);
            let k = self.emit_strength();
            if self.frame.tracks_emit(k) {
                for sx in lo..=hi {
                    if a > bayer(sx.wrapping_sub(px), r.sy.wrapping_sub(py)) {
                        self.frame.emit_put(r.i0 + (sx - r.x0) as usize, k);
                    }
                }
            }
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
            let k = p.emit_strength();
            if solid {
                p.frame.emit_fill(run.i0, run.i0 + run.n, k);
            } else if p.frame.tracks_emit(k) {
                for i in run.i0..=run.i0 + run.n {
                    p.frame.emit_blend(i, k, a as f32);
                }
            }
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
            if (!(a < 1.0) || a > self.threshold(sx, sy)) && x >= 0 && y >= 0 && x < w && y < h && self.clip_ok(sx, sy) {
                self.frame.color[(y * w + x) as usize] = c;
                self.frame.mark_color(x as i32, y as i32, x as i32, y as i32);
                self.frame.emit_put((y * w + x) as usize, self.emit_strength());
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
            return self.glow_runs((x, y), (cx, cy), r, c, k, fl, (x0, x1, y0, y1));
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
        let xa = (js::min(ax, bx) - r).floor();
        let xb = (js::max(ax, bx) + r).ceil();
        let ya = (js::min(ay, by) - r).floor();
        let yb = (js::max(ay, by) + r).ceil();
        let fl = self.fade * self.light_k;
        if [ax, ay, bx, by, r, k, fl].iter().all(|v| v.is_finite()) {
            return self.glow_line_runs([x0, y0, x1, y1], [ax, ay, dx, dy], r, c, k, fl, (xa, xb, ya, yb));
        }
        let l2 = dx * dx + dy * dy;
        let l2 = if l2 == 0.0 || l2.is_nan() { 1e-9 } else { l2 };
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
            return self.glow_ring_runs((x, y), (cx, cy), big_r, r, c, k, fl, bounds);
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
    /// `glow` with finite numbers: only the rows and columns bright enough to add light. `at` is the centre in local
    /// space, `(cx, cy)` on screen: the screen one only picks the rows and columns to visit, the distances are
    /// measured in local space, so the light does not depend on where the origin sits in the frame.
    #[allow(clippy::too_many_arguments)]
    fn glow_runs(&mut self, at: (f64, f64), (cx, cy): (f64, f64), r: f64, c: u32, k: f64, fl: f64, (x0, x1, y0, y1): (f64, f64, f64, f64)) {
        let Some(reach) = Self::glow_reach(k, fl) else { return };
        let Some((c0, c1, r0, r1)) = self.in_frame(x0, x1, y0, y1) else { return };
        let xf = self.xform();
        for sy in r0..=r1 {
            let dy = (sy as f64 + 0.5 - cy) / r;
            if dy.abs() > reach + 1e-6 {
                continue;
            }
            let half = (reach * reach - dy * dy).max(0.0).sqrt() * r;
            let (lo, hi) = cols(cx - half, cx + half, c0, c1);
            let s_at = |sx: i64| {
                let (px, py) = (sx as f64 + 0.5, sy as f64 + 0.5);
                let (lx, ly) = ((xf.x(px, py) - at.0) / r, (xf.y(px, py) - at.1) / r);
                let d = lx * lx + ly * ly;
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
    /// `glow_line` with finite numbers: per row, only the columns near enough to the segment to add light. `local` is
    /// the segment's ends in local space, `seg` = ax, ay, dx, dy on screen: the screen one only picks the rows and
    /// columns to visit, the distances are measured in local space.
    #[allow(clippy::too_many_arguments)]
    fn glow_line_runs(&mut self, local: [f64; 4], seg: [f64; 4], r: f64, c: u32, k: f64, fl: f64, (x0, x1, y0, y1): (f64, f64, f64, f64)) {
        let [ax, ay, dx, dy] = seg;
        let [lax, lay, lbx, lby] = local;
        let (ldx, ldy) = (lbx - lax, lby - lay);
        let l2 = ldx * ldx + ldy * ldy;
        let l2 = if l2 == 0.0 || l2.is_nan() { 1e-9 } else { l2 };
        let xf = self.xform();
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
                let (lx, ly) = (xf.x(px, py), xf.y(px, py));
                let u = clamp01(((lx - lax) * ldx + (ly - lay) * ldy) / l2);
                let ex = lax + ldx * u - lx;
                let ey = lay + ldy * u - ly;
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
    /// light, left of the center and right of it. `at` is the centre in local space, `(cx, cy)` on screen: the screen
    /// one only picks the rows and columns to visit, the distances are measured in local space.
    #[allow(clippy::too_many_arguments)]
    fn glow_ring_runs(&mut self, at: (f64, f64), (cx, cy): (f64, f64), big_r: f64, r: f64, c: u32, k: f64, fl: f64, (x0, x1, y0, y1): (f64, f64, f64, f64)) {
        let Some(reach) = Self::glow_reach(k, fl) else { return };
        let Some((c0, c1, r0, r1)) = self.in_frame(x0, x1, y0, y1) else { return };
        let xf = self.xform();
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
                let (px, py) = (sx as f64 + 0.5, sy as f64 + 0.5);
                let d = (js::hypot(xf.x(px, py) - at.0, xf.y(px, py) - at.1) - big_r).abs() / r;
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

/// A placement: where local space sits in the frame (`Painter::place`).
#[derive(Clone, Copy)]
struct Xform {
    tx: f64,
    ty: f64,
    fx: f64,
    cs: f64,
    sn: f64,
}

impl Xform {
    /// The local x of screen point (sx, sy): `Painter::from_x`.
    #[inline]
    fn x(&self, sx: f64, sy: f64) -> f64 {
        let dx = sx - self.tx;
        let dy = sy - self.ty;
        (dx * self.cs + dy * self.sn) * self.fx
    }
    /// The local y of screen point (sx, sy): `Painter::from_y`.
    #[inline]
    fn y(&self, sx: f64, sy: f64) -> f64 {
        let dx = sx - self.tx;
        let dy = sy - self.ty;
        -dx * self.sn + dy * self.cs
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::fx::{clear_frame, create_frame, create_split_frame};
    use crate::core::testkit::{art, drawn};
    use std::f64::consts::PI;

    const RED: u32 = 0xffff0000;
    const GREEN: u32 = 0xff00ff00;
    const BLUE: u32 = 0xff0000ff;
    const WHITE: u32 = 0xffffffff;

    fn pic(rows: &[&str]) -> String {
        rows.join("\n")
    }

    /// The colour buffer being painted as rows: the character `key` gives for each colour, '.' for none, '?' for a
    /// colour not in `key`.
    fn colours(f: &Frame, key: &[(u32, char)]) -> String {
        let row = |row: &[u32]| row.iter().map(|&c| if c == 0 { '.' } else { key.iter().find(|k| k.0 == c).map_or('?', |k| k.1) }).collect::<String>();
        f.color.chunks(f.w).map(row).collect::<Vec<_>>().join("\n")
    }

    /// A fresh frame (not split, origin 0, 0) painted by `draw`.
    fn paint(w: usize, h: usize, draw: impl FnOnce(&mut Painter)) -> Frame {
        let mut f = create_frame(w, h, 0, 0);
        draw(&mut Painter::new(&mut f));
        f
    }

    fn red(c: u32) -> u32 {
        (c >> 16) & 255
    }

    // ---- layer routing

    type Draw = fn(&mut Painter);

    macro_rules! draws {
        ($($name:literal => |$p:ident| $body:expr),* $(,)?) => {
            vec![$(($name, (|$p: &mut Painter| { $body; }) as Draw)),*]
        };
    }

    /// Every primitive that paints colour, once with arguments the fast paths take and once with closures that
    /// force the per-pixel path, each drawing something inside a 12 x 12 frame.
    fn colour_prims() -> Vec<(&'static str, Draw)> {
        draws! {
            "put" => |p| p.put(5.0, 5.0, RED, 1.0),
            "px" => |p| p.px(5.5, 5.5, RED),
            "dot" => |p| p.dot(5.0, 5.0, RED, 1.0),
            "blend" => |p| p.blend(5.0, 5.0, RED, 0.5),
            "blend_px" => |p| p.blend_px(5.0, 5.0, RED, 0.5),
            "disc (fast)" => |p| p.disc(6.0, 6.0, 3.0, RED, 1.0),
            "disc (per pixel)" => |p| p.disc(6.0, 6.0, 3.0, |_: f64, _: f64| RED, |_: f64, _: f64| 1.0),
            "disc (one pixel)" => |p| p.disc(6.0, 6.0, 0.3, RED, 1.0),
            "line (fast)" => |p| p.line(1.0, 1.0, 9.0, 5.0, RED, 1.0),
            "line (per pixel)" => |p| p.line(1.0, 1.0, 9.0, 5.0, |_: f64| RED, |_: f64| 1.0),
            "polyline" => |p| p.polyline(&[[1.0, 1.0], [9.0, 1.0], [9.0, 9.0]], RED, 1.0),
            "beam" => |p| p.beam(2.0, 2.0, 9.0, 6.0, 2.0, RED, 1.0),
            "circle (fast)" => |p| p.circle(6.0, 6.0, 3.0, RED, 1.0),
            "circle (per pixel)" => |p| p.circle(6.0, 6.0, 3.0, |_: f64, _: f64| RED, |_: f64, _: f64| 1.0),
            "circle (one pixel)" => |p| p.circle(6.0, 6.0, 0.5, RED, 1.0),
            "ellipse" => |p| p.ellipse(6.0, 6.0, 4.0, 2.0, RED, 1.0),
            "ring (fast)" => |p| p.ring(6.0, 6.0, 4.0, 2.0, RED, 1.0),
            "ring (per pixel)" => |p| p.ring(6.0, 6.0, 4.0, 2.0, |_: f64, _: f64| RED, |_: f64, _: f64| 1.0),
            "arc" => |p| p.arc(6.0, 6.0, 4.0, 2.0, 0.0, 3.0, RED, 1.0),
            "rect" => |p| p.rect(2.0, 3.0, 5.0, 4.0, RED, 1.0),
            "poly (fast)" => |p| p.poly(&[[2.0, 2.0], [10.0, 3.0], [5.0, 10.0]], RED, 1.0),
            "poly (per pixel)" => |p| p.poly(&[[2.0, 2.0], [10.0, 3.0], [5.0, 10.0]], |_: f64, _: f64| RED, |_: f64, _: f64| 1.0),
            "tri" => |p| p.tri(2.0, 2.0, 10.0, 3.0, 5.0, 10.0, RED, 1.0),
            "shade" => |p| p.shade(2.0, 2.0, 6.0, 6.0, |_, _, o| {
                o.c = RED;
                0
            }),
            "each" => |p| p.each(2.0, 2.0, 6.0, 6.0, |p, _, _, sx, sy| p.put(sx, sy, RED, 1.0)),
            "sprite" => |p| p.sprite(&["#.#", ".#."], &[('#', RED)], 3.0, 3.0, &SpriteOpts::default()),
            "text" => |p| p.text("I", 2.0, 2.0, RED, &TextOpts::default()),
            "mask" => |p| p.mask(&Mask { w: 2, h: 2, data: vec![1, 1, 1, 1] }, 3.0, 3.0, RED, 1.0),
            "outline" => |p| p.outline(&Mask { w: 2, h: 2, data: vec![1, 1, 1, 1] }, 3.0, 3.0, RED, 1.0),
        }
    }

    /// Every primitive that adds light, inside a 12 x 12 frame.
    fn light_prims() -> Vec<(&'static str, Draw)> {
        draws! {
            "add" => |p| p.add(5.0, 5.0, WHITE, 1.0),
            "light" => |p| p.light(5.5, 5.5, WHITE, 1.0),
            "glow" => |p| p.glow(6.0, 6.0, 4.0, WHITE, 1.0),
            "glow_line" => |p| p.glow_line(3.0, 6.0, 9.0, 6.0, 3.0, WHITE, 1.0),
            "glow_ring" => |p| p.glow_ring(6.0, 6.0, 3.0, 2.0, WHITE, 1.0),
        }
    }

    #[test]
    fn every_colour_primitive_writes_only_the_layer_on() {
        for (name, draw) in colour_prims() {
            let mut reference = create_split_frame(12, 12, 0, 0);
            draw(&mut Painter::new(&mut reference));
            let want = reference.pixels(Layer::Base).to_vec();
            assert!(want.iter().any(|&c| c != 0), "{name} paints nothing on Base");
            assert!(reference.pixels(Layer::Light).iter().all(|&c| c == 0), "{name} writes light");
            for layer in Layer::COLORS {
                let mut f = create_split_frame(12, 12, 0, 0);
                let mut p = Painter::new(&mut f);
                p.on(layer);
                draw(&mut p);
                assert_eq!(drawn(&f), vec![layer], "{name} on {layer:?}");
                assert!(f.pixels(layer) == want.as_slice(), "{name} on {layer:?} paints other pixels than on Base");
            }
        }
    }

    #[test]
    fn every_light_primitive_writes_only_light_whatever_layer_is_on() {
        for (name, draw) in light_prims() {
            let mut reference = create_split_frame(12, 12, 0, 0);
            draw(&mut Painter::new(&mut reference));
            let want = reference.pixels(Layer::Light).to_vec();
            assert!(want.iter().any(|&c| c != 0), "{name} adds no light");
            for layer in Layer::ALL {
                let mut f = create_split_frame(12, 12, 0, 0);
                let mut p = Painter::new(&mut f);
                p.on(layer);
                draw(&mut p);
                assert_eq!(drawn(&f), vec![Layer::Light], "{name} on {layer:?}");
                assert!(f.pixels(Layer::Light) == want.as_slice(), "{name} on {layer:?} adds other light than on Base");
            }
        }
    }

    #[test]
    fn shade_puts_its_colour_on_the_layer_on_and_its_light_on_light() {
        for layer in Layer::COLORS {
            let mut f = create_split_frame(6, 6, 0, 0);
            let mut p = Painter::new(&mut f);
            p.on(layer);
            p.shade(0.0, 0.0, 3.0, 3.0, |_, _, o| {
                o.c = RED;
                o.k = 0.5;
                0
            });
            assert_eq!(drawn(&f), vec![layer, Layer::Light], "shade with light on {layer:?}");
        }
    }

    #[test]
    fn on_does_nothing_in_a_frame_that_is_not_split() {
        let prims: Vec<_> = colour_prims().into_iter().chain(light_prims()).collect();
        for (name, draw) in prims {
            let mut base = create_frame(12, 12, 0, 0);
            draw(&mut Painter::new(&mut base));
            for layer in Layer::ALL {
                let mut f = create_frame(12, 12, 0, 0);
                let mut p = Painter::new(&mut f);
                p.on(layer);
                assert_eq!(p.layer(), Layer::Base, "{name}: on({layer:?}) moved a frame that is not split");
                draw(&mut p);
                assert!(f.color == base.color && f.light == base.light, "{name}: on({layer:?}) changed what is painted");
                assert!(f.pixels(Layer::Back).is_empty() && f.pixels(Layer::Front).is_empty(), "{name}: on({layer:?}) made a layer");
            }
        }
    }

    #[test]
    fn on_light_leaves_colour_going_to_the_layer_before() {
        let mut f = create_split_frame(6, 6, 0, 0);
        let mut p = Painter::new(&mut f);
        p.on(Layer::Front);
        p.on(Layer::Light);
        assert_eq!(p.layer(), Layer::Front);
        p.put(2.0, 2.0, RED, 1.0);
        assert_eq!(drawn(&f), vec![Layer::Front]);
    }

    #[test]
    fn layers_keep_their_pixels_across_switches() {
        let mut f = create_split_frame(4, 1, 0, 0);
        let mut p = Painter::new(&mut f);
        p.on(Layer::Back);
        p.put(0.0, 0.0, RED, 1.0);
        p.on(Layer::Base);
        p.put(1.0, 0.0, GREEN, 1.0);
        p.on(Layer::Front);
        p.put(2.0, 0.0, BLUE, 1.0);
        p.on(Layer::Back);
        p.put(3.0, 0.0, RED, 1.0);
        assert_eq!(f.pixels(Layer::Back), &[RED, 0, 0, RED]);
        assert_eq!(f.pixels(Layer::Base), &[0, GREEN, 0, 0]);
        assert_eq!(f.pixels(Layer::Front), &[0, 0, BLUE, 0]);
        // A clear wipes every layer, the ones off included.
        clear_frame(&mut f);
        assert!(drawn(&f).is_empty());
    }

    // ---- raw writes and single pixels

    #[test]
    fn put_overwrites_with_the_colour_whole_and_zero_never_erases() {
        let f = paint(3, 1, |p| {
            p.put(0.0, 0.0, RED, 1.0);
            p.put(0.0, 0.0, BLUE, 1.0);
            p.put(1.0, 0.0, GREEN, 1.0);
            p.put(1.0, 0.0, 0, 1.0);
            p.px(2.0, 0.0, GREEN);
            p.px(2.0, 0.0, 0);
        });
        assert_eq!(f.color, vec![BLUE, GREEN, GREEN]);
    }

    #[test]
    fn put_outside_the_frame_is_dropped_and_never_wraps_to_another_row() {
        let f = paint(8, 4, |p| {
            p.put(8.0, 0.0, RED, 1.0);
            p.put(-1.0, 1.0, RED, 1.0);
            p.put(0.0, 4.0, RED, 1.0);
            p.put(0.0, -1.0, RED, 1.0);
            p.add(8.0, 0.0, WHITE, 1.0);
            p.add(-1.0, 1.0, WHITE, 1.0);
        });
        assert!(f.color.iter().chain(&f.light).all(|&c| c == 0));
        // And rects and discs crossing an edge keep what is inside only.
        let f = paint(8, 4, |p| p.rect(-2.0, 1.0, 4.0, 1.0, RED, 1.0));
        assert_eq!(art(&f, Layer::Base), pic(&["........", "##......", "........", "........"]));
    }

    #[test]
    fn the_frame_origin_offsets_screen_coordinates() {
        let mut f = create_frame(4, 4, -2, -2);
        let mut p = Painter::new(&mut f);
        p.put(-2.0, -2.0, RED, 1.0);
        p.put(1.0, 1.0, BLUE, 1.0);
        p.put(2.0, 2.0, GREEN, 1.0);
        p.put(-3.0, -3.0, GREEN, 1.0);
        p.px(-1.5, 0.5, WHITE);
        assert_eq!(f.color[0], RED);
        assert_eq!(f.color[15], BLUE);
        assert_eq!(f.color[2 * 4], WHITE);
        assert_eq!(f.color.iter().filter(|&&c| c != 0).count(), 3);
    }

    #[test]
    fn px_paints_the_cell_that_holds_the_point() {
        let f = paint(4, 4, |p| {
            p.px(2.7, 3.2, RED);
            p.px(0.0, 0.0, RED);
            p.px(1.999, 1.999, RED);
        });
        assert_eq!(art(&f, Layer::Base), pic(&["#...", ".#..", "....", "..#."]));
        // A cell left of 0 is a cell, not 0.
        let f = paint(4, 4, |p| p.px(-0.5, 1.0, RED));
        assert!(f.color.iter().all(|&c| c == 0));
    }

    #[test]
    fn dot_draws_nothing_at_alpha_zero_and_everything_from_one() {
        let f = paint(4, 1, |p| {
            p.dot(0.0, 0.0, RED, 0.0);
            p.dot(1.0, 0.0, RED, -1.0);
            p.dot(2.0, 0.0, RED, 1.0);
            p.dot(3.0, 0.0, RED, 7.0);
        });
        assert_eq!(f.color, vec![0, 0, RED, RED]);
    }

    #[test]
    fn get_reads_the_colour_under_a_local_point() {
        let mut f = create_frame(4, 4, 0, 0);
        let mut p = Painter::new(&mut f);
        p.px(2.0, 3.0, RED);
        assert_eq!(p.get(2.7, 3.2), RED);
        assert_eq!(p.get(1.0, 3.0), 0);
        assert_eq!(p.get(-1.0, 0.0), 0);
        assert_eq!(p.get(9.0, 9.0), 0);
    }

    #[test]
    fn get_reads_back_a_placed_point_in_a_frame_with_an_origin() {
        // The frame's top-left is screen (-2, -3): screen (0, 0) is buffer cell (2, 3).
        let mut f = create_frame(6, 6, -2, -3);
        let mut p = Painter::new(&mut f);
        p.px(0.5, 0.5, RED);
        assert_eq!(p.get(0.7, 0.2), RED);
        assert_eq!(p.get(1.5, 0.5), 0);
        // Mirrored about x = 1, local (2, 0) is screen (-2, 1): buffer cell (0, 4).
        p.place(1.0, 1.0, true, 0.0);
        p.px(2.0, 0.0, GREEN);
        assert_eq!(p.get(2.5, 0.5), GREEN);
        assert_eq!(p.get(1.5, 0.5), 0);
        assert_eq!(f.color[3 * 6 + 2], RED);
        assert_eq!(f.color[4 * 6], GREEN);
    }

    // ---- fade: alpha by ordered dither

    #[test]
    fn alpha_is_an_ordered_dither_never_a_blend() {
        let fill = |a: f64| {
            paint(4, 4, |p| {
                for y in 0..4 {
                    for x in 0..4 {
                        p.put(x as f64, y as f64, RED, a);
                    }
                }
            })
        };
        assert_eq!(art(&fill(0.0), Layer::Base), pic(&["....", "....", "....", "...."]));
        assert_eq!(art(&fill(1.0), Layer::Base), pic(&["####", "####", "####", "####"]));
        assert_eq!(art(&fill(0.5), Layer::Base), pic(&["#.#.", ".#.#", "#.#.", ".#.#"]));
        assert_eq!(art(&fill(0.25), Layer::Base), pic(&["#.#.", "....", "#.#.", "...."]));
        // A pixel that passes the dither is the colour itself.
        assert!(fill(0.5).color.iter().all(|&c| c == 0 || c == RED));
    }

    #[test]
    fn the_dither_follows_screen_coordinates_not_frame_coordinates() {
        let mut f = create_frame(4, 4, 1, 0);
        let mut p = Painter::new(&mut f);
        for y in 0..4 {
            for x in 1..5 {
                p.put(x as f64, y as f64, RED, 0.5);
            }
        }
        assert_eq!(art(&f, Layer::Base), pic(&[".#.#", "#.#.", ".#.#", "#.#."]));
    }

    /// A dithered drawing from each primitive that dithers, around local (0, 0): per pixel, row spans (constant
    /// colour and alpha) and the shape loops.
    fn dithered_prims() -> Vec<(&'static str, Draw)> {
        draws! {
            "dot" => |p| for i in 0..12 { p.dot(f64::from(i), f64::from(i % 5), RED, 0.4) },
            "beam" => |p| p.beam(-8.0, -3.0, 8.0, 4.0, 4.0, RED, 0.4),
            "ellipse" => |p| p.ellipse(0.0, 0.0, 8.0, 5.0, RED, 0.4),
            "arc" => |p| p.arc(0.0, 0.0, 8.0, 3.0, 0.5, 4.0, RED, 0.4),
            "circle (fast)" => |p| p.circle(0.0, 0.0, 8.0, RED, 0.4),
            "circle (per pixel)" => |p| p.circle(0.0, 0.0, 8.0, |_: f64, _: f64| RED, |_: f64, _: f64| 0.4),
            "ring (per pixel)" => |p| p.ring(0.0, 0.0, 8.0, 3.0, |_: f64, _: f64| RED, |_: f64, _: f64| 0.4),
            "ring (fast)" => |p| p.ring(0.0, 0.0, 8.0, 3.0, RED, 0.4),
            "line (fast)" => |p| p.line(-9.0, -7.0, 8.0, 6.0, RED, 0.4),
            "line (per pixel)" => |p| p.line(-9.0, -7.0, 8.0, 6.0, |_: f64| RED, |_: f64| 0.4),
            "polyline" => |p| p.polyline(&[[-8.0, -8.0], [8.0, -6.0], [7.0, 8.0]], RED, 0.4),
            "rect" => |p| p.rect(-6.0, -5.0, 12.0, 9.0, RED, 0.4),
            "poly (fast)" => |p| p.poly(&[[-8.0, -7.0], [8.0, -5.0], [1.0, 8.0]], RED, 0.4),
            "tri" => |p| p.tri(-8.0, -7.0, 8.0, -5.0, 1.0, 8.0, RED, 0.4),
            "shade" => |p| p.shade(-6.0, -6.0, 6.0, 6.0, |_, _, o| {
                o.c = RED;
                o.a = 0.4;
                0
            }),
            "text" => |p| p.text("HI", -5.0, -3.0, RED, &TextOpts { a: 0.4, shadow: Some(BLUE), ..TextOpts::default() }),
            "mask" => |p| p.mask(&Mask { w: 8, h: 8, data: vec![1; 64] }, -4.0, -4.0, RED, 0.4),
        }
    }

    /// What `draw` paints into a 48 x 48 frame with the effect's origin at (x, y).
    fn dithered_at(draw: Draw, x: f64, y: f64) -> Frame {
        paint(48, 48, |p| {
            p.place(x, y, false, 0.0);
            draw(p);
        })
    }

    /// The lit pixels of a frame as (x, y, colour).
    fn lit(f: &Frame) -> Vec<(i64, i64, u32)> {
        (0..f.w * f.h).filter(|&i| f.color[i] != 0).map(|i| ((i % f.w) as i64, (i / f.w) as i64, f.color[i])).collect()
    }

    #[test]
    fn a_dithered_drawing_translates_exactly_when_its_origin_moves_whatever_the_offset_mod_4() {
        for (name, draw) in dithered_prims() {
            let (x, y) = (20.25, 21.75);
            let base = lit(&dithered_at(draw, x, y));
            // the same drawing at full alpha: the dither must have thinned it
            let solid = lit(&paint(48, 48, |p| {
                p.place(x, y, false, 0.0);
                p.fade = 10.0;
                draw(p);
            }));
            assert!(!base.is_empty() && base.len() < solid.len(), "{name}: the test drawing is not dithered ({} of {})", base.len(), solid.len());
            for (dx, dy) in [(1, 0), (0, 1), (2, 3), (3, 1), (5, 2), (6, 7), (4, 8), (7, 5)] {
                let moved = lit(&dithered_at(draw, x + f64::from(dx), y + f64::from(dy)));
                // `lit` lists row by row, which a shift by whole cells keeps
                let want: Vec<_> = base.iter().map(|&(px, py, c)| (px + i64::from(dx), py + i64::from(dy), c)).collect();
                assert_eq!(moved, want, "{name}: origin moved by ({dx}, {dy})");
            }
        }
    }

    #[test]
    fn the_dither_counts_from_the_floored_origin_cell_where_the_threshold_is_lowest() {
        // `put` stays in screen space; the origin cell passes any alpha above 0, its right neighbour does not
        for (x, y) in [(0.0, 0.0), (5.0, 3.0), (6.0, 9.0), (7.75, 7.5), (13.0, 2.25)] {
            let f = paint(16, 16, |p| {
                p.place(x, y, false, 0.0);
                p.put(x.floor(), y.floor(), RED, 0.05);
                p.put(x.floor() + 1.0, y.floor(), RED, 0.05);
            });
            assert_eq!(lit(&f), vec![(x.floor() as i64, y.floor() as i64, RED)], "origin ({x}, {y})");
        }
    }

    #[test]
    fn fade_multiplies_the_alpha_of_every_colour_write() {
        let f = paint(4, 4, |p| {
            p.fade = 0.5;
            p.rect(0.0, 0.0, 4.0, 4.0, RED, 1.0);
        });
        assert_eq!(art(&f, Layer::Base), pic(&["#.#.", ".#.#", "#.#.", ".#.#"]));
        let f = paint(4, 4, |p| {
            p.fade = 0.5;
            p.rect(0.0, 0.0, 4.0, 4.0, RED, 0.5);
        });
        assert_eq!(art(&f, Layer::Base), pic(&["#.#.", "....", "#.#.", "...."]));
        let f = paint(4, 4, |p| {
            p.fade = 0.0;
            p.rect(0.0, 0.0, 4.0, 4.0, RED, 1.0);
            p.glow(2.0, 2.0, 4.0, WHITE, 1.0);
        });
        assert!(f.color.iter().chain(&f.light).all(|&c| c == 0));
    }

    // ---- light

    #[test]
    fn add_sums_light_per_channel_and_clamps_at_255() {
        let f = paint(2, 1, |p| {
            p.add(0.0, 0.0, 0xff80c040, 1.0);
            p.add(0.0, 0.0, 0xff80c040, 1.0);
            p.add(1.0, 0.0, WHITE, 0.5);
        });
        assert_eq!(f.light, vec![0xffffff80, 0xff7f7f7f]);
        assert!(f.color.iter().all(|&c| c == 0), "light must not touch the colour");
    }

    #[test]
    fn many_glows_saturate_at_255_instead_of_wrapping() {
        let f = paint(8, 8, |p| {
            for _ in 0..8 {
                p.glow(4.0, 4.0, 3.0, WHITE, 1.0);
            }
        });
        assert_eq!(f.light[3 * 8 + 3], WHITE);
    }

    #[test]
    fn fade_and_light_k_scale_the_light_added() {
        let f = paint(3, 1, |p| {
            p.fade = 0.5;
            p.add(0.0, 0.0, WHITE, 1.0);
            p.fade = 1.0;
            p.light_k = 0.5;
            p.add(1.0, 0.0, WHITE, 1.0);
            p.fade = 0.5;
            p.add(2.0, 0.0, WHITE, 1.0);
        });
        assert_eq!(f.light, vec![0xff7f7f7f, 0xff7f7f7f, 0xff3f3f3f]);
        let f = paint(3, 1, |p| {
            p.light_k = 0.0;
            p.add(0.0, 0.0, WHITE, 1.0);
        });
        assert!(f.light.iter().all(|&c| c == 0));
    }

    #[test]
    fn glow_is_brightest_at_the_centre_symmetric_and_dark_from_radius_r() {
        let f = paint(16, 16, |p| p.glow(8.0, 8.0, 5.0, WHITE, 1.0));
        let at = |x: usize, y: usize| f.light[y * 16 + x];
        let peak = red(at(7, 7));
        assert!(peak > 0);
        for y in 0..16 {
            for x in 0..16 {
                let v = at(x, y);
                let dist = (x as f64 + 0.5 - 8.0).hypot(y as f64 + 0.5 - 8.0);
                assert!(red(v) <= peak, "({x},{y}) is brighter than the centre");
                assert!(v == at(15 - x, y) && v == at(x, 15 - y) && v == at(y, x), "({x},{y}) breaks the symmetry");
                if dist >= 5.0 {
                    assert_eq!(v, 0, "({x},{y}) lies {dist} from the centre, past r");
                }
                if dist <= 3.0 {
                    assert_eq!(v, 0xff000000 | (red(v) * 0x010101), "({x},{y}) is not a lit grey");
                    assert!(red(v) > 0, "({x},{y}) lies {dist} from the centre and gets no light");
                }
            }
        }
        for x in 8..15 {
            assert!(at(x + 1, 7) <= at(x, 7), "the glow grows again going out along row 7 at x = {x}");
        }
    }

    #[test]
    fn glow_strength_follows_k_and_its_colour_the_colour() {
        let strong = paint(16, 16, |p| p.glow(8.0, 8.0, 5.0, WHITE, 1.0));
        let weak = paint(16, 16, |p| p.glow(8.0, 8.0, 5.0, WHITE, 0.5));
        let (s, w) = (red(strong.light[7 * 16 + 7]), red(weak.light[7 * 16 + 7]));
        assert!(w > 0 && (2 * w).abs_diff(s) <= 1, "half the k gives {w} against {s}");
        let tinted = paint(16, 16, |p| p.glow(8.0, 8.0, 5.0, RED, 1.0));
        assert_eq!(tinted.light[7 * 16 + 7] & 0x0000_ffff, 0);
        assert_eq!(red(tinted.light[7 * 16 + 7]), s);
        // No glow smaller than a pixel, none too faint to see.
        let none = paint(16, 16, |p| {
            p.glow(8.0, 8.0, 0.5, WHITE, 1.0);
            p.glow(8.0, 8.0, 5.0, WHITE, 0.004);
            p.glow_line(2.0, 8.0, 12.0, 8.0, 0.5, WHITE, 1.0);
            p.glow_ring(8.0, 8.0, 4.0, 0.5, WHITE, 1.0);
        });
        assert!(none.light.iter().all(|&c| c == 0));
    }

    #[test]
    fn glow_line_lights_around_a_segment_evenly_along_it() {
        let f = paint(16, 16, |p| p.glow_line(4.0, 8.0, 12.0, 8.0, 4.0, WHITE, 1.0));
        let at = |x: usize, y: usize| red(f.light[y * 16 + x]);
        for y in 0..16 {
            for x in 0..16 {
                // The distance from the pixel's center to the segment from (4, 8) to (12, 8).
                let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                let dist = (px.clamp(4.0, 12.0) - px).hypot(py - 8.0);
                assert_eq!(at(x, y), at(x, 15 - y), "({x},{y}) is not mirrored across the segment");
                if dist >= 4.0 {
                    assert_eq!(at(x, y), 0, "({x},{y}) lies {dist} from the segment, past r");
                }
            }
        }
        for x in 5..12 {
            assert_eq!(at(x, 7), at(4, 7), "light varies along the segment at x = {x}");
        }
        assert!(at(4, 7) > at(3, 7) && at(3, 7) > at(2, 7) && at(2, 7) > 0, "the light does not fall off past the end");
        assert!(at(8, 8) > at(8, 9) && at(8, 9) > at(8, 10), "the light does not fall off across the segment");
    }

    #[test]
    fn glow_ring_lights_a_band_around_the_circle_and_leaves_the_middle_dark() {
        let f = paint(16, 16, |p| p.glow_ring(8.0, 8.0, 4.0, 2.0, WHITE, 1.0));
        let at = |x: usize, y: usize| red(f.light[y * 16 + x]);
        for y in 0..16 {
            for x in 0..16 {
                let dist = (x as f64 + 0.5 - 8.0).hypot(y as f64 + 0.5 - 8.0);
                assert_eq!(at(x, y), at(15 - x, y), "({x},{y}) is not mirrored left to right");
                assert_eq!(at(x, y), at(x, 15 - y), "({x},{y}) is not mirrored top to bottom");
                if (dist - 4.0).abs() >= 2.0 {
                    assert_eq!(at(x, y), 0, "({x},{y}) lies {dist} from the center, outside the band");
                }
            }
        }
        assert_eq!((at(7, 7), at(8, 8)), (0, 0));
        assert!(at(12, 8) > at(10, 8) && at(10, 8) > 0, "the band does not peak at the radius");
        assert_eq!(at(14, 8), 0);
    }

    #[test]
    fn glow_follows_the_placement() {
        let at = |place: Option<(f64, f64, bool, f64)>, x: f64, y: f64| {
            let mut f = create_frame(16, 16, 0, 0);
            let mut p = Painter::new(&mut f);
            if let Some((tx, ty, flip, angle)) = place {
                p.place(tx, ty, flip, angle);
            }
            p.glow(x, y, 4.0, WHITE, 1.0);
            f.light
        };
        let want = at(None, 6.0, 5.0);
        assert!(want.iter().any(|&c| c != 0));
        assert!(at(Some((4.0, 2.0, false, 0.0)), 2.0, 3.0) == want, "moved");
        assert!(at(Some((8.0, 5.0, true, 0.0)), 2.0, 0.0) == want, "mirrored");
        assert!(at(Some((8.0, 4.0, false, PI / 2.0)), 1.0, 2.0) == want, "turned");
    }

    /// The light of a glow drawn with its origin at `origin` in a 360 x 260 frame, read in the 40 x 40 cells around
    /// the origin.
    fn glow_cells(origin: (f64, f64), draw: impl Fn(&mut Painter)) -> Vec<u32> {
        let mut f = create_frame(360, 260, 0, 0);
        {
            let mut p = Painter::new(&mut f);
            p.place(origin.0, origin.1, false, 0.0);
            draw(&mut p);
        }
        let (ox, oy) = (origin.0 as usize - 20, origin.1 as usize - 20);
        (0..40).flat_map(|y| (0..40).map(move |x| (x, y))).map(|(x, y)| f.light[(oy + y) * 360 + ox + x]).collect()
    }

    type Drawing = Box<dyn Fn(&mut Painter)>;

    #[test]
    fn glow_does_not_depend_on_where_the_origin_sits_in_the_frame() {
        // Each glow has pixels exactly half way out (falloff 0.5, so 32 of 128), where a centre off by 1e-14 either
        // side decides between 32 and 31: the same light wherever the origin is.
        for e in [-1e-13, -3e-14, -1e-14, 0.0, 1e-14, 3e-14, 1e-13] {
            let glows: [(&str, Drawing); 3] = [
                ("glow", Box::new(move |p| p.glow(-10.5 + e, 0.5, 4.0, 0xff80_8080, 1.0))),
                ("glow_line", Box::new(move |p| p.glow_line(-12.0, 6.5 + e, 12.0, 6.5 + e, 4.0, 0xff80_8080, 1.0))),
                ("glow_ring", Box::new(move |p| p.glow_ring(0.5 + e, -10.5, 3.0, 4.0, 0xff80_8080, 1.0))),
            ];
            for (name, draw) in &glows {
                let at = |origin| glow_cells(origin, draw);
                let want = at((101.0, 97.0));
                assert!(want.iter().any(|&c| c != 0), "{name} at {e:e} lit nothing");
                for origin in [(132.0, 97.0), (300.0, 200.0), (37.0, 61.0)] {
                    assert!(at(origin) == want, "{name} off by {e:e}: the light at origin {origin:?} differs from origin (101, 97)");
                }
            }
        }
    }

    #[test]
    fn clip_cuts_light_at_the_clip_box() {
        // A single pixel cannot straddle a box, so every primitive is tried against several boxes: it must lose light
        // to one at least and keep some in one at least.
        for (name, draw) in light_prims() {
            let mut free = create_frame(12, 12, 0, 0);
            draw(&mut Painter::new(&mut free));
            let (mut cut, mut kept) = (false, false);
            for clip in [(3.0, 12.0), (8.0, 7.0), (9.0, 12.0), (12.0, 4.0), (6.0, 6.0)] {
                let mut clipped = create_frame(12, 12, 0, 0);
                let mut p = Painter::new(&mut clipped);
                p.clip = Some(clip);
                draw(&mut p);
                for (i, &v) in free.light.iter().enumerate() {
                    let inside = (i % 12) as f64 + 0.5 < clip.0 && (i / 12) as f64 + 0.5 < clip.1;
                    assert_eq!(clipped.light[i], if inside { v } else { 0 }, "{name} at ({},{}) with clip {clip:?}", i % 12, i / 12);
                }
                cut |= clipped.light != free.light;
                kept |= clipped.light.iter().any(|&v| v != 0);
            }
            assert!(cut && kept, "{name}: no box both cut it and left some of it (cut {cut}, kept {kept})");
        }
    }

    // ---- shapes

    #[test]
    fn rect_covers_its_box_rounded_to_whole_pixels() {
        let f = paint(6, 5, |p| p.rect(1.0, 2.0, 3.0, 2.0, RED, 1.0));
        assert_eq!(art(&f, Layer::Base), pic(&["......", "......", ".###..", ".###..", "......"]));
        // Edges at half a pixel round up.
        let f = paint(6, 5, |p| p.rect(0.5, 0.5, 2.0, 2.0, RED, 1.0));
        assert_eq!(art(&f, Layer::Base), pic(&["......", ".##...", ".##...", "......", "......"]));
        let f = paint(6, 5, |p| p.rect(2.0, 2.0, 0.0, 3.0, RED, 1.0));
        assert!(f.color.iter().all(|&c| c == 0));
    }

    #[test]
    fn line_is_one_pixel_wide_with_both_ends() {
        let f = paint(6, 4, |p| p.line(0.0, 0.0, 4.0, 0.0, RED, 1.0));
        assert_eq!(art(&f, Layer::Base), pic(&["#####.", "......", "......", "......"]));
        let f = paint(6, 4, |p| p.line(4.0, 3.0, 1.0, 0.0, RED, 1.0));
        assert_eq!(art(&f, Layer::Base), pic(&[".#....", "..#...", "...#..", "....#."]));
        let f = paint(6, 4, |p| p.line(2.0, 2.0, 2.0, 2.0, RED, 1.0));
        assert_eq!(art(&f, Layer::Base), pic(&["......", "......", "..#...", "......"]));
        // A shallow line: one pixel per column, rows never going back, both ends on their cells.
        let f = paint(8, 5, |p| p.line(1.0, 1.0, 6.0, 3.0, RED, 1.0));
        let rows: Vec<Vec<usize>> = (1..=6).map(|x| (0..5).filter(|&y| f.color[y * 8 + x] != 0).collect()).collect();
        assert!(rows.iter().all(|r| r.len() == 1), "not one pixel per column: {rows:?}");
        let ys: Vec<usize> = rows.iter().map(|r| r[0]).collect();
        assert!(ys[0] == 1 && ys[5] == 3 && ys.windows(2).all(|w| w[1] == w[0] || w[1] == w[0] + 1), "{ys:?}");
        assert_eq!(f.color.iter().filter(|&&c| c != 0).count(), 6);
    }

    #[test]
    fn line_colour_and_alpha_can_follow_the_position_along_it() {
        let f = paint(5, 1, |p| p.line(0.0, 0.0, 4.0, 0.0, |u: f64| if u < 0.5 { RED } else { BLUE }, 1.0));
        assert_eq!(colours(&f, &[(RED, 'r'), (BLUE, 'b')]), "rrbbb");
        // Alpha grows with u: 0 draws nothing, then the dither lets pixels through from 0.5 on.
        let f = paint(5, 1, |p| p.line(0.0, 0.0, 4.0, 0.0, RED, |u: f64| u));
        assert_eq!(art(&f, Layer::Base), "..###");
    }

    #[test]
    fn polyline_joins_its_points_in_order() {
        let f = paint(5, 4, |p| p.polyline(&[[0.0, 0.0], [3.0, 0.0], [3.0, 3.0]], RED, 1.0));
        assert_eq!(art(&f, Layer::Base), pic(&["####.", "...#.", "...#.", "...#."]));
        let f = paint(5, 4, |p| p.polyline(&[[2.0, 2.0]], RED, 1.0));
        assert!(f.color.iter().all(|&c| c == 0), "a single point has no segment");
    }

    #[test]
    fn beam_covers_the_pixels_within_half_the_width_of_its_segment() {
        let f = paint(8, 5, |p| p.beam(2.0, 2.0, 6.0, 2.0, 2.0, RED, 1.0));
        assert_eq!(art(&f, Layer::Base), pic(&["........", ".######.", ".######.", "........", "........"]));
        // c is a function of u, 0 at the start to 1 at the end.
        let f = paint(8, 5, |p| p.beam(2.0, 2.0, 6.0, 2.0, 2.0, |u: f64, _v: f64| if u < 0.5 { RED } else { BLUE }, 1.0));
        assert_eq!(colours(&f, &[(RED, 'r'), (BLUE, 'b')]), pic(&["........", ".rrrbbb.", ".rrrbbb.", "........", "........"]));
    }

    #[test]
    fn disc_and_circle_cover_the_pixels_whose_centres_are_within_r() {
        let want = pic(&["........", "........", "...##...", "..####..", "..####..", "...##...", "........", "........"]);
        let fast = paint(8, 8, |p| p.circle(4.0, 4.0, 2.0, RED, 1.0));
        assert_eq!(art(&fast, Layer::Base), want);
        let slow = paint(8, 8, |p| p.circle(4.0, 4.0, 2.0, |_: f64, _: f64| RED, |_: f64, _: f64| 1.0));
        assert_eq!(art(&slow, Layer::Base), want);
        let fast = paint(8, 8, |p| p.disc(4.0, 4.0, 2.0, RED, 1.0));
        assert_eq!(art(&fast, Layer::Base), want);
        let slow = paint(8, 8, |p| p.disc(4.0, 4.0, 2.0, |_: f64, _: f64| RED, |_: f64, _: f64| 1.0));
        assert_eq!(art(&slow, Layer::Base), want);
        // A disc under half a pixel, a circle under 0.6 of one: just the cell.
        let one = pic(&["....", ".#..", "....", "...."]);
        assert_eq!(art(&paint(4, 4, |p| p.disc(1.5, 1.5, 0.4, RED, 1.0)), Layer::Base), one);
        assert_eq!(art(&paint(4, 4, |p| p.circle(1.5, 1.5, 0.55, RED, 1.0)), Layer::Base), one);
    }

    #[test]
    fn disc_and_circle_colour_can_follow_the_distance_from_the_centre() {
        // d is 0 at the centre and 1 at the rim: the 2x2 core is under 0.5, the rest of r = 2 is over.
        let c = |d: f64, _: f64| if d < 0.5 { RED } else { BLUE };
        let want = pic(&["........", "........", "...bb...", "..brrb..", "..brrb..", "...bb...", "........", "........"]);
        let f = paint(8, 8, |p| p.circle(4.0, 4.0, 2.0, c, 1.0));
        assert_eq!(colours(&f, &[(RED, 'r'), (BLUE, 'b')]), want);
        let f = paint(8, 8, |p| p.disc(4.0, 4.0, 2.0, c, 1.0));
        assert_eq!(colours(&f, &[(RED, 'r'), (BLUE, 'b')]), want);
    }

    /// Colours by quadrant of the angle: up and right RED, up and left GREEN, down and right BLUE, down and left WHITE
    /// (angles run from +x toward +y, which is down the screen).
    fn quadrant(_: f64, ang: f64) -> u32 {
        match (ang < 0.0, ang.abs() < PI / 2.0) {
            (true, true) => RED,
            (true, false) => GREEN,
            (false, true) => BLUE,
            (false, false) => WHITE,
        }
    }

    #[test]
    fn the_angle_handed_to_disc_circle_ellipse_and_ring_runs_from_plus_x_toward_plus_y() {
        let key = [(RED, 'r'), (GREEN, 'g'), (BLUE, 'b'), (WHITE, 'w')];
        let disc = pic(&["........", "........", "...gr...", "..ggrr..", "..wwbb..", "...wb...", "........", "........"]);
        let f = paint(8, 8, |p| p.disc(4.0, 4.0, 2.0, quadrant, 1.0));
        assert_eq!(colours(&f, &key), disc);
        let f = paint(8, 8, |p| p.circle(4.0, 4.0, 2.0, quadrant, 1.0));
        assert_eq!(colours(&f, &key), disc);
        let f = paint(8, 8, |p| p.ellipse(4.0, 4.0, 3.0, 2.0, quadrant, 1.0));
        assert_eq!(colours(&f, &key), pic(&["........", "........", "..ggrr..", ".gggrrr.", ".wwwbbb.", "..wwbb..", "........", "........"]));
        let f = paint(8, 8, |p| p.ring(4.0, 4.0, 3.0, 1.0, quadrant, 1.0));
        assert_eq!(colours(&f, &key), pic(&["........", "..ggrr..", ".gg..rr.", ".g....r.", ".w....b.", ".ww..bb.", "..wwbb..", "........"]));
    }

    #[test]
    fn ring_colour_can_follow_v_from_the_inner_edge_to_the_outer() {
        // r = 3, w = 2: the band runs from 1 to 3, v = (d - 1) / 2. The pixels at 1.58 from the centre are under
        // half way (v = 0.29), those at 2.12 and beyond are over it.
        let f = paint(8, 8, |p| p.ring(4.0, 4.0, 3.0, 2.0, |v: f64, _: f64| if v < 0.5 { RED } else { BLUE }, 1.0));
        let want = pic(&["........", "..bbbb..", ".bbrrbb.", ".br..rb.", ".br..rb.", ".bbrrbb.", "..bbbb..", "........"]);
        assert_eq!(colours(&f, &[(RED, 'r'), (BLUE, 'b')]), want);
    }

    #[test]
    fn ellipse_colour_can_follow_the_distance_from_the_centre() {
        // d is 1 at the rim of the ellipse in every direction: under 0.5 only the four middle pixels, whose
        // centres are 0.5 across and 0.5 down from the centre, i.e. d = 0.30.
        let f = paint(8, 8, |p| p.ellipse(4.0, 4.0, 3.0, 2.0, |d: f64, _: f64| if d < 0.5 { RED } else { BLUE }, 1.0));
        let want = pic(&["........", "........", "..bbbb..", ".bbrrbb.", ".bbrrbb.", "..bbbb..", "........", "........"]);
        assert_eq!(colours(&f, &[(RED, 'r'), (BLUE, 'b')]), want);
    }

    #[test]
    fn beam_colour_can_follow_v_across_the_segment() {
        // r = 2 around the row y = 3: v = 0.25 for the rows whose centres are half a pixel off the segment (also at the
        // round ends, 0.35), 0.75 for the rows 1.5 off.
        let f = paint(8, 6, |p| p.beam(1.0, 3.0, 7.0, 3.0, 4.0, |_: f64, v: f64| if v < 0.5 { RED } else { BLUE }, 1.0));
        let want = pic(&["........", "bbbbbbbb", "rrrrrrrr", "rrrrrrrr", "bbbbbbbb", "........"]);
        assert_eq!(colours(&f, &[(RED, 'r'), (BLUE, 'b')]), want);
    }

    #[test]
    fn arc_colour_can_follow_v_and_its_width_can_follow_u() {
        // Lower half of the band 1..3 around (4, 4): v = (d - 1) / 2, over 0.5 from d = 2 on.
        let f = paint(8, 8, |p| p.arc(4.0, 4.0, 3.0, 2.0, 0.0, PI, |_: f64, v: f64| if v < 0.5 { RED } else { BLUE }, 1.0));
        let want = pic(&["........", "........", "........", "........", ".br..rb.", ".bbrrbb.", "..bbbb..", "........"]);
        assert_eq!(colours(&f, &[(RED, 'r'), (BLUE, 'b')]), want);
        // The width is 1 on the first half of the sweep (the right side, u < 0.5) and 2 on the second (the left).
        let f = paint(8, 8, |p| p.arc(4.0, 4.0, 3.0, |u: f64| if u < 0.5 { 1.0 } else { 2.0 }, 0.0, PI, RED, 1.0));
        assert_eq!(art(&f, Layer::Base), pic(&["........", "........", "........", "........", ".##...#.", ".###.##.", "..####..", "........"]));
    }

    #[test]
    fn disc_blends_over_what_is_there_keeping_the_result_alpha() {
        let under = |p: &mut Painter| {
            for y in 0..4 {
                for x in 0..4 {
                    p.put(x as f64, y as f64, BLUE, 1.0);
                }
            }
        };
        let want = [0xff7f007f, BLUE];
        for fast in [true, false] {
            let f = paint(4, 4, |p| {
                under(p);
                if fast {
                    p.disc(2.0, 2.0, 1.0, RED, 0.5);
                } else {
                    p.disc(2.0, 2.0, 1.0, |_: f64, _: f64| RED, |_: f64, _: f64| 0.5);
                }
            });
            let got = &f.color;
            for (i, &c) in got.iter().enumerate() {
                let inside = matches!((i % 4, i / 4), (1, 1) | (2, 1) | (1, 2) | (2, 2));
                assert_eq!(c, want[!inside as usize], "fast = {fast}, pixel {i}");
            }
        }
        // Over nothing the colour stays, and its alpha is the disc's.
        let f = paint(4, 4, |p| p.disc(2.0, 2.0, 1.0, RED, 0.5));
        assert_eq!(f.color[2 * 4 + 2], 0x7fff0000);
        let f = paint(4, 4, |p| p.disc(2.0, 2.0, 1.0, RED, 1.0));
        assert_eq!(f.color[2 * 4 + 2], RED);
        // Too faint to show, or no colour: nothing.
        let f = paint(4, 4, |p| {
            p.disc(2.0, 2.0, 1.0, RED, 0.004);
            p.disc(2.0, 2.0, 1.0, 0, 1.0);
            p.blend(1.0, 1.0, RED, 0.0);
        });
        assert!(f.color.iter().all(|&c| c == 0));
    }

    #[test]
    fn blending_over_a_translucent_pixel_weighs_both_alphas() {
        // Blue at 0.5 over red with alpha 0x80: the result's alpha is 0.5 + 128 / 255 * 0.5 = 0.751 (0xbf), blue
        // weighs 0.5 / 0.751 = 0.666 (255 * 0.666 = 169 = 0xa9) and red 0.334 (255 * 0.334 = 85 = 0x55).
        let (under, want) = (0x80ff0000, 0xbf5500a9);
        let fill = |p: &mut Painter| {
            for y in 0..4 {
                for x in 0..4 {
                    p.put(x as f64, y as f64, under, 1.0);
                }
            }
        };
        let f = paint(4, 4, |p| {
            fill(p);
            p.blend(1.0, 1.0, BLUE, 0.5);
        });
        assert_eq!(f.color[4 + 1], want);
        assert_eq!(f.color.iter().filter(|&&c| c == under).count(), 15);
        for fast in [true, false] {
            let f = paint(4, 4, |p| {
                fill(p);
                if fast {
                    p.disc(2.0, 2.0, 1.0, BLUE, 0.5);
                } else {
                    p.disc(2.0, 2.0, 1.0, |_: f64, _: f64| BLUE, |_: f64, _: f64| 0.5);
                }
            });
            for (i, &c) in f.color.iter().enumerate() {
                let inside = matches!((i % 4, i / 4), (1, 1) | (2, 1) | (1, 2) | (2, 2));
                assert_eq!(c, if inside { want } else { under }, "fast = {fast}, pixel {i}");
            }
        }
    }

    #[test]
    fn ellipse_covers_the_pixels_whose_centres_lie_inside_it() {
        let f = paint(8, 8, |p| p.ellipse(4.0, 4.0, 3.0, 2.0, RED, 1.0));
        assert_eq!(art(&f, Layer::Base), pic(&["........", "........", "..####..", ".######.", ".######.", "..####..", "........", "........"]));
        let f = paint(8, 8, |p| {
            p.ellipse(4.0, 4.0, 0.0, 2.0, RED, 1.0);
            p.ellipse(4.0, 4.0, 3.0, -1.0, RED, 1.0);
        });
        assert!(f.color.iter().all(|&c| c == 0));
    }

    #[test]
    fn ring_covers_the_band_from_r_minus_w_to_r() {
        let want = pic(&["........", "..####..", ".##..##.", ".#....#.", ".#....#.", ".##..##.", "..####..", "........"]);
        let fast = paint(8, 8, |p| p.ring(4.0, 4.0, 3.0, 1.0, RED, 1.0));
        assert_eq!(art(&fast, Layer::Base), want);
        let slow = paint(8, 8, |p| p.ring(4.0, 4.0, 3.0, 1.0, |_: f64, _: f64| RED, |_: f64, _: f64| 1.0));
        assert_eq!(art(&slow, Layer::Base), want);
        // A band wider than the radius reaches the center: a disc.
        let disc = pic(&["........", "........", "...##...", "..####..", "..####..", "...##...", "........", "........"]);
        assert_eq!(art(&paint(8, 8, |p| p.ring(4.0, 4.0, 2.0, 5.0, RED, 1.0)), Layer::Base), disc);
        let f = paint(8, 8, |p| p.ring(4.0, 4.0, 2.0, 5.0, |_: f64, _: f64| RED, |_: f64, _: f64| 1.0));
        assert_eq!(art(&f, Layer::Base), disc);
    }

    #[test]
    fn arc_covers_the_band_between_its_angles_and_colours_by_position_along_it() {
        // Angles run from +x toward +y (down the screen): 0 to PI is the lower half.
        let c = |u: f64, _: f64| if u < 0.5 { RED } else { BLUE };
        let f = paint(8, 8, |p| p.arc(4.0, 4.0, 3.0, 1.0, 0.0, PI, c, 1.0));
        let key = [(RED, 'r'), (BLUE, 'b')];
        assert_eq!(colours(&f, &key), pic(&["........", "........", "........", "........", ".b....r.", ".bb..rr.", "..bbrr..", "........"]));
        // No width, nothing.
        let f = paint(8, 8, |p| p.arc(4.0, 4.0, 3.0, 0.0, 0.0, PI, RED, 1.0));
        assert!(f.color.iter().all(|&c| c == 0));
    }

    #[test]
    fn tri_fills_the_pixels_whose_centres_lie_inside() {
        let want = pic(&["######..", "#####...", "####....", "###.....", "##......", "#.......", "........", "........"]);
        let f = paint(8, 8, |p| p.tri(0.0, 0.0, 6.5, 0.0, 0.0, 6.5, RED, 1.0));
        assert_eq!(art(&f, Layer::Base), want);
        let f = paint(8, 8, |p| p.tri(0.0, 0.0, 6.5, 0.0, 0.0, 6.5, |_: f64, _: f64| RED, |_: f64, _: f64| 1.0));
        assert_eq!(art(&f, Layer::Base), want);
    }

    #[test]
    fn poly_follows_the_even_odd_rule() {
        // An outer square and an inner one in a single path, joined by a diagonal drawn there and back.
        let pts = [[0.0, 0.0], [8.0, 0.0], [8.0, 8.0], [0.0, 8.0], [0.0, 0.0], [2.0, 2.0], [2.0, 6.0], [6.0, 6.0], [6.0, 2.0], [2.0, 2.0]];
        let want = pic(&["########", "########", "##....##", "##....##", "##....##", "##....##", "########", "########"]);
        let f = paint(8, 8, |p| p.poly(&pts, RED, 1.0));
        assert_eq!(art(&f, Layer::Base), want);
        let f = paint(8, 8, |p| p.poly(&pts, |_: f64, _: f64| RED, |_: f64, _: f64| 1.0));
        assert_eq!(art(&f, Layer::Base), want);
    }

    #[test]
    fn poly_colour_is_a_function_of_the_local_position() {
        let f = paint(4, 2, |p| p.poly(&[[0.0, 0.0], [4.0, 0.0], [4.0, 2.0], [0.0, 2.0]], |x: f64, _: f64| if x < 2.0 { RED } else { BLUE }, 1.0));
        assert_eq!(colours(&f, &[(RED, 'r'), (BLUE, 'b')]), pic(&["rrbb", "rrbb"]));
    }

    // ---- shade, each

    #[test]
    fn shade_paints_the_returned_colour_or_out_c_and_leaves_pixels_alone_on_zero() {
        let key = [(RED, 'r'), (BLUE, 'b'), (GREEN, 'g')];
        let f = paint(4, 2, |p| p.shade(0.0, 0.0, 4.0, 2.0, |x, _, _| if x < 2.0 { RED } else { 0 }));
        assert_eq!(colours(&f, &key), pic(&["rr..", "rr.."]));
        let f = paint(4, 2, |p| {
            p.shade(0.0, 0.0, 4.0, 2.0, |_, _, o| {
                o.c = BLUE;
                0
            })
        });
        assert_eq!(colours(&f, &key), pic(&["bbbb", "bbbb"]));
        // The returned colour wins over out.c.
        let f = paint(4, 2, |p| {
            p.shade(0.0, 0.0, 4.0, 2.0, |_, _, o| {
                o.c = BLUE;
                GREEN
            })
        });
        assert_eq!(colours(&f, &key), pic(&["gggg", "gggg"]));
        // Nothing returned or set: what is there stays.
        let f = paint(4, 2, |p| {
            p.rect(0.0, 0.0, 4.0, 2.0, RED, 1.0);
            p.shade(0.0, 0.0, 4.0, 2.0, |_, _, _| 0)
        });
        assert_eq!(colours(&f, &key), pic(&["rrrr", "rrrr"]));
    }

    #[test]
    fn shade_adds_light_in_l_or_the_colour_and_dithers_by_a() {
        let f = paint(4, 4, |p| {
            p.shade(0.0, 0.0, 4.0, 4.0, |_, _, o| {
                o.c = 0xff804020;
                o.k = 0.5;
                0
            })
        });
        assert!(f.color.iter().all(|&c| c == 0xff804020));
        assert!(f.light.iter().all(|&c| c == 0xff402010), "light is not the colour at half strength");
        let f = paint(4, 4, |p| {
            p.shade(0.0, 0.0, 4.0, 4.0, |_, _, o| {
                o.c = 0xff804020;
                o.l = BLUE;
                o.k = 1.0;
                0
            })
        });
        assert!(f.light.iter().all(|&c| c == BLUE));
        // Light alone leaves the colour untouched.
        let f = paint(4, 4, |p| {
            p.shade(0.0, 0.0, 4.0, 4.0, |_, _, o| {
                o.l = BLUE;
                o.k = 1.0;
                0
            })
        });
        assert!(f.color.iter().all(|&c| c == 0));
        assert!(f.light.iter().all(|&c| c == BLUE));
        // a is the colour's alpha, dithered.
        let f = paint(4, 4, |p| {
            p.shade(0.0, 0.0, 4.0, 4.0, |_, _, o| {
                o.c = RED;
                o.a = 0.5;
                0
            })
        });
        assert_eq!(art(&f, Layer::Base), pic(&["#.#.", ".#.#", "#.#.", ".#.#"]));
    }

    #[test]
    fn shade_hands_out_a_fresh_out_for_every_pixel_and_the_pixel_centre_in_local_space() {
        let mut seen = Vec::new();
        let mut f = create_frame(4, 4, 0, 0);
        let mut p = Painter::new(&mut f);
        p.place(1.0, 1.0, false, 0.0);
        p.shade(0.0, 0.0, 2.0, 2.0, |x, y, o| {
            seen.push((x, y, o.c, o.a, o.l, o.k));
            o.c = RED;
            o.a = 0.1;
            o.l = BLUE;
            o.k = 3.0;
            0
        });
        assert!(seen.iter().all(|s| (s.2, s.3, s.4, s.5) == (0, 1.0, 0, 0.0)), "an Out carried over: {seen:?}");
        for centre in [(0.5, 0.5), (1.5, 0.5), (0.5, 1.5), (1.5, 1.5)] {
            assert!(seen.iter().any(|s| (s.0, s.1) == centre), "no call for the pixel centered at {centre:?}");
        }
        assert!(seen.iter().all(|s| s.0.fract() == 0.5 && s.1.fract() == 0.5), "not pixel centers: {seen:?}");
    }

    #[test]
    fn each_visits_every_pixel_whose_centre_is_in_a_turned_box() {
        // A quarter turn about (6, 6): local (x, y) is at screen (6 - y, 6 + x).
        let mut f = create_frame(12, 12, 0, 0);
        let mut p = Painter::new(&mut f);
        p.place(6.0, 6.0, false, PI / 2.0);
        let mut visited = Vec::new();
        p.each(1.0, 0.0, 4.0, 2.0, |_, lx, ly, sx, sy| visited.push((lx, ly, sx as i32, sy as i32)));
        for (lx, ly, sx, sy) in &visited {
            // The local point handed over is the one under the pixel's center.
            assert!((6.0 - ly - (*sx as f64 + 0.5)).abs() < 1e-9 && (6.0 + lx - (*sy as f64 + 0.5)).abs() < 1e-9, "{lx},{ly} is not under pixel {sx},{sy}");
        }
        for sy in 0..12 {
            for sx in 0..12 {
                // Screen pixel -> local point by hand: x = sy + 0.5 - 6, y = 6 - (sx + 0.5).
                let (lx, ly) = (sy as f64 + 0.5 - 6.0, 6.0 - (sx as f64 + 0.5));
                if (1.0..=4.0).contains(&lx) && (0.0..=2.0).contains(&ly) {
                    assert!(visited.iter().any(|v| (v.2, v.3) == (sx, sy)), "pixel {sx},{sy} (local {lx},{ly}) not visited");
                }
            }
        }
    }

    #[test]
    fn a_quarter_or_half_turn_visits_exactly_the_box_wherever_the_origin_sits() {
        // cos(PI / 2) is 6e-17, not 0: it must not push a box edge a pixel out. The box [-3, -1, 3, 4] turned by a
        // multiple of a quarter turn spans whole pixels, so it has as many cells as the unturned box.
        let (x0, y0, x1, y1) = (-3.0, -1.0, 3.0, 4.0);
        let cells = |origin: (f64, f64), angle: f64, shade: bool| {
            let mut f = create_frame(460, 340, 0, 0);
            {
                let mut p = Painter::new(&mut f);
                p.place(origin.0, origin.1, false, angle);
                if shade {
                    p.shade(x0, y0, x1, y1, |_, _, _| RED);
                } else {
                    p.each(x0, y0, x1, y1, |p, _, _, sx, sy| p.put(sx, sy, RED, 1.0));
                }
            }
            (0..460 * 340).filter(|&i| f.color[i] != 0).map(|i| ((i % 460) as i64 - origin.0 as i64, (i / 460) as i64 - origin.1 as i64)).collect::<Vec<_>>()
        };
        for shade in [false, true] {
            let unturned = cells((48.0, 61.0), 0.0, shade).len();
            assert_eq!(unturned, 7 * 6, "the box's cells: its pixel centres and the row and column its edges touch");
            for turn in 1..4 {
                let angle = turn as f64 * PI / 2.0;
                let want = cells((48.0, 61.0), angle, shade);
                assert_eq!(want.len(), unturned, "turn {turn} (shade {shade}) has the box's cells and no more: {want:?}");
                let (min, max) = (want.iter().map(|c| c.0.min(c.1)).min().unwrap(), want.iter().map(|c| c.0.max(c.1)).max().unwrap());
                assert!(min >= -5 && max <= 5, "turn {turn} (shade {shade}) strays: {min}..{max}");
                for origin in [(70.0, 97.0), (132.0, 140.0), (300.0, 200.0), (200.0, 45.0)] {
                    assert!(cells(origin, angle, shade) == want, "turn {turn} (shade {shade}) differs at origin {origin:?}");
                }
            }
        }
    }

    #[test]
    fn each_and_shade_visit_the_same_cells_wherever_the_origin_sits() {
        // A box edge a few ulps either side of a pixel centre's edge (x1 = 100 * 1.1 is 110.00000000000001) must give
        // the same cells, relative to the origin, at every origin.
        let ulp = |v: f64, n: i64| f64::from_bits((v.to_bits() as i64 + n * if v < 0.0 { -1 } else { 1 }) as u64);
        for (slot, base) in [(0, -40.0), (0, -40.5), (2, 40.0), (2, 110.0), (1, -40.0), (1, -40.5), (3, 40.0), (3, 110.0)] {
            for n in -8..=8 {
                let v = ulp(base, n);
                let mut b = [-3.0, -3.0, 40.0, 40.0];
                b[slot] = v;
                let cells = |origin: (f64, f64), shade: bool| {
                    let mut f = create_frame(460, 340, 0, 0);
                    {
                        let mut p = Painter::new(&mut f);
                        p.place(origin.0, origin.1, false, 0.0);
                        if shade {
                            p.shade(b[0], b[1], b[2], b[3], |_, _, _| RED);
                        } else {
                            p.each(b[0], b[1], b[2], b[3], |p, _, _, sx, sy| p.put(sx, sy, RED, 1.0));
                        }
                    }
                    (0..460 * 340).filter(|&i| f.color[i] != 0).map(|i| ((i % 460) as i64 - origin.0 as i64, (i / 460) as i64 - origin.1 as i64)).collect::<Vec<_>>()
                };
                for shade in [false, true] {
                    let want = cells((48.0, 61.0), shade);
                    assert!(!want.is_empty());
                    for origin in [(70.0, 97.0), (132.0, 140.0), (300.0, 200.0), (200.0, 45.0)] {
                        assert!(cells(origin, shade) == want, "box {b:?} (shade {shade}) differs at origin {origin:?} from (48, 61)");
                    }
                }
            }
        }
    }

    // ---- sprite, text, masks

    #[test]
    fn sprite_draws_its_marks_at_the_top_left_in_the_palette_colours() {
        let pal = [('A', RED), ('B', BLUE), ('C', GREEN)];
        let rows = ["A.B", " C.", "X.."];
        let key = [(RED, 'r'), (BLUE, 'b'), (GREEN, 'g')];
        let sprite = |opts: SpriteOpts| paint(8, 8, |p| p.sprite(&rows, &pal, 1.0, 1.0, &opts));
        // '.' and ' ' are empty, and X is not in the palette.
        let plain = pic(&["........", ".r.b....", "..g.....", "........", "........", "........", "........", "........"]);
        assert_eq!(colours(&sprite(SpriteOpts::default()), &key), plain);
        let flipped = pic(&["........", ".b.r....", "..g.....", "........", "........", "........", "........", "........"]);
        assert_eq!(colours(&sprite(SpriteOpts { flip: true, ..SpriteOpts::default() }), &key), flipped);
        // Upside down, the empty bottom row comes first.
        let upside = pic(&["........", "........", "..g.....", ".r.b....", "........", "........", "........", "........"]);
        assert_eq!(colours(&sprite(SpriteOpts { flip_y: true, ..SpriteOpts::default() }), &key), upside);
        // A tint paints every mark in it, those the palette does not know included.
        let tinted = pic(&["........", ".g.g....", "..g.....", ".g......", "........", "........", "........", "........"]);
        assert_eq!(colours(&sprite(SpriteOpts { tint: Some(GREEN), ..SpriteOpts::default() }), &key), tinted);
        assert!(sprite(SpriteOpts { a: 0.0, ..SpriteOpts::default() }).color.iter().all(|&c| c == 0));
    }

    #[test]
    fn sprite_scale_makes_every_mark_a_square_of_that_size() {
        let f = paint(8, 6, |p| p.sprite(&["A.B", ".C."], &[('A', RED), ('B', BLUE), ('C', GREEN)], 1.0, 1.0, &SpriteOpts { scale: 2.0, ..SpriteOpts::default() }));
        let key = [(RED, 'r'), (BLUE, 'b'), (GREEN, 'g')];
        assert_eq!(colours(&f, &key), pic(&["........", ".rr..bb.", ".rr..bb.", "...gg...", "...gg...", "........"]));
    }

    #[test]
    fn a_scaled_sprite_flips_whole_marks_too() {
        let (rows, pal) = (["A.B", ".C."], [('A', RED), ('B', BLUE), ('C', GREEN)]);
        let key = [(RED, 'r'), (BLUE, 'b'), (GREEN, 'g')];
        let sprite = |flip: bool, flip_y: bool| paint(8, 6, |p| p.sprite(&rows, &pal, 1.0, 1.0, &SpriteOpts { scale: 2.0, flip, flip_y, ..SpriteOpts::default() }));
        assert_eq!(colours(&sprite(true, false), &key), pic(&["........", ".bb..rr.", ".bb..rr.", "...gg...", "...gg...", "........"]));
        assert_eq!(colours(&sprite(false, true), &key), pic(&["........", "...gg...", "...gg...", ".rr..bb.", ".rr..bb.", "........"]));
    }

    fn extent(f: &Frame) -> (usize, usize) {
        let cols: Vec<usize> = (0..f.color.len()).filter(|&i| f.color[i] != 0).map(|i| i % f.w).collect();
        (*cols.iter().min().unwrap(), *cols.iter().max().unwrap())
    }

    #[test]
    fn text_aligns_left_centre_and_right_of_the_given_x() {
        // "II" in the mini font is two 3-pixel-wide I's with a 1-pixel gap: 7 pixels, inked at both ends of the top row.
        let at = |align: Align, x: f64| extent(&paint(24, 8, |p| p.text("II", x, 1.0, RED, &TextOpts { align, ..TextOpts::default() })));
        assert_eq!(at(Align::Left, 3.0), (3, 9));
        assert_eq!(at(Align::Right, 20.0), (13, 19));
        // The centre starts at x - 3.5, rounded half up like JS: 12 -> 8.5 -> 9, 11 -> 7.5 -> 8.
        assert_eq!(at(Align::Center, 12.0), (9, 15));
        assert_eq!(at(Align::Center, 11.0), (8, 14));
    }

    #[test]
    fn text_alpha_dithers_the_ink_and_the_shadow() {
        let text = |a: f64, shadow: Option<u32>| paint(16, 12, |p| p.text("HI", 3.0, 3.0, RED, &TextOpts { a, shadow, ..TextOpts::default() }));
        // Half alpha keeps the pixels with x + y even (the checkerboard the dither test pins).
        let (solid, half) = (text(1.0, None), text(0.5, None));
        assert!(solid.color.iter().filter(|&&c| c != 0).count() > 10);
        for i in 0..16 * 12 {
            assert_eq!(half.color[i], if (i % 16 + i / 16) % 2 == 0 { solid.color[i] } else { 0 }, "pixel {},{}", i % 16, i / 16);
        }
        let shadowed = text(0.5, Some(BLUE));
        assert!(shadowed.color.contains(&BLUE));
        assert!(shadowed.color.iter().enumerate().all(|(i, &c)| c == 0 || (i % 16 + i / 16) % 2 == 0), "a pixel off the checkerboard");
    }

    #[test]
    fn text_scale_multiplies_every_font_pixel_into_a_square() {
        let count = |scale: f64| paint(40, 20, |p| p.text("HI", 2.0, 2.0, RED, &TextOpts { scale, ..TextOpts::default() })).color.iter().filter(|&&c| c != 0).count();
        assert_eq!(count(2.0), 4 * count(1.0));
        assert_eq!(count(3.0), 9 * count(1.0));
        let mut f = create_frame(1, 1, 0, 0);
        let p = Painter::new(&mut f);
        let (one, two) = (p.measure("HI", &TextOpts::default()), p.measure("HI", &TextOpts { scale: 2.0, ..TextOpts::default() }));
        assert_eq!([one[0] * 2.0, one[1] * 2.0], two);
    }

    #[test]
    fn text_colour_can_follow_the_font_pixel() {
        // The font pixels of the first column are red, all others blue.
        let f = paint(12, 8, |p| p.text("II", 2.0, 1.0, |gx: f64, _gy: f64| if gx == 0.0 { RED } else { BLUE }, &TextOpts::default()));
        let shown = colours(&f, &[(RED, 'r'), (BLUE, 'b')]);
        for row in shown.split('\n') {
            assert!(!row.contains('?') && !row[..2].contains(['r', 'b']) && !row[3..].contains('r'), "{row}");
            assert!(row.as_bytes()[2] != b'b', "{row}");
        }
        assert!(shown.contains('r') && shown.contains('b'), "{shown}");
    }

    #[test]
    fn text_shadow_sits_one_pixel_down_right_and_outline_one_around_under_the_text() {
        let text = |opts: TextOpts| paint(16, 12, |p| p.text("HI", 3.0, 3.0, RED, &opts));
        let plain = text(TextOpts::default());
        let ink = |x: i64, y: i64| x >= 0 && y >= 0 && x < 16 && y < 12 && plain.color[(y * 16 + x) as usize] != 0;
        let shadowed = text(TextOpts { shadow: Some(BLUE), ..TextOpts::default() });
        let outlined = text(TextOpts { outline: Some(GREEN), ..TextOpts::default() });
        assert!(plain.color.iter().any(|&c| c != 0));
        for y in 0..12 {
            for x in 0..16 {
                let i = (y * 16 + x) as usize;
                let near = (-1..=1).any(|dy| (-1..=1).any(|dx| ink(x + dx, y + dy)));
                assert_eq!(shadowed.color[i], if ink(x, y) { RED } else if ink(x - 1, y - 1) { BLUE } else { 0 }, "shadow at {x},{y}");
                assert_eq!(outlined.color[i], if ink(x, y) { RED } else if near { GREEN } else { 0 }, "outline at {x},{y}");
            }
        }
    }

    #[test]
    fn mask_fills_its_set_cells_and_outline_hugs_them_from_outside() {
        let m = Mask { w: 3, h: 2, data: vec![1, 2, 0, 0, 9, 0] };
        let f = paint(5, 4, |p| p.mask(&m, 1.0, 1.0, RED, 1.0));
        assert_eq!(art(&f, Layer::Base), pic(&[".....", ".##..", "..#..", "....."]));
        let f = paint(5, 4, |p| p.mask(&m, 1.0, 1.0, |mx: f64, my: f64| if my == 0.0 && mx == 1.0 { RED } else { BLUE }, 1.0));
        assert_eq!(colours(&f, &[(RED, 'r'), (BLUE, 'b')]), pic(&[".....", ".br..", "..b..", "....."]));
        // A single cell: its four neighbours, which lie outside the mask's own box, and not its diagonals.
        let one = Mask { w: 1, h: 1, data: vec![1] };
        let f = paint(5, 5, |p| p.outline(&one, 2.0, 2.0, RED, 1.0));
        assert_eq!(art(&f, Layer::Base), pic(&[".....", "..#..", ".#.#.", "..#..", "....."]));
        let f = paint(5, 5, |p| p.outline(&m, 1.0, 1.0, RED, 1.0));
        assert!(f.color[2 * 5 + 2] == 0 && f.color[2 * 5 + 1] != 0, "the outline paints over the mask itself");
    }

    #[test]
    fn mask_alpha_dithers_and_can_follow_the_cell() {
        let m = Mask { w: 4, h: 4, data: vec![1; 16] };
        let f = paint(4, 4, |p| p.mask(&m, 0.0, 0.0, RED, 0.5));
        assert_eq!(art(&f, Layer::Base), pic(&["#.#.", ".#.#", "#.#.", ".#.#"]));
        let f = paint(4, 4, |p| p.mask(&m, 0.0, 0.0, RED, |mx: f64, _: f64| if mx < 2.0 { 1.0 } else { 0.0 }));
        assert_eq!(art(&f, Layer::Base), pic(&["##..", "##..", "##..", "##.."]));
    }

    // ---- placement and clip

    #[test]
    fn place_moves_mirrors_and_turns_what_is_drawn() {
        // Four pixels, ### over #.. at the origin, drawn under each placement into a 6 x 6 frame.
        let cases = [
            ("moved", (1.0, 1.0, false, 0.0), ["......", ".###..", ".#....", "......", "......", "......"]),
            ("mirrored", (3.0, 3.0, true, 0.0), ["......", "......", "......", "###...", "..#...", "......"]),
            ("turned a quarter", (3.0, 3.0, false, PI / 2.0), ["......", "......", "......", ".##...", "..#...", "..#..."]),
            ("turned a half", (3.0, 3.0, false, PI), ["......", "..#...", "###...", "......", "......", "......"]),
            ("turned three quarters", (3.0, 3.0, false, PI * 1.5), ["...#..", "...#..", "...##.", "......", "......", "......"]),
            ("mirrored top to bottom", (1.0, 3.0, true, PI), ["......", ".#....", ".###..", "......", "......", "......"]),
        ];
        for (name, (x, y, flip, angle), want) in cases {
            let f = paint(6, 6, |p| {
                p.place(x, y, flip, angle);
                for (px, py) in [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (0.0, 1.0)] {
                    p.px(px, py, RED);
                }
            });
            assert_eq!(art(&f, Layer::Base), pic(&want), "{name}");
        }
    }

    #[test]
    fn every_single_pixel_call_follows_the_placement() {
        // Local cell (1, 0) lands on the screen pixel the picture in the test above shows for it.
        let cases = [
            ("moved", (1.0, 1.0, false, 0.0), (2, 1)),
            ("mirrored", (3.0, 3.0, true, 0.0), (1, 3)),
            ("turned a quarter", (3.0, 3.0, false, PI / 2.0), (2, 4)),
            ("turned a half", (3.0, 3.0, false, PI), (1, 2)),
        ];
        let colour_calls: [(&str, Draw); 3] = [("px", |p| p.px(1.25, 0.75, RED)), ("dot", |p| p.dot(1.25, 0.75, RED, 1.0)), ("blend", |p| p.blend(1.25, 0.75, RED, 1.0))];
        for (name, (x, y, flip, angle), (sx, sy)) in cases {
            for (call, draw) in colour_calls {
                let f = paint(6, 6, |p| {
                    p.place(x, y, flip, angle);
                    draw(p);
                });
                let mut want = vec![0; 36];
                want[sy * 6 + sx] = RED;
                assert!(f.color == want, "{call} {name}: {:?}", f.color);
                assert!(f.light.iter().all(|&c| c == 0));
            }
            let f = paint(6, 6, |p| {
                p.place(x, y, flip, angle);
                p.light(1.25, 0.75, WHITE, 1.0);
            });
            let mut want = vec![0; 36];
            want[sy * 6 + sx] = WHITE;
            assert!(f.light == want, "light {name}: {:?}", f.light);
            assert!(f.color.iter().all(|&c| c == 0));
        }
    }

    #[test]
    fn a_rect_follows_a_quarter_turn() {
        let f = paint(6, 6, |p| {
            p.place(3.0, 3.0, false, PI / 2.0);
            p.rect(0.0, 0.0, 2.0, 1.0, RED, 1.0);
        });
        assert_eq!(art(&f, Layer::Base), pic(&["......", "......", "......", "..#...", "..#...", "......"]));
    }

    #[test]
    fn clip_drops_colour_outside_the_local_box_wherever_it_is_placed() {
        let f = paint(8, 8, |p| {
            p.place(2.0, 2.0, false, 0.0);
            p.clip = Some((3.0, 2.0));
            p.rect(-2.0, -2.0, 10.0, 10.0, RED, 1.0);
        });
        assert_eq!(art(&f, Layer::Base), pic(&["........", "........", "..###...", "..###...", "........", "........", "........", "........"]));
        // Mirrored, the box runs left from the origin's column.
        let f = paint(8, 8, |p| {
            p.place(6.0, 2.0, true, 0.0);
            p.clip = Some((3.0, 2.0));
            p.rect(-6.0, -2.0, 12.0, 8.0, RED, 1.0);
        });
        assert_eq!(art(&f, Layer::Base), pic(&["........", "........", "...###..", "...###..", "........", "........", "........", "........"]));
        // And the shapes with their own paths honour it too. A single pixel cannot straddle a box, so every primitive
        // is tried against several boxes: it must lose pixels to one at least and keep some in one at least.
        for (name, draw) in colour_prims() {
            let mut free = create_frame(12, 12, 0, 0);
            draw(&mut Painter::new(&mut free));
            let (mut cut, mut kept) = (false, false);
            for clip in [(3.0, 12.0), (6.0, 12.0), (9.0, 12.0), (12.0, 4.0), (12.0, 7.0), (6.0, 6.0)] {
                let mut f = create_frame(12, 12, 0, 0);
                let mut p = Painter::new(&mut f);
                p.clip = Some(clip);
                draw(&mut p);
                let inside = |i: usize| (i % 12) as f64 + 0.5 < clip.0 && (i / 12) as f64 + 0.5 < clip.1;
                let want: Vec<u32> = free.color.iter().enumerate().map(|(i, &c)| if inside(i) { c } else { 0 }).collect();
                assert!(f.color == want, "{name} ignores the clip box {clip:?}");
                cut |= f.color != free.color;
                kept |= f.color.iter().any(|&c| c != 0);
            }
            assert!(cut && kept, "{name}: no box both cut it and left some of it (cut {cut}, kept {kept})");
        }
    }

    #[test]
    fn reset_clears_the_placement_fade_light_and_clip() {
        let mut f = create_frame(6, 6, 0, 0);
        let mut p = Painter::new(&mut f);
        p.place(3.0, 3.0, true, 1.0);
        p.fade = 0.0;
        p.light_k = 0.0;
        p.clip = Some((0.5, 0.5));
        p.reset();
        p.rect(1.0, 1.0, 2.0, 2.0, RED, 1.0);
        p.light(4.0, 4.0, WHITE, 1.0);
        assert_eq!(art(&f, Layer::Base), pic(&["......", ".##...", ".##...", "......", "......", "......"]));
        assert_eq!(f.light[4 * 6 + 4], WHITE);
    }

    // ---- the fast paths against the per-pixel path

    #[test]
    fn constant_arguments_are_constant_and_closures_are_not() {
        // The sweeps below take the fast path with the first and the per-pixel path with the second.
        assert_eq!(ColorArg2::constant(&RED), Some(RED));
        assert_eq!(NumArg2::constant(&0.5), Some(0.5));
        assert_eq!(ColorArg1::constant(&RED), Some(RED));
        assert_eq!(NumArg1::constant(&0.5), Some(0.5));
        assert_eq!(ColorArg2::constant(&|_: f64, _: f64| RED), None);
        assert_eq!(NumArg2::constant(&|_: f64, _: f64| 0.5), None);
        assert_eq!(ColorArg1::constant(&|_: f64| RED), None);
        assert_eq!(NumArg1::constant(&|_: f64| 0.5), None);
    }

    /// Deterministic pseudo-random picks, the same on every run.
    struct Pick(u64);
    impl Pick {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        fn of<T: Copy>(&mut self, xs: &[T]) -> T {
            xs[(self.next() >> 16) as usize % xs.len()]
        }
        /// True one time in `n`.
        fn chance(&mut self, n: u64) -> bool {
            (self.next() >> 16).is_multiple_of(n)
        }
    }

    /// The placements the fast paths handle (a move, maybe mirrored, maybe turned a half: `sn` is 0, `cs` is ±1):
    /// (tx, ty, fx, cs, sn).
    const AXIS_ALIGNED: [(f64, f64, f64, f64, f64); 6] =
        [(0.0, 0.0, 1.0, 1.0, 0.0), (5.5, 3.25, 1.0, 1.0, 0.0), (6.0, 4.0, -1.0, 1.0, 0.0), (7.25, 2.5, 1.0, -1.0, 0.0), (4.5, 5.5, -1.0, -1.0, 0.0), (-0.5, 1.0, 1.0, 1.0, 0.0)];
    /// Two they leave to the per-pixel path.
    const TURNED: [(f64, f64, f64, f64, f64); 2] = [(6.0, 4.0, 1.0, 0.955_336_489_125_606, 0.295_520_206_661_339_55), (6.0, 4.0, -1.0, 0.0, 1.0)];

    /// How a painter is set up: placement, clip box, fade, light strength.
    #[derive(Clone, Copy, Debug)]
    struct Setup {
        place: (f64, f64, f64, f64, f64),
        clip: Option<(f64, f64)>,
        fade: f64,
        light_k: f64,
    }

    impl Setup {
        /// Mostly the placements and clips that leave something to see: the rotated ones are one pick in sixteen.
        fn pick(rng: &mut Pick) -> Setup {
            let place = if rng.chance(16) { rng.of(&TURNED) } else { rng.of(&AXIS_ALIGNED) };
            let clip = rng.of(&[None, None, None, None, Some((5.0, 4.0)), Some((9.5, 6.25)), Some((40.0, 40.0)), Some((0.0, 3.0))]);
            Setup { place, clip, fade: rng.of(&[1.0, 1.0, 1.0, 0.75, 0.5]), light_k: rng.of(&[1.0, 1.0, 1.0, 0.6, 0.3]) }
        }
        /// Whether the fast paths take this placement.
        fn axis_aligned(&self) -> bool {
            self.place.4 == 0.0 && self.place.3.abs() == 1.0
        }
        fn apply(&self, p: &mut Painter) {
            let (tx, ty, fx, cs, sn) = self.place;
            (p.tx, p.ty, p.fx, p.cs, p.sn) = (tx, ty, fx, cs, sn);
            p.clip = self.clip;
            p.fade = self.fade;
            p.light_k = self.light_k;
        }
    }

    /// The frame `render` paints: its size and its origin.
    const RW: usize = 16;
    const RH: usize = 12;
    const ROX: i32 = -3;
    const ROY: i32 = -2;

    /// A split frame whose origin is not 0, painting Front, maybe with something under; then `draw` under `s`.
    fn render(s: &Setup, under: bool, draw: impl Fn(&mut Painter)) -> Frame {
        let mut f = create_split_frame(RW, RH, ROX, ROY);
        {
            let mut p = Painter::new(&mut f);
            p.on(Layer::Front);
            if under {
                const COLOURS: [u32; 4] = [0, 0xffa01020, 0x80ff0000, BLUE];
                for sy in ROY..ROY + RH as i32 {
                    for sx in ROX..ROX + RW as i32 {
                        p.put(sx as f64, sy as f64, COLOURS[(sx * 5 + sy * 3).rem_euclid(4) as usize], 1.0);
                        p.add(sx as f64, sy as f64, 0xffd0d0d0, (sx + sy).rem_euclid(5) as f64 * 0.2);
                    }
                }
            }
        }
        let mut p = Painter::new(&mut f);
        s.apply(&mut p);
        draw(&mut p);
        f
    }

    /// `n` random cases: `draw(p, params, true)` and `draw(p, params, false)` must leave the same pixels on every
    /// layer, and, drawn on an empty frame, must be fully removed by a `clear_frame`. Returns how many cases were
    /// effective: under a placement the fast paths take, with a call that has a fast path (`fast_path`), and
    /// changing the frame. Only those compare two different code paths; the rest are drawn for the edges.
    fn sweep<P: std::fmt::Debug>(n: usize, seed: u64, pick: impl Fn(&mut Pick) -> P, fast_path: impl Fn(&P) -> bool, draw: impl Fn(&mut Painter, &P, bool)) -> usize {
        let mut rng = Pick(seed);
        let mut effective = 0;
        for i in 0..n {
            let s = Setup::pick(&mut rng);
            let prm = pick(&mut rng);
            let under = rng.chance(3);
            let mut fast = render(&s, under, |p| draw(p, &prm, true));
            let mut slow = render(&s, under, |p| draw(p, &prm, false));
            for layer in Layer::ALL {
                assert!(fast.pixels(layer) == slow.pixels(layer), "case {i} differs on {layer:?}: {s:?} {prm:?}");
            }
            let changed = if under {
                let before = render(&s, true, |_| {});
                Layer::ALL.iter().any(|&l| fast.pixels(l) != before.pixels(l))
            } else {
                !drawn(&fast).is_empty()
            };
            effective += (s.axis_aligned() && fast_path(&prm) && changed) as usize;
            if !under {
                for f in [&mut fast, &mut slow] {
                    clear_frame(f);
                    assert!(drawn(f).is_empty(), "case {i}: clear_frame left pixels behind: {s:?} {prm:?}");
                }
            }
        }
        effective
    }

    const GRID: [f64; 14] = [-3.0, -1.5, 0.0, 0.5, 1.0, 1.5, 2.25, 3.0, 3.5, 4.0, 5.0, 6.5, 8.0, 12.0];
    const RADII: [f64; 12] = [0.3, 0.55, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 5.0, 6.0, 7.0, 9.0];
    const WIDTHS: [f64; 7] = [0.0, 0.5, 1.0, 2.0, 3.5, 6.0, 100.0];
    const ALPHAS: [f64; 12] = [1.0, 1.0, 1.0, 0.9, 0.8, 0.65, 0.5, 0.4, 0.25, 0.004, 0.0, 2.0];
    const SHAPE_COLOURS: [u32; 8] = [0xffe04020, 0xff2080ff, 0x80ff0000, 0xff60c040, 0xffffffff, 0xff101010, 0xff906020, 0];

    #[test]
    fn disc_fast_path_matches_the_per_pixel_path() {
        let effective = sweep(
            3500,
            1,
            |r| (r.of(&GRID), r.of(&GRID), r.of(&RADII), r.of(&SHAPE_COLOURS), r.of(&ALPHAS)),
            |&(_, _, rad, _, _)| rad >= 0.5,
            |p, &(cx, cy, rad, c, a), fast| {
                if fast {
                    p.disc(cx, cy, rad, c, a)
                } else {
                    p.disc(cx, cy, rad, |_: f64, _: f64| c, |_: f64, _: f64| a)
                }
            },
        );
        assert!(effective >= 1000, "only {effective} effective cases");
    }

    /// A translucent disc blends each colour under it once and remembers it in a 64-slot table keyed by a hash
    /// of the colour; with far more colours than slots, many pairs share a slot and the table must hand each
    /// pixel its own blend, not a neighbour's.
    #[test]
    fn translucent_disc_over_many_colours_blends_each_colour_by_itself() {
        let under = |f: &mut Frame| {
            let mut p = Painter::new(f);
            for y in 0..20 {
                for x in 0..20 {
                    // 400 distinct opaque colours, in an order that keeps changing the colour from pixel to pixel
                    let i = (y * 20 + x) as u32;
                    let c = 0xff00_0000 | ((i * 0x0001_0305) ^ ((i.wrapping_mul(0x9e37_79b1) >> 8) & 0x00ff_ffff));
                    p.put(x as f64, y as f64, c, 1.0);
                }
            }
        };
        let paint = |fast: bool| {
            let mut f = create_frame(20, 20, 0, 0);
            under(&mut f);
            let mut p = Painter::new(&mut f);
            if fast {
                p.disc(10.0, 10.0, 9.0, 0xffe04020, 0.5)
            } else {
                p.disc(10.0, 10.0, 9.0, |_: f64, _: f64| 0xffe04020, |_: f64, _: f64| 0.5)
            }
            f.pixels(Layer::Base).to_vec()
        };
        let before = {
            let mut f = create_frame(20, 20, 0, 0);
            under(&mut f);
            f.pixels(Layer::Base).to_vec()
        };
        let distinct = before.iter().collect::<std::collections::HashSet<_>>().len();
        assert!(distinct > 300, "{distinct} colours under");
        let fast = paint(true);
        assert_ne!(fast, before);
        assert!(fast == paint(false));
    }

    #[test]
    fn circle_fast_path_matches_the_per_pixel_path() {
        let effective = sweep(
            3500,
            2,
            |r| (r.of(&GRID), r.of(&GRID), r.of(&RADII), r.of(&SHAPE_COLOURS), r.of(&ALPHAS)),
            |&(_, _, rad, _, _)| rad >= 0.6,
            |p, &(cx, cy, rad, c, a), fast| {
                if fast {
                    p.circle(cx, cy, rad, c, a)
                } else {
                    p.circle(cx, cy, rad, |_: f64, _: f64| c, |_: f64, _: f64| a)
                }
            },
        );
        assert!(effective >= 1000, "only {effective} effective cases");
    }

    #[test]
    fn ring_fast_path_matches_the_per_pixel_path() {
        let effective = sweep(
            3500,
            3,
            |r| (r.of(&GRID), r.of(&GRID), r.of(&RADII), r.of(&WIDTHS), r.of(&SHAPE_COLOURS), r.of(&ALPHAS)),
            |_| true,
            |p, &(cx, cy, rad, w, c, a), fast| {
                if fast {
                    p.ring(cx, cy, rad, w, c, a)
                } else {
                    p.ring(cx, cy, rad, w, |_: f64, _: f64| c, |_: f64, _: f64| a)
                }
            },
        );
        assert!(effective >= 1000, "only {effective} effective cases");
    }

    #[test]
    fn poly_fast_path_matches_the_per_pixel_path() {
        let effective = sweep(
            3500,
            4,
            |r| {
                let n = 3 + (r.next() % 5) as usize;
                let pts: Vec<[f64; 2]> = (0..n).map(|_| [r.of(&GRID), r.of(&GRID)]).collect();
                (pts, r.of(&SHAPE_COLOURS), r.of(&ALPHAS))
            },
            |_| true,
            |p, prm, fast| {
                let (pts, c, a) = (&prm.0, prm.1, prm.2);
                if fast {
                    p.poly(pts, c, a)
                } else {
                    p.poly(pts, |_: f64, _: f64| c, |_: f64, _: f64| a)
                }
            },
        );
        assert!(effective >= 1000, "only {effective} effective cases");
    }

    #[test]
    fn line_fast_path_matches_the_per_pixel_path() {
        let effective = sweep(
            3500,
            5,
            |r| (r.of(&GRID), r.of(&GRID), r.of(&GRID), r.of(&GRID), r.of(&SHAPE_COLOURS), r.of(&ALPHAS)),
            |_| true,
            |p, &(x0, y0, x1, y1, c, a), fast| {
                if fast {
                    p.line(x0, y0, x1, y1, c, a)
                } else {
                    p.line(x0, y0, x1, y1, |_: f64| c, |_: f64| a)
                }
            },
        );
        assert!(effective >= 1000, "only {effective} effective cases");
    }

    // ---- glow: what the contract says, whatever the falloff

    /// The local point under the centre of screen pixel (sx, sy) when painting under `place` = (tx, ty, fx, cs, sn):
    /// the placement undone by hand.
    fn local_under(place: (f64, f64, f64, f64, f64), sx: i32, sy: i32) -> (f64, f64) {
        let (tx, ty, fx, cs, sn) = place;
        let (dx, dy) = (sx as f64 + 0.5 - tx, sy as f64 + 0.5 - ty);
        ((dx * cs + dy * sn) * fx, -dx * sn + dy * cs)
    }

    /// A way to draw a glow at strength k.
    type DrawAt = Box<dyn Fn(&mut Painter, f64)>;

    /// A glow call: its radius, strength and colour, how far a local point is from what it lights in its own measure
    /// (the light stops where that reaches `r`), and a way to draw it at strength k.
    struct Glow {
        r: f64,
        k: f64,
        c: u32,
        dist: Box<dyn Fn(f64, f64) -> f64>,
        draw: DrawAt,
    }

    /// `n` random glows under random placements, fades and clips, drawn on an empty frame and on one with light
    /// under it. Checked without naming the falloff:
    /// - no pixel loses light, a channel the colour lacks gains none, and nothing at or past `r` changes;
    /// - on an empty frame the light never grows with the distance (a pixel nearer than a lit one is lit too);
    /// - twice the strength never lights less;
    /// - fade and light strength (powers of two, so exact) scale the strength: the same as drawing with k times both;
    /// - a clip box leaves the pixels whose centres are inside it as unclipped and the rest as before.
    ///
    /// Returns how many cases lit any pixel.
    fn glow_props(n: usize, seed: u64, pick: impl Fn(&mut Pick) -> Glow) -> usize {
        let mut rng = Pick(seed);
        let mut lit = 0;
        let light = |f: Frame| f.pixels(Layer::Light).to_vec();
        let chan = |v: u32, sh: u32| (v >> sh) & 255;
        for i in 0..n {
            let picked = Setup::pick(&mut rng);
            let s = Setup { clip: None, ..picked };
            let g = pick(&mut rng);
            let under = rng.chance(3);
            let draw_k = |s: &Setup, k: f64| light(render(s, under, |p| (g.draw)(p, k)));
            let (base, plain) = (light(render(&s, under, |_| {})), draw_k(&s, g.k));
            let ctx = format!("case {i}: {picked:?} r {} k {} c {:#x} under {under}", g.r, g.k, g.c);
            let strongest = [16u32, 8, 0].into_iter().max_by_key(|&sh| chan(g.c, sh)).unwrap();
            let at = |idx: usize| ((idx % RW) as i32 + ROX, (idx / RW) as i32 + ROY);
            let mut falling = Vec::new();
            for idx in 0..plain.len() {
                let (sx, sy) = at(idx);
                let (lx, ly) = local_under(s.place, sx, sy);
                let d = (g.dist)(lx, ly);
                for sh in [16u32, 8, 0] {
                    assert!(chan(plain[idx], sh) >= chan(base[idx], sh), "{ctx}: pixel {sx},{sy} lost light");
                    if chan(g.c, sh) == 0 {
                        assert_eq!(chan(plain[idx], sh), chan(base[idx], sh), "{ctx}: pixel {sx},{sy} gained light in a channel the colour lacks");
                    }
                }
                if d > g.r + 1e-9 {
                    assert_eq!(plain[idx], base[idx], "{ctx}: pixel {sx},{sy} is {d} from the glow, past r");
                } else if !under && d < g.r - 1e-9 {
                    falling.push((d, chan(plain[idx], strongest)));
                }
            }
            // Everything clearly nearer than a pixel is at least as bright.
            falling.sort_by(|a, b| a.0.total_cmp(&b.0));
            let (mut j, mut nearer) = (0, u32::MAX);
            for &(d, v) in &falling {
                while falling[j].0 < d - 1e-9 {
                    nearer = nearer.min(falling[j].1);
                    j += 1;
                }
                assert!(v <= nearer, "{ctx}: a pixel {d} out is brighter ({v}) than one nearer ({nearer})");
            }
            let more = draw_k(&s, g.k * 2.0);
            for idx in 0..plain.len() {
                for sh in [16u32, 8, 0] {
                    assert!(chan(more[idx], sh) >= chan(plain[idx], sh), "{ctx}: twice the strength lights pixel {:?} less", at(idx));
                }
            }
            let (fade, light_k) = (rng.of(&[1.0, 0.5, 0.25]), rng.of(&[1.0, 0.5, 0.25]));
            let faded = draw_k(&Setup { fade, light_k, ..s }, g.k);
            let scaled = draw_k(&Setup { fade: 1.0, light_k: 1.0, ..s }, g.k * fade * light_k);
            assert!(faded == scaled, "{ctx}: fade {fade} and light {light_k} differ from scaling k");
            if let Some((cw, ch)) = picked.clip {
                let clipped = draw_k(&picked, g.k);
                for idx in 0..plain.len() {
                    let (sx, sy) = at(idx);
                    let (lx, ly) = local_under(s.place, sx, sy);
                    let inside = lx >= 0.0 && ly >= 0.0 && lx < cw && ly < ch;
                    assert_eq!(clipped[idx], if inside { plain[idx] } else { base[idx] }, "{ctx}: clip box at pixel {sx},{sy}");
                }
            }
            lit += (plain != base) as usize;
        }
        lit
    }

    const GLOW_RADII: [f64; 8] = [0.5, 1.0, 1.5, 3.0, 5.0, 8.0, 12.0, 30.0];
    const GLOW_KS: [f64; 7] = [0.004, 0.005, 0.05, 0.3, 0.5, 1.0, 2.5];
    const GLOW_COLOURS: [u32; 3] = [WHITE, 0xff80c0ff, RED];

    #[test]
    fn glow_follows_its_contract_under_any_placement_fade_and_clip() {
        let lit = glow_props(1200, 6, |r| {
            let (x, y, rad, c, k) = (r.of(&GRID), r.of(&GRID), r.of(&GLOW_RADII), r.of(&GLOW_COLOURS), r.of(&GLOW_KS));
            Glow { r: rad, k, c, dist: Box::new(move |lx, ly| (lx - x).hypot(ly - y)), draw: Box::new(move |p, k| p.glow(x, y, rad, c, k)) }
        });
        assert!(lit >= 650, "only {lit} cases lit anything");
    }

    #[test]
    fn glow_line_follows_its_contract_under_any_placement_fade_and_clip() {
        let lit = glow_props(1200, 7, |r| {
            let (a, b) = ([r.of(&GRID), r.of(&GRID)], [r.of(&GRID), r.of(&GRID)]);
            let (rad, c, k) = (r.of(&GLOW_RADII), r.of(&GLOW_COLOURS), r.of(&GLOW_KS));
            // The distance from a point to the segment a-b, by hand.
            let dist = move |x: f64, y: f64| {
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let l2 = dx * dx + dy * dy;
                let u = if l2 == 0.0 { 0.0 } else { (((x - a[0]) * dx + (y - a[1]) * dy) / l2).clamp(0.0, 1.0) };
                (a[0] + dx * u - x).hypot(a[1] + dy * u - y)
            };
            Glow { r: rad, k, c, dist: Box::new(dist), draw: Box::new(move |p, k| p.glow_line(a[0], a[1], b[0], b[1], rad, c, k)) }
        });
        assert!(lit >= 650, "only {lit} cases lit anything");
    }

    #[test]
    fn glow_ring_follows_its_contract_under_any_placement_fade_and_clip() {
        let lit = glow_props(1200, 8, |r| {
            let (x, y, big_r) = (r.of(&GRID), r.of(&GRID), r.of(&[0.0, 1.0, 2.5, 4.0, 6.5, 11.0]));
            let (rad, c, k) = (r.of(&GLOW_RADII), r.of(&GLOW_COLOURS), r.of(&GLOW_KS));
            Glow { r: rad, k, c, dist: Box::new(move |lx, ly| ((lx - x).hypot(ly - y) - big_r).abs()), draw: Box::new(move |p, k| p.glow_ring(x, y, big_r, rad, c, k)) }
        });
        assert!(lit >= 650, "only {lit} cases lit anything");
    }
    // ---- emission: the plane follows the colour on every write

    /// The emission strength of every pixel of the colour being painted (the layer has no plane: all 0).
    fn emission(f: &Frame) -> Vec<f32> {
        f.emission(Layer::Base).map_or_else(|| vec![0.0; f.w * f.h], <[f32]>::to_vec)
    }

    #[test]
    fn what_a_primitive_draws_in_a_scope_emits_and_a_plain_write_over_it_does_not() {
        // Blends mix by alpha, so only the opaque primitives are asked for a hard 0 or 1
        for (name, draw) in colour_prims().into_iter().filter(|(n, _)| !n.starts_with("blend")) {
            let glowed = paint(12, 12, |p| p.glowing(1.0, draw));
            let colour = &glowed.color;
            assert!(colour.iter().any(|&c| c != 0), "{name} paints nothing");
            for (i, (&c, e)) in colour.iter().zip(emission(&glowed)).enumerate() {
                assert_eq!(e, if c != 0 { 1.0 } else { 0.0 }, "{name}, pixel {i}: glowing then nothing");
            }
            let over = paint(12, 12, |p| {
                p.glowing(1.0, draw);
                draw(p);
            });
            assert!(emission(&over).iter().all(|&e| e == 0.0), "{name}: a plain write over a glowing one still emits");
            let under = paint(12, 12, |p| {
                draw(p);
                p.glowing(1.0, draw);
            });
            assert_eq!(emission(&under), emission(&glowed), "{name}: a glowing write over a plain one doesn't emit in full");
        }
    }

    #[test]
    fn a_plain_blend_over_a_glowing_pixel_keeps_the_share_it_does_not_cover() {
        let blends = draws! {
            "blend_px" => |p| p.blend_px(5.0, 5.0, WHITE, 0.5),
            "blend" => |p| p.blend(5.0, 5.0, WHITE, 0.5),
            "disc (translucent runs)" => |p| p.disc(5.5, 5.5, 0.6, WHITE, 0.5),
            "disc (per pixel)" => |p| p.disc(5.5, 5.5, 0.6, |_: f64, _: f64| WHITE, |_: f64, _: f64| 0.5),
        };
        for (name, blend) in blends {
            let f = paint(12, 12, |p| {
                p.glowing(1.0, |p| p.rect(4.0, 4.0, 3.0, 3.0, RED, 1.0));
                blend(p);
            });
            let e = emission(&f);
            assert_eq!(e[5 * 12 + 5], 0.5, "{name}");
            assert_eq!(e[4 * 12 + 4], 1.0, "{name}: what the blend leaves alone");
        }
    }

    #[test]
    fn a_dithered_run_emits_on_the_pixels_it_keeps_and_a_plain_one_over_it_clears_just_those() {
        let f = paint(12, 12, |p| {
            p.glowing(1.0, |p| p.circle(6.0, 6.0, 5.0, RED, 0.5));
            p.circle(6.0, 6.0, 3.0, WHITE, 0.5);
        });
        let (mut kept, mut cleared) = (0, 0);
        for (&c, e) in f.color.iter().zip(emission(&f)) {
            match c {
                RED => {
                    assert_eq!(e, 1.0);
                    kept += 1;
                }
                WHITE => {
                    assert_eq!(e, 0.0);
                    cleared += 1;
                }
                _ => assert_eq!(e, 0.0),
            }
        }
        assert!(kept > 0 && cleared > 0, "{kept} kept, {cleared} cleared");
    }

    #[test]
    fn a_glowing_blend_over_nothing_emits_its_strength_times_its_alpha() {
        let f = paint(12, 12, |p| p.glowing(0.8, |p| p.blend_px(5.0, 5.0, WHITE, 0.5)));
        assert!((emission(&f)[5 * 12 + 5] - 0.4).abs() < 1e-6);
    }

    #[test]
    fn nested_scopes_and_the_light_option_multiply_into_a_pixels_strength() {
        let f = paint(12, 12, |p| {
            p.light_k = 0.5;
            p.glowing(0.5, |p| p.glowing(0.5, |p| p.px(5.5, 5.5, RED)));
        });
        assert_eq!(emission(&f)[5 * 12 + 5], 0.125);
    }

    #[test]
    fn a_layer_that_never_emits_gets_no_plane_and_a_plane_follows_its_layer_across_on() {
        let mut f = create_split_frame(12, 12, 0, 0);
        let mut p = Painter::new(&mut f);
        p.px(1.5, 1.5, RED);
        p.on(Layer::Front);
        p.glowing(1.0, |p| p.px(2.5, 2.5, RED));
        p.on(Layer::Base);
        p.px(1.5, 1.5, WHITE);
        assert!(f.emission(Layer::Base).is_none() && f.emission(Layer::Back).is_none());
        assert_eq!(f.emission(Layer::Front).map(|e| e[2 * 12 + 2]), Some(1.0));
    }
}
