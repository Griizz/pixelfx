//! Shared by the status effects (port of `status/_lib.js`): the character's shape, noise that loops, and the
//! toolkit's flame, smoke and ember particles drawn from their age alone, so loops stay seamless.
//! The flame tongue, flame puff, smoke and ember recipes are
//! adapted from Sprite Fusion's open-source fire (https://www.spritefusion.com/pixel-art-vfx/fire),
//! MIT License, Copyright (c) 2026 Hugo Duprez.
//! The shaded, outlined icons are
//! adapted from Sprite Fusion's open-source heal (https://www.spritefusion.com/pixel-art-vfx/heal),
//! MIT License, Copyright (c) 2026 Hugo Duprez.

#![allow(dead_code)]

use pixelfx::core::js;
use pixelfx::core::*;
use pixelfx::core::bounds::{box_reach, glow_reach, reach, rect};

/// The character's shape in mask space (0, 0 = its top-left): `on(x, y)`, `body` ([x, y] of every pixel), `up`
/// (pixels with nothing above them), `side` ([x, y, dir] of pixels open to the left (-1) or right (1)),
/// `outline` ([x, y, nx, ny]), `top` (each column's first row, -1 if empty) and `rows` ([left, right] of each row).
pub struct Shape {
    pub w: f64,
    pub h: f64,
    pub mask: std::sync::Arc<Mask>,
    pub body: Vec<[f64; 2]>,
    pub up: Vec<[f64; 2]>,
    pub side: Vec<[f64; 3]>,
    pub outline: Vec<[f64; 4]>,
    pub top: Vec<f64>,
    pub rows: Vec<[f64; 2]>,
}

impl Shape {
    /// `on(x, y)`: is mask pixel (x, y) set? (a non-integer index reads undefined in JS: false)
    pub fn on(&self, x: f64, y: f64) -> bool {
        if !(x >= 0.0 && y >= 0.0 && x < self.w && y < self.h) {
            return false;
        }
        let i = y * self.w + x;
        if i.fract() != 0.0 {
            return false;
        }
        self.mask.data[i as usize] > 0
    }
    /// `S.rows[my]` (None when out of range: undefined in JS).
    pub fn row(&self, my: f64) -> Option<[f64; 2]> {
        if my >= 0.0 && my.fract() == 0.0 && (my as usize) < self.rows.len() {
            Some(self.rows[my as usize])
        } else {
            None
        }
    }
}

/// `shape(a)` (JS caches it per mask; it is a pure function of the mask).
pub fn shape(a: &Actor) -> Shape {
    let m = &*a.mask;
    let mut s = Shape {
        w: m.w as f64,
        h: m.h as f64,
        mask: a.mask.clone(),
        body: Vec::new(),
        up: Vec::new(),
        side: Vec::new(),
        outline: Vec::new(),
        top: Vec::new(),
        rows: Vec::new(),
    };
    let (w, h) = (s.w, s.h);
    let mut x = 0.0;
    while x < w {
        let mut y = 0.0;
        while y < h && !s.on(x, y) {
            y += 1.0;
        }
        s.top.push(if y < h { y } else { -1.0 });
        x += 1.0;
    }
    let mut y = 0.0;
    while y < h {
        let mut l = -1.0;
        let mut r = -1.0;
        let mut x = 0.0;
        while x < w {
            if s.on(x, y) {
                if l < 0.0 {
                    l = x;
                }
                r = x;
                s.body.push([x, y]);
                if !s.on(x, y - 1.0) {
                    s.up.push([x, y]);
                }
                if !s.on(x - 1.0, y) {
                    s.side.push([x, y, -1.0]);
                }
                if !s.on(x + 1.0, y) {
                    s.side.push([x, y, 1.0]);
                }
            }
            x += 1.0;
        }
        s.rows.push([l, r]);
        y += 1.0;
    }
    let mut y = -1.0;
    while y <= h {
        let mut x = -1.0;
        while x <= w {
            if !s.on(x, y) {
                let mut nx = 0.0;
                let mut ny = 0.0;
                for dy in [-1.0, 0.0, 1.0] {
                    for dx in [-1.0, 0.0, 1.0] {
                        if s.on(x + dx, y + dy) {
                            nx -= dx;
                            ny -= dy;
                        }
                    }
                }
                if s.on(x - 1.0, y) || s.on(x + 1.0, y) || s.on(x, y - 1.0) || s.on(x, y + 1.0) {
                    let l = js::hypot(nx, ny);
                    let l = if l == 0.0 || l.is_nan() { 1.0 } else { l };
                    s.outline.push([x, y, nx / l, ny / l]);
                }
            }
            x += 1.0;
        }
        y += 1.0;
    }
    s
}

/// The character's own color at mask pixel (x, y), or a mid grey for a mask without pixels (0 out of range).
pub fn color_at(a: &Actor, x: f64, y: f64) -> u32 {
    let w = a.mask.w as f64;
    let i = y * w + x;
    if i < 0.0 || i.fract() != 0.0 || i as usize >= a.mask.data.len() {
        return 0;
    }
    let i = i as usize;
    match a.pixels.as_deref() {
        Some(px) => px[i],
        None => {
            if a.mask.data[i] != 0 {
                0xff6b6b6b
            } else {
                0
            }
        }
    }
}

/// 1D value noise in [-1, 1] whose lattice wraps every P cells. (JS default seed = 0.)
pub fn wnoise(x: f64, p: f64, seed: f64) -> f64 {
    let i = x.floor();
    let f = x - i;
    let u = f * f * (3.0 - 2.0 * f);
    let a = rand!(wrap(i, p), seed);
    let b = rand!(wrap(i + 1.0, p), seed);
    (a + (b - a) * u) * 2.0 - 1.0
}

/// Noise of time t that repeats every D seconds, about f wiggles a second. (JS defaults seed = 0, off = 0.)
pub fn tnoise(t: f64, d: f64, f: f64, seed: f64, off: f64) -> f64 {
    let p = js::max(2.0, js::round(f * d));
    wnoise((t / d) * p + off, p, seed)
}

/// How far something has moved after age a, launched at speed v under acceleration g with linear drag d.
pub fn travel(v: f64, g: f64, d: f64, a: f64) -> f64 {
    if d > 0.0 {
        (g / d) * a + ((v - g / d) * (1.0 - js::exp(-d * a))) / d
    } else {
        v * a + 0.5 * g * a * a
    }
}

/// `travel`'s least and greatest displacement over `[0, t]` for any launch speed in `v` (`[lo, hi]`): the reach is
/// linear in the launch speed, so its ends decide.
pub fn travel_span(v: [f64; 2], g: f64, d: f64, t: f64) -> [f64; 2] {
    let (a, b) = (fly_span(v[0], g, d, t), fly_span(v[1], g, d, t));
    [a[0].min(b[0]), a[1].max(b[1])]
}

/// The box of an actor's mask with a cell of outline round it.
pub fn actor_box(a: &Actor) -> Extent {
    box_reach(a.x, a.y, a.x + a.w, a.y + a.h)
}

/// A tongue's nested layers: [width, height, ramp step (0 brightest)].
pub const LAYERS: [[f64; 3]; 4] = [[1.0, 1.0, 6.0], [0.76, 0.86, 4.0], [0.54, 0.68, 2.0], [0.3, 0.42, 0.0]];
/// A tongue's half-width wobbles by up to this much; its tip by this much times its height along it.
pub const TONGUE_HALF_NOISE: f64 = 0.5;
pub const TONGUE_SHIFT_NOISE: f64 = 1.1;

/// The cells a tongue of height `h`, width `w` and lean `sx` (at most) standing on the origin covers.
pub fn tongue_reach(h: f64, w: f64, sx: f64) -> Extent {
    let x = sx.abs() + TONGUE_SHIFT_NOISE + w + TONGUE_HALF_NOISE + 1.5;
    rect([-x, x], [-(h + 1.0), 2.0])
}

/// A flame tongue standing on (x, y). (JS default layers = LAYERS.)
#[allow(clippy::too_many_arguments)]
pub fn tongue(p: &mut Painter, x: f64, y: f64, h: f64, w: f64, sx: f64, f: &[u32], t: f64, d: f64, n: f64, layers: &[[f64; 3]]) {
    if h < 1.0 {
        return;
    }
    for &[lw, lh, ri] in layers {
        if ri == 0.0 && h < 4.0 {
            continue;
        }
        let hh = h * lh;
        let col = f[ri as usize];
        let mut r = 0.0;
        while r <= hh {
            let u = r / js::max(1.0, hh);
            let half = w * lw * js::pow(1.0 - u, 0.85) * js::min(1.0, (r + 1.5) / 3.5) + tnoise(t, d, 9.0, n, r * 0.45) * TONGUE_HALF_NOISE;
            if half >= 0.3 {
                let cx = x + sx * u * u * lh + tnoise(t, d, 4.0, n + 7.0, r * 0.2) * u * TONGUE_SHIFT_NOISE;
                let mut px = js::round(cx - half);
                let end = js::round(cx + half);
                while px <= end {
                    p.px(px, js::round(y - r), col);
                    px += 1.0;
                }
            }
            r += 1.0;
        }
    }
}

/// A ball of flame at age u (0..1). (JS default heatSeed = 0.)
#[allow(clippy::too_many_arguments)]
pub fn flame(p: &mut Painter, x: f64, y: f64, size: f64, u: f64, f: &[u32], heat_seed: f64) {
    let n = f.len() as f64;
    let k = 1.0 - u;
    let heat = js::min(0.999, js::pow(u, 0.62) + heat_seed * 0.1);
    let idx = js::min(n - 2.0, (heat * (n - 1.0)).floor());
    let r = size * (0.55 + 0.45 * js::min(1.0, u * 7.0)) * (1.0 - u * 0.55);
    let c = f[idx as usize];
    if idx >= n - 2.0 {
        p.disc(x, y, r, c, js::min(1.0, k * 3.0) * 0.85);
        return;
    }
    p.circle(x, y, r, f[js::min(n - 1.0, idx + 2.0) as usize], 1.0);
    p.circle(x - r * 0.16, y - r * 0.22, r * 0.78, c, 1.0);
    if r > 1.6 {
        p.circle(x, y - r * 0.9, r * 0.42, c, 1.0);
    }
    if idx <= 3.0 && r > 1.8 {
        p.circle(x - r * 0.28, y - r * 0.34, r * 0.36, f[js::max(0.0, idx - 1.0) as usize], 1.0);
    }
    if idx < 6.0 {
        p.glow(x, y, r * 2.4 + 2.0, c, 0.18 * k);
    }
}

fn ramp_at(r: &[u32], t: f64) -> u32 {
    r[js::min(r.len() as f64 - 1.0, js::max(0.0, (t * r.len() as f64).floor())) as usize]
}

/// A puff of smoke's radius at age u (0..1) is `size * (SMOKE_R.0 + min(1, 2.5 u) * SMOKE_R.1 + u * SMOKE_R.2)`.
pub const SMOKE_R: (f64, f64, f64) = (0.65, 0.45, 0.4);

/// The cells a puff of smoke of `size` covers whatever its age: its discs sit within its radius.
pub fn smoke_reach(x: f64, y: f64, size: f64) -> Extent {
    reach(x, y, size * (SMOKE_R.0 + SMOKE_R.1 + SMOKE_R.2))
}

/// A puff of smoke at age u (0..1). (JS defaults k = 1, warm = 0.)
#[allow(clippy::too_many_arguments)]
pub fn smoke(p: &mut Painter, x: f64, y: f64, size: f64, u: f64, col: u32, k: f64, warm: u32) {
    let r = size * (SMOKE_R.0 + js::min(1.0, u * 2.5) * SMOKE_R.1 + u * SMOKE_R.2);
    let a = js::min(1.0, u * 12.0) * js::min(1.0, (1.0 - u) * 2.4) * 0.58 * k;
    if a <= 0.01 {
        return;
    }
    let c = if col != 0 { mix(col, ramp_at(&SMOKE_RAMP, u), u) } else { ramp_at(&SMOKE_RAMP, u * 1.05) };
    p.disc(x, y, r, c, a * 0.45);
    p.disc(x + r * 0.05, y + r * 0.06, r * 0.74, c, a * 0.62);
    if warm != 0 && u < 0.6 {
        p.disc(x + r * 0.1, y + r * 0.3, r * 0.56, mix(c, warm, 0.5), a * 0.7 * (1.0 - u / 0.6));
    }
    if u < 0.5 {
        p.disc(x - r * 0.22, y - r * 0.3, r * 0.5, mix(c, WHITE, 0.12), a * 0.4 * (1.0 - u * 2.0));
    }
}

/// An ember's glow: radius and strength (times its fade and `k`).
pub const EMBER_GLOW: (f64, f64) = (3.0, 0.32);

/// The cells an ember drawn with `k` covers.
pub fn ember_reach(x: f64, y: f64, k: f64) -> Extent {
    glow_reach(x, y, EMBER_GLOW.0, EMBER_GLOW.1 * k).union(reach(x, y, 1.0))
}

/// An ember at age u. E is [hot, warm, cool]. (JS default k = 1.)
#[allow(clippy::too_many_arguments)]
pub fn ember(p: &mut Painter, x: f64, y: f64, u: f64, e: &[u32], ph: f64, k: f64) {
    let left = 1.0 - u;
    if left < 0.22 && js::sin(ph * 40.0) < 0.0 {
        return;
    }
    let c = if left > 0.5 {
        if js::sin(ph * 22.0) > -0.2 {
            e[0]
        } else {
            e[1]
        }
    } else if left > 0.22 {
        e[1]
    } else {
        e[2]
    };
    p.px(x, y, c);
    p.glow(x, y, EMBER_GLOW.0, c, EMBER_GLOW.1 * left * k);
}

/// A flat, translucent bank of haze centred on (x, y), rx by ry.
#[allow(clippy::too_many_arguments)]
pub fn haze(p: &mut Painter, x: f64, y: f64, rx: f64, ry: f64, col: u32, a: f64) {
    if a <= 0.01 || rx < 0.5 || ry < 0.5 {
        return;
    }
    let mut py = (y - ry).floor();
    while py <= (y + ry).ceil() {
        let mut px = (x - rx).floor();
        while px <= (x + rx).ceil() {
            let dx = (px + 0.5 - x) / rx;
            let dy = (py + 0.5 - y) / ry;
            let d = dx * dx + dy * dy;
            if d < 1.0 {
                p.blend(px, py, col, a * (1.0 - d));
            }
            px += 1.0;
        }
        py += 1.0;
    }
}

/// `bitmap(rows, k, flip)`: inside(dx, dy) giving the bitmap's character there ('\0' for ""). (JS defaults
/// k = 1, flip = false.)
pub fn bitmap(rows: &'static [&'static str], k: f64, flip: bool) -> impl Fn(f64, f64) -> char + Clone {
    let h = rows.len() as f64;
    let w = rows[0].len() as f64;
    let ox = ((w * k) / 2.0).floor();
    let oy = ((h * k) / 2.0).floor();
    move |dx: f64, dy: f64| {
        let mut bx = ((dx + ox) / k).floor();
        let by = ((dy + oy) / k).floor();
        if bx < 0.0 || by < 0.0 || bx >= w || by >= h {
            return '\0';
        }
        if flip {
            bx = w - 1.0 - bx;
        }
        match rows[by as usize].as_bytes().get(bx as usize) {
            None | Some(b'.') => '\0',
            Some(&c) => c as char,
        }
    }
}

/// The cells `icon` covers round (`x`, `y`): `ext` and an outline cell, whichever way `x` rounds.
pub fn icon_reach(x: f64, y: f64, ext: f64) -> Extent {
    reach(x, y, ext + 2.0)
}

/// A little shaded pixel icon at (x, y). R = [outline, shadow, body, light]; paint recolours characters.
/// (JS defaults a = 1, paint = null.)
#[allow(clippy::too_many_arguments)]
pub fn icon(p: &mut Painter, x: f64, y: f64, ext: f64, inside: impl Fn(f64, f64) -> char, r: &[u32], a: f64, paint: Option<&[(char, u32)]>) {
    let xx = js::round(x);
    let yy = js::round(y);
    let at = |dx: f64, dy: f64| inside(dx, dy) != '\0';
    let mut dy = -ext - 1.0;
    while dy <= ext + 1.0 {
        let mut dx = -ext - 1.0;
        while dx <= ext + 1.0 {
            let ch = inside(dx, dy);
            let c;
            if ch != '\0' {
                if let Some(&(_, pc)) = paint.and_then(|pt| pt.iter().find(|(k, _)| *k == ch)) {
                    c = pc;
                } else {
                    let top = !at(dx, dy - 1.0);
                    let left = !at(dx - 1.0, dy);
                    let bottom = !at(dx, dy + 1.0);
                    let right = !at(dx + 1.0, dy);
                    c = if top || left {
                        r[3]
                    } else if bottom || right {
                        r[1]
                    } else {
                        r[2]
                    };
                }
            } else if r[0] != 0 && (at(dx - 1.0, dy) || at(dx + 1.0, dy) || at(dx, dy - 1.0) || at(dx, dy + 1.0)) {
                c = r[0];
            } else {
                dx += 1.0;
                continue;
            }
            p.dot(xx + dx, yy + dy, c, a);
            dx += 1.0;
        }
        dy += 1.0;
    }
}

/// The cells a `sparkle` of `arm` and glow strength `k` covers: its arms, and the glow of `4 + 2 arm`.
pub fn sparkle_reach(x: f64, y: f64, arm: f64, k: f64) -> Extent {
    let n = js::round(arm);
    if n < 1.0 {
        return Extent::point(x, y);
    }
    reach(x, y, n + 1.0).union(glow_reach(x, y, 4.0 + n * 2.0, k))
}

/// inside(dx, dy) for a shape given in its own unit space by f(u, v), rotated by ang and scaled by s px.
/// (JS default ang = 0.)
pub fn shaped(f: impl Fn(f64, f64) -> bool, s: f64, ang: f64) -> impl Fn(f64, f64) -> char {
    let c = js::cos(ang);
    let n = js::sin(ang);
    move |dx: f64, dy: f64| {
        let x = dx + 0.5;
        let y = dy + 0.5;
        if f((x * c + y * n) / s, (-x * n + y * c) / s) {
            '#'
        } else {
            '\0'
        }
    }
}

/// A five-pointed star in unit space (points at radius 1, inner corners at r0). (JS default r0 = 0.45.)
pub fn star_shape(r0: f64) -> impl Fn(f64, f64) -> bool + Copy {
    move |u: f64, v: f64| {
        let a = js::atan2(v, u) + PI / 2.0;
        let d = js::hypot(u, v);
        let seg = (2.0 * PI) / 5.0;
        let k = 1.0 - ((((a % seg) + seg) % seg) - seg / 2.0).abs() / (seg / 2.0);
        d <= 1.0 - (1.0 - r0) * js::pow(k, 0.8)
    }
}

/// A heart in unit space.
pub fn heart_shape(u: f64, v: f64) -> bool {
    js::pow(u + 0.5, 2.0) + js::pow(v + 0.32, 2.0) <= js::pow(0.55, 2.0)
        || js::pow(u - 0.5, 2.0) + js::pow(v + 0.32, 2.0) <= js::pow(0.55, 2.0)
        || ((-0.32..=1.0).contains(&v) && u.abs() <= 1.04 * js::pow(1.0 - (v + 0.32) / 1.32, 0.75))
}

/// One eye: `{ x0, x1, y0, y1, px, skin }` in mask space.
#[derive(Clone, Debug)]
pub struct Eye {
    pub x0: f64,
    pub x1: f64,
    pub y0: f64,
    pub y1: f64,
    pub px: Vec<[f64; 2]>,
    pub skin: u32,
}

/// `eyes(a)`: the character's eyes, left to right ([] when nothing looks like eyes). JS caches it per mask.
pub fn eyes(a: &Actor) -> Vec<Eye> {
    if let Some(es) = a.eyes {
        return es
            .iter()
            .map(|&[x, y]| Eye { x0: x, x1: x, y0: y, y1: y + 1.0, px: vec![[x, y], [x, y + 1.0]], skin: color_at(a, x, y) })
            .collect();
    }
    let s = shape(a);
    let ww = s.w;
    let col = |x: f64, y: f64| if s.on(x, y) { color_at(a, x, y) } else { 0 };
    let dark = |x: f64, y: f64| {
        s.on(x, y) && y < s.h * 0.4 && luma(col(x, y)) < 0.15 && s.on(x - 1.0, y) && s.on(x + 1.0, y) && s.on(x, y - 1.0) && s.on(x, y + 1.0)
    };
    let mut seen: std::collections::HashSet<i64> = std::collections::HashSet::new();
    let key = |x: f64, y: f64| (y * ww + x) as i64;
    let mut list: Vec<Eye> = Vec::new();
    for &[x0, y0] in &s.body {
        if seen.contains(&key(x0, y0)) || !dark(x0, y0) {
            continue;
        }
        let mut px: Vec<[f64; 2]> = Vec::new();
        let mut q = vec![[x0, y0]];
        seen.insert(key(x0, y0));
        while let Some([x, y]) = q.pop() {
            px.push([x, y]);
            for [dx, dy] in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]] {
                let nx = x + dx;
                let ny = y + dy;
                let k = key(nx, ny);
                if seen.contains(&k) || !(dark(nx, ny) || (s.on(nx, ny) && luma(col(nx, ny)) > 0.95)) {
                    continue;
                }
                seen.insert(k);
                q.push([nx, ny]);
            }
        }
        if px.len() < 2 || px.len() > 14 {
            continue;
        }
        let xs: Vec<f64> = px.iter().map(|p| p[0]).collect();
        let ys: Vec<f64> = px.iter().map(|p| p[1]).collect();
        // insertion-ordered counts
        let mut counts: Vec<(u32, u32)> = Vec::new();
        for &[x, y] in &px {
            for [dx, dy] in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0], [2.0, 0.0], [-2.0, 0.0]] {
                let c = col(x + dx, y + dy);
                let l = luma(c);
                if c != 0 && l > 0.5 && l < 0.95 && !px.iter().any(|p| p[0] == x + dx && p[1] == y + dy) {
                    match counts.iter_mut().find(|(k, _)| *k == c) {
                        Some(e) => e.1 += 1,
                        None => counts.push((c, 1)),
                    }
                }
            }
        }
        counts.sort_by_key(|p| std::cmp::Reverse(p.1));
        let e = Eye { x0: js::min_n(&xs), x1: js::max_n(&xs), y0: js::min_n(&ys), y1: js::max_n(&ys), skin: counts.first().map_or(0, |c| c.0), px };
        if e.skin != 0 && e.x1 - e.x0 <= 4.0 && e.y1 - e.y0 <= 5.0 {
            list.push(e);
        }
    }
    list.sort_by(|p, q| (p.x0 - q.x0).partial_cmp(&0.0).unwrap());
    if list.len() > 2 {
        list.clear();
    }
    list
}

// ---- V8's Array.prototype.sort (TimSort), for comparators whose answers are not a consistent order
// (`list.sort(() => R.next() - 0.5)`): the result depends on exactly which comparisons V8 makes, in which order.
// A port of V8's third_party array-sort.tq (binary insertion sort for short runs, galloping merges).

struct V8Sort<'a, T: Copy, F: FnMut(&T, &T) -> f64> {
    a: &'a mut [T],
    cmp: F,
    min_gallop: usize,
    runs: Vec<(usize, usize)>,
}

const MIN_GALLOP_WINS: usize = 7;

impl<T: Copy, F: FnMut(&T, &T) -> f64> V8Sort<'_, T, F> {
    fn compare(&mut self, x: T, y: T) -> f64 {
        let v = (self.cmp)(&x, &y);
        if v.is_nan() {
            0.0
        } else {
            v
        }
    }

    fn count_and_make_run(&mut self, low_arg: usize, high: usize) -> usize {
        let low = low_arg + 1;
        if low == high {
            return 1;
        }
        let mut run = 2;
        let el = self.a[low];
        let el_pre = self.a[low - 1];
        let order = self.compare(el, el_pre);
        let desc = order < 0.0;
        let mut prev = el;
        for idx in low + 1..high {
            let cur = self.a[idx];
            let order = self.compare(cur, prev);
            if desc {
                if order >= 0.0 {
                    break;
                }
            } else if order < 0.0 {
                break;
            }
            prev = cur;
            run += 1;
        }
        if desc {
            self.a[low_arg..low_arg + run].reverse();
        }
        run
    }

    fn binary_insertion_sort(&mut self, low: usize, start_arg: usize, high: usize) {
        let mut start = if low == start_arg { start_arg + 1 } else { start_arg };
        while start < high {
            let mut left = low;
            let mut right = start;
            let pivot = self.a[start];
            while left < right {
                let mid = left + ((right - left) >> 1);
                let order = self.compare(pivot, self.a[mid]);
                if order < 0.0 {
                    right = mid;
                } else {
                    left = mid + 1;
                }
            }
            let mut p = start;
            while p > left {
                self.a[p] = self.a[p - 1];
                p -= 1;
            }
            self.a[left] = pivot;
            start += 1;
        }
    }

    fn gallop_left(&mut self, arr: &[T], key: T, base: usize, length: usize, hint: usize) -> usize {
        let mut last: isize = 0;
        let mut off: isize = 1;
        let order = self.compare(arr[base + hint], key);
        let h = hint as isize;
        if order < 0.0 {
            let max = length as isize - h;
            while off < max {
                let order = self.compare(arr[(base as isize + h + off) as usize], key);
                if order >= 0.0 {
                    break;
                }
                last = off;
                off = (off << 1) + 1;
            }
            if off > max {
                off = max;
            }
            last += h;
            off += h;
        } else {
            let max = h + 1;
            while off < max {
                let order = self.compare(arr[(base as isize + h - off) as usize], key);
                if order < 0.0 {
                    break;
                }
                last = off;
                off = (off << 1) + 1;
            }
            if off > max {
                off = max;
            }
            let tmp = last;
            last = h - off;
            off = h - tmp;
        }
        last += 1;
        while last < off {
            let m = last + ((off - last) >> 1);
            let order = self.compare(arr[(base as isize + m) as usize], key);
            if order < 0.0 {
                last = m + 1;
            } else {
                off = m;
            }
        }
        off as usize
    }

    fn gallop_right(&mut self, arr: &[T], key: T, base: usize, length: usize, hint: usize) -> usize {
        let mut last: isize = 0;
        let mut off: isize = 1;
        let order = self.compare(key, arr[base + hint]);
        let h = hint as isize;
        if order < 0.0 {
            let max = h + 1;
            while off < max {
                let order = self.compare(key, arr[(base as isize + h - off) as usize]);
                if order >= 0.0 {
                    break;
                }
                last = off;
                off = (off << 1) + 1;
            }
            if off > max {
                off = max;
            }
            let tmp = last;
            last = h - off;
            off = h - tmp;
        } else {
            let max = length as isize - h;
            while off < max {
                let order = self.compare(key, arr[(base as isize + h + off) as usize]);
                if order < 0.0 {
                    break;
                }
                last = off;
                off = (off << 1) + 1;
            }
            if off > max {
                off = max;
            }
            last += h;
            off += h;
        }
        last += 1;
        while last < off {
            let m = last + ((off - last) >> 1);
            let order = self.compare(key, arr[(base as isize + m) as usize]);
            if order < 0.0 {
                off = m;
            } else {
                last = m + 1;
            }
        }
        off as usize
    }

    fn merge_low(&mut self, base_a: usize, la: usize, base_b: usize, lb: usize) {
        let (mut len_a, mut len_b) = (la, lb);
        let tmp: Vec<T> = self.a[base_a..base_a + len_a].to_vec();
        let mut dest = base_a;
        let mut ct = 0;
        let mut cb = base_b;
        self.a[dest] = self.a[cb];
        dest += 1;
        cb += 1;
        // 0: succeed, 1: copy B
        let end: u8 = 'outer: {
            len_b -= 1;
            if len_b == 0 {
                break 'outer 0;
            }
            if len_a == 1 {
                break 'outer 1;
            }
            let mut min_gallop = self.min_gallop;
            loop {
                let mut wins_a = 0;
                let mut wins_b = 0;
                loop {
                    let order = self.compare(self.a[cb], tmp[ct]);
                    if order < 0.0 {
                        self.a[dest] = self.a[cb];
                        dest += 1;
                        cb += 1;
                        wins_b += 1;
                        len_b -= 1;
                        wins_a = 0;
                        if len_b == 0 {
                            break 'outer 0;
                        }
                        if wins_b >= min_gallop {
                            break;
                        }
                    } else {
                        self.a[dest] = tmp[ct];
                        dest += 1;
                        ct += 1;
                        wins_a += 1;
                        len_a -= 1;
                        wins_b = 0;
                        if len_a == 1 {
                            break 'outer 1;
                        }
                        if wins_a >= min_gallop {
                            break;
                        }
                    }
                }
                min_gallop += 1;
                let mut first = true;
                while wins_a >= MIN_GALLOP_WINS || wins_b >= MIN_GALLOP_WINS || first {
                    first = false;
                    min_gallop = min_gallop.saturating_sub(1).max(1);
                    self.min_gallop = min_gallop;
                    let key = self.a[cb];
                    wins_a = self.gallop_right(&tmp, key, ct, len_a, 0);
                    if wins_a > 0 {
                        self.a[dest..dest + wins_a].copy_from_slice(&tmp[ct..ct + wins_a]);
                        dest += wins_a;
                        ct += wins_a;
                        len_a -= wins_a;
                        if len_a == 1 {
                            break 'outer 1;
                        }
                        if len_a == 0 {
                            break 'outer 0;
                        }
                    }
                    self.a[dest] = self.a[cb];
                    dest += 1;
                    cb += 1;
                    len_b -= 1;
                    if len_b == 0 {
                        break 'outer 0;
                    }
                    let key = tmp[ct];
                    let arr = self.a.to_vec();
                    wins_b = self.gallop_left(&arr, key, cb, len_b, 0);
                    if wins_b > 0 {
                        self.a.copy_within(cb..cb + wins_b, dest);
                        dest += wins_b;
                        cb += wins_b;
                        len_b -= wins_b;
                        if len_b == 0 {
                            break 'outer 0;
                        }
                    }
                    self.a[dest] = tmp[ct];
                    dest += 1;
                    ct += 1;
                    len_a -= 1;
                    if len_a == 1 {
                        break 'outer 1;
                    }
                }
                min_gallop += 1;
                self.min_gallop = min_gallop;
            }
        };
        if end == 0 {
            if len_a > 0 {
                self.a[dest..dest + len_a].copy_from_slice(&tmp[ct..ct + len_a]);
            }
        } else {
            self.a.copy_within(cb..cb + len_b, dest);
            self.a[dest + len_b] = tmp[ct];
        }
    }

    fn merge_high(&mut self, base_a: usize, la: usize, base_b: usize, lb: usize) {
        let (mut len_a, mut len_b) = (la, lb);
        let tmp: Vec<T> = self.a[base_b..base_b + len_b].to_vec();
        let mut dest = (base_b + len_b - 1) as isize;
        let mut ct = len_b as isize - 1;
        let mut ca = (base_a + len_a - 1) as isize;
        self.a[dest as usize] = self.a[ca as usize];
        dest -= 1;
        ca -= 1;
        // 0: succeed, 1: copy A
        let end: u8 = 'outer: {
            len_a -= 1;
            if len_a == 0 {
                break 'outer 0;
            }
            if len_b == 1 {
                break 'outer 1;
            }
            let mut min_gallop = self.min_gallop;
            loop {
                let mut wins_a = 0;
                let mut wins_b = 0;
                loop {
                    let order = self.compare(tmp[ct as usize], self.a[ca as usize]);
                    if order < 0.0 {
                        self.a[dest as usize] = self.a[ca as usize];
                        dest -= 1;
                        ca -= 1;
                        wins_a += 1;
                        len_a -= 1;
                        wins_b = 0;
                        if len_a == 0 {
                            break 'outer 0;
                        }
                        if wins_a >= min_gallop {
                            break;
                        }
                    } else {
                        self.a[dest as usize] = tmp[ct as usize];
                        dest -= 1;
                        ct -= 1;
                        wins_b += 1;
                        len_b -= 1;
                        wins_a = 0;
                        if len_b == 1 {
                            break 'outer 1;
                        }
                        if wins_b >= min_gallop {
                            break;
                        }
                    }
                }
                min_gallop += 1;
                let mut first = true;
                while wins_a >= MIN_GALLOP_WINS || wins_b >= MIN_GALLOP_WINS || first {
                    first = false;
                    min_gallop = min_gallop.saturating_sub(1).max(1);
                    self.min_gallop = min_gallop;
                    let key = tmp[ct as usize];
                    let arr = self.a.to_vec();
                    let k = self.gallop_right(&arr, key, base_a, len_a, len_a - 1);
                    wins_a = len_a - k;
                    if wins_a > 0 {
                        dest -= wins_a as isize;
                        ca -= wins_a as isize;
                        self.a.copy_within((ca + 1) as usize..(ca + 1) as usize + wins_a, (dest + 1) as usize);
                        len_a -= wins_a;
                        if len_a == 0 {
                            break 'outer 0;
                        }
                    }
                    self.a[dest as usize] = tmp[ct as usize];
                    dest -= 1;
                    ct -= 1;
                    len_b -= 1;
                    if len_b == 1 {
                        break 'outer 1;
                    }
                    let key = self.a[ca as usize];
                    let k = self.gallop_left(&tmp, key, 0, len_b, len_b - 1);
                    wins_b = len_b - k;
                    if wins_b > 0 {
                        dest -= wins_b as isize;
                        ct -= wins_b as isize;
                        let (s, d) = ((ct + 1) as usize, (dest + 1) as usize);
                        self.a[d..d + wins_b].copy_from_slice(&tmp[s..s + wins_b]);
                        len_b -= wins_b;
                        if len_b == 1 {
                            break 'outer 1;
                        }
                        if len_b == 0 {
                            break 'outer 0;
                        }
                    }
                    self.a[dest as usize] = self.a[ca as usize];
                    dest -= 1;
                    ca -= 1;
                    len_a -= 1;
                    if len_a == 0 {
                        break 'outer 0;
                    }
                }
                min_gallop += 1;
                self.min_gallop = min_gallop;
            }
        };
        if end == 0 {
            if len_b > 0 {
                let d = (dest - (len_b as isize - 1)) as usize;
                self.a[d..d + len_b].copy_from_slice(&tmp[..len_b]);
            }
        } else {
            dest -= len_a as isize;
            ca -= len_a as isize;
            self.a.copy_within((ca + 1) as usize..(ca + 1) as usize + len_a, (dest + 1) as usize);
            self.a[dest as usize] = tmp[ct as usize];
        }
    }

    fn merge_at(&mut self, i: usize) {
        let (mut base_a, mut len_a) = self.runs[i];
        let (base_b, mut len_b) = self.runs[i + 1];
        self.runs[i].1 = len_a + len_b;
        self.runs.remove(i + 1);
        let key_right = self.a[base_b];
        let arr = self.a.to_vec();
        let k = self.gallop_right(&arr, key_right, base_a, len_a, 0);
        base_a += k;
        len_a -= k;
        if len_a == 0 {
            return;
        }
        let key_left = self.a[base_a + len_a - 1];
        len_b = self.gallop_left(&arr, key_left, base_b, len_b, len_b - 1);
        if len_b == 0 {
            return;
        }
        if len_a <= len_b {
            self.merge_low(base_a, len_a, base_b, len_b);
        } else {
            self.merge_high(base_a, len_a, base_b, len_b);
        }
    }

    fn invariant(&self, n: usize) -> bool {
        if n < 2 {
            return true;
        }
        self.runs[n - 2].1 > self.runs[n - 1].1 + self.runs[n].1
    }

    fn merge_collapse(&mut self) {
        while self.runs.len() > 1 {
            let mut n = self.runs.len() - 2;
            if !self.invariant(n + 1) || !self.invariant(n) {
                if self.runs[n - 1].1 < self.runs[n + 1].1 {
                    n -= 1;
                }
                self.merge_at(n);
            } else if self.runs[n].1 <= self.runs[n + 1].1 {
                self.merge_at(n);
            } else {
                break;
            }
        }
    }

    fn merge_force_collapse(&mut self) {
        while self.runs.len() > 1 {
            let mut n = self.runs.len() - 2;
            if n > 0 && self.runs[n - 1].1 < self.runs[n + 1].1 {
                n -= 1;
            }
            self.merge_at(n);
        }
    }
}

/// `list.sort(cmp)` exactly as V8 does it: the same comparisons in the same order, so an inconsistent
/// comparator (one that draws from an Rng) gives the same order and the same Rng state as in JS.
pub fn v8_sort<T: Copy>(a: &mut [T], cmp: impl FnMut(&T, &T) -> f64) {
    let length = a.len();
    if length < 2 {
        return;
    }
    let mut s = V8Sort { a, cmp, min_gallop: MIN_GALLOP_WINS, runs: Vec::new() };
    // V8's ArrayTimSort: "Faster for small arrays."
    if length < 8 {
        s.binary_insertion_sort(0, 0, length);
        return;
    }
    let mut n = length;
    let mut r = 0;
    while n >= 64 {
        r |= n & 1;
        n >>= 1;
    }
    let min_run = n + r;
    let mut remaining = length;
    let mut low = 0;
    while remaining != 0 {
        let mut run = s.count_and_make_run(low, low + remaining);
        if run < min_run {
            let forced = min_run.min(remaining);
            s.binary_insertion_sort(low, low + run, low + forced);
            run = forced;
        }
        s.runs.push((low, run));
        s.merge_collapse();
        low += run;
        remaining -= run;
    }
    s.merge_force_collapse();
}
