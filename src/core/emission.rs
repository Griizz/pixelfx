//! Emission: how strongly each colour pixel of a layer emits light, as a game's bloom sees it, and the CPU bloom the
//! previews draw from it.
//!
//! While drawing, a frame keeps an emission strength per colour pixel (`Frame::emission`, set by the painter's
//! `glowing` scopes). It leaves the engine as one byte per pixel (`layer_emit_in`): `round(clamp(s / EMIT_MAX) * 255)`
//! after a boost for pixels that stand alone, which a game's glow would otherwise barely light. Previews put the same
//! light on screen with `bloom`; sheets never contain it.

use super::fx::Frame;
use super::js;
use super::math::Rect;
use super::painter::Layer;

/// The strength a sheet byte of 255 stands for: it covers the Glow control's range (0..2) times nested scopes.
pub const EMIT_MAX: f32 = 2.0;
/// How much light a unit of strength adds to its pixel's hue (the shader's `emit_scale`).
pub const EMIT_SCALE: f32 = 1.5;
/// The brightest channel a hue is divided by at least: grey left over an emitting pixel doesn't bloom white.
pub const HUE_FLOOR: f32 = 0.35;
/// A pixel's strength grows by `(1 / coverage) ^ 0.5`, `coverage` being the share of emitting pixels in the
/// `WINDOW` x `WINDOW` block around it, but at most `BOOST_MAX` times: sparks bloom, solid areas stay as drawn.
const BOOST_MAX: f32 = 3.0;
const WINDOW: usize = 5;
const REACH: usize = WINDOW / 2;

/// The byte of strength `s`.
#[inline]
fn encode(s: f32) -> u8 {
    ((s / EMIT_MAX).clamp(0.0, 1.0) * 255.0).round() as u8
}

/// The strength of byte `b`.
#[inline]
pub fn decode(b: u8) -> f32 {
    f32::from(b) / 255.0 * EMIT_MAX
}

/// The emission bytes of colour layer `layer` in `r` (inside the frame): `r.w * r.h` bytes, rows of `r.w`, boost
/// applied; `None` when nothing in `r` emits, and always for Light.
pub fn layer_emit_in(f: &Frame, layer: Layer, r: Rect) -> Option<Vec<u8>> {
    boosted(f.emission(layer)?, f.w, f.h, r)
}

/// `layer_emit_in` over the whole frame.
pub fn layer_emit(f: &Frame, layer: Layer) -> Option<Vec<u8>> {
    layer_emit_in(f, layer, Rect { x: 0, y: 0, w: f.w as i32, h: f.h as i32 })
}

/// The boosted bytes of `plane` (`w` x `h`) in `r`. The block that decides a pixel's boost reaches outside `r` into the
/// plane, so a pixel's byte doesn't depend on the cut. The blocks' pixel counts come from running sums.
fn boosted(plane: &[f32], w: usize, h: usize, r: Rect) -> Option<Vec<u8>> {
    let (x0, y0, rw, rh) = (r.x as usize, r.y as usize, r.w as usize, r.h as usize);
    let (cx0, cx1) = (x0.saturating_sub(REACH), (x0 + rw + REACH).min(w));
    let emits = |e: f32| u8::from(encode(e) > 0);
    // how many pixels emit in each column of the rows around the one at hand
    let mut col = vec![0u8; cx1 - cx0];
    let row_of = |col: &mut [u8], y: usize, add: bool| {
        for (c, &e) in col.iter_mut().zip(&plane[y * w + cx0..y * w + cx1]) {
            if add {
                *c += emits(e);
            } else {
                *c -= emits(e);
            }
        }
    };
    for y in y0.saturating_sub(REACH)..(y0 + REACH + 1).min(h) {
        row_of(&mut col, y, true);
    }
    let mut boost = [0.0f32; WINDOW * WINDOW + 1];
    for (n, b) in boost.iter_mut().enumerate().skip(1) {
        *b = ((WINDOW * WINDOW) as f32 / n as f32).sqrt().min(BOOST_MAX);
    }
    let mut out = vec![0u8; rw * rh];
    let mut any = false;
    for (row, out) in out.chunks_exact_mut(rw).enumerate() {
        let y = y0 + row;
        if row > 0 {
            if y + REACH < h {
                row_of(&mut col, y + REACH, true);
            }
            if y > REACH {
                row_of(&mut col, y - REACH - 1, false);
            }
        }
        let at = |x: usize| usize::from(if (cx0..cx1).contains(&x) { col[x - cx0] } else { 0 });
        let mut n: usize = (x0.saturating_sub(REACH)..=x0 + REACH).map(at).sum();
        for (j, o) in out.iter_mut().enumerate() {
            let x = x0 + j;
            if j > 0 {
                n += at(x + REACH);
                n -= x.checked_sub(REACH + 1).map_or(0, at);
            }
            let e = plane[y * w + x];
            if encode(e) > 0 {
                *o = encode(e * boost[n]);
                any = true;
            }
        }
    }
    any.then_some(out)
}

/// What Godot's 2D glow does with the strength sheets carry, as the demo's `WorldEnvironment` sets it up (4.7.2,
/// Forward+, `rendering/viewport/hdr_2d`): glow on, additive, intensity 1, strength 1, bloom 0, HDR threshold 1, HDR
/// scale 2, luminance cap 12, levels 0..=3 at weight 1 (the engine's `rendering/environment/glow/upscale_mode` is
/// bicubic). Everything is linear light, `hdr_2d` blends and glows in linear and converts to sRGB at the very end.
///
/// 1. The glow pass of the layer shader adds `hue * strength * EMIT_SCALE * alpha` to the pixel (`hue` the linear
///    colour over its brightest channel, at least `HUE_FLOOR`): bright pixels go past 1 and clip on the way out.
/// 2. The glow takes the finished image, halves it by averaging 2 x 2 (level 0), softens bright spots against
///    fireflies (`x / (1 + luma(x) / 12)`), blurs with a 9-tap gaussian, undoes the softening and keeps what is
///    brighter than the threshold: `x * smoothstep(1, 3, max(x))`, at most 12 per channel. This is the only level that
///    looks at brightness, and it looks at the *blurred* image, so a lone bright pixel does not glow.
/// 3. Each next level averages the one before 2 x 2 and blurs it the same way. The final image adds the four levels,
///    each sampled with a cubic B-spline.
///
/// Godot works at screen resolution. A game shows a pixel of art as `GLOW_ZOOM` screen pixels, so level 0 has two
/// texels per art pixel and level 3 a quarter of one; the reach of the glow *in art pixels* depends on that zoom and
/// the previews (CLI, Studio, gallery) assume this one (the owner's comparison page uses it too). A game that shows
/// its art at a lower zoom gets a wider glow in art pixels than the preview, at a higher zoom a narrower one. Studio
/// is to read the zoom from the project's settings; until then it is fixed at 4.
const GLOW_ZOOM: i32 = 4;
/// Texels per art pixel of each level as `num / den`: level 0 is half the screen resolution, each level half of the one
/// before. `GLOW_ZOOM` 4: 2, 1, 1/2, 1/4.
const LEVEL_SCALE: [(i32, i32); GLOW_LEVELS] = [(2, 1), (1, 1), (1, 2), (1, 4)];
const GLOW_LEVELS: usize = 4;
/// A region of the frame is cut in cells of this many art pixels so every level's texels line up with them.
const CELL: i32 = 4;
/// Godot's glow kernel (`copy.glsl`, `MODE_GLOW`): taps at distance 0..=4 of a separable gaussian.
const KERNEL: [f32; 5] = [0.2024, 0.1790, 0.1240, 0.0672, 0.0285];
const LUMA: [f32; 3] = [0.299, 0.587, 0.114];
/// `glow_hdr_luminance_cap` (the shader uses at least 6 for the firefly softening).
const LUMINANCE_CAP: f32 = 12.0;
/// `glow_hdr_threshold` and `glow_hdr_scale`: the first level keeps `smoothstep(threshold, threshold + scale, x)`.
const HDR_THRESHOLD: f32 = 1.0;
const HDR_SCALE: f32 = 2.0;
/// How far from the emitting pixels (art pixels) the levels still have light worth a byte: the first level's tail, then
/// the reach of the blur of each coarser one, and the cubic filter.
const GLOW_REACH: i32 = 40;
/// How far (art pixels) from the emitters each level has light worth keeping: its own kernel past the one before.
const LEVEL_REACH: [i32; GLOW_LEVELS] = [LEVEL0_REACH, 8, 16, GLOW_REACH];
/// The first level is lit only within this many art pixels of an emitting one (4 texels of its kernel at 2 per pixel).
const LEVEL0_REACH: i32 = 2;
/// Art pixels of canvas a flat sheet needs around the drawing for the bloom not to be cut at the edge: the reach of
/// the coarsest glow level.
pub const BLOOM_MARGIN: usize = GLOW_REACH as usize;

/// The sRGB transfer function, 8-bit values to linear light and back, from `js::pow` so every platform has the same.
struct Srgb {
    linear: [f32; 256],
    /// The linear value between code `k` and `k + 1`.
    cut: [f32; 255],
}

fn srgb() -> &'static Srgb {
    static TABLE: std::sync::OnceLock<Srgb> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        let lin = |v: f64| if v < 0.04045 { v / 12.92 } else { js::pow((v + 0.055) / 1.055, 2.4) };
        let mut t = Srgb { linear: [0.0; 256], cut: [0.0; 255] };
        for (k, v) in t.linear.iter_mut().enumerate() {
            *v = lin(k as f64 / 255.0) as f32;
        }
        for (k, v) in t.cut.iter_mut().enumerate() {
            *v = lin((k as f64 + 0.5) / 255.0) as f32;
        }
        t
    })
}

/// The 8-bit sRGB code of linear `x`: `round(255 * encode(x))`, clipped to 0..=255.
#[inline]
fn encode_srgb(t: &Srgb, x: f32) -> u8 {
    t.cut.partition_point(|&c| c <= x) as u8
}

/// A byte pixel `base` (straight alpha, sRGB) lit by linear `add` as the glow adds it to the buffer: in linear light,
/// premultiplied, then converted back. Over transparency the result is as opaque as the light is bright.
pub(crate) fn lit_px(base: [u8; 4], add: [f32; 3]) -> [u8; 4] {
    let t = srgb();
    let pa = f32::from(base[3]) / 255.0;
    let p: [f32; 3] = std::array::from_fn(|c| t.linear[usize::from(base[c])] * pa + add[c]);
    if base[3] == 255 {
        return [encode_srgb(t, p[0]), encode_srgb(t, p[1]), encode_srgb(t, p[2]), 255];
    }
    let glow = f32::from(encode_srgb(t, add[0].max(add[1]).max(add[2]))) / 255.0;
    let na = pa.max(glow).min(1.0);
    if na <= 0.0 {
        return base;
    }
    [encode_srgb(t, p[0] / na), encode_srgb(t, p[1] / na), encode_srgb(t, p[2] / na), (na * 255.0).round() as u8]
}

/// A plane of texels at `num / den` texels per art pixel, its first texel at (`x0`, `y0`) in that level's texel grid.
struct Level {
    x0: i32,
    y0: i32,
    w: usize,
    h: usize,
    data: Vec<[f32; 3]>,
}

impl Level {
    /// The texel at (`x`, `y`) of the level's grid; nothing outside the plane.
    fn at(&self, x: i32, y: i32) -> [f32; 3] {
        let (x, y) = (x - self.x0, y - self.y0);
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
            [0.0; 3]
        } else {
            self.data[y as usize * self.w + x as usize]
        }
    }

    /// Adds this level, a cubic B-spline sampled at the centre of every art pixel of `x0..x1` x `y0..y1` (the glow's
    /// `texture2D_bicubic`), to `out` (`stride` wide, indexed by art pixel). Does the rows first, so a sample costs
    /// four taps twice instead of sixteen.
    fn add_cubic(&self, scale: (i32, i32), out: &mut [[f32; 3]], stride: usize, (x0, x1): (i32, i32), (y0, y1): (i32, i32)) {
        let reaches = |tx: i32, size: usize, origin: i32| tx + 4 > origin && tx < origin + size as i32;
        let xs: Vec<(i32, i32, [f32; 4])> = (x0..x1).map(|x| (x, taps(x, scale))).map(|(x, (t, w))| (x, t, w)).filter(|&(_, tx, _)| reaches(tx, self.w, self.x0)).collect();
        let ys: Vec<(i32, i32, [f32; 4])> = (y0..y1).map(|y| (y, taps(y, scale))).map(|(y, (t, w))| (y, t, w)).filter(|&(_, ty, _)| reaches(ty, self.h, self.y0)).collect();
        if xs.is_empty() || ys.is_empty() {
            return;
        }
        let (ty0, ty1) = (ys[0].1, ys[ys.len() - 1].1);
        // the level's rows ty0..ty1 + 4, each resampled along x
        let rows = (ty1 + 4 - ty0) as usize;
        let mut mid = vec![[0.0f32; 3]; rows * xs.len()];
        for (r, row) in mid.chunks_exact_mut(xs.len()).enumerate() {
            let ty = ty0 + r as i32 - self.y0;
            if ty < 0 || ty as usize >= self.h {
                continue;
            }
            let src = &self.data[ty as usize * self.w..][..self.w];
            for (o, &(_, tx, w)) in row.iter_mut().zip(&xs) {
                for (k, wk) in w.iter().enumerate() {
                    let i = tx + k as i32 - self.x0;
                    if i >= 0 && (i as usize) < self.w {
                        for c in 0..3 {
                            o[c] += wk * src[i as usize][c];
                        }
                    }
                }
            }
        }
        for &(y, ty, w) in &ys {
            for (j, wj) in w.iter().enumerate() {
                let row = &mid[(ty + j as i32 - ty0) as usize * xs.len()..][..xs.len()];
                for (&(x, _, _), m) in xs.iter().zip(row) {
                    let o = &mut out[y as usize * stride + x as usize];
                    for c in 0..3 {
                        o[c] += wj * m[c];
                    }
                }
            }
        }
    }
}

/// Where a cubic B-spline sample of art pixel `a`'s centre falls in a level of `num / den` texels per art pixel (the
/// glow's `texture2D_bicubic`): the first of four texels and their weights.
fn taps(a: i32, (num, den): (i32, i32)) -> (i32, [f32; 4]) {
    let n = (2 * a + 1) * num + den;
    let (iuv, rem) = (n.div_euclid(2 * den), n.rem_euclid(2 * den));
    let f = rem as f32 / (2 * den) as f32;
    let w0 = (1.0 / 6.0) * (f * (f * (-f + 3.0) - 3.0) + 1.0);
    let w1 = (1.0 / 6.0) * (f * f * (3.0 * f - 6.0) + 4.0);
    let w2 = (1.0 / 6.0) * (f * (f * (-3.0 * f + 3.0) + 3.0) + 1.0);
    let w3 = (1.0 / 6.0) * (f * f * f);
    (iuv - 2, [w0, w1, w2, w3])
}

#[inline]
fn dot_luma(c: [f32; 3]) -> f32 {
    c[0] * LUMA[0] + c[1] * LUMA[1] + c[2] * LUMA[2]
}

/// `src` (`w` x `h`) blurred by the glow's separable 9-tap kernel; nothing beyond the edges.
fn blur(src: &[[f32; 3]], w: usize, h: usize) -> Vec<[f32; 3]> {
    const R: usize = KERNEL.len() - 1;
    let sym = |at: &dyn Fn(isize) -> [f32; 3]| -> [f32; 3] {
        let mut acc = at(0).map(|v| v * KERNEL[0]);
        for (d, k) in KERNEL.iter().enumerate().skip(1) {
            let (a, b) = (at(-(d as isize)), at(d as isize));
            for c in 0..3 {
                acc[c] += k * (a[c] + b[c]);
            }
        }
        acc
    };
    let mut tmp = vec![[0.0f32; 3]; w * h];
    for (row, out) in src.chunks_exact(w).zip(tmp.chunks_exact_mut(w)) {
        for (x, o) in out.iter_mut().enumerate() {
            *o = if x >= R && x + R < w {
                sym(&|d| row[(x as isize + d) as usize])
            } else {
                sym(&|d| usize::try_from(x as isize + d).ok().and_then(|i| row.get(i)).copied().unwrap_or([0.0; 3]))
            };
        }
    }
    let mut out = vec![[0.0f32; 3]; w * h];
    for (y, out) in out.chunks_exact_mut(w).enumerate() {
        let row = |d: isize| usize::try_from(y as isize + d).ok().filter(|&r| r < h).map(|r| &tmp[r * w..][..w]);
        for (d, &k) in KERNEL.iter().enumerate() {
            for side in if d == 0 { [Some(0isize), None] } else { [Some(d as isize), Some(-(d as isize))] } {
                let Some(src) = side.and_then(row) else { continue };
                for (o, p) in out.iter_mut().zip(src) {
                    for c in 0..3 {
                        o[c] += k * p[c];
                    }
                }
            }
        }
    }
    out
}

/// What Godot's glow adds to each pixel of `f` (the colour layers `layers`), as linear light: the emitting pixels'
/// own boost and the four glow levels around them (see `GLOW_ZOOM`). `base` is the frame as the layers and raw light
/// make it without any of this (RGBA bytes over the background, `f.w * f.h * 4`), which the first glow level
/// thresholds together with the boost. `layers` are in draw order: a colour layer's boost is covered by the layers
/// after it, by their alpha. `None` when nothing emits.
pub(crate) fn bloom(f: &Frame, layers: &[Layer], base: &[u8]) -> Option<Vec<[f32; 3]>> {
    let sources: Vec<(Layer, Rect, Vec<u8>)> = layers
        .iter()
        .filter_map(|&l| {
            let r = f.drawn_box(l)?;
            Some((l, r, layer_emit_in(f, l, r)?))
        })
        .collect();
    let first = sources.first()?;
    let mut area = first.1;
    for (_, r, _) in &sources {
        let (x1, y1) = ((area.x + area.w).max(r.x + r.w), (area.y + area.h).max(r.y + r.h));
        (area.x, area.y) = (area.x.min(r.x), area.y.min(r.y));
        (area.w, area.h) = (x1 - area.x, y1 - area.y);
    }
    let t = srgb();
    let (fw, fh) = (f.w as i32, f.h as i32);

    // The boost of every emitting pixel, in the box `e` around the emitters wide enough for level 0's kernel.
    let reach = 2 * LEVEL0_REACH;
    let (ex, ey, ew, eh) = (area.x - reach, area.y - reach, (area.w + 2 * reach) as usize, (area.h + 2 * reach) as usize);
    let mut boost = vec![[0.0f32; 3]; ew * eh];
    for (layer, r, bytes) in &sources {
        let px = f.pixels(*layer);
        // Godot adds a layer's glow right after its colour, so the colour layers above cover it by their alpha
        let above: Vec<&[u32]> = layers[layers.iter().position(|l| l == layer).map_or(0, |i| i + 1)..].iter().map(|&l| f.pixels(l)).filter(|p| !p.is_empty()).collect();
        for (row, bytes) in bytes.chunks_exact(r.w as usize).enumerate() {
            let y = r.y + row as i32;
            for (j, &b) in bytes.iter().enumerate().filter(|(_, b)| **b > 0) {
                let x = r.x + j as i32;
                let c = px[y as usize * f.w + x as usize];
                let lin: [f32; 3] = std::array::from_fn(|i| t.linear[((c >> (8 * i)) & 255) as usize]);
                let uncovered: f32 = above.iter().map(|p| 1.0 - (p[y as usize * f.w + x as usize] >> 24) as f32 / 255.0).product();
                let k = decode(b) * EMIT_SCALE * ((c >> 24) & 255) as f32 / 255.0 * uncovered / lin[0].max(lin[1]).max(lin[2]).max(HUE_FLOOR);
                let d = &mut boost[(y - ey) as usize * ew + (x - ex) as usize];
                for i in 0..3 {
                    d[i] += lin[i] * k;
                }
            }
        }
    }

    // Level 0: the image (base and boost), a texel per half screen pixel, softened, blurred and thresholded, kept
    // only where the kernel of an emitting pixel reaches.
    let z = GLOW_ZOOM as usize / 2;
    let mut hdr = vec![[0.0f32; 3]; ew * z * eh * z];
    for y in 0..eh {
        for x in 0..ew {
            let (gx, gy) = (ex + x as i32, ey + y as i32);
            let mut c = boost[y * ew + x];
            if (0..fw).contains(&gx) && (0..fh).contains(&gy) {
                let b = &base[(gy as usize * f.w + gx as usize) * 4..][..4];
                let pa = f32::from(b[3]) / 255.0;
                for i in 0..3 {
                    c[i] += t.linear[usize::from(b[i])] * pa;
                }
            }
            let k = 1.0 / (1.0 + dot_luma(c) / LUMINANCE_CAP);
            let c = c.map(|v| v * k);
            for j in 0..z {
                hdr[(y * z + j) * ew * z + x * z..][..z].fill(c);
            }
        }
    }
    let blurred = blur(&hdr, ew * z, eh * z);
    drop(hdr);
    // the part around the emitters
    let (lw, lh) = ((area.w + 2 * LEVEL0_REACH) as usize * z, (area.h + 2 * LEVEL0_REACH) as usize * z);
    let skip = (reach - LEVEL0_REACH) as usize * z;
    let mut l0 = Level { x0: (area.x - LEVEL0_REACH) * z as i32, y0: (area.y - LEVEL0_REACH) * z as i32, w: lw, h: lh, data: vec![[0.0; 3]; lw * lh] };
    for y in 0..lh {
        for x in 0..lw {
            let c = blurred[(y + skip) * ew * z + x + skip];
            let c = c.map(|v| v / (1.0 - dot_luma(c) / LUMINANCE_CAP));
            let lum = c[0].max(c[1]).max(c[2]);
            let s = ((lum - HDR_THRESHOLD) / HDR_SCALE).clamp(0.0, 1.0);
            let feedback = s * s * (3.0 - 2.0 * s);
            l0.data[y * lw + x] = c.map(|v| (v * feedback).min(LUMINANCE_CAP));
        }
    }
    drop(blurred);

    // Levels 1..=3, each over the region its light can reach (in whole cells of `CELL` art pixels), made from the one
    // before: averaged 2 x 2, then blurred.
    let floor = |v: i32| v.div_euclid(CELL) * CELL;
    let mut levels = vec![l0];
    for (&(num, den), reach) in LEVEL_SCALE.iter().zip(LEVEL_REACH).skip(1) {
        let (ax0, ay0) = (floor(area.x - reach), floor(area.y - reach));
        let (aw, ah) = (floor(area.x + area.w + reach + CELL - 1) - ax0, floor(area.y + area.h + reach + CELL - 1) - ay0);
        let (x0, y0) = (ax0 * num / den, ay0 * num / den);
        let (w, h) = ((aw * num / den) as usize, (ah * num / den) as usize);
        let prev = levels.last().unwrap();
        let mut data = vec![[0.0f32; 3]; w * h];
        for (y, row) in data.chunks_exact_mut(w).enumerate() {
            for (x, o) in row.iter_mut().enumerate() {
                let (px, py) = (2 * (x0 + x as i32), 2 * (y0 + y as i32));
                let (a, b, c, d) = (prev.at(px, py), prev.at(px + 1, py), prev.at(px, py + 1), prev.at(px + 1, py + 1));
                *o = std::array::from_fn(|i| (a[i] + b[i] + c[i] + d[i]) * 0.25);
            }
        }
        let data = blur(&data, w, h);
        levels.push(Level { x0, y0, w, h, data });
    }

    // The sum of the levels at the centre of each art pixel, plus the boost.
    let mut out = vec![[0.0f32; 3]; f.w * f.h];
    let last = &levels[GLOW_LEVELS - 1];
    let (x0, x1) = (((last.x0 * 4).max(0)), ((last.x0 + last.w as i32) * 4).min(fw));
    let (y0, y1) = ((last.y0 * 4).max(0), ((last.y0 + last.h as i32) * 4).min(fh));
    for (level, &scale) in levels.iter().zip(&LEVEL_SCALE) {
        level.add_cubic(scale, &mut out, f.w, (x0, x1), (y0, y1));
    }
    for (y, row) in boost.chunks_exact(ew).enumerate() {
        for (x, b) in row.iter().enumerate().filter(|(_, b)| b.iter().any(|&v| v > 0.0)) {
            let o = &mut out[(ey + y as i32) as usize * f.w + (ex + x as i32) as usize];
            for c in 0..3 {
                o[c] += b[c];
            }
        }
    }
    Some(out)
}

/// `out` (RGBA bytes of `f`) with the light of `add` (`bloom`) put on it.
pub(crate) fn light_up(out: &mut [u8], add: &[[f32; 3]]) {
    for (px, a) in out.as_chunks_mut::<4>().0.iter_mut().zip(add) {
        if a.iter().any(|&v| v > 0.0) {
            *px = lit_px(*px, *a);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::color::rgb;
    use crate::core::fx::{create_frame, create_split_frame, layer_rgba, painter_for};

    const BLUE: u32 = 0xffff_0000;

    /// A square of `n` x `n` pixels at (x, y) painted at emission strength `k`.
    fn block(f: &mut Frame, x: f64, y: f64, n: u32, k: f64) {
        let mut p = painter_for(f);
        p.glowing(k, |p| {
            for j in 0..n {
                for i in 0..n {
                    p.px(x + f64::from(i) + 0.5, y + f64::from(j) + 0.5, BLUE);
                }
            }
        });
    }

    fn byte(f: &Frame, x: usize, y: usize) -> u8 {
        let all = layer_emit(f, Layer::Base).expect("something emits");
        all[y * f.w + x]
    }

    #[test]
    fn nested_scopes_and_the_light_option_end_up_in_the_byte_of_a_pixel_inside_a_solid_area() {
        let mut f = create_frame(32, 32, 0, 0);
        {
            let mut p = painter_for(&mut f);
            p.light_k = 0.5;
            p.glowing(1.0, |p| {
                p.glowing(0.5, |p| {
                    for j in 0..9 {
                        for i in 0..9 {
                            p.px(f64::from(i) + 8.5, f64::from(j) + 8.5, BLUE);
                        }
                    }
                })
            });
        }
        // 1 x 0.5 x 0.5 = 0.25 of EMIT_MAX 2: round(0.125 * 255)
        assert_eq!(byte(&f, 12, 12), 32);
        assert_eq!(encode(1.0), 128, "1.0 is the middle of the range");
        assert_eq!(encode(5.0), 255);
    }

    #[test]
    fn a_pixel_alone_is_boosted_and_one_inside_a_solid_area_is_not() {
        let mut f = create_frame(32, 32, 0, 0);
        block(&mut f, 3.0, 3.0, 1, 0.25);
        block(&mut f, 12.0, 12.0, 9, 0.25);
        let lone = byte(&f, 3, 3);
        assert_eq!(byte(&f, 16, 16), 32);
        // a fifth of the strength for coverage 1/25: boosted by min(3, 5)
        assert_eq!(lone, encode(0.25 * BOOST_MAX));
        // beside a few others it grows by less
        block(&mut f, 5.0, 3.0, 2, 0.25);
        assert!(byte(&f, 3, 3) < lone && byte(&f, 3, 3) > 32);
    }

    #[test]
    fn a_pixels_byte_does_not_depend_on_where_the_rect_is_cut() {
        let mut f = create_frame(32, 32, 0, 0);
        for x in [8.0, 10.0, 11.0, 12.0] {
            block(&mut f, x, 10.0, 1, 0.5);
        }
        let whole = layer_emit(&f, Layer::Base).unwrap();
        // the rect holds only the pixel at x = 10; the three beside it, outside the rect, still count in its block
        let cut = layer_emit_in(&f, Layer::Base, Rect { x: 10, y: 9, w: 1, h: 3 }).unwrap();
        assert_eq!(cut, [0, whole[10 * 32 + 10], 0]);
        assert!(whole[10 * 32 + 10] < encode(0.5 * BOOST_MAX), "four in a block of 25: boosted by 2.5, not 3");
    }

    #[test]
    fn nothing_emits_without_a_scope_and_the_light_never_does() {
        let mut f = create_split_frame(16, 16, 0, 0);
        painter_for(&mut f).px(4.5, 4.5, BLUE);
        assert_eq!(layer_emit(&f, Layer::Base), None);
        block(&mut f, 6.0, 6.0, 2, 1.0);
        assert!(layer_emit(&f, Layer::Base).is_some());
        assert_eq!(layer_emit(&f, Layer::Light), None);
        assert_eq!(layer_emit(&f, Layer::Front), None);
    }

    /// Composites a `n` x `n` red square (`n` > 0) at (16, 16) of a 48 x 48 frame over black; `glow` says whether it emits.
    fn red_square(glow: bool, n: u32) -> (Frame, Vec<u8>) {
        let mut f = create_frame(48, 48, 0, 0);
        let red = rgb(255.0, 0.0, 0.0);
        let mut p = painter_for(&mut f);
        let paint = |p: &mut crate::core::painter::Painter| {
            for j in 0..n {
                for i in 0..n {
                    p.px(16.5 + f64::from(i), 16.5 + f64::from(j), red);
                }
            }
        };
        if glow {
            p.glowing(1.0, paint);
        } else {
            paint(&mut p);
        }
        let mut out = vec![0; 48 * 48 * 4];
        crate::core::fx::composite(&f, &mut out, crate::core::fx::Bg::Flat(0xff00_0000), 1.0);
        (f, out)
    }

    fn px(out: &[u8], x: usize, y: usize) -> [u8; 4] {
        <[u8; 4]>::try_from(&out[(y * 48 + x) * 4..][..4]).unwrap()
    }

    #[test]
    fn composite_lights_the_surroundings_of_an_emitting_area_in_its_hue_and_leaves_the_sheet_alone() {
        let (plain, flat) = red_square(false, 9);
        let (glowing, bloomed) = red_square(true, 9);
        assert_eq!(px(&flat, 28, 20), [0, 0, 0, 255]);
        let near = px(&bloomed, 27, 20);
        assert!(near[0] > 0 && near[1] == 0 && near[2] == 0, "{near:?} is not red light");
        assert!(px(&bloomed, 32, 20)[0] < near[0], "the light falls off");
        assert!(px(&bloomed, 0, 0)[0] < near[0] / 8, "far from it hardly anything is lit");
        // what is baked into a sheet doesn't change
        assert_eq!(layer_rgba(&glowing, Layer::Base), layer_rgba(&plain, Layer::Base));
    }

    #[test]
    fn the_glow_thresholds_the_blurred_image_so_a_lone_pixel_lights_nothing_around_it() {
        let (_, bloomed) = red_square(true, 1);
        for (x, y) in [(15, 16), (17, 16), (16, 18), (14, 14)] {
            assert_eq!(px(&bloomed, x, y), [0, 0, 0, 255], "({x}, {y})");
        }
    }

    #[test]
    fn an_emitting_pixel_is_brighter_than_its_colour_in_the_hue_of_its_colour() {
        let mut f = create_frame(8, 8, 0, 0);
        let c = rgb(120.0, 60.0, 30.0);
        painter_for(&mut f).glowing(0.25, |p| p.px(3.5, 3.5, c));
        let mut out = vec![0; 8 * 8 * 4];
        crate::core::fx::composite(&f, &mut out, crate::core::fx::Bg::Flat(0xff00_0000), 1.0);
        let lit = px8(&out, 3, 3);
        // the boost is 0.25 * 3 * 1.5 of the hue; red is the brightest channel
        assert!(lit[0] > 200 && lit[0] > lit[1] && lit[1] > lit[2], "{lit:?}");
        assert!(lit[1] > 60 && lit[2] > 30, "{lit:?}");
    }

    fn px8(out: &[u8], x: usize, y: usize) -> [u8; 4] {
        <[u8; 4]>::try_from(&out[(y * 8 + x) * 4..][..4]).unwrap()
    }

    #[test]
    fn light_is_added_in_linear_space_and_nothing_added_changes_no_byte() {
        for k in 0..=255u8 {
            assert_eq!(lit_px([k, k, k, 255], [0.0; 3]), [k, k, k, 255]);
        }
        // linear 0.2140 is sRGB code 127.5: a quarter of the light of white on black is the middle of the byte range
        let half = lit_px([0, 0, 0, 255], [0.2140, 0.2140, 0.2140]);
        assert!(half[0] == 127 || half[0] == 128, "{half:?}");
        // over transparency the result is as opaque as the light is bright
        let over_nothing = lit_px([0, 0, 0, 0], [1.0, 1.0, 1.0]);
        assert_eq!(over_nothing, [255, 255, 255, 255]);
    }

    #[test]
    fn composite_layers_blooms_only_the_layers_it_shows() {
        let mut f = create_split_frame(48, 48, 0, 0);
        let mut p = painter_for(&mut f);
        p.on(Layer::Front);
        p.glowing(1.0, |p| {
            for j in 0..9 {
                for i in 0..9 {
                    p.px(16.5 + f64::from(i), 16.5 + f64::from(j), rgb(255.0, 0.0, 0.0));
                }
            }
        });
        let lit = |show: &[Layer]| {
            let mut out = vec![0; 48 * 48 * 4];
            crate::core::fx::composite_layers(&f, &mut out, crate::core::fx::Bg::Flat(0xff00_0000), show);
            out[(20 * 48 + 27) * 4]
        };
        assert!(lit(&[Layer::Front]) > 0);
        assert_eq!(lit(&[Layer::Base, Layer::Back]), 0);
    }

    /// What `bloom` adds at (8, 8) for a lone emitting pixel there on Base under a plain pixel of `cover` on Front.
    fn boost_under(cover: Option<u32>) -> f32 {
        let mut f = create_split_frame(16, 16, 0, 0);
        let mut p = painter_for(&mut f);
        p.on(Layer::Base);
        p.glowing(1.0, |p| p.px(8.5, 8.5, BLUE));
        if let Some(c) = cover {
            p.on(Layer::Front);
            p.px(8.5, 8.5, c);
        }
        let out = bloom(&f, &[Layer::Back, Layer::Base, Layer::Front], &vec![0; 16 * 16 * 4]).unwrap();
        out[8 * 16 + 8].iter().sum()
    }

    #[test]
    fn a_colour_layer_above_covers_the_boost_of_a_layer_below_by_its_alpha() {
        let open = boost_under(None);
        assert!(open > 0.0);
        assert_eq!(boost_under(Some(0xff30_3030)), 0.0, "an opaque pixel hides it");
        let half = boost_under(Some(0x8030_3030));
        assert!((half - open * (1.0 - 128.0 / 255.0)).abs() < open * 1e-4, "half covered: {half} of {open}");
    }
}
