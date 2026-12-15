//! Emission: how strongly each colour pixel of a layer emits light, as a game's bloom sees it, and the CPU bloom the
//! previews draw from it.
//!
//! While drawing, a frame keeps an emission strength per colour pixel (`Frame::emission`, set by the painter's
//! `glowing` scopes). It leaves the engine as one byte per pixel (`layer_emit_in`): `round(clamp(s / EMIT_MAX) * 255)`
//! after a boost for pixels that stand alone, which a game's glow would otherwise barely light. Previews put the same
//! light on screen with `bloom`; sheets never contain it.

use super::fx::Frame;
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

/// The light the emission of the colour layers `layers` of `f` throws around it, one RGB triple per pixel in the
/// 0..=255 scale of the light buffer, blurred over the scales of a game's glow levels 0..=3. `None` when nothing
/// emits. A pixel adds its hue, `rgb / max(brightest channel, HUE_FLOOR)`, times its boosted strength, `EMIT_SCALE` and
/// its alpha (the shader's boost is premultiplied by it); the whole frame's is summed and blurred once.
pub(crate) fn bloom(f: &Frame, layers: &[Layer]) -> Option<Vec<[f32; 3]>> {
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
    // the blurs spread a source a few radii of the largest level
    let pad = ((3 * RADIUS) << (LEVELS - 1)) as i32 + 2;
    let (bx0, by0) = ((area.x - pad).max(0) as usize, (area.y - pad).max(0) as usize);
    let (bx1, by1) = (((area.x + area.w + pad) as usize).min(f.w), ((area.y + area.h + pad) as usize).min(f.h));
    let (bw, bh) = (bx1 - bx0, by1 - by0);
    let mut src = vec![[0.0f32; 3]; bw * bh];
    for (layer, r, bytes) in &sources {
        let px = f.pixels(*layer);
        for (row, bytes) in bytes.chunks_exact(r.w as usize).enumerate() {
            let y = r.y as usize + row;
            for (j, &b) in bytes.iter().enumerate().filter(|(_, b)| **b > 0) {
                let x = r.x as usize + j;
                let c = px[y * f.w + x];
                let ch = |n: u32| ((c >> n) & 255) as f32 / 255.0;
                let (cr, cg, cb) = (ch(0), ch(8), ch(16));
                let scale = decode(b) * EMIT_SCALE * ch(24) * 255.0 / cr.max(cg).max(cb).max(HUE_FLOOR);
                let d = &mut src[(y - by0) * bw + x - bx0];
                for (d, v) in d.iter_mut().zip([cr, cg, cb]) {
                    *d += v * scale;
                }
            }
        }
    }
    let sum = levels(src, bw, bh);
    let mut out = vec![[0.0f32; 3]; f.w * f.h];
    for (row, sum) in sum.chunks_exact(bw).enumerate() {
        out[(by0 + row) * f.w + bx0..][..bw].copy_from_slice(sum);
    }
    Some(out)
}

/// How many levels the blur has: levels 0..=3 of a game's glow, each half the size of the one before.
const LEVELS: usize = 4;
/// What each level adds: together they give an area as much light as it emits.
const LEVEL_WEIGHT: f32 = 0.25;
/// The radius of the three-pass box blur at every level, about a gaussian of 2.4 cells: with the halvings it spreads
/// light over about 2.4, 4.8, 9.6 and 19 pixels.
const RADIUS: usize = 2;

/// `src` (`w` x `h`) blurred over the scales of a game's glow levels: each level is the one before halved by averaging
/// and then blurred, and the levels are added up from the smallest, each upsampled bilinearly into the next.
fn levels(src: Vec<[f32; 3]>, w: usize, h: usize) -> Vec<[f32; 3]> {
    let mut sizes = vec![(w, h)];
    let mut planes = vec![src];
    for _ in 1..LEVELS {
        let (pw, ph) = *sizes.last().unwrap();
        let (nw, nh) = (pw.div_ceil(2), ph.div_ceil(2));
        planes.push(halve(planes.last().unwrap(), pw, nw, nh));
        sizes.push((nw, nh));
    }
    let mut tmp = Vec::new();
    for (plane, &(pw, ph)) in planes.iter_mut().zip(&sizes) {
        tmp.resize(pw * ph, [0.0; 3]);
        for _ in 0..3 {
            box_rows(plane, &mut tmp, pw, RADIUS);
            box_cols(&tmp, plane, pw, ph, RADIUS);
        }
        for p in plane.iter_mut() {
            *p = p.map(|v| v * LEVEL_WEIGHT);
        }
    }
    for l in (1..LEVELS).rev() {
        let (small, big) = planes.split_at_mut(l);
        up_add(&mut small[l - 1], sizes[l - 1], &big[0], sizes[l]);
    }
    planes.swap_remove(0)
}

/// `src` (`w` wide) at half the size (`nw` x `nh`) by averaging each 2 x 2 block (cells past the edge count as nothing).
fn halve(src: &[[f32; 3]], w: usize, nw: usize, nh: usize) -> Vec<[f32; 3]> {
    let mut out = vec![[0.0f32; 3]; nw * nh];
    for (y, row) in src.chunks_exact(w).enumerate() {
        for (x, p) in row.iter().enumerate() {
            add(&mut out[(y / 2) * nw + x / 2], p, 0.25);
        }
    }
    out
}

/// Add `small` (`sw` x `sh`) to `big` (`bw` x `bh`, twice as large or one cell short of it), blended bilinearly: a cell
/// takes three parts of the small cell it lies in and one of the nearer neighbour.
fn up_add(big: &mut [[f32; 3]], (bw, bh): (usize, usize), small: &[[f32; 3]], (sw, sh): (usize, usize)) {
    let near = |i: usize, n: usize| if i.is_multiple_of(2) { (i / 2).saturating_sub(1) } else { (i / 2 + 1).min(n - 1) };
    for y in 0..bh {
        let (y0, y1) = (y / 2, near(y, sh));
        for x in 0..bw {
            let (x0, x1) = (x / 2, near(x, sw));
            let d = &mut big[y * bw + x];
            for (c, d) in d.iter_mut().enumerate() {
                let top = small[y0 * sw + x0][c] * 0.75 + small[y0 * sw + x1][c] * 0.25;
                let bottom = small[y1 * sw + x0][c] * 0.75 + small[y1 * sw + x1][c] * 0.25;
                *d += top * 0.75 + bottom * 0.25;
            }
        }
    }
}

/// `dst` = `src` box-blurred along rows with radius `r` (zero beyond the ends).
fn box_rows(src: &[[f32; 3]], dst: &mut [[f32; 3]], w: usize, r: usize) {
    let k = 1.0 / (2 * r + 1) as f32;
    for (src, dst) in src.chunks_exact(w).zip(dst.chunks_exact_mut(w)) {
        let mut acc = [0.0f32; 3];
        for p in &src[..(r + 1).min(w)] {
            add(&mut acc, p, 1.0);
        }
        for (x, d) in dst.iter_mut().enumerate() {
            *d = acc.map(|a| a * k);
            if x + r + 1 < w {
                add(&mut acc, &src[x + r + 1], 1.0);
            }
            if x >= r {
                add(&mut acc, &src[x - r], -1.0);
            }
        }
    }
}

/// `dst` = `src` box-blurred along columns with radius `r` (zero beyond the ends).
fn box_cols(src: &[[f32; 3]], dst: &mut [[f32; 3]], w: usize, h: usize, r: usize) {
    let k = 1.0 / (2 * r + 1) as f32;
    let mut acc = vec![[0.0f32; 3]; w];
    for y in 0..(r + 1).min(h) {
        for (a, p) in acc.iter_mut().zip(&src[y * w..][..w]) {
            add(a, p, 1.0);
        }
    }
    for y in 0..h {
        for (d, a) in dst[y * w..][..w].iter_mut().zip(&acc) {
            *d = a.map(|a| a * k);
        }
        if y + r + 1 < h {
            for (a, p) in acc.iter_mut().zip(&src[(y + r + 1) * w..][..w]) {
                add(a, p, 1.0);
            }
        }
        if y >= r {
            for (a, p) in acc.iter_mut().zip(&src[(y - r) * w..][..w]) {
                add(a, p, -1.0);
            }
        }
    }
}

#[inline]
fn add(acc: &mut [f32; 3], p: &[f32; 3], sign: f32) {
    for (a, p) in acc.iter_mut().zip(p) {
        *a += sign * p;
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

    /// Composites a lone emitting red pixel at (20, 20) of a 40 x 40 frame over black; `glow` says whether it emits.
    fn lone_red(glow: bool) -> (Frame, Vec<u8>) {
        let mut f = create_frame(40, 40, 0, 0);
        let red = rgb(255.0, 0.0, 0.0);
        let mut p = painter_for(&mut f);
        if glow {
            p.glowing(1.0, |p| p.px(20.5, 20.5, red));
        } else {
            p.px(20.5, 20.5, red);
        }
        let mut out = vec![0; 40 * 40 * 4];
        crate::core::fx::composite(&f, &mut out, crate::core::fx::Bg::Flat(0xff00_0000), 1.0);
        (f, out)
    }

    #[test]
    fn composite_lights_the_neighbours_of_an_emitting_pixel_in_its_hue_and_leaves_the_sheet_alone() {
        let (plain, flat) = lone_red(false);
        let (glowing, bloomed) = lone_red(true);
        let px = |out: &[u8], x: usize, y: usize| <[u8; 4]>::try_from(&out[(y * 40 + x) * 4..][..4]).unwrap();
        assert_eq!(px(&flat, 22, 20), [0, 0, 0, 255]);
        let near = px(&bloomed, 22, 20);
        assert!(near[0] > 0 && near[1] == 0 && near[2] == 0, "{near:?} is not red light");
        assert!(px(&bloomed, 23, 20)[0] < near[0], "the light falls off");
        assert_eq!(px(&bloomed, 0, 0), [0, 0, 0, 255], "far from it nothing is lit");
        // what is baked into a sheet doesn't change
        assert_eq!(layer_rgba(&glowing, Layer::Base), layer_rgba(&plain, Layer::Base));
    }

    #[test]
    fn composite_layers_blooms_only_the_layers_it_shows() {
        let mut f = create_split_frame(40, 40, 0, 0);
        let mut p = painter_for(&mut f);
        p.on(Layer::Front);
        p.glowing(1.0, |p| p.px(20.5, 20.5, rgb(255.0, 0.0, 0.0)));
        let lit = |show: &[Layer]| {
            let mut out = vec![0; 40 * 40 * 4];
            crate::core::fx::composite_layers(&f, &mut out, crate::core::fx::Bg::Flat(0xff00_0000), show);
            out[(20 * 40 + 22) * 4]
        };
        assert!(lit(&[Layer::Front]) > 0);
        assert_eq!(lit(&[Layer::Base, Layer::Back]), 0);
    }
}
