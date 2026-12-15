// The orb (a glassy bubble that thickens towards its rim, a hot core, a double rim, a highlight arc and spot,
// motes orbiting in front and behind) is adapted from Sprite Fusion's open-source energy orb
// (https://www.spritefusion.com/pixel-art-vfx/energy), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::mote;
use pixelfx::core::bounds::{ellipse_reach, glow_reach, halo_reach, reach};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 2.4;
const Y0: f64 = -52.0;
// what reaches: the floor glow and the row of dots on it, the rings' sizes, the motes' orbits, the sparks' drift; the
// pixels of each light source that can sit within one block of the halo's cells: the orb, the rings' beads, the motes
const FLOOR_GLOW: f64 = 36.0;
const FLOOR_K: f64 = 0.26;
const FLOOR_HALF: f64 = 20.0;
const ORB_PX: f64 = 500.0;
const RINGS_PX: f64 = 60.0;
const MOTES_PX: f64 = 40.0;
const RING_R: [f64; 2] = [31.0, 27.0];
const MOTE_ORBIT: [f64; 2] = [5.0, 12.0];
const SPARK_OUT: [f64; 2] = [8.0, 18.0];
const SPARK_RISE: f64 = 10.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Arcane orb",
        desc: "A floating orb of smoky violet glass with a swirl turning round a white-hot heart, two tilted rings of light orbiting behind and in front.",
        tags: &["arcane", "orb", "sphere", "magic", "floating", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        // palette: PAL.arcane
        options: r##"{ "palette": ["#140a26", "#2b1252", "#481c88", "#6b2cc0", "#9a48ec", "#c684ff", "#ecc8ff", "#ffffff"], "radius": 17, "core": 1, "swirl": 2, "bob": 2, "orb_glow": 1, "ring_size": 1, "outer_beads": 3, "inner_beads": 2, "ring_spin": 1, "rings_glow": 1, "motes": 8, "sparks": 10, "motes_glow": 1, "seed": 6 }"##,
        controls: &[
            Control { key: "radius", label: "Orb radius", group: "Orb", help: "Size of the glass orb.", kind: ControlKind::Num { min: 9.0, max: 22.0, step: 0.5 } },
            Control { key: "core", label: "Core size", group: "Orb", help: "Size of the white-hot heart.", kind: ControlKind::Num { min: 0.4, max: 1.6, step: 0.05 } },
            Control { key: "swirl", label: "Swirl turns", group: "Orb", help: "How many times the swirl goes round per loop.", kind: ControlKind::Count { min: 0, max: 5 } },
            Control { key: "bob", label: "Bob height", group: "Orb", help: "How far the orb bobs up and down.", kind: ControlKind::Num { min: 0.0, max: 6.0, step: 0.5 } },
            Control::glow("orb_glow", "Orb"),
            Control { key: "ring_size", label: "Ring size", group: "Rings", help: "Radius of the two orbiting rings.", kind: ControlKind::Num { min: 0.6, max: 1.3, step: 0.05 } },
            Control { key: "outer_beads", label: "Outer ring beads", group: "Rings", help: "Beads of light running round the larger ring.", kind: ControlKind::Count { min: 0, max: 6 } },
            Control { key: "inner_beads", label: "Inner ring beads", group: "Rings", help: "Beads of light running round the smaller ring.", kind: ControlKind::Count { min: 0, max: 6 } },
            Control { key: "ring_spin", label: "Ring speed", group: "Rings", help: "How fast the beads run round (laps per loop, times the base speed).", kind: ControlKind::Count { min: 1, max: 3 } },
            Control::glow("rings_glow", "Rings"),
            Control { key: "motes", label: "Orbiting motes", group: "Motes", help: "Motes circling the orb.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "sparks", label: "Drifting sparks", group: "Motes", help: "Sparks drifting off the orb.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control::glow("motes_glow", "Motes"),
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

// two rings, each a circle tilted in depth (sy) and rolled in the picture (rot), beads running round it
struct Ring {
    r: f64,
    sy: f64,
    rot: f64,
    beads: usize,
    turn: f64,
    c: f64,
}
fn rings(o: &Opts) -> [Ring; 2] {
    let (k, spin) = (o.num("ring_size"), o.num("ring_spin"));
    [
        Ring { r: RING_R[0] * k, sy: 0.24, rot: 0.36, beads: o.num("outer_beads") as usize, turn: 2.0 * spin, c: 0.0 },
        Ring { r: RING_R[1] * k, sy: 0.3, rot: -0.55, beads: o.num("inner_beads") as usize, turn: -3.0 * spin, c: 1.0 },
    ]
}

struct Setup {
    ph: f64,
    cx: f64,
    cy: f64,
    rad: f64,
    core: f64,
    swirl: f64,
    motes: usize,
    sparks: usize,
    // the glow of the orb, the rings and the motes
    glow: [f64; 3],
}
fn setup(t: f64, o: &Opts) -> Setup {
    let ph = t / D;
    Setup {
        ph,
        cx: 0.0,
        cy: Y0 + js::sin(ph * TAU) * o.num("bob"),
        rad: o.num("radius"),
        core: o.num("core"),
        swirl: o.num("swirl"),
        motes: o.num("motes") as usize,
        sparks: o.num("sparks") as usize,
        glow: [o.num("orb_glow"), o.num("rings_glow"), o.num("motes_glow")],
    }
}

// one ring's points on the near (z > 0) or far side; beads brighter, with light
fn ring(p: &mut Painter, c: &[u32], s: &Setup, rg: &Ring, near: bool) {
    let (ph, cx, cy) = (s.ph, s.cx, s.cy);
    let rot = rg.rot + 0.12 * js::sin(ph * TAU + rg.c);
    let cr = js::cos(rot);
    let sr = js::sin(rot);
    let n = (rg.r * TAU * 1.5).ceil();
    let pos = |g: f64| {
        let lx = js::cos(g) * rg.r;
        let ly = js::sin(g) * rg.r * rg.sy;
        [cx + lx * cr - ly * sr, cy + lx * sr + ly * cr]
    };
    // the ring itself throws no light; its beads do
    p.glowing(0.0, |p| {
    let mut j = 0.0;
    while j < n {
        let g = (j / n) * TAU;
        let z = js::sin(g);
        if (z > 0.0) == near {
            let [x, y] = pos(g);
            p.dot(x, y, if near { c[5] } else { c[4] }, if near { 0.7 } else { 0.4 });
        }
        j += 1.0;
    }
    });
    for b in 0..rg.beads {
        let g = ph * TAU * rg.turn + (b as f64 * TAU) / rg.beads as f64;
        for k in 0..7 {
            let kf = k as f64;
            // a bead and its trail along the ring
            let gg = g - js::sign(rg.turn) * kf * 0.07;
            let z = js::sin(gg);
            if (z > 0.0) != near {
                continue;
            }
            let [x, y] = pos(gg);
            p.dot(x, y, if k == 0 { WHITE } else if k < 3 { c[6] } else { c[5] }, if k < 4 { 1.0 } else { 1.0 - (kf - 3.0) / 4.0 });
        }
    }
}

// the orb itself: smoky glass, the swirl, the heart, the rim, the highlights
fn orb(p: &mut Painter, c: &[u32], s: &Setup) {
    let (ph, cx, cy, rad) = (s.ph, s.cx, s.cy, s.rad);
    // the glass: translucent, thicker towards the rim
    let (c1, c2) = (c[1], c[2]);
    p.glowing(0.0, |p| p.disc(cx, cy, rad, |d: f64, _: f64| if d > 0.82 { c2 } else { c1 }, |d: f64, _: f64| 0.32 + 0.5 * d * d));
    p.glowing(s.glow[0], |p| {
        // the swirl: two bright arms with a lilac edge, and two faint ones between, turning twice a loop
        for (s0, main) in [(0.0, true), (PI, true), (PI / 2.0, false), ((3.0 * PI) / 2.0, false)] {
            let mut u = 0.08;
            while u <= 0.85 {
                let a = ph * TAU * s.swirl + s0 + u * 3.4;
                let r = u * rad * 0.92;
                let x = cx + js::cos(a) * r;
                let y = cy + js::sin(a) * r;
                let fade = if u < 0.6 { 1.0 } else { 1.0 - (u - 0.6) / 0.25 };
                if !main {
                    p.dot(x, y, c[4], fade * 0.8);
                } else {
                    // the arm's lit edge trails just behind it
                    let b = a - 0.16;
                    let xb = cx + js::cos(b) * r;
                    let yb = cy + js::sin(b) * r;
                    p.dot(xb, yb, if u < 0.4 { c[6] } else { c[5] }, fade);
                    p.dot(x, y, if u < 0.3 { WHITE } else if u < 0.55 { c[6] } else { c[5] }, fade);
                }
                u += 0.012;
            }
        }
        // the heart
        let pulse = 0.85 + 0.15 * js::sin(ph * TAU * 3.0);
        p.circle(cx, cy, (3.6 * pulse + 1.0) * s.core, c[5], 1.0);
        p.circle(cx, cy, 2.8 * pulse * s.core, c[6], 1.0);
        p.circle(cx, cy, 1.7 * pulse * s.core, WHITE, 1.0);
        // the rim: a bright line just inside a dark one, a highlight arc and spot top left, a glint bottom right
        p.ring(cx, cy, rad + 0.4, 1.0, c[5], 1.0);
        p.glowing(0.0, |p| p.ring(cx, cy, rad + 1.3, 1.0, c[2], 0.8));
        let mut a = 3.5;
        while a < 4.7 {
            p.dot(cx + js::cos(a) * (rad - 2.4), cy + js::sin(a) * (rad - 2.4), if a > 3.85 && a < 4.35 { WHITE } else { c[6] }, 1.0);
            a += 0.03;
        }
        p.circle(cx - rad * 0.42, cy - rad * 0.5, 1.3, WHITE, 1.0);
        p.dot(cx + rad * 0.52, cy + rad * 0.55, c[6], 1.0);
        sparkle(p, cx - rad * 0.42, cy - rad * 0.5, 1.5 + js::max(0.0, js::sin(ph * TAU * 2.0)) * 2.0, c[6], c[5], 0.0);
    });
}

// motes orbiting on tilted paths, and sparks drifting off the orb
fn motes(p: &mut Painter, c: &[u32], s: &Setup, sd: f64, near: bool) {
    let (ph, cx, cy, rad) = (s.ph, s.cx, s.cy, s.rad);
    p.glowing(if near { s.glow[2] } else { 0.0 }, |p| {
    for i in 0..s.motes {
        let fi = i as f64;
        let a = ((fi * 2.4 + sd) % TAU) + ph * TAU * (if i % 2 != 0 { 1.0 } else { -1.0 }) * (1.0 + (i % 3) as f64);
        let rr = rad + MOTE_ORBIT[0] + ((fi * 0.37) % 1.0) * MOTE_ORBIT[1];
        let tilt = (((fi * 0.71) % 1.0) - 0.5) * 1.4;
        let x0 = js::cos(a) * rr;
        let z = js::sin(a);
        if (z > 0.0) != near {
            continue;
        }
        let x = cx + x0 * js::cos(tilt);
        let y = cy + x0 * js::sin(tilt) + z * rr * 0.28;
        let dir = if i % 2 != 0 { 1.0 } else { -1.0 };
        if near {
            p.dot(x, y, WHITE, 1.0);
            p.dot(x - dir, y, c[6], 1.0);
            p.dot(x - 2.0 * dir, y, c[4], 0.6);
        } else {
            p.dot(x, y, c[5], 1.0);
            p.dot(x - dir, y, c[4], 0.6);
        }
    }
    });
    if !near {
        return;
    }
    p.glowing(s.glow[2], |p| cycle(ph * D, D, s.sparks, sd * 3.0 + 1.0, |g: &Rng| g.range(0.6, 1.0), |age, life, r, _| {
        let a = r.range(0.0, TAU);
        let q = age / life;
        let d = rad + 1.0 + q * r.range(SPARK_OUT[0], SPARK_OUT[1]);
        let x = cx + js::cos(a) * d;
        let y = cy + js::sin(a) * d - q * SPARK_RISE;
        mote(p, x, y, js::cos(a) * 25.0, js::sin(a) * 25.0 - 12.0, if r.chance(0.5) { c[6] } else { c[5] }, 0.6, 1.0 - q);
    }));
}

// the orb bobs between `Y0 - bob` and `Y0 + bob`; round it, at both ends, go its glow, rim and heart, the rings
// (an ellipse that rolls by up to 0.12 more than its tilt), the motes' orbits and the sparks (up to `SPARK_RISE`
// higher); the floor glow gets stronger as it bobs down, and has no source drawn there: it stays a glow, at the orb's
// strength
fn extent(o: &Opts) -> Extent {
    let (bob, rad) = (o.num("bob"), o.num("radius"));
    let mut e = ellipse_reach(0.0, 0.0, FLOOR_HALF, 0.0).union(glow_reach(0.0, -1.0, FLOOR_GLOW, (FLOOR_K + 0.02 * bob) * o.num("orb_glow")));
    for cy in [Y0 - bob, Y0 + bob] {
        let orb = reach(0.0, cy, rad + 1.3);
        let mut ring_src = Extent::ZERO;
        for rg in rings(o) {
            let roll = js::min(rg.rot.abs() + 0.12, PI / 2.0);
            ring_src = ring_src.union(ellipse_reach(0.0, cy, rg.r, rg.r * js::hypot(js::sin(roll), rg.sy)));
        }
        let mut motes = Extent::ZERO;
        if o.num("motes") > 0.0 {
            motes = reach(0.0, cy, rad + MOTE_ORBIT[0] + MOTE_ORBIT[1] + 2.0);
        }
        if o.num("sparks") > 0.0 {
            let far = rad + 1.0 + SPARK_OUT[1] + 4.0;
            motes = motes.union(reach(0.0, cy, far)).union(reach(0.0, cy - SPARK_RISE, far));
        }
        e = e.union(orb).union(ring_src).union(motes);
        e = e.union(halo_reach(orb, ORB_PX, o.num("orb_glow"))).union(halo_reach(ring_src, RINGS_PX, o.num("rings_glow"))).union(halo_reach(motes, MOTES_PX, o.num("motes_glow")));
    }
    e
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let s = setup(t, o);
    let lift = (s.cy - Y0) / 2.0;
    // the light it throws on the floor, stronger as it bobs down
    p.glow(0.0, -1.0, FLOOR_GLOW, c[4], (FLOOR_K - 0.04 * lift) * s.glow[0]);
    for x in -(FLOOR_HALF as i32)..=(FLOOR_HALF as i32) {
        let x = x as f64;
        let u = (x + 0.5).abs() / FLOOR_HALF;
        p.dot(x, 0.0, if u < 0.3 { c[6] } else { c[5] }, (1.1 - u) * (0.9 - 0.15 * lift));
    }
    p.glowing(s.glow[1], |p| {
        for rg in &rings(o) {
            ring(p, &c, &s, rg, false);
        }
    });
    motes(p, &c, &s, o.num("seed"), false);
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let s = setup(t, o);
    orb(p, &c, &s);
    p.glowing(s.glow[1], |p| {
        for rg in &rings(o) {
            ring(p, &c, &s, rg, true);
        }
    });
    motes(p, &c, &s, o.num("seed"), true);
}
