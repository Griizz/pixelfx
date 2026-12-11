//! Shared by the arcane effects (port of `arcane/_lib.js`): a dithered light ramp, closed-form motes and streaks
//! for loops, crackling arcs, floor rings and an original rune alphabet.
//! The dithered ramp (tone) is adapted from Sprite Fusion's open-source black hole
//! (https://www.spritefusion.com/pixel-art-vfx/black-hole), and the arc drawing from its energy
//! (https://www.spritefusion.com/pixel-art-vfx/energy), MIT License, Copyright (c) 2026 Hugo Duprez.

#![allow(dead_code)]

use pixelfx::core::js;
use pixelfx::core::*;
use pixelfx::core::bounds::{reach, Fly};
use pixelfx::core::extent::sim_span;

/// How far a glow of radius `r` and strength at most `k` adds light: `Painter::add` drops a pixel's `f * f * k` at
/// 0.004 or less, so it reaches `r * (1 - sqrt(0.004 / k))`.
pub fn glow_radius(r: f64, k: f64) -> f64 {
    if k > 0.004 { r * (1.0 - (0.004 / k).sqrt()) } else { 0.0 }
}

/// The cells such a glow at (`x`, `y`) covers.
pub fn glow_reach(x: f64, y: f64, r: f64, k: f64) -> Extent {
    reach(x, y, glow_radius(r, k))
}

/// The same for `glow_ring` round a circle of radius `big_r` with a falloff of width `r`.
pub fn glow_ring_reach(x: f64, y: f64, big_r: f64, r: f64, k: f64) -> Extent {
    reach(x, y, big_r + glow_radius(r, k))
}

/// The cells of the box from (`x0`, `y0`) to (`x1`, `y1`), each a cell centre: half a cell more on every side.
pub fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Extent {
    Extent::new(0.5 - x0, 0.5 - y0, x1 + 0.5, y1 + 0.5)
}

/// The box bodies of `f` fly in under accelerations `ax`, `ay` (px/s², each a range) and drag `kx`, `ky` (1/s): the
/// sim's semi-implicit Euler is bounded by `sim_span`, axis by axis; the start ranges are added.
pub fn drift(f: &Fly, ax: [f64; 2], ay: [f64; 2], kx: f64, ky: f64) -> Extent {
    let axis = |x0: [f64; 2], v: [f64; 2], a: [f64; 2], k: f64| {
        let mut m = [f64::MAX, f64::MIN];
        for v0 in v {
            for a0 in a {
                let s = sim_span(v0, a0, k, f.life);
                m = [m[0].min(s[0]), m[1].max(s[1])];
            }
        }
        [x0[0] + m[0], x0[1] + m[1]]
    };
    let [x0, x1] = axis(f.x, f.vx, ax, kx);
    let [y0, y1] = axis(f.y, f.vy, ay, ky);
    Extent::new(-x0, -y0, x1, y1)
}

/// What `Particles::update_with` does to an `P::EMBER`: a sway of 45 and a rise of 10 to 50 px/s², drag 1.6.
pub struct Forces {
    pub ax: [f64; 2],
    pub ay: [f64; 2],
    pub drag: f64,
}
pub const EMBER: Forces = Forces { ax: [-45.0, 45.0], ay: [-50.0, -10.0], drag: 1.6 };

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
const CROSS: [[f64; 2]; 4] = [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]];

/// The 4x4 ordered-dither threshold (0..1) of the pixel cell holding (x, y).
pub fn bayer(x: f64, y: f64) -> f64 {
    BAYER[(((js::i32(y.floor()) & 3) << 2) | (js::i32(x.floor()) & 3)) as usize]
}

/// Light intensity I (0..1) to a step of ramp R (dark to bright), dithered; 0 (draw nothing) below lo.
/// (JS defaults lo = 0.06, sharp = 0.)
pub fn tone(r: &[u32], i: f64, x: f64, y: f64, lo: f64, sharp: f64) -> u32 {
    let b = bayer(x, y);
    if i < lo && b > i / lo {
        return 0;
    }
    let n = r.len() as f64 - 1.0;
    let f = clamp(i, 0.0, 1.0) * n;
    let mut k = f.floor();
    let q = if sharp > 0.0 { clamp((f - k - 0.5) / (1.0 - sharp) + 0.5, 0.0, 1.0) } else { f - k };
    if q > b {
        k = js::min(n, k + 1.0);
    }
    r[k as usize]
}

/// A drifting mote at (x, y) moving (vx, vy) px/s. (JS defaults size = 1, k = 1, glow = 0.4.)
#[allow(clippy::too_many_arguments)]
pub fn mote(p: &mut Painter, x: f64, y: f64, vx: f64, vy: f64, c: u32, size: f64, k: f64, glow: f64) {
    let sp = js::hypot(vx, vy);
    let sp = if sp == 0.0 || sp.is_nan() { 1.0 } else { sp };
    let ux = vx / sp;
    let uy = vy / sp;
    let len = js::min(16.0, 0.5 + sp * 0.026) * size;
    let a = if k < 0.35 { k / 0.35 } else { 1.0 };
    if len > 1.2 {
        p.line(x - ux * len, y - uy * len, x - ux * len * 0.35, y - uy * len * 0.35, scale(c, 0.55), a);
    }
    p.line(x - ux * len * 0.4, y - uy * len * 0.4, x, y, c, a);
    if glow > 0.0 {
        p.glow(x, y, 2.5 + size, c, glow * k);
    }
}

/// Energy rushing in: a white tip, a colored body, a dim dotted tail. (JS defaults a = 1, maxLen = 7, glow = 0.4.)
#[allow(clippy::too_many_arguments)]
pub fn streak(p: &mut Painter, x: f64, y: f64, vx: f64, vy: f64, c: u32, a: f64, max_len: f64, glow: f64) {
    let sp = js::hypot(vx, vy);
    let sp = if sp == 0.0 || sp.is_nan() { 1.0 } else { sp };
    let ux = vx / sp;
    let uy = vy / sp;
    let l = clamp(sp / 30.0, 1.0, max_len);
    let mut d = l;
    while d >= 0.0 {
        p.dot(
            x - ux * d,
            y - uy * d,
            if d < 1.0 {
                WHITE
            } else if d < l * 0.5 {
                c
            } else {
                scale(c, 0.6)
            },
            (if d < l * 0.5 { 1.0 } else { 1.2 - d / l }) * a,
        );
        d -= 0.5;
    }
    if glow > 0.0 {
        p.glow(x, y, 4.0, c, glow * a);
    }
}

/// One path of an arc: `{ pts, w }`.
#[derive(Clone, Debug)]
pub struct ArcPath {
    pub pts: Vec<[f64; 2]>,
    pub w: f64,
}

/// `arc()` options. JS defaults: jag 0.3, forks 1, forkLen 0.5.
#[derive(Clone, Copy, Debug)]
pub struct ArcOpts {
    pub jag: f64,
    pub forks: f64,
    pub fork_len: f64,
}
impl Default for ArcOpts {
    fn default() -> Self {
        ArcOpts { jag: 0.3, forks: 1.0, fork_len: 0.5 }
    }
}

/// A crackling arc from (x0, y0) to (x1, y1): a jagged main path plus forks.
#[allow(clippy::too_many_arguments)]
pub fn arc(r: &Rng, x0: f64, y0: f64, x1: f64, y1: f64, o: ArcOpts) -> Vec<ArcPath> {
    let l = js::hypot(x1 - x0, y1 - y0);
    let depth = js::max(1.0, js::min(5.0, js::round(js::log2(l / 1.5))));
    let main = bolt(r, x0, y0, x1, y1, o.jag, depth);
    let n = main.len();
    let mut out = vec![ArcPath { pts: main, w: 1.0 }];
    let mut k = 0.0;
    while k < o.forks && n > 3 {
        k += 1.0;
        if r.next() > 0.7 {
            continue;
        }
        let i = 1.0 + (r.next() * (n as f64 - 2.0)).floor();
        let [x, y] = out[0].pts[i as usize];
        let [px, py] = out[0].pts[i as usize - 1];
        let sg = if r.next() < 0.5 { -1.0 } else { 1.0 };
        let a = js::atan2(y - py, x - px) + sg * (0.4 + r.next() * 0.6);
        let fl = l * o.fork_len * (0.4 + 0.6 * r.next()) * (1.0 - i / n as f64);
        if fl > 1.5 {
            let pts = bolt(r, x, y, x + js::cos(a) * fl, y + js::sin(a) * fl, o.jag * 1.1, js::max(1.0, depth - 2.0));
            out.push(ArcPath { pts, w: 0.55 });
        }
    }
    out
}

/// `drawArc` colors: `{ core, body, halo, glow }`.
#[derive(Clone, Copy, Debug)]
pub struct ArcCols {
    pub core: u32,
    pub body: u32,
    pub halo: u32,
    pub glow: u32,
}

fn steps(paths: &[ArcPath], mut f: impl FnMut(f64, f64, &ArcPath, usize, bool)) {
    for path in paths {
        for i in 0..path.pts.len().saturating_sub(1) {
            let [ax, ay] = path.pts[i];
            let [bx, by] = path.pts[i + 1];
            let l = js::max(1.0, js::hypot(bx - ax, by - ay));
            let mut d = 0.0;
            while d <= l {
                f(ax + ((bx - ax) * d) / l, ay + ((by - ay) * d) / l, path, i, d == 0.0);
                d += 0.5;
            }
        }
    }
}

/// Draw arc paths: a dithered halo while fresh, a body beside the core, a white core, light along the path.
/// k: 1 fresh .. 0 gone. (JS defaults k = 1, glowK = 0.5.)
pub fn draw_arc(p: &mut Painter, paths: &[ArcPath], cols: ArcCols, k: f64, glow_k: f64) {
    if k > 0.45 {
        steps(paths, |x, y, path, _, _| {
            if path.w >= 1.0 {
                for [dx, dy] in CROSS {
                    p.dot(x + dx * 1.5, y + dy * 1.5, cols.halo, (k - 0.45) * 1.6);
                }
            }
        });
    }
    if k > 0.25 {
        steps(paths, |x, y, path, _, _| {
            if path.w > 0.4 {
                p.dot(x + 1.0, y, cols.body, 1.0);
                p.dot(x, y + 1.0, cols.body, 1.0);
            }
        });
    }
    steps(paths, |x, y, path, i, first| {
        p.px(x, y, if path.w >= 1.0 && k > 0.3 { cols.core } else { cols.body });
        if first && i % 3 == 0 {
            p.glow(x, y, (if path.w >= 1.0 { 9.0 } else { 5.0 }) * (0.5 + k * 0.5), cols.glow, glow_k * k * path.w);
        }
    });
}

/// A ring lying on the floor: centre (cx, cy), radius r, squashed by sy, 1 px thick. c and a are functions of
/// the angle g around it (pass `|_| col` for a plain one); keep picks which part to draw (JS default a = 1,
/// keep = null → None).
#[allow(clippy::too_many_arguments)]
pub fn floor_ring(p: &mut Painter, cx: f64, cy: f64, r: f64, sy: f64, c: impl Fn(f64) -> u32, a: impl Fn(f64) -> f64, keep: Option<&dyn Fn(f64) -> bool>) {
    if r < 0.5 {
        return;
    }
    let ry = r * sy;
    p.shade(cx - r - 1.0, cy - ry - 1.0, cx + r + 1.0, cy + ry + 1.0, |x, y, o| {
        let nx = (x - cx) / r;
        let ny = (y - cy) / js::max(0.3, ry);
        let d = js::hypot(nx, ny);
        if d < 1e-6 {
            return 0;
        }
        let g = js::hypot(nx / r, ny / js::max(0.3, ry)) / d;
        if (d - 1.0).abs() / g > 0.5 {
            return 0;
        }
        let ang = js::atan2(ny, nx);
        if let Some(k) = keep {
            if !k(ang) {
                return 0;
            }
        }
        o.c = c(ang);
        o.a = a(ang);
        0
    });
}

// An original rune alphabet: angular 3 x 5 glyphs that stay readable standing upright at 1x.
pub const GLYPHS: [&[&str]; 8] = [
    &[".#.", "#.#", ".#.", ".#.", "#.#"],
    &["#.#", "#.#", ".#.", "#.#", "#.#"],
    &["##.", "#.#", "##.", "#..", "#.."],
    &["#..", "#.#", "###", "#.#", "..#"],
    &[".##", "#..", ".#.", "..#", "##."],
    &["###", ".#.", "###", ".#.", ".#."],
    &["#.#", "###", "#.#", "..#", "..#"],
    &[".#.", ".##", ".#.", "##.", ".#."],
];

/// Rune i standing on (x, y). (JS defaults a = 1, under = 0.)
#[allow(clippy::too_many_arguments)]
pub fn glyph(p: &mut Painter, i: f64, x: f64, y: f64, c: u32, a: f64, under: u32) {
    let n = GLYPHS.len() as f64;
    let g = GLYPHS[(((i % n) + n) % n) as usize];
    let xx = js::round(x) - 1.0;
    let yy = js::round(y) - g.len() as f64 + 1.0;
    if under != 0 {
        p.sprite(g, &[], xx, yy + 1.0, &SpriteOpts { tint: Some(under), a, ..SpriteOpts::default() });
    }
    p.sprite(g, &[], xx, yy, &SpriteOpts { tint: Some(c), a, ..SpriteOpts::default() });
}

// Larger original sigils, 5 x 7, for runes that fly or hover on their own.
pub const SIGILS: [&[&str]; 8] = [
    &["..#..", ".#.#.", "#.#.#", "..#..", ".###.", "..#..", ".#.#."],
    &["#...#", ".#.#.", "..#..", ".###.", "..#..", ".#.#.", "#...#"],
    &["#....", "##...", "#.#..", "#..#.", "#.#..", "##...", "#...."],
    &["..#..", "#.#.#", ".###.", "..#..", "..#..", ".#.#.", "#...#"],
    &["#.#.#", "#.#.#", "#####", "..#..", "..#..", "..#..", ".###."],
    &["#...#", "##.##", "#.#.#", "#...#", "#.#.#", "##.##", "#...#"],
    &["..#..", ".#.#.", "#...#", ".#.#.", "..#..", "..#..", "..#.."],
    &["#..#.", "#.#..", "##...", "#....", "##...", "#.#..", "#..#."],
];

/// Sigil i centred on (x, y) in color c, ringed by a 1 px edge. (JS defaults a = 1, edge = 0.)
#[allow(clippy::too_many_arguments)]
pub fn sigil(p: &mut Painter, i: f64, x: f64, y: f64, c: u32, a: f64, edge: u32) {
    let n = SIGILS.len() as f64;
    let g = SIGILS[(((i % n) + n) % n) as usize];
    let xx = js::round(x) - 2.0;
    let yy = js::round(y) - 3.0;
    if edge != 0 {
        for [dx, dy] in CROSS {
            p.sprite(g, &[], xx + dx, yy + dy, &SpriteOpts { tint: Some(edge), a, ..SpriteOpts::default() });
        }
    }
    p.sprite(g, &[], xx, yy, &SpriteOpts { tint: Some(c), a, ..SpriteOpts::default() });
}

/// A character's silhouette shaded by how light each pixel is: 1 its dark outline, 2 mid, 3 light (0 empty).
pub fn shades(a: &Actor) -> Vec<u8> {
    let n = (a.w * a.h) as usize;
    (0..n)
        .map(|i| {
            if a.mask.data[i] == 0 {
                0
            } else if let Some(px) = a.pixels.as_deref() {
                let l = luma(px[i]);
                if l < 0.24 {
                    1
                } else if l < 0.62 {
                    2
                } else {
                    3
                }
            } else {
                2
            }
        })
        .collect()
}

/// Silhouette A squeezed to sx of its width about its middle and shifted by dx. (JS defaults a = 1, dx = 0.)
#[allow(clippy::too_many_arguments)]
pub fn squeezed(p: &mut Painter, a: &Actor, sh: &[u8], sx: f64, body: u32, edge: u32, al: f64, dx: f64) {
    if sx <= 0.02 {
        return;
    }
    let cx = a.x + a.w / 2.0;
    let half = a.w / 2.0 + 1.0;
    let mut y = 0.0;
    while y < a.h {
        let mut x = (cx - half * sx).floor();
        while x <= (cx + half * sx).ceil() {
            let i = js::round(cx + (x + 0.5 - cx) / sx - 0.5) - a.x;
            let v = if i < 0.0 || i >= a.w { 0 } else { sh[(y * a.w + i) as usize] };
            if v != 0 {
                p.dot(x + dx, a.y + y, if v == 1 { edge } else { body }, al);
            }
            x += 1.0;
        }
        y += 1.0;
    }
}
