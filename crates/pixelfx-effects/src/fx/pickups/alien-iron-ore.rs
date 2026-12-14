use super::lib_::pool;
use pixelfx::core::bounds::{glow_radius, halo_reach, rect};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Alien iron ore",
        desc: "A top-down lump of dark iron ore cut with branching alien veins that breathe: glow swells, holds and ebbs, a pulse runs along them, a halo swells on the ground.",
        tags: &["pickups", "pickup", "ore", "alien", "iron", "rock", "veins", "glow", "topdown", "loop"],
        canvas: reach!(extent, fit: FIT),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "dark",
        options: r##"{
            "palette": ["#06201e", "#0b4a44", "#10806a", "#1cc48a", "#46f0b0", "#92ffd8", "#d4fff4", "#ffffff"],
            "rock": ["#0f0d16", "#1c1926", "#2b2635", "#423a49", "#5d5360", "#82767e"],
            "size": 1,
            "veins": 3,
            "breath": 0.8,
            "vein_glow": 1,
            "seed": 1
        }"##,
        controls: &[
            Control { key: "size", label: "Rock size", group: "Rock", help: "How big the lump of ore is.", kind: ControlKind::Num { min: 0.6, max: 1.4, step: 0.1 } },
            Control { key: "veins", label: "Veins", group: "Vein", help: "How many veins cross the rock.", kind: ControlKind::Count { min: 1, max: 6 } },
            Control { key: "breath", label: "Breath depth", group: "Vein", help: "How far the veins dim between breaths.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.1 } },
            Control { key: "palette", label: "Vein palette", group: "Vein", help: "Vein and glow colours, dark to bright.", kind: ControlKind::Palette },
            Control::glow("vein_glow", "Vein"),
            Control { key: "rock", label: "Rock palette", group: "Rock", help: "Rock colours, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const D: f64 = 2.4;
// the canvas is cut to this much of the reach
const FIT: [f64; 2] = [0.46, 0.44];
// the rock's half-width and half-height (before the vertices' wobble of up to HI), and how far the cells reach
const RX: f64 = 15.0;
const RY: f64 = 11.5;
const LO: f64 = 0.76;
const HI: f64 = 1.15;
const SIDES: usize = 11;
const SITES: usize = 6;
// the cell grid the rock is built on: half-width and half-height, for the biggest rock
const GW: i32 = 28;
const GH: i32 = 24;
// the halo on the ground: its reach past the rock (x, y) and strength; the shadow's offset; the pixels one block of
// the halo's cells holds of each vein
const VEIN_PX: f64 = 25.0;
const HALO: [f64; 3] = [12.0, 9.0, 0.2];
const HALO_BIG: [f64; 2] = [10.0, 0.06];
const SHADOW: [f64; 2] = [2.0, 3.0];
const MOTES: usize = 4;

// the rock and its halo at the biggest size, and the glows at their strongest
fn extent(o: &Opts) -> Extent {
    let s = o.num("size");
    let g = o.num("vein_glow");
    let hx = RX * HI * s + HALO[0] + 2.0;
    let hy = RY * HI * s + HALO[1] + 2.0;
    let big = glow_radius(HALO_BIG[0] + RX * s, HALO[2] * g);
    let x = js::max(hx, big);
    let y = js::max(hy, big);
    // the veins light the scene from inside the rock
    let rock = rect([-(RX * HI * s + 1.0), RX * HI * s + 1.0], [-(RY * HI * s + 1.0), RY * HI * s + 1.0]);
    // (the fit scales the reach, so the halo's growth is divided by it to come out whole)
    let h = halo_reach(rock, VEIN_PX * o.num("veins"), g);
    let halo = Extent::new(rock.l + (h.l - rock.l) / FIT[0], rock.t + (h.t - rock.t) / FIT[1], rock.r + (h.r - rock.r) / FIT[0], rock.b + (h.b - rock.b) / FIT[1]);
    rect([-x, x], [-y, y]).grow(SHADOW[0] + SHADOW[1]).union(halo)
}

// how far the veins have breathed in at phase ph (0..1): up slowly, a short hold, down, a rest
fn breath(ph: f64) -> f64 {
    if ph < 0.06 {
        0.0
    } else if ph < 0.5 {
        smooth(0.0, 1.0, (ph - 0.06) / 0.44)
    } else if ph < 0.6 {
        1.0
    } else if ph < 0.94 {
        1.0 - smooth(0.0, 1.0, (ph - 0.6) / 0.34)
    } else {
        0.0
    }
}

#[derive(Clone, Copy)]
struct Vein {
    // how far along its vein (0 root to 1 tip), its weight (the thick second pixel of a trunk is dimmer), the vein's own
    // phase offset for the pulse running along it
    u: f64,
    w: f64,
    off: f64,
}

struct Rock {
    mask: Vec<bool>,
    // 0 outside, else the rock ramp index, with the veins and the mote spots kept apart
    tone: Vec<u8>,
    vein: Vec<Option<Vein>>,
    cells: Vec<(i32, i32)>,
}

impl Rock {
    fn at(i: i32, j: i32) -> Option<usize> {
        if !(-GW..GW).contains(&i) || !(-GH..GH).contains(&j) {
            None
        } else {
            Some(((j + GH) * (2 * GW) + (i + GW)) as usize)
        }
    }
    fn inside(&self, i: i32, j: i32) -> bool {
        Rock::at(i, j).map(|k| self.mask[k]).unwrap_or(false)
    }
    // inside and not on the rim
    fn deep(&self, i: i32, j: i32) -> bool {
        self.inside(i, j) && self.inside(i - 1, j) && self.inside(i + 1, j) && self.inside(i, j - 1) && self.inside(i, j + 1)
    }
}

// the polygon of the rock: SIDES corners, each pulled in or out
fn outline(r: &Rng, s: f64) -> Vec<[f64; 2]> {
    let phase = r.range(0.0, TAU);
    (0..SIDES)
        .map(|k| {
            let a = phase + (k as f64 + r.range(-0.3, 0.3)) / SIDES as f64 * TAU;
            let f = if k % 2 == 0 { r.range(0.98, HI) } else { r.range(LO, 0.9) };
            [js::cos(a) * RX * f * s, js::sin(a) * RY * f * s]
        })
        .collect()
}

fn in_poly(poly: &[[f64; 2]], x: f64, y: f64) -> bool {
    let mut c = false;
    let n = poly.len();
    let mut j = n - 1;
    for i in 0..n {
        let (a, b) = (poly[i], poly[j]);
        if (a[1] > y) != (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0] {
            c = !c;
        }
        j = i;
    }
    c
}

// 1 px steps along a path through `pts`, calling f(i, j, u) for every cell it passes (u: 0 at the start, 1 at the end)
fn walk(pts: &[[f64; 2]], mut f: impl FnMut(i32, i32, f64)) {
    let mut len = 0.0;
    for k in 1..pts.len() {
        len += js::hypot(pts[k][0] - pts[k - 1][0], pts[k][1] - pts[k - 1][1]);
    }
    let mut run = 0.0;
    for k in 1..pts.len() {
        let (a, b) = (pts[k - 1], pts[k]);
        let l = js::hypot(b[0] - a[0], b[1] - a[1]);
        let n = js::max(1.0, (l * 2.0).ceil());
        let mut m = 0.0;
        while m < n {
            let q = m / n;
            f((lerp(a[0], b[0], q)).floor() as i32, (lerp(a[1], b[1], q)).floor() as i32, (run + l * q) / js::max(len, 0.001));
            m += 1.0;
        }
        run += l;
    }
}

// a path from `a` to `b` in `n` stretches, each corner knocked about by up to `wob`
fn wander(r: &Rng, a: [f64; 2], b: [f64; 2], n: usize, wob: f64) -> Vec<[f64; 2]> {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l = js::max(js::hypot(dx, dy), 0.001);
    let (nx, ny) = (-dy / l, dx / l);
    (0..=n)
        .map(|k| {
            let q = k as f64 / n as f64;
            let w = if k == 0 || k == n { 0.0 } else { r.range(-wob, wob) };
            [a[0] + dx * q + nx * w, a[1] + dy * q + ny * w]
        })
        .collect()
}

fn build(o: &Opts) -> Rock {
    let s = o.num("size");
    let r = Rng::new(o.num("seed"));
    let poly = outline(&r, s);
    // chunky bits: knobs standing out of the outline, bites taken out of it (centre x, y, radius)
    let lump = |r: &Rng, d: f64, rad: f64| {
        let a = r.range(0.0, TAU);
        [js::cos(a) * RX * d * s, js::sin(a) * RY * d * s, rad * s]
    };
    let knobs: Vec<[f64; 3]> = (0..2).map(|_| lump(&r, 0.8, r.range(2.8, 3.6))).collect();
    let bites: Vec<[f64; 3]> = (0..2).map(|_| lump(&r, 1.0, r.range(2.0, 2.6))).collect();
    let (w, h) = ((2 * GW) as usize, (2 * GH) as usize);
    let mut rock = Rock { mask: vec![false; w * h], tone: vec![0; w * h], vein: vec![None; w * h], cells: Vec::new() };
    for j in -GH..GH {
        for i in -GW..GW {
            let k = Rock::at(i, j).unwrap();
            let (x, y) = (i as f64 + 0.5, j as f64 + 0.5);
            rock.mask[k] = in_poly(&poly, x, y) || knobs.iter().any(|q| (x - q[0]).powi(2) + (y - q[1]).powi(2) < q[2] * q[2]);
        }
    }
    for j in -GH..GH {
        for i in -GW..GW {
            let k = Rock::at(i, j).unwrap();
            let (x, y) = (i as f64 + 0.5, j as f64 + 0.5);
            if rock.mask[k] && bites.iter().any(|q| (x - q[0]).powi(2) + (y - q[1]).powi(2) < q[2] * q[2]) {
                rock.mask[k] = false;
            }
        }
    }
    // facets: the nearest site gives a cell its lean to the light (hard steps), a slow slope from the top left under it
    let sites: Vec<[f64; 3]> = (0..SITES)
        .map(|_| {
            let a = r.range(0.0, TAU);
            let d = (r.next()).sqrt();
            [js::cos(a) * RX * 0.85 * d * s, js::sin(a) * RY * 0.85 * d * s, [0.05, 0.5, 0.95][r.pick_index(3)]]
        })
        .collect();
    for j in -GH..GH {
        for i in -GW..GW {
            let k = Rock::at(i, j).unwrap();
            if !rock.mask[k] {
                continue;
            }
            let (x, y) = (i as f64 + 0.5, j as f64 + 0.5);
            let mut best = f64::INFINITY;
            let mut lean = 0.5;
            for q in &sites {
                // sites are squashed the way the rock is, so the facets lie across its short side too
                let d = (x - q[0]) * (x - q[0]) + (y - q[1]) * (y - q[1]) * 1.6;
                if d < best {
                    best = d;
                    lean = q[2];
                }
            }
            let slope = clamp01(0.5 - (x / (RX * s)) * 0.32 - (y / (RY * s)) * 0.42);
            let v = clamp01((lean * 0.45 + slope * 0.55 - 0.42) * 1.7 + 0.5);
            rock.tone[k] = (1.0 + (v * 4.0).floor().min(3.0)) as u8;
        }
    }
    // the lit edge up and left, the dark step down and right, the dark rim all round
    let before = rock.tone.clone();
    for j in -GH..GH {
        for i in -GW..GW {
            let k = Rock::at(i, j).unwrap();
            if !rock.mask[k] {
                continue;
            }
            let t = before[k] as i32;
            let out = |a: i32, b: i32| !rock.inside(i + a, j + b);
            let nt = if out(1, 0) || out(0, 1) {
                0
            } else if out(-1, 0) || out(0, -1) {
                1
            } else if out(-2, 0) || out(0, -2) || out(-1, -1) {
                js::min(t as f64 + 1.0, 5.0) as i32
            } else if out(2, 0) || out(0, 2) || out(1, 1) {
                js::max(t as f64 - 2.0, 1.0) as i32
            } else {
                t
            };
            rock.tone[k] = nt as u8;
        }
    }
    // pits and cracks: dark marks, a lit chip up and left of each pit
    for _ in 0..4 {
        let a = r.range(0.0, TAU);
        let d = (r.range(0.1, 0.8)).sqrt();
        let (i, j) = ((js::cos(a) * RX * 0.8 * d * s).floor() as i32, (js::sin(a) * RY * 0.8 * d * s).floor() as i32);
        if rock.deep(i - 1, j - 1) && rock.deep(i, j) && rock.deep(i + 1, j + 1) {
            let k = Rock::at(i, j).unwrap();
            rock.tone[k] = 0;
            let up = Rock::at(i - 1, j - 1).unwrap();
            rock.tone[up] = js::min(rock.tone[up] as f64 + 1.0, 5.0) as u8;
        }
    }
    for _ in 0..2 {
        let a = r.range(0.0, TAU);
        let d = r.range(0.2, 0.7);
        let (x, y) = (js::cos(a) * RX * d * s, js::sin(a) * RY * d * s);
        let b = r.range(0.0, TAU);
        let l = r.range(4.0, 7.0) * s;
        let pts = wander(&r, [x, y], [x + js::cos(b) * l, y + js::sin(b) * l], 3, 1.2);
        walk(&pts, |i, j, _| {
            if rock.deep(i, j) && rock.deep(i + 1, j + 1) {
                let k = Rock::at(i, j).unwrap();
                rock.tone[k] = 0;
            }
        });
    }
    // veins: seams running across the rock side by side, each a trunk with a couple of branches off it
    let n = js::round(o.num("veins")) as usize;
    let tilt = r.range(-0.5, 0.5);
    for v in 0..n {
        let off = v as f64 / js::max(n as f64, 1.0) + r.range(0.0, 0.2);
        let lane = ((v as f64 + 0.5) / n as f64 * 2.0 - 1.0) * 0.62 + r.range(-0.08, 0.08);
        let a = tilt + r.range(-0.3, 0.3) + if v % 2 == 0 { 0.0 } else { 0.25 };
        let (ca, sa) = (js::cos(a), js::sin(a));
        let e0 = r.range(0.9, 1.05);
        let e1 = r.range(0.7, 0.95);
        // along the seam and across it, in rock units, turned by a
        let put = |al: f64, ac: f64| [(ca * al * RX - sa * ac * RY) * s, (sa * al * RX + ca * ac * RY) * s];
        let start = put(-e0, lane);
        let end = put(e1, lane + r.range(-0.2, 0.2));
        let trunk = wander(&r, start, end, 5, 2.2 * s);
        let mut paths: Vec<(Vec<[f64; 2]>, bool)> = vec![(trunk.clone(), v == n / 2)];
        for _ in 0..2 {
            let k = r.range(1.0, trunk.len() as f64 - 1.5);
            let i = k.floor() as usize;
            let q = k - i as f64;
            let from = [lerp(trunk[i][0], trunk[i + 1][0], q), lerp(trunk[i][1], trunk[i + 1][1], q)];
            let dir = js::atan2(end[1] - start[1], end[0] - start[0]) + r.sign() * r.range(0.5, 1.0);
            let l = r.range(5.0, 9.0) * s;
            let to = [from[0] + js::cos(dir) * l, from[1] + js::sin(dir) * l * 0.8];
            paths.push((wander(&r, from, to, 3, 1.2 * s), false));
        }
        for (pts, thick) in &paths {
            walk(pts, |i, j, u| {
                if !rock.deep(i, j) {
                    return;
                }
                let k = Rock::at(i, j).unwrap();
                rock.vein[k] = Some(Vein { u, w: 1.0, off });
                if *thick && u > 0.25 && u < 0.6 {
                    // the second pixel beside it
                    let next = if (i + j) % 2 == 0 { (i + 1, j) } else { (i, j + 1) };
                    if rock.deep(next.0, next.1) {
                        let k2 = Rock::at(next.0, next.1).unwrap();
                        if rock.vein[k2].is_none() {
                            rock.vein[k2] = Some(Vein { u, w: 0.8, off });
                        }
                    }
                }
            });
        }
    }
    // the groove the veins sit in: dark where the rock above and left of them shades them
    for j in -GH..GH {
        for i in -GW..GW {
            let k = Rock::at(i, j).unwrap();
            if rock.vein[k].is_some() || !rock.deep(i, j) {
                continue;
            }
            let v = |a: i32, b: i32| Rock::at(i + a, j + b).map(|q| rock.vein[q].is_some()).unwrap_or(false);
            if v(1, 0) || v(0, 1) {
                rock.tone[k] = 0;
            }
        }
    }
    for j in -GH..GH {
        for i in -GW..GW {
            if rock.vein[Rock::at(i, j).unwrap()].is_some() {
                rock.cells.push((i, j));
            }
        }
    }
    rock
}

const PI_: f64 = TAU / 2.0;

pub fn draw_back(p: &mut Painter, _t: f64, o: &Opts) {
    let s = o.num("size");
    // a soft shadow down and right of the rock: the ground it presses on
    let ink = hex("#07050c");
    let (cx, cy, rx, ry) = (SHADOW[0] * s, SHADOW[1] * s + 1.0, RX * 1.02 * s, RY * 0.98 * s);
    p.each(cx - rx, cy - ry, cx + rx, cy + ry, |p, x, y, _, _| {
        let d = ((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2);
        if d < 1.0 {
            p.blend(x, y, ink, 0.55 * (1.0 - d * d));
        }
    });
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let ph = t / D;
    let c = fit(&o.ramp("palette"), 8);
    let rc = fit(&o.ramp("rock"), 6);
    let (s, g, depth) = (o.num("size"), o.num("vein_glow"), o.num("breath"));
    let b = breath(ph);
    // how lit the veins are now: dim down to 1 - depth of full
    let lit = 1.0 - depth * (1.0 - b);
    let rock = build(o);
    for j in -GH..GH {
        for i in -GW..GW {
            let k = Rock::at(i, j).unwrap();
            if !rock.mask[k] || rock.vein[k].is_some() {
                continue;
            }
            p.px(i as f64 + 0.5, j as f64 + 0.5, rc[rock.tone[k] as usize]);
        }
    }
    // the veins light the scene, less as they dim between breaths
    p.glowing(g * (0.35 + 0.65 * lit), |p| {
        for j in -GH..GH {
            for i in -GW..GW {
                let k = Rock::at(i, j).unwrap();
                if !rock.mask[k] {
                    continue;
                }
                if let Some(v) = rock.vein[k] {
                    // a pulse of brightness running along the vein, once a loop
                    let pos = ((ph + v.off) % 1.0) * 1.5 - 0.25;
                    let pulse = clamp01(1.0 - (v.u - pos).abs() / 0.16);
                    p.px(i as f64 + 0.5, j as f64 + 0.5, c[(1.0 + (lit * v.w * 4.999).floor() + (pulse * 2.99).floor()).min(7.0) as usize]);
                }
            }
        }
    });
    // the halo on the ground has no drawn source: the veins' glow scales it, swelling with the breath
    let hb = 0.2 + 0.8 * lit;
    p.glow(0.0, 0.0, HALO_BIG[0] + RX * s, c[3], HALO[2] * 0.9 * g * hb);
    pool(p, 0.0, 1.0, RX * HI * s + HALO[0] * hb, RY * HI * s + HALO[1] * hb, c[2], HALO[2] * 1.5 * g * hb);
    // a few motes lifting off the veins as they breathe in
    if !rock.cells.is_empty() {
        let r = Rng::new(o.num("seed") + 17.0);
        p.glowing(1.0, |p| for m in 0..MOTES {
            let (i, j) = rock.cells[(r.range(0.0, rock.cells.len() as f64)).floor() as usize % rock.cells.len()];
            let at = ((ph + m as f64 / MOTES as f64 + r.range(0.0, 0.2)) % 1.0) / 0.22;
            if at < 1.0 && b > 0.35 {
                let tw = js::sin(at * PI_);
                let (x, y) = (i as f64 + 0.5, j as f64 + 0.5 - at * 3.0);
                if tw > 0.3 {
                    p.glowing(g * tw, |p| p.px(x, y, c[if tw > 0.8 { 7 } else { 5 }]));
                }
            }
        });
    }
}
