// A floating pickup that bobs, glints, glows and has motes circling in front and behind follows the recipe
// in Sprite Fusion's open-source pickup gem (https://www.spritefusion.com/pixel-art-vfx/pickup),
// MIT License, Copyright (c) 2026 Hugo Duprez.

use super::lib_::sparkle_r;
use pixelfx::core::js;
use pixelfx::core::bounds::{glow_reach, halo_reach};
use pixelfx::core::*;

const D: f64 = 3.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Ice crystal",
        desc: "A floating ice crystal turning slowly in its own cold light: its facets brighten and darken as they turn, glints flash on them, frost motes circle it.",
        tags: &["ice", "crystal", "gem", "pickup", "float", "magic", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#151a3d", "#212f6b", "#2c58aa", "#3a8bd8", "#62c8f4", "#a6ecff", "#dcfbff", "#ffffff"], "height": 34, "size": 8, "bob": 2.5, "turns": 1, "motes": 16, "orbit": 1, "crystal_glow": 1, "motes_glow": 1, "seed": 21 }"##,
        controls: &[
            Control { key: "height", label: "Float height", group: "Crystal", help: "How high the crystal floats above the ground.", kind: ControlKind::Num { min: 20.0, max: 60.0, step: 1.0 } },
            Control { key: "size", label: "Crystal size", group: "Crystal", help: "Size of the crystal.", kind: ControlKind::Num { min: 5.0, max: 12.0, step: 0.5 } },
            Control { key: "bob", label: "Bob", group: "Crystal", help: "How far the crystal bobs up and down.", kind: ControlKind::Num { min: 0.0, max: 6.0, step: 0.25 } },
            Control { key: "turns", label: "Turns per loop", group: "Crystal", help: "Sixth-turns the crystal makes in one loop (0 holds it still).", kind: ControlKind::Count { min: 0, max: 3 } },
            Control::glow("crystal_glow", "Crystal"),
            Control { key: "motes", label: "Frost motes", group: "Motes", help: "Frost motes circling the crystal.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "orbit", label: "Orbit width", group: "Motes", help: "How wide the motes circle.", kind: ControlKind::Num { min: 0.6, max: 1.4, step: 0.05 } },
            Control::glow("motes_glow", "Motes"),
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const TIP: f64 = 0.28;
// the crystal: its apex `TOP` and foot `FOOT` above and below the middle, its rings `RING` (of the size) off it, the
// rim `RIM` out; a face glints with an arm of up to `GLINT`'s `(least, spec from, per spec)` and the top glint's arm
const TOP: f64 = 2.2;
const FOOT: f64 = 1.7;
const RING: f64 = 0.45;
const RIM: f64 = 1.2;
const GLINT: (f64, f64, f64) = (2.0, 0.96, 150.0);
const TOP_ARM: f64 = 5.0;
// the floor shadow's half width at size 8 (and its growth with `bob`) and the glow the crystal throws on the floor
const SHADOW_X: f64 = 11.0;
const SHADOW_BOB: f64 = 12.0;
const FLOOR_GLOW: f64 = 24.0;
// the pixels of each light source that can sit within one block of the halo's cells: the crystal, a few motes' crosses
const CRYSTAL_PX: f64 = 250.0;
const MOTES_PX: f64 = 25.0;
// motes: orbit radius, start height, rise, life, turn, how flat the orbit looks
const MOTE_R: [f64; 2] = [14.0, 22.0];
const MOTE_Y: [f64; 2] = [-14.0, 12.0];
const MOTE_RISE: [f64; 2] = [3.0, 7.0];
const MOTE_LIFE: [f64; 2] = [1.6, 2.6];
const MOTE_TURN: [f64; 2] = [1.6, 2.6];
const MOTE_FLAT: f64 = 0.3;

// the crystal and its glints and rim as it bobs, the light it throws, the shadow and the motes round it; height,
// size, bob and the orbit move them
fn extent(o: &Opts) -> Extent {
    let (h, r, bob, orbit) = (o.num("height"), o.num("size"), o.num("bob"), o.num("orbit"));
    let (up, down) = (-h - bob, -h + bob);
    let (ct, st) = (js::cos(TIP), js::sin(TIP));
    let top = js::max(TOP * ct, RING * ct + st) * r + RIM + 1.0;
    let foot = js::max(FOOT * ct, RING * ct + st) * r + RIM + 1.0;
    let arm = js::round(GLINT.0 + (1.0 - GLINT.1) * GLINT.2);
    let crystal = Extent::new(r + RIM + 1.0, top - up, r + RIM + 1.0, down + foot).grow(sparkle_r(arm));
    let g = o.num("crystal_glow");
    let rx = SHADOW_X * (1.0 + bob / SHADOW_BOB) * (r / 8.0);
    let mut e = crystal.union(Extent::new(rx + 1.0, 0.0, rx + 1.0, 2.0)).union(glow_reach(0.0, -1.0, FLOOR_GLOW, 0.25 * g));
    let mr = MOTE_R[1] * orbit;
    let motes = Extent::new(mr, -up - MOTE_Y[0] + MOTE_RISE[1] * MOTE_LIFE[1] + MOTE_FLAT * mr, mr, down + MOTE_Y[1] + MOTE_FLAT * mr).grow(2.0);
    e = e.union(motes);
    e = e.union(halo_reach(crystal, CRYSTAL_PX, g));
    e.union(halo_reach(motes, MOTES_PX, o.num("motes_glow")))
}

fn norm([x, y, z]: [f64; 3]) -> [f64; 3] {
    let h = js::hypot_n(&[x, y, z]);
    let l = if h != 0.0 && !h.is_nan() { h } else { 1.0 };
    [x / l, y / l, z / l]
}

struct Face {
    pts: Vec<[f64; 2]>,
    lit: f64,
    spec: f64,
    cx: f64,
    cy: f64,
}

fn crystal_faces(th: f64, r: f64) -> Vec<Face> {
    let light = norm([-0.55, -0.75, -0.45]);
    let ct = js::cos(TIP);
    let st = js::sin(TIP);
    let pp = |x: f64, y: f64, z: f64| [x, y * ct - z * st, y * st + z * ct];
    let ring = |y: f64| -> Vec<[f64; 3]> { (0..6).map(|k| pp(js::cos(th + (k as f64 * TAU) / 6.0) * r, y, js::sin(th + (k as f64 * TAU) / 6.0) * r)).collect() };
    let top = ring(-r * RING);
    let bot = ring(r * RING);
    let a = pp(0.0, -r * TOP, 0.0);
    let z = pp(0.0, r * FOOT, 0.0);
    let mut faces: Vec<Vec<[f64; 3]>> = Vec::new();
    for k in 0..6 {
        let j = (k + 1) % 6;
        faces.push(vec![a, top[j], top[k]]);
        faces.push(vec![top[k], top[j], bot[j], bot[k]]);
        faces.push(vec![bot[k], bot[j], z]);
    }
    let mut out = Vec::new();
    for f in &faces {
        let (a, b, c) = (f[0], f[1], f[2]);
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let mut n = norm([u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]);
        let fl = f.len() as f64;
        let cx = f.iter().fold(0.0, |s, q| s + q[0]) / fl;
        let cy = f.iter().fold(0.0, |s, q| s + q[1]) / fl;
        let cz = f.iter().fold(0.0, |s, q| s + q[2]) / fl;
        if n[0] * cx + n[1] * cy + n[2] * cz < 0.0 {
            n = [-n[0], -n[1], -n[2]];
        }
        if n[2] >= -0.02 {
            continue;
        }
        let lit = js::max(0.0, n[0] * light[0] + n[1] * light[1] + n[2] * light[2]);
        let h = norm([light[0], light[1], light[2] - 1.0]);
        let spec = js::max(0.0, n[0] * h[0] + n[1] * h[1] + n[2] * h[2]);
        out.push(Face { pts: f.iter().map(|q| [q[0], q[1]]).collect(), lit, spec, cx, cy });
    }
    out
}

fn hull_of(pts: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut pp = pts.to_vec();
    pp.sort_by(|a, b| {
        let d = a[0] - b[0];
        let d = if d != 0.0 { d } else { a[1] - b[1] };
        d.partial_cmp(&0.0).unwrap()
    });
    let cross = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    let mut lo: Vec<[f64; 2]> = Vec::new();
    let mut hi: Vec<[f64; 2]> = Vec::new();
    for &q in &pp {
        while lo.len() >= 2 && cross(lo[lo.len() - 2], lo[lo.len() - 1], q) <= 0.0 {
            lo.pop();
        }
        lo.push(q);
    }
    pp.reverse();
    for &q in &pp {
        while hi.len() >= 2 && cross(hi[hi.len() - 2], hi[hi.len() - 1], q) <= 0.0 {
            hi.pop();
        }
        hi.push(q);
    }
    lo.pop();
    hi.pop();
    lo.extend(hi);
    lo
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ph = t / D;
    let bob = js::sin(TAU * ph) * o.num("bob");
    let y = -o.num("height") + bob;
    let s = 1.0 - bob / SHADOW_BOB;
    let rx = SHADOW_X * s * (o.num("size") / 8.0);
    let mut x = (-rx).floor();
    while x <= rx {
        let f = 1.0 - js::pow(x / rx, 2.0);
        p.blend(x + 0.5, 0.0, c[0], 0.65 * f);
        if x.abs() < rx * 0.6 {
            p.blend(x + 0.5, 1.0, c[0], 0.4 * f);
        }
        x += 1.0;
    }
    // the light on the floor has no source drawn there: it stays a glow, at the crystal's strength
    p.glow(0.0, -1.0, FLOOR_GLOW, c[4], (0.2 + 0.05 * js::sin(TAU * ph * 2.0)) * o.num("crystal_glow"));
    motes(p, &c, t, o, y, false);
}

fn motes(p: &mut Painter, c: &[u32], t: f64, o: &Opts, y0: f64, front: bool) {
    let orbit = o.num("orbit");
    cycle(t, D, o.num("motes") as usize, o.num("seed"), |g: &Rng| g.range(MOTE_LIFE[0], MOTE_LIFE[1]), |age, life, r, i| {
        let th = r.range(0.0, TAU) + age * r.range(MOTE_TURN[0], MOTE_TURN[1]);
        let rr = r.range(MOTE_R[0], MOTE_R[1]) * orbit;
        let y = y0 + r.range(MOTE_Y[0], MOTE_Y[1]) - age * r.range(MOTE_RISE[0], MOTE_RISE[1]);
        let s = js::sin(th);
        let k = age / life;
        if (s >= 0.0) != front {
            return;
        }
        let x = js::cos(th) * rr;
        let yy = y + s * rr * MOTE_FLAT;
        let a = js::min(1.0, age / 0.2) * (if k > 0.75 { (1.0 - k) / 0.25 } else { 1.0 });
        if front {
            p.glowing(o.num("motes_glow"), |p| {
                p.dot(x, yy, if i % 4 == 0 { WHITE } else { c[6] }, a);
                if i % 4 == 0 {
                    for [dx, dy] in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]] {
                        p.dot(x + dx, yy + dy, c[5], a);
                    }
                }
            });
        } else {
            p.dot(x, yy, c[4], a * 0.9);
        }
    });
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ph = t / D;
    let bob = js::sin(TAU * ph) * o.num("bob");
    let y0 = -o.num("height") + bob;
    let r = o.num("size");
    let faces = crystal_faces((TAU / 6.0) * ph * o.num("turns"), r);
    let all: Vec<[f64; 2]> = faces.iter().flat_map(|f| f.pts.iter().copied()).collect();
    let hull = hull_of(&all);
    let (mut mx, mut my) = (0.0, 0.0);
    for &[x, y] in &hull {
        mx += x;
        my += y;
    }
    mx /= hull.len() as f64;
    my /= hull.len() as f64;
    let rimp: Vec<[f64; 2]> = hull
        .iter()
        .map(|&[x, y]| {
            let h = js::hypot(x - mx, y - my);
            let d = if h != 0.0 && !h.is_nan() { h } else { 1.0 };
            [x + ((x - mx) / d) * RIM, y + y0 + ((y - my) / d) * RIM]
        })
        .collect();
    // the rim is dark; the facets, their edges and the glints light what is round the crystal
    p.glowing(0.0, |p| p.poly(&rimp, c[1], 1.0));
    p.glowing(o.num("crystal_glow"), |p| {
        for f in &faces {
            let col = if f.spec > 0.985 { WHITE } else { c[clamp(js::round(1.0 + js::pow(f.lit, 1.4) * 6.6), 1.0, 7.0) as usize] };
            let pts: Vec<[f64; 2]> = f.pts.iter().map(|&[x, y]| [x, y + y0]).collect();
            p.poly(&pts, col, 1.0);
        }
        for f in &faces {
            for i in 0..f.pts.len() {
                let [x0, yy0] = f.pts[i];
                let [x1, yy1] = f.pts[(i + 1) % f.pts.len()];
                p.line(x0, yy0 + y0, x1, yy1 + y0, if f.lit > 0.6 { c[7] } else if f.lit > 0.3 { c[6] } else { c[4] }, 1.0);
            }
        }
        for f in &faces {
            if f.spec > 0.96 {
                sparkle(p, f.cx, f.cy + y0, js::round(GLINT.0 + (f.spec - GLINT.1) * GLINT.2), c[6], c[4], 0.0);
            }
        }
        let g = (ph * 2.0) % 1.0;
        if g < 0.12 {
            sparkle(p, 0.0, y0 - r * TOP * js::cos(TIP), js::round(TOP_ARM * js::sin((g / 0.12) * PI)), c[6], c[4], 0.0);
        }
    });
    motes(p, &c, t, o, y0, true);
}
