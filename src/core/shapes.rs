//! Point lists for shapes effects keep reaching for (port of `shapes.js`): lightning paths, stars, polygons,
//! trails. Points are `[x, y]`.

use super::js;
use super::math::{Rng, TAU};

/// A jagged lightning path from (x0, y0) to (x1, y1) by midpoint displacement.
/// `bolt(r, x0, y0, x1, y1)` in JS = `jag 0.22, depth 5`.
#[allow(clippy::too_many_arguments)]
pub fn bolt(r: &Rng, x0: f64, y0: f64, x1: f64, y1: f64, jag: f64, depth: f64) -> Vec<[f64; 2]> {
    let mut pts = vec![[x0, y0], [x1, y1]];
    let mut d = 0.0;
    while d < depth {
        let mut next = Vec::with_capacity(pts.len() * 2);
        next.push(pts[0]);
        for i in 1..pts.len() {
            let [ax, ay] = pts[i - 1];
            let [bx, by] = pts[i];
            let dx = bx - ax;
            let dy = by - ay;
            let l = js::hypot(dx, dy);
            let off = (r.next() * 2.0 - 1.0) * jag * l;
            let ll = if l == 0.0 || l.is_nan() { 1.0 } else { l };
            next.push([(ax + bx) / 2.0 + (-dy / ll) * off, (ay + by) / 2.0 + (dx / ll) * off]);
            next.push(pts[i]);
        }
        pts = next;
        d += 1.0;
    }
    pts
}

/// `forks()` options. JS defaults: count 3, len 20, jag 0.3, spread 0.9.
#[derive(Clone, Copy, Debug)]
pub struct ForkOpts {
    pub count: f64,
    pub len: f64,
    pub jag: f64,
    pub spread: f64,
}
impl Default for ForkOpts {
    fn default() -> Self {
        ForkOpts { count: 3.0, len: 20.0, jag: 0.3, spread: 0.9 }
    }
}

/// Forks off a bolt path: count branches, each up to len px long. Returns a list of paths.
pub fn forks(r: &Rng, path: &[[f64; 2]], o: ForkOpts) -> Vec<Vec<[f64; 2]>> {
    let mut out = Vec::new();
    let mut k = 0.0;
    while k < o.count {
        let i = 1 + (r.next() * (path.len() as f64 - 2.0)).floor() as usize;
        let [x, y] = path[i];
        let [px, py] = path[i - 1];
        let a = js::atan2(y - py, x - px) + (if r.next() < 0.5 { -1.0 } else { 1.0 }) * o.spread * (0.4 + 0.6 * r.next());
        let l = o.len * (0.4 + 0.6 * r.next());
        out.push(bolt(r, x, y, x + js::cos(a) * l, y + js::sin(a) * l, o.jag, 3.0));
        k += 1.0;
    }
    out
}

/// A star: n points between radii r1 (tips) and r0 (inner corners). JS defaults: n 5, rot -PI/2.
pub fn star(cx: f64, cy: f64, r0: f64, r1: f64, n: f64, rot: f64) -> Vec<[f64; 2]> {
    let mut pts = Vec::new();
    let mut i = 0.0;
    while i < n * 2.0 {
        let a = rot + (i * std::f64::consts::PI) / n;
        let r = if i % 2.0 != 0.0 { r0 } else { r1 };
        pts.push([cx + js::cos(a) * r, cy + js::sin(a) * r]);
        i += 1.0;
    }
    pts
}

/// A regular polygon with n sides. JS defaults: n 6, rot 0.
pub fn ngon(cx: f64, cy: f64, r: f64, n: usize, rot: f64) -> Vec<[f64; 2]> {
    (0..n)
        .map(|i| {
            let i = i as f64;
            let nn = n as f64;
            [cx + js::cos(rot + (i * TAU) / nn) * r, cy + js::sin(rot + (i * TAU) / nn) * r]
        })
        .collect()
}

/// Positions of pos(t - i * dt) for i = 0..n-1: a moving thing's trail, newest first.
pub fn trail<T>(pos: impl Fn(f64) -> T, t: f64, n: usize, dt: f64) -> Vec<T> {
    (0..n).map(|i| pos(js::max(0.0, t - i as f64 * dt))).collect()
}
