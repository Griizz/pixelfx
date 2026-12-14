//! The light a drawing throws, derived from the pixels it drew.
//!
//! Inside `Painter::glowing` every colour write also records what the pixel emits: its colour times the scope's
//! strength, and its mass (alpha). When the outermost scope ends, `shine` turns the record into light: the
//! emission is gathered into square cells of 1, 2, 4, 8 and 16 px; a cell throws a soft tent of its colour from its
//! centre of mass, and only when the cells around it are dense enough (`gate`), so a lone spark glows a little, a
//! blast a lot, and sparse specks none. Cells are counted from the painter's origin cell, so the light does not
//! depend on where the origin sits in the frame.
//!
//! All sums are f32 and use `+ - * /`, `min`, `max` and `floor` only, so native and wasm builds agree to the bit.

use super::fx::Dirty;
use super::math::Rect;
use super::painter::Painter;

const LEVELS: usize = 5;
/// The mass a level's 5 x 5 block of cells must hold, per unit of tent weight, to count as dense.
pub(crate) const MU: [f32; LEVELS] = [1.0, 4.0, 16.0, 64.0, 256.0];
/// How much light each level throws.
pub(crate) const GAIN: [f32; LEVELS] = [0.40, 0.20, 0.15, 0.15, 0.20];
/// The density below which a cell throws nothing; it ramps to full at 1.
pub(crate) const DEAD: f32 = 0.2;
/// How much of the light a pixel's own mass hides.
const SELF: f32 = 0.75;
/// The farthest a halo reaches, in px: three cells of the largest level.
pub(crate) const REACH: f32 = 3.0 * (1 << (LEVELS - 1)) as f32;

/// How much of its light a cell throws at density `r` (S / (9 MU)): 0 at `DEAD` and below, 1 at 1 and above.
#[inline]
pub(crate) fn gate(r: f32) -> f32 {
    ((r - DEAD) / (1.0 - DEAD)).clamp(0.0, 1.0)
}

/// What the pixels drawn inside a `glowing` scope emit, per frame pixel; all buffers are `w * h`.
#[derive(Clone, Debug)]
pub(crate) struct Emit {
    /// Emitted colour, channels by shift 0, 8, 16, 0..255 scaled by strength and alpha.
    rgb: Vec<[f32; 3]>,
    mass: Vec<f32>,
    area: Dirty,
    /// The light being gathered, same channels.
    acc: Vec<[f32; 3]>,
    lit: Dirty,
    cells: Vec<Cell>,
    /// First and last emitting column of each row of `area` (scratch).
    spans: Vec<(i64, i64)>,
    /// The tent weight of each column of the cell being splatted (scratch).
    tx: Vec<f32>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Cell {
    m: f32,
    e: [f32; 3],
    /// Sum of mass times the offset of the pixel's centre from the cell's near corner.
    ox: f32,
    oy: f32,
}

impl Emit {
    pub(crate) fn new(n: usize) -> Emit {
        Emit { rgb: vec![[0.0; 3]; n], mass: vec![0.0; n], area: Dirty::EMPTY, acc: vec![[0.0; 3]; n], lit: Dirty::EMPTY, cells: Vec::new(), spans: Vec::new(), tx: Vec::new() }
    }

    #[inline]
    pub(crate) fn put(&mut self, i: usize, x: i32, y: i32, c: u32, k: f64) {
        let a = (c >> 24) as f32 / 255.0;
        let k = k as f32 * a;
        self.rgb[i] = [(c & 255) as f32 * k, ((c >> 8) & 255) as f32 * k, ((c >> 16) & 255) as f32 * k];
        self.mass[i] = a;
        self.area.grow(x, y, x, y);
    }

    #[inline]
    pub(crate) fn blend(&mut self, i: usize, x: i32, y: i32, c: u32, alpha: f64, k: f64) {
        let (al, k) = (alpha as f32, k as f32);
        let was = 1.0 - al;
        let r = &mut self.rgb[i];
        r[0] = r[0] * was + (c & 255) as f32 * k * al;
        r[1] = r[1] * was + ((c >> 8) & 255) as f32 * k * al;
        r[2] = r[2] * was + ((c >> 16) & 255) as f32 * k * al;
        self.mass[i] = self.mass[i] * was + al;
        self.area.grow(x, y, x, y);
    }

    /// Forget everything recorded (`clear_frame`).
    pub(crate) fn clear(&mut self, w: usize) {
        self.wipe(w);
        self.lit.clear(&mut self.acc, w);
    }

    /// Zero the colour and mass over the box they were written in.
    fn wipe(&mut self, w: usize) {
        let mut a = self.area;
        a.clear(&mut self.rgb, w);
        self.area.clear(&mut self.mass, w);
    }
}

/// Turn what the open scope's pixels emitted into light, and forget the emission.
pub(crate) fn shine(p: &mut Painter) {
    let Some(mut e) = p.frame.emit.take() else { return };
    if let Some(area) = e.area.rect() {
        gather(p, &mut e, area);
        deposit(p, &mut e);
        e.wipe(p.frame.w);
    }
    p.frame.emit = Some(e);
}

/// Splat the light of every dense cell at every level into `e.acc`.
fn gather(p: &Painter, e: &mut Emit, area: Rect) {
    let (w, h) = (p.frame.w as i64, p.frame.h as i64);
    let (fox, foy) = (p.frame.ox as i64, p.frame.oy as i64);
    let (phx, phy) = p.phase();
    // frame pixel (x, y) is at screen (x + fox, y + foy); cell i of level s covers screen [i * s + phx, ..)
    let (ax0, ay0, ax1, ay1) = (area.x as i64, area.y as i64, (area.x + area.w - 1) as i64, (area.y + area.h - 1) as i64);
    let mut cells = std::mem::take(&mut e.cells);
    let mut spans = std::mem::take(&mut e.spans);
    let mut txs = std::mem::take(&mut e.tx);
    spans.clear();
    for y in ay0..=ay1 {
        let row = &e.mass[(y * w + ax0) as usize..=(y * w + ax1) as usize];
        let first = row.iter().position(|&m| m > 0.0);
        spans.push(match first {
            Some(f) => (ax0 + f as i64, ax0 + row.iter().rposition(|&m| m > 0.0).unwrap() as i64),
            None => (1, 0),
        });
    }
    for lvl in 0..LEVELS {
        let s = 1i64 << lvl;
        let sf = s as f32;
        let inv = 1.0 / sf;
        let cx0 = (ax0 + fox - phx).div_euclid(s);
        let cy0 = (ay0 + foy - phy).div_euclid(s);
        let gw = ((ax1 + fox - phx).div_euclid(s) - cx0 + 1) as usize;
        let gh = ((ay1 + foy - phy).div_euclid(s) - cy0 + 1) as usize;
        cells.clear();
        cells.resize(gw * gh, Cell::default());
        for y in ay0..=ay1 {
            let (xa, xb) = spans[(y - ay0) as usize];
            let cy = ((y + foy - phy).div_euclid(s) - cy0) as usize;
            let oy = (y + foy - phy).rem_euclid(s) as f32 + 0.5;
            for x in xa..=xb {
                let i = (y * w + x) as usize;
                let m = e.mass[i];
                if m <= 0.0 {
                    continue;
                }
                let cx = ((x + fox - phx).div_euclid(s) - cx0) as usize;
                let c = &mut cells[cy * gw + cx];
                let rgb = e.rgb[i];
                c.m += m;
                c.e[0] += rgb[0];
                c.e[1] += rgb[1];
                c.e[2] += rgb[2];
                c.ox += m * ((x + fox - phx).rem_euclid(s) as f32 + 0.5);
                c.oy += m * oy;
            }
        }
        let norm = 9.0 * MU[lvl];
        for gy in 0..gh {
            for gx in 0..gw {
                let c = cells[gy * gw + gx];
                if c.m <= 0.0 {
                    continue;
                }
                let mut sum = 0.0f32;
                for dy in -2i64..=2 {
                    let ny = gy as i64 + dy;
                    if ny < 0 || ny >= gh as i64 {
                        continue;
                    }
                    let ty = (3 - dy.abs()) as f32;
                    for dx in -2i64..=2 {
                        let nx = gx as i64 + dx;
                        if nx < 0 || nx >= gw as i64 {
                            continue;
                        }
                        sum += cells[ny as usize * gw + nx as usize].m * ((3 - dx.abs()) as f32 * ty);
                    }
                }
                let g = gate(sum / norm);
                if g <= 0.0 {
                    continue;
                }
                let wgt = GAIN[lvl] * g / sum.max(norm);
                // the centroid, from the cell's near corner (frame pixels): exact whatever the frame origin
                let (rx, ry) = (c.ox / c.m, c.oy / c.m);
                let left = (cx0 + gx as i64) * s + phx - fox;
                let top = (cy0 + gy as i64) * s + phy - foy;
                let (wr, wg, wb) = (wgt * c.e[0], wgt * c.e[1], wgt * c.e[2]);
                let (x0, x1) = ((left - 3 * s).max(0), (left + 4 * s).min(w - 1));
                let (y0, y1) = ((top - 3 * s).max(0), (top + 4 * s).min(h - 1));
                if x0 > x1 || y0 > y1 {
                    continue;
                }
                e.lit.grow(x0 as i32, y0 as i32, x1 as i32, y1 as i32);
                // the tent is positive over one run of columns: keep just that run
                txs.clear();
                txs.extend((x0..=x1).map(|x| 3.0 - ((x - left) as f32 + 0.5 - rx).abs() * inv));
                let Some(lo) = txs.iter().position(|&t| t > 0.0) else { continue };
                let hi = txs.iter().rposition(|&t| t > 0.0).unwrap();
                txs.truncate(hi + 1);
                txs.drain(..lo);
                for y in y0..=y1 {
                    let ty = 3.0 - ((y - top) as f32 + 0.5 - ry).abs() * inv;
                    if ty <= 0.0 {
                        continue;
                    }
                    let base = (y * w + x0) as usize + lo;
                    for (a, &tx) in e.acc[base..base + txs.len()].iter_mut().zip(txs.iter()) {
                        let t = tx * ty;
                        a[0] += wr * t;
                        a[1] += wg * t;
                        a[2] += wb * t;
                    }
                }
            }
        }
    }
    e.cells = cells;
    e.spans = spans;
    e.tx = txs;
}

/// Add the gathered light to the frame, less what the source pixels hide, and empty `e.acc`.
fn deposit(p: &mut Painter, e: &mut Emit) {
    let Some(lit) = e.lit.rect() else { return };
    let w = p.frame.w;
    let fl = (p.fade * p.light_k) as f32;
    let (fox, foy) = (p.frame.ox as f64, p.frame.oy as f64);
    for y in lit.y..lit.y + lit.h {
        for x in lit.x..lit.x + lit.w {
            let i = y as usize * w + x as usize;
            let a = e.acc[i];
            let keep = (1.0 - SELF * e.mass[i].min(1.0)) * fl;
            let v = [a[0] * keep, a[1] * keep, a[2] * keep];
            if !(v[0].max(v[1]).max(v[2]) >= 1.0) {
                continue;
            }
            let Some((j, px, py)) = p.write_index(x as f64 + fox, y as f64 + foy) else { continue };
            let d = p.frame.light[j];
            let ch = |s: u32, add: f32| -> u32 { (((d >> s) & 255) as f32 + add).min(255.0) as u32 };
            p.frame.light[j] = 0xff00_0000 | (ch(16, v[2]) << 16) | (ch(8, v[1]) << 8) | ch(0, v[0]);
            p.frame.mark_light(px, py, px, py);
        }
    }
    let mut lit_box = e.lit;
    lit_box.clear(&mut e.acc, w);
    e.lit = Dirty::EMPTY;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::fx::{clear_frame, create_frame, painter_for, Frame};

    const WHITE: u32 = 0xffff_ffff;
    const RED: u32 = 0xffff_0000;

    fn paint(w: usize, h: usize, draw: impl FnOnce(&mut Painter<'_>)) -> Frame {
        let mut f = create_frame(w, h, 0, 0);
        draw(&mut painter_for(&mut f));
        f
    }
    /// The light at (x, y) as (r, g, b).
    fn light(f: &Frame, x: usize, y: usize) -> (u32, u32, u32) {
        let c = f.light[y * f.w + x];
        ((c >> 16) & 255, (c >> 8) & 255, c & 255)
    }
    /// The lit pixels of the light layer: (x, y, colour).
    fn lit(f: &Frame) -> Vec<(usize, usize, u32)> {
        (0..f.w * f.h).filter(|&i| f.light[i] != 0).map(|i| (i % f.w, i / f.w, f.light[i])).collect()
    }
    fn pixel(p: &mut Painter<'_>, x: f64, y: f64, c: u32) {
        p.put(x, y, c, 1.0);
    }
    /// How far (in px) from (cx, cy) light reaches.
    fn reach_of(f: &Frame, cx: i64, cy: i64) -> i64 {
        lit(f).iter().map(|&(x, y, _)| (x as i64 - cx).abs().max((y as i64 - cy).abs())).max().unwrap_or(0)
    }

    #[test]
    fn a_lone_pixel_lights_its_neighbours_and_nothing_four_pixels_out() {
        let f = paint(48, 48, |p| p.glowing(1.0, |p| pixel(p, 24.0, 24.0, WHITE)));
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (2, 0), (0, 2)] {
            let (r, g, b) = light(&f, (24 + dx) as usize, (24 + dy) as usize);
            assert!(r > 0 && r == g && g == b, "({dx}, {dy}): {r} {g} {b}");
        }
        for (dx, dy) in [(4, 0), (-4, 0), (0, 4), (0, -4), (4, 4)] {
            assert_eq!(light(&f, (24 + dx) as usize, (24 + dy) as usize), (0, 0, 0), "({dx}, {dy})");
        }
        // the pixel hides most of the light on itself, but the colour is its own
        assert_eq!(f.color[24 * 48 + 24], WHITE);
    }

    #[test]
    fn the_light_takes_the_colour_of_what_emitted_it() {
        let f = paint(48, 48, |p| p.glowing(1.0, |p| pixel(p, 24.0, 24.0, RED)));
        let (r, g, b) = light(&f, 25, 24);
        assert!(r > 0 && g == 0 && b == 0, "{r} {g} {b}");
    }

    #[test]
    fn twice_the_strength_gives_twice_the_light_below_the_clamp() {
        let at = |k: f64| light(&paint(48, 48, |p| p.glowing(k, |p| pixel(p, 24.0, 24.0, WHITE))), 25, 24).0 as i64;
        let (half, whole) = (at(0.5), at(1.0));
        assert!(half > 10, "{half}");
        assert!((whole - 2 * half).abs() <= 1, "{half} vs {whole}");
    }

    #[test]
    fn a_dense_blob_lights_further_out_than_a_pixel() {
        let one = paint(64, 64, |p| p.glowing(1.0, |p| pixel(p, 32.0, 32.0, WHITE)));
        let nine = paint(64, 64, |p| {
            p.glowing(1.0, |p| {
                for (x, y) in (0..9).map(|i| (i % 3, i / 3)) {
                    pixel(p, 31.0 + x as f64, 31.0 + y as f64, WHITE);
                }
            })
        });
        assert!(reach_of(&nine, 32, 32) > reach_of(&one, 32, 32) + 2, "{} vs {}", reach_of(&nine, 32, 32), reach_of(&one, 32, 32));
    }

    #[test]
    fn the_light_is_the_same_cells_whatever_the_origin() {
        let draw = |at: i32| {
            let mut f = create_frame(160, 160, 0, 0);
            {
                let mut p = painter_for(&mut f);
                p.place(f64::from(60 + at), f64::from(60 + at), false, 0.0);
                p.glowing(1.0, |p| p.circle(0.0, 0.0, 4.0, WHITE, 1.0));
            }
            f
        };
        let base = lit(&draw(0));
        assert!(base.len() > 200, "the blob must light a good area ({})", base.len());
        for at in [1, 2, 3, 5] {
            let want: Vec<_> = base.iter().map(|&(x, y, c)| (x + at as usize, y + at as usize, c)).collect();
            assert_eq!(lit(&draw(at)), want, "origin moved by {at}");
        }
    }

    #[test]
    fn a_scope_of_strength_zero_adds_no_light_and_the_colour_is_the_same_as_without_one() {
        let draw = |p: &mut Painter<'_>| p.circle(24.0, 24.0, 4.0, WHITE, 1.0);
        let off = paint(48, 48, |p| p.glowing(0.0, draw));
        assert!(lit(&off).is_empty());
        let none = paint(48, 48, draw);
        assert!(lit(&none).is_empty());
        assert_eq!(off.color, none.color);
        let on = paint(48, 48, |p| p.glowing(1.0, draw));
        assert_eq!(on.color, none.color);
        assert!(!lit(&on).is_empty());
    }

    #[test]
    fn nested_scopes_multiply_their_strengths() {
        let draw = |p: &mut Painter<'_>| p.circle(32.0, 32.0, 3.0, WHITE, 1.0);
        let nested = paint(64, 64, |p| p.glowing(0.5, |p| p.glowing(0.5, draw)));
        let single = paint(64, 64, |p| p.glowing(0.25, draw));
        assert!(!lit(&single).is_empty());
        assert_eq!(nested.light, single.light);
        // and a scope inside one that is off stays off
        assert!(lit(&paint(64, 64, |p| p.glowing(0.0, |p| p.glowing(1.0, draw)))).is_empty());
    }

    #[test]
    fn scopes_open_inside_a_scope_do_not_light_until_the_outer_one_ends() {
        let f = paint(48, 48, |p| {
            p.glowing(1.0, |p| {
                p.glowing(1.0, |p| pixel(p, 24.0, 24.0, WHITE));
                assert!(p.emitting());
                assert!(p.frame.light.iter().all(|&c| c == 0));
            });
            assert!(!p.emitting());
        });
        assert!(!lit(&f).is_empty());
    }

    #[test]
    fn clear_frame_forgets_what_was_emitted() {
        let mut f = create_frame(48, 48, 0, 0);
        f.emit_put(10 * 48 + 10, 10, 10, WHITE, 1.0);
        clear_frame(&mut f);
        painter_for(&mut f).glowing(1.0, |p| pixel(p, 30.0, 30.0, WHITE));
        assert!(lit(&f).iter().all(|&(x, y, _)| x > 20 && y > 20), "light near the cleared emission");
        assert!(!lit(&f).is_empty());
    }

    #[test]
    fn light_follows_the_clip_box() {
        let f = paint(48, 48, |p| {
            p.clip = Some((26.0, 48.0));
            p.glowing(1.0, |p| p.circle(24.0, 24.0, 3.0, WHITE, 1.0));
        });
        assert!(!lit(&f).is_empty());
        assert!(lit(&f).iter().all(|&(x, _, _)| x < 26));
    }
}
