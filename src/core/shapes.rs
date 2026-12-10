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

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: [f64; 2], b: [f64; 2]) -> bool {
        (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9
    }
    fn len(a: [f64; 2], b: [f64; 2]) -> f64 {
        js::hypot(a[0] - b[0], a[1] - b[1])
    }

    #[test]
    fn a_bolt_runs_from_its_start_to_its_end_in_two_to_the_depth_segments() {
        let path = bolt(&Rng::new(3.0), 2.0, 3.0, 40.0, -10.0, 0.22, 5.0);
        assert_eq!(path.len(), 33);
        assert_eq!((path[0], path[32]), ([2.0, 3.0], [40.0, -10.0]));
    }

    #[test]
    fn a_bolt_without_jag_is_the_straight_line_in_even_steps() {
        let path = bolt(&Rng::new(3.0), 0.0, 0.0, 32.0, -16.0, 0.0, 5.0);
        for (i, &p) in path.iter().enumerate() {
            assert!(close(p, [i as f64, -(i as f64) / 2.0]), "point {i}: {p:?}");
        }
    }

    #[test]
    fn a_bolt_is_the_same_for_the_same_seed_and_jagged_for_another() {
        let b = |seed| bolt(&Rng::new(seed), 0.0, 0.0, 30.0, 0.0, 0.22, 5.0);
        assert_eq!(b(4.0), b(4.0));
        assert_ne!(b(4.0), b(5.0));
        assert!(b(4.0).iter().any(|p| p[1].abs() > 0.5), "a jagged bolt leaves the straight line");
    }

    #[test]
    fn forks_branch_off_the_bolt_path_with_the_requested_count_and_reach() {
        let r = Rng::new(7.0);
        let main = bolt(&r, 0.0, 0.0, 60.0, 0.0, 0.22, 5.0);
        let o = ForkOpts { count: 4.0, len: 20.0, jag: 0.0, spread: 0.9 };
        let f = forks(&r, &main, o);
        assert_eq!(f.len(), 4);
        for branch in &f {
            assert!(main[1..main.len() - 1].contains(&branch[0]), "a fork starts on a vertex of the bolt: {:?}", branch[0]);
            // jag 0: a straight branch of 0.4..1 times len
            let l = len(branch[0], *branch.last().unwrap());
            assert!((0.4 * 20.0 - 1e-9..=20.0 + 1e-9).contains(&l), "reach {l}");
        }
    }

    #[test]
    fn a_star_alternates_tip_and_inner_radius_starting_with_a_tip_at_the_given_rotation() {
        let s = star(10.0, 20.0, 3.0, 8.0, 5.0, 0.0);
        assert_eq!(s.len(), 10);
        assert!(close(s[0], [18.0, 20.0]));
        for (i, &p) in s.iter().enumerate() {
            assert!((len(p, [10.0, 20.0]) - if i % 2 == 0 { 8.0 } else { 3.0 }).abs() < 1e-9, "point {i}");
        }
        // tips are 72 degrees apart
        assert!(close(s[2], [10.0 + 8.0 * (std::f64::consts::TAU / 5.0).cos(), 20.0 + 8.0 * (std::f64::consts::TAU / 5.0).sin()]));
    }

    #[test]
    fn an_ngon_has_n_corners_on_its_circle_starting_at_rot() {
        let sq = ngon(5.0, 5.0, 2.0, 4, 0.0);
        let want = [[7.0, 5.0], [5.0, 7.0], [3.0, 5.0], [5.0, 3.0]];
        assert_eq!(sq.len(), 4);
        for (p, w) in sq.iter().zip(want) {
            assert!(close(*p, w), "{p:?} vs {w:?}");
        }
        let turned = ngon(5.0, 5.0, 2.0, 4, std::f64::consts::FRAC_PI_2);
        assert!(close(turned[0], [5.0, 7.0]));
    }

    #[test]
    fn a_trail_lists_the_positions_newest_first_and_never_looks_before_t_zero() {
        let t = trail(|t| t, 0.25, 4, 0.1);
        assert_eq!(t.len(), 4);
        for (got, want) in t.iter().zip([0.25, 0.15, 0.05, 0.0]) {
            assert!((got - want).abs() < 1e-12, "{t:?}");
        }
    }
}
