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
    /// The light being gathered, a plane per channel; all zero between shines.
    acc: [Vec<f32>; 3],
    /// The rows `acc` was written in, and in each row the first and last such column (empty when none).
    lit: Dirty,
    lit_x: Vec<(i32, i32)>,
    /// The cells of the level being gathered, in a grid with a 2-cell margin of empty cells all round; all empty
    /// between levels.
    cells: Vec<Cell>,
    /// The emitting pixels of `area`, row by row (scratch).
    pixels: Vec<Pixel>,
    /// A bit per cell of the grid, a row of the grid per `ceil(gw / 64)` words: set where the cell holds mass; all
    /// clear between levels.
    occupied: Vec<u64>,
    /// The tent weight of each column of the cell being splatted (scratch).
    tx: Vec<f32>,
    /// The dense cells of one row of the grid, to splat together, and their tents (scratch).
    band: Vec<Splat>,
    tents: Vec<f32>,
}

/// A dense cell's light, waiting to be splatted.
#[derive(Clone, Copy, Debug)]
struct Splat {
    /// Where its first lit column is in the frame buffers, and that column and the last.
    at: usize,
    lx0: i32,
    lx1: i32,
    /// Its tent weights, from `tents[tent]`, one per lit column.
    tent: usize,
    wr: f32,
    wg: f32,
    wb: f32,
    /// The centroid's offset from the cell's top, in px.
    ry: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Cell {
    m: f32,
    e: [f32; 3],
    /// Sum of mass times the offset of the pixel's centre from the cell's near corner.
    ox: f32,
    oy: f32,
}

/// An emitting pixel: its index in the frame buffers and its column and row.
#[derive(Clone, Copy, Debug)]
struct Pixel {
    i: usize,
    x: i64,
    y: i64,
}

const NO_LIT: (i32, i32) = (i32::MAX, i32::MIN);

impl Emit {
    pub(crate) fn new(n: usize) -> Emit {
        Emit {
            rgb: vec![[0.0; 3]; n],
            mass: vec![0.0; n],
            area: Dirty::EMPTY,
            acc: [vec![0.0; n], vec![0.0; n], vec![0.0; n]],
            lit: Dirty::EMPTY,
            lit_x: Vec::new(),
            cells: Vec::new(),
            pixels: Vec::new(),
            occupied: Vec::new(),
            tx: Vec::new(),
            band: Vec::new(),
            tents: Vec::new(),
        }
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

    /// Forget everything recorded (`clear_frame`). The light is always deposited and emptied by the `shine` that
    /// gathered it.
    pub(crate) fn clear(&mut self, w: usize) {
        self.wipe(w);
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
    let Emit { rgb, mass, acc: [acc_r, acc_g, acc_b], lit, lit_x, cells, pixels, occupied, tx: txs, band, tents, .. } = e;
    if lit_x.len() < h as usize {
        lit_x.resize(h as usize, NO_LIT);
    }
    pixels.clear();
    for y in ay0..=ay1 {
        let at = (y * w) as usize;
        for x in ax0..=ax1 {
            if mass[at + x as usize] > 0.0 {
                pixels.push(Pixel { i: at + x as usize, x, y });
            }
        }
    }
    for lvl in 0..LEVELS {
        // cells are powers of two wide: a shift is the floor division, a mask the euclidean remainder
        let s = 1i64 << lvl;
        let mask = s - 1;
        let inv = 1.0 / s as f32;
        let cx0 = (ax0 + fox - phx) >> lvl;
        let cy0 = (ay0 + foy - phy) >> lvl;
        let gw = (((ax1 + fox - phx) >> lvl) - cx0 + 1) as usize;
        let gh = (((ay1 + foy - phy) >> lvl) - cy0 + 1) as usize;
        let pw = gw + 4;
        let ow = gw.div_ceil(64);
        if cells.len() < pw * (gh + 4) {
            cells.resize(pw * (gh + 4), Cell::default());
        }
        if occupied.len() < ow * gh {
            occupied.resize(ow * gh, 0);
        }
        for &Pixel { i, x, y } in pixels.iter() {
            let (sx, sy) = (x + fox - phx, y + foy - phy);
            let (cx, cy) = (((sx >> lvl) - cx0) as usize, ((sy >> lvl) - cy0) as usize);
            occupied[cy * ow + (cx >> 6)] |= 1 << (cx & 63);
            let c = &mut cells[(cy + 2) * pw + cx + 2];
            let (m, rgb) = (mass[i], rgb[i]);
            c.m += m;
            c.e[0] += rgb[0];
            c.e[1] += rgb[1];
            c.e[2] += rgb[2];
            c.ox += m * ((sx & mask) as f32 + 0.5);
            c.oy += m * ((sy & mask) as f32 + 0.5);
        }
        let norm = 9.0 * MU[lvl];
        for gy in 0..gh {
            for wi in 0..ow {
                let mut bits = occupied[gy * ow + wi];
                while bits != 0 {
                    let gx = wi * 64 + bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    let c = cells[(gy + 2) * pw + gx + 2];
                    if c.m <= 0.0 {
                        continue;
                    }
                    // the margin cells are empty, so a block reaching past the grid adds nothing
                    let mut sum = 0.0f32;
                    for dy in 0..5usize {
                        let ty = (3 - (dy as i64 - 2).abs()) as f32;
                        let block = &cells[(gy + dy) * pw + gx..][..5];
                        for (dx, n) in block.iter().enumerate() {
                            sum += n.m * ((3 - (dx as i64 - 2).abs()) as f32 * ty);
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
                    // the tent is positive over one run of columns: keep just that run
                    txs.clear();
                    let from = (x0 - left) as i32;
                    txs.extend((from..from + (x1 - x0) as i32 + 1).map(|d| 3.0 - (d as f32 + 0.5 - rx).abs() * inv));
                    let Some(lo) = txs.iter().position(|&t| t > 0.0) else { continue };
                    let hi = txs.iter().rposition(|&t| t > 0.0).unwrap();
                    band.push(Splat {
                        at: (y0 * w + x0) as usize + lo,
                        lx0: (x0 + lo as i64) as i32,
                        lx1: (x0 + hi as i64) as i32,
                        tent: tents.len(),
                        wr,
                        wg,
                        wb,
                        ry,
                    });
                    tents.extend_from_slice(&txs[lo..=hi]);
                }
            }
            // every cell of the row throws over the same rows, so splat them row by row: one row of the light stays
            // in the cache while all its cells add to it, in the order they were found
            if !band.is_empty() {
                let top = (cy0 + gy as i64) * s + phy - foy;
                let (y0, y1) = ((top - 3 * s).max(0), (top + 4 * s).min(h - 1));
                for y in y0..=y1 {
                    let dy = (y - top) as i32 as f32 + 0.5;
                    let ty = |ry: f32| 3.0 - (dy - ry).abs() * inv;
                    let row = ((y - y0) * w) as usize;
                    for c in band.iter() {
                        let ty = ty(c.ry);
                        if ty <= 0.0 {
                            continue;
                        }
                        lit.grow(c.lx0, y as i32, c.lx1, y as i32);
                        let r = &mut lit_x[y as usize];
                        *r = (r.0.min(c.lx0), r.1.max(c.lx1));
                        let n = (c.lx1 - c.lx0) as usize + 1;
                        let at = c.at + row;
                        let (ar, ag, ab) = (&mut acc_r[at..at + n], &mut acc_g[at..at + n], &mut acc_b[at..at + n]);
                        for (((r, g), b), &tx) in ar.iter_mut().zip(ag.iter_mut()).zip(ab.iter_mut()).zip(&tents[c.tent..c.tent + n]) {
                            let t = tx * ty;
                            *r += c.wr * t;
                            *g += c.wg * t;
                            *b += c.wb * t;
                        }
                    }
                }
                band.clear();
                tents.clear();
            }
        }
        for gy in 0..gh {
            for wi in 0..ow {
                let mut bits = std::mem::take(&mut occupied[gy * ow + wi]);
                while bits != 0 {
                    let gx = wi * 64 + bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    cells[(gy + 2) * pw + gx + 2] = Cell::default();
                }
            }
        }
    }
}

/// Add the gathered light to the frame, less what the source pixels hide, and empty `e.acc`.
fn deposit(p: &mut Painter, e: &mut Emit) {
    let Some(lit) = e.lit.rect() else { return };
    let w = p.frame.w;
    let fl = (p.fade * p.light_k) as f32;
    let (fox, foy) = (p.frame.ox as f64, p.frame.oy as f64);
    // an unclipped painter over its own frame writes every pixel in the box where it stands
    let direct = p.clip.is_none() && p.w == w as f64 && p.h == p.frame.h as f64 && p.ox == fox && p.oy == foy;
    let [acc_r, acc_g, acc_b] = &mut e.acc;
    for y in lit.y..lit.y + lit.h {
        let (x0, x1) = std::mem::replace(&mut e.lit_x[y as usize], NO_LIT);
        if x0 > x1 {
            continue;
        }
        let row = y as usize * w;
        let (i0, i1) = (row + x0 as usize, row + x1 as usize);
        let mut drawn = NO_LIT;
        if direct {
            // no branches: a pixel too dim to count keeps what it had
            let n = i1 - i0 + 1;
            let (mass, ar, ag, ab) = (&e.mass[i0..=i1], &acc_r[i0..=i1], &acc_g[i0..=i1], &acc_b[i0..=i1]);
            let light = &mut p.frame.light[i0..=i1];
            let (mut first, mut last) = (i32::MAX, i32::MIN);
            for k in 0..n {
                let keep = (1.0 - SELF * mass[k].min(1.0)) * fl;
                let v = [ar[k] * keep, ag[k] * keep, ab[k] * keep];
                let counts = v[0].max(v[1]).max(v[2]) >= 1.0;
                let d = light[k];
                let ch = |s: u32, add: f32| -> u32 { (((d >> s) & 255) as f32 + add).min(255.0) as u32 };
                let lit = 0xff00_0000 | (ch(16, v[2]) << 16) | (ch(8, v[1]) << 8) | ch(0, v[0]);
                light[k] = if counts { lit } else { d };
                first = first.min(if counts { k as i32 } else { i32::MAX });
                last = last.max(if counts { k as i32 } else { i32::MIN });
            }
            if first <= last {
                drawn = (x0 + first, x0 + last);
            }
        } else {
            for (k, i) in (i0..=i1).enumerate() {
                let keep = (1.0 - SELF * e.mass[i].min(1.0)) * fl;
                let v = [acc_r[i] * keep, acc_g[i] * keep, acc_b[i] * keep];
                if !(v[0].max(v[1]).max(v[2]) >= 1.0) {
                    continue;
                }
                let x = x0 + k as i32;
                let Some((j, px, py)) = p.write_index(x as f64 + fox, y as f64 + foy) else { continue };
                let d = p.frame.light[j];
                let ch = |s: u32, add: f32| -> u32 { (((d >> s) & 255) as f32 + add).min(255.0) as u32 };
                p.frame.light[j] = 0xff00_0000 | (ch(16, v[2]) << 16) | (ch(8, v[1]) << 8) | ch(0, v[0]);
                p.frame.mark_light(px, py, px, py);
            }
        }
        if drawn.0 <= drawn.1 {
            p.frame.mark_light(drawn.0, y, drawn.1, y);
        }
        acc_r[i0..=i1].fill(0.0);
        acc_g[i0..=i1].fill(0.0);
        acc_b[i0..=i1].fill(0.0);
    }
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
