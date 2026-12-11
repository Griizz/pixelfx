#![allow(dead_code)]
//! Helpers for the ui effects (port of `ui/_lib.js`). Big pixel words with a hand-made finish, a character lit
//! or flashed by the effect, HUD plates and a whole-pixel shake.
//! tintActor adapts the body flash of Sprite Fusion's open-source power-up
//! (https://www.spritefusion.com/pixel-art-vfx/power-up), MIT License, Copyright (c) 2026 Hugo Duprez.

use pixelfx::core::font::Glyph;
use pixelfx::core::*;

/// One letter of a `spell()`: its glyph (None for a space), left edge, width and height in font pixels.
#[derive(Clone, Copy)]
pub struct Letter {
    pub ch: char,
    pub g: Option<&'static Glyph>,
    pub x: f64,
    pub w: f64,
    pub h: f64,
}

/// `spell()`'s result: `{ letters, w, h }`.
pub struct Word {
    pub letters: Vec<Letter>,
    pub w: f64,
    pub h: f64,
}

/// The letters of str in a pixel font, laid out left to right in font pixels (`spell(str, font = "big")`).
pub fn spell(s: &str, font_name: &str) -> Word {
    let f = font(font_name);
    let mut letters = Vec::new();
    let mut x = 0.0;
    for ch in s.chars() {
        let g = f.glyph(ch);
        let w = g.map_or(f.space, |g| g.w) as f64;
        letters.push(Letter { ch, g, x, w, h: f.h as f64 });
        x += w + f.gap as f64;
    }
    Word { letters, w: js::max(0.0, x - f.gap as f64), h: f.h as f64 }
}

/// One letter for `draw_word`: glyph, top-left (local px), px per font pixel, alpha (JS default 1), flash
/// (0..1 white, JS undefined = 0), slant (px of lean per font row, JS default 0).
#[derive(Clone, Copy)]
pub struct WordItem {
    pub g: &'static Glyph,
    pub x: f64,
    pub y: f64,
    pub sx: f64,
    pub sy: f64,
    pub a: f64,
    pub flash: f64,
    pub slant: f64,
}

/// `drawWord`'s style. JS defaults: edge = fill top, under = fill bottom, outline undefined (0: nothing),
/// ow = 1, shadow undefined (0: none), shine null, shineY = the word box's top, glint = WHITE.
#[derive(Clone)]
pub struct WordStyle {
    pub fill: Vec<u32>,
    pub edge: Option<u32>,
    pub under: Option<u32>,
    pub outline: u32,
    pub ow: f64,
    pub shadow: u32,
    pub shine: Option<f64>,
    pub shine_y: Option<f64>,
    pub glint: Option<u32>,
}

impl Default for WordStyle {
    fn default() -> Self {
        WordStyle { fill: Vec::new(), edge: None, under: None, outline: 0, ow: 1.0, shadow: 0, shine: None, shine_y: None, glint: None }
    }
}

#[inline]
fn cell(r: &[bool], i: f64) -> bool {
    i >= 0.0 && (i as usize) < r.len() && r[i as usize]
}

/// Draw letters as one word with a crafted finish at the 1 px level (`drawWord(p, items, st)`).
pub fn draw_word(p: &mut Painter, items: &[WordItem], st: &WordStyle) {
    if items.is_empty() {
        return;
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for it in items {
        let gh = it.g.rows.len() as f64;
        let h = gh * it.sy;
        let w = it.g.w as f64 * it.sx;
        let sl = it.slant.abs() * gh;
        x0 = js::min(x0, it.x - sl);
        x1 = js::max(x1, it.x + w + sl);
        y0 = js::min(y0, it.y);
        y1 = js::max(y1, it.y + h);
    }
    let ow = st.ow;
    let x0 = x0.floor() - 1.0 - ow;
    let y0 = y0.floor() - 1.0 - ow;
    let x1 = x1.ceil() + 2.0 + ow;
    let y1 = y1.ceil() + 3.0 + ow;
    let ww = x1 - x0;
    let hh = y1 - y0;
    let n = (ww * hh) as usize;
    // JS reuses scratch arrays between calls; edges are only read where ids were written this call
    let mut ids = vec![0i16; n];
    let mut edges = vec![0u8; n];
    for (k, it) in items.iter().enumerate() {
        let g = it.g;
        let gh = g.rows.len();
        let h = gh as f64 * it.sy;
        let bot = it.y + h;
        let sl = it.slant;
        let mut py = it.y.floor();
        while py < bot.ceil() {
            let gy = ((py + 0.5 - it.y) / it.sy).floor();
            if gy < 0.0 || gy >= gh as f64 {
                py += 1.0;
                continue;
            }
            let gyi = gy as usize;
            let shift = js::round(((bot - py - 0.5) / it.sy) * sl);
            let ry = py + 0.5 - it.y - gy * it.sy;
            let row = &g.rows[gyi];
            let mut px = (it.x + shift).floor() - 1.0;
            let pe = (it.x + shift + g.w as f64 * it.sx).ceil();
            while px <= pe {
                let fx = px + 0.5 - it.x - shift;
                let gx = (fx / it.sx).floor();
                if gx < 0.0 || gx >= g.w as f64 || !row[gx as usize] {
                    px += 1.0;
                    continue;
                }
                let i = (py - y0) * ww + (px - x0);
                if i < 0.0 || i >= ww * hh {
                    px += 1.0;
                    continue;
                }
                let i = i as usize;
                ids[i] = (k + 1) as i16;
                // the bevel follows the font pixels, so italic steps don't break it: lit top, shaded underside,
                // lit left. Only flat edges get it.
                let rx = fx - gx * it.sx;
                let up = if gyi > 0 { Some(&g.rows[gyi - 1]) } else { None };
                let dn = if gyi < gh - 1 { Some(&g.rows[gyi + 1]) } else { None };
                let open = |r: Option<&Vec<bool>>| match r {
                    None => true,
                    Some(r) => !cell(r, gx) && !cell(r, gx - 1.0) && !cell(r, gx + 1.0),
                };
                edges[i] = (if ry < 1.0 && open(up) { 1 } else { 0 })
                    | (if ry >= it.sy - 1.0 && open(dn) { 2 } else { 0 })
                    | (if rx < 1.0 && !(gx > 0.0 && row[gx as usize - 1]) { 4 } else { 0 });
                px += 1.0;
            }
            py += 1.0;
        }
    }
    let at = |x: f64, y: f64| -> usize {
        if x < x0 || y < y0 || x >= x1 || y >= y1 {
            0
        } else {
            ids[((y - y0) * ww + (x - x0)) as usize] as usize
        }
    };
    let f = &st.fill;
    let nf = f.len();
    let glint = st.glint.unwrap_or(WHITE);
    let sy0 = st.shine_y.unwrap_or(y0);
    let mut y = y0;
    while y < y1 {
        let mut x = x0;
        while x < x1 {
            let id = at(x, y);
            if id != 0 {
                let it = &items[id - 1];
                let v = (y + 0.5 - it.y) / (it.g.rows.len() as f64 * it.sy);
                let i = js::min(nf as f64 - 1.0, js::max(0.0, ((1.0 - v) * nf as f64).floor())) as usize;
                let mut c = f[i];
                let e = edges[((y - y0) * ww + (x - x0)) as usize];
                if e & 1 != 0 {
                    c = st.edge.unwrap_or(f[nf - 1]);
                } else if e & 2 != 0 {
                    c = st.under.unwrap_or(f[0]);
                } else if e & 4 != 0 && i < nf - 1 {
                    c = f[i + 1];
                }
                if let Some(shine) = st.shine {
                    let d = (x + 0.5 - (y + 0.5 - sy0) * 0.6 - shine).abs();
                    if d < 1.1 {
                        c = WHITE;
                    } else if d < 2.4 {
                        c = glint;
                    }
                }
                // a flash is white all over, then wipes up off the letter (no dither)
                if it.flash > 0.6 || (it.flash > 0.25 && v < 0.5) {
                    c = WHITE;
                }
                p.dot(x, y, c, it.a);
                x += 1.0;
                continue;
            }
            // the outline hugs every letter; the shadow drops below and right of it
            let mut n = 0;
            let mut dy = -ow;
            while dy <= ow && n == 0 {
                let mut dx = -ow;
                while dx <= ow && n == 0 {
                    if ow < 2.0 || dx.abs() + dy.abs() < 4.0 {
                        n = at(x + dx, y + dy);
                    }
                    dx += 1.0;
                }
                dy += 1.0;
            }
            if n != 0 {
                p.dot(x, y, st.outline, items[n - 1].a);
                x += 1.0;
                continue;
            }
            let mut s = at(x - ow, y - 1.0 - ow);
            if s == 0 {
                s = at(x + 1.0 - ow, y - 1.0 - ow);
            }
            if s == 0 {
                s = at(x - ow, y - ow);
            }
            if s != 0 && st.shadow != 0 {
                p.dot(x, y, st.shadow, items[s - 1].a * 0.9);
            }
            x += 1.0;
        }
        y += 1.0;
    }
}

/// Flash a character in light (`tintActor(p, A, k, ramp)`): its own pixels recolored by brightness into a
/// bright ramp ([shadow, middle, light]).
pub fn tint_actor(p: &mut Painter, a: Option<&Actor>, k: f64, ramp: &[u32]) {
    let Some(a) = a else { return };
    if k <= 0.12 {
        return;
    }
    let m = &*a.mask;
    let pix = a.pixels.as_deref();
    let cut = if k > 0.6 { 0.0 } else if k > 0.3 { 0.22 } else { 0.5 };
    for j in 0..m.h {
        for i in 0..m.w {
            let q = j * m.w + i;
            if m.data[q] == 0 {
                continue;
            }
            let l = match pix {
                Some(px) => luma(px[q]),
                None => 0.6,
            };
            if l < cut {
                continue;
            }
            p.px(a.x + i as f64, a.y + j as f64, if l > 0.5 { if k > 0.8 { WHITE } else { ramp[2] } } else if l > 0.22 { ramp[1] } else { ramp[0] });
        }
    }
}

/// Light a character (`lightActor(p, A, c, k, rim = 0, t = 0)`): warm additive light over its body, and light
/// catching the edge just inside its dark outline.
pub fn light_actor(p: &mut Painter, a: Option<&Actor>, c: u32, k: f64, rim: f64, t: f64) {
    let Some(a) = a else { return };
    if k <= 0.01 && rim <= 0.01 {
        return;
    }
    let m = &*a.mask;
    let pix = a.pixels.as_deref();
    let has = |i: i64, j: i64| i >= 0 && j >= 0 && i < m.w as i64 && j < m.h as i64 && m.data[j as usize * m.w + i as usize] != 0;
    for j in 0..m.h {
        for i in 0..m.w {
            if m.data[j * m.w + i] == 0 {
                continue;
            }
            let (fi, fj) = (i as f64, j as f64);
            if k > 0.01 {
                p.light(a.x + fi, a.y + fj, c, k * (1.1 - (0.5 * fj) / m.h as f64));
            }
            let (ii, jj) = (i as i64, j as i64);
            if rim <= 0.01 || !has(ii - 1, jj) || !has(ii + 1, jj) || !has(ii, jj - 1) {
                continue;
            }
            if has(ii - 2, jj) && has(ii + 2, jj) && has(ii, jj - 2) {
                continue;
            }
            let f = rim * (0.75 + 0.35 * noise(fj * 0.6 - t * 8.0, fi * 3.0));
            if f > 0.25 {
                let own = match pix {
                    Some(px) if px[j * m.w + i] != 0 => px[j * m.w + i],
                    _ => c,
                };
                p.px(a.x + fi, a.y + fj, mix(own, c, js::min(0.85, f)));
            }
        }
    }
}

/// A glowing 1 px line just outside a character, flickering (`haloActor(p, A, c, k, t = 0)`).
pub fn halo_actor(p: &mut Painter, a: Option<&Actor>, c: u32, k: f64, t: f64) {
    let Some(a) = a else { return };
    if k <= 0.02 {
        return;
    }
    p.outline(&a.mask, a.x, a.y, c, |mx: f64, my: f64| k * (0.75 + 0.45 * noise(my * 0.45 - t * 7.0, mx * 3.0)));
}

/// A UI plate's colors: `{ outline, rim, top, body, low }`.
#[derive(Clone, Copy, Debug)]
pub struct PanelCol {
    pub outline: u32,
    pub rim: u32,
    pub top: u32,
    pub body: u32,
    pub low: u32,
}

/// `panel()` options; JS defaults `{ r = 3, a = 1, shine = null }`.
#[derive(Clone, Copy, Debug)]
pub struct PanelOpts {
    pub r: f64,
    pub a: f64,
    pub shine: Option<f64>,
}
impl Default for PanelOpts {
    fn default() -> Self {
        PanelOpts { r: 3.0, a: 1.0, shine: None }
    }
}

/// A UI plate (`panel(p, x, y, w, h, col, opts)`): a rounded rectangle with a dark outline, a lit top rim, a
/// body that darkens towards the bottom and a shaded bottom edge.
#[allow(clippy::too_many_arguments)]
pub fn panel(p: &mut Painter, x: f64, y: f64, w: f64, h: f64, col: PanelCol, o: PanelOpts) {
    if w < 2.0 || h < 2.0 {
        return;
    }
    let (r, a, shine) = (o.r, o.a, o.shine);
    let x1 = x + w;
    let y1 = y + h;
    p.shade(x, y, x1, y1, |px, py, out| {
        let cx = js::max_n(&[x + r - px, 0.0, px - (x1 - r)]);
        let cy = js::max_n(&[y + r - py, 0.0, py - (y1 - r)]);
        let e = if cx > 0.0 && cy > 0.0 { r - js::hypot(cx, cy) } else { js::min_n(&[px - x, x1 - px, py - y, y1 - py]) };
        if e < 0.0 {
            return 0;
        }
        out.a = a;
        if e < 1.0 {
            return col.outline;
        }
        if py - y < 2.0 {
            return col.rim;
        }
        if y1 - py < 2.0 {
            return col.low;
        }
        if let Some(shine) = shine {
            let d = (px - (py - y) * 0.6 - shine).abs();
            if d < 1.3 {
                return WHITE;
            }
            if d < 3.0 {
                return col.rim;
            }
        }
        if py - y < h * 0.45 {
            col.top
        } else {
            col.body
        }
    });
}

/// A HUD heart, 13 x 12: k outline, w highlight, h light, o body, m shade, d deep shade.
pub const HEART: &[&str] = &[
    "..kkk...kkk..",
    ".khhok.khook.",
    "khwhookoooomk",
    "khwoooooooomk",
    "khoooooooommk",
    "kooooooooomdk",
    ".kooooooomdk.",
    "..kooooomdk..",
    "...kooomdk...",
    "....komdk....",
    ".....kdk.....",
    "......k......",
];
/// `heartPal(C)`: a ramp onto the heart (C[0] outline .. C[4] body, white highlight).
pub fn heart_pal(c: &[u32]) -> Vec<(char, u32)> {
    vec![('k', c[0]), ('w', WHITE), ('h', c[5]), ('o', c[4]), ('m', c[3]), ('d', c[2])]
}

/// How far `shake` pushes along x and y at full amplitude (times `amp`).
pub const SHAKE: [f64; 2] = [1.7, 1.3];
/// How far `shake(.., amp, ..)` moves a drawing in whole pixels, per side.
pub fn shake_reach(amp: f64) -> Extent {
    Extent::new(amp * SHAKE[0] + 0.5, amp * SHAKE[1] + 0.5, amp * SHAKE[0] + 0.5, amp * SHAKE[1] + 0.5)
}
/// A whole-pixel shake that dies away (`shake(t, amp, t0 = 0, len = 0.3, seed = 1, hz = 32)`): [dx, dy].
pub fn shake(t: f64, amp: f64, t0: f64, len: f64, seed: f64, hz: f64) -> [f64; 2] {
    if t < t0 || t > t0 + len {
        return [0.0, 0.0];
    }
    let k = 1.0 - (t - t0) / len;
    [js::round(noise(t * hz, seed) * amp * k * SHAKE[0]), js::round(noise(t * hz, seed + 7.0) * amp * k * SHAKE[1])]
}

/// The cells `draw_word` writes round letters that span `x` and `y` (each `[lo, hi]`, local px): its scratch box
/// runs `1 + ow` before to `2 + ow` after them horizontally and `1 + ow` above to `3 + ow` below, a cell more each
/// side for the floor or ceil of the edge; a slanted letter leans `slant` px (its per-row lean times its rows) more.
pub fn word_reach(x: [f64; 2], y: [f64; 2], ow: f64, slant: f64) -> Extent {
    pixelfx::core::bounds::rect(x, y).plus(Extent::new(ow + 2.0 + slant, ow + 2.0, ow + 3.0 + slant, ow + 4.0))
}

/// The box of an actor's mask with a cell of outline round it.
pub fn actor_box(a: &Actor) -> Extent {
    pixelfx::core::bounds::box_reach(a.x, a.y, a.x + a.w, a.y + a.h)
}

/// Bodies thrown from `f` (where they start and how long they live) in any direction `a` at `speed`, their x part
/// scaled by `kx`, their y part by `ky` and lifted `lift` up, that `scan` bounds from a launch: the sides come from
/// the launch at `kx`, the top and bottom from the one at `ky`.
pub fn skewed(f: pixelfx::core::bounds::Fly, a: [f64; 2], speed: [f64; 2], kx: f64, ky: f64, lift: f64, scan: impl Fn(&pixelfx::core::bounds::Fly) -> Extent) -> Extent {
    let at = |k: f64| scan(&f.polar(a, [speed[0] * k, speed[1] * k]).push([0.0; 2], [-lift; 2]));
    let (sides, ends) = (at(kx), at(ky));
    Extent::new(sides.l, ends.t, sides.r, ends.b)
}

/// How long a spark launched at `v` px/s may live before its drag carries it `d` px (so none leaves the canvas).
pub fn spark_cap(v: f64, d: f64) -> f64 {
    if v <= d * 2.2 {
        9.0
    } else {
        -js::log(1.0 - (d * 2.2) / v) / 2.2
    }
}

/// Sparks of `skewed` launches whose life `spark_cap` cuts to `cap` px of drag: sliced by launch speed, each slice
/// at the longest life its slowest spark gets (a faster spark lives less). They bounce off `floor`.
#[allow(clippy::too_many_arguments)]
pub fn capped_sparks(f: pixelfx::core::bounds::Fly, a: [f64; 2], v: [f64; 2], kx: f64, ky: f64, lift: f64, cap: f64, floor: f64) -> Extent {
    const SLICES: usize = 12;
    let at = |i: usize| v[0] + (v[1] - v[0]) * i as f64 / SLICES as f64;
    (0..SLICES).fold(Extent::ZERO, |e, i| {
        let mut f = f;
        f.life = f.life.min(spark_cap(at(i) * kx.max(ky), cap));
        e.union(skewed(f, a, [at(i), at(i + 1)], kx, ky, lift, |f| pixelfx::core::bounds::spark(f, floor)))
    })
}
