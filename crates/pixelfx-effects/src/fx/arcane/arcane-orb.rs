// The orb (a glassy bubble that thickens towards its rim, a hot core, a double rim, a highlight arc and spot,
// motes orbiting in front and behind) is adapted from Sprite Fusion's open-source energy orb
// (https://www.spritefusion.com/pixel-art-vfx/energy), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::mote;
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 2.4;
const RAD: f64 = 17.0;
const Y0: f64 = -52.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Arcane orb",
        desc: "A floating orb of smoky violet glass with a swirl turning round a white-hot heart, two tilted rings of light orbiting behind and in front.",
        tags: &["arcane", "orb", "sphere", "magic", "floating", "loop"],
        size: [136.0, 112.0],
        origin: [68.0, 104.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        // palette: PAL.arcane
        options: r##"{ "palette": ["#140a26", "#2b1252", "#481c88", "#6b2cc0", "#9a48ec", "#c684ff", "#ecc8ff", "#ffffff"], "seed": 6 }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Light],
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
const RINGS: [Ring; 2] = [Ring { r: 31.0, sy: 0.24, rot: 0.36, beads: 3, turn: 2.0, c: 0.0 }, Ring { r: 27.0, sy: 0.3, rot: -0.55, beads: 2, turn: -3.0, c: 1.0 }];

struct Setup {
    ph: f64,
    cx: f64,
    cy: f64,
}
fn setup(t: f64) -> Setup {
    let ph = t / D;
    Setup { ph, cx: 0.0, cy: Y0 + js::sin(ph * TAU) * 2.0 }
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
            if k == 0 {
                p.glow(x, y, if near { 7.0 } else { 5.0 }, c[6], if near { 0.5 } else { 0.25 });
            }
        }
    }
}

// the orb itself: smoky glass, the swirl, the heart, the rim, the highlights
fn orb(p: &mut Painter, c: &[u32], s: &Setup) {
    let (ph, cx, cy) = (s.ph, s.cx, s.cy);
    // the glass: translucent, thicker towards the rim
    let (c1, c2) = (c[1], c[2]);
    p.disc(cx, cy, RAD, |d: f64, _: f64| if d > 0.82 { c2 } else { c1 }, |d: f64, _: f64| 0.32 + 0.5 * d * d);
    // the swirl: two bright arms with a lilac edge, and two faint ones between, turning twice a loop
    for (s0, main) in [(0.0, true), (PI, true), (PI / 2.0, false), ((3.0 * PI) / 2.0, false)] {
        let mut u = 0.08;
        while u <= 0.85 {
            let a = ph * TAU * 2.0 + s0 + u * 3.4;
            let r = u * RAD * 0.92;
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
    p.circle(cx, cy, 3.6 * pulse + 1.0, c[5], 1.0);
    p.circle(cx, cy, 2.8 * pulse, c[6], 1.0);
    p.circle(cx, cy, 1.7 * pulse, WHITE, 1.0);
    // the rim: a bright line just inside a dark one, a highlight arc and spot top left, a glint bottom right
    p.ring(cx, cy, RAD + 0.4, 1.0, c[5], 1.0);
    p.ring(cx, cy, RAD + 1.3, 1.0, c[2], 0.8);
    let mut a = 3.5;
    while a < 4.7 {
        p.dot(cx + js::cos(a) * (RAD - 2.4), cy + js::sin(a) * (RAD - 2.4), if a > 3.85 && a < 4.35 { WHITE } else { c[6] }, 1.0);
        a += 0.03;
    }
    p.circle(cx - RAD * 0.42, cy - RAD * 0.5, 1.3, WHITE, 1.0);
    p.dot(cx + RAD * 0.52, cy + RAD * 0.55, c[6], 1.0);
    p.glow(cx, cy, 20.0, c[6], 0.26 * pulse);
    p.glow_ring(cx, cy, RAD, 6.0, c[5], 0.25);
}

// motes orbiting on tilted paths, and sparks drifting off the orb
fn motes(p: &mut Painter, c: &[u32], s: &Setup, sd: f64, near: bool) {
    let (ph, cx, cy) = (s.ph, s.cx, s.cy);
    for i in 0..8 {
        let fi = i as f64;
        let a = ((fi * 2.4 + sd) % TAU) + ph * TAU * (if i % 2 != 0 { 1.0 } else { -1.0 }) * (1.0 + (i % 3) as f64);
        let rr = RAD + 5.0 + ((fi * 0.37) % 1.0) * 12.0;
        let tilt = (((fi * 0.71) % 1.0) - 0.5) * 1.4;
        let x0 = js::cos(a) * rr;
        let z = js::sin(a);
        if (z > 0.0) != near {
            continue;
        }
        let x = cx + x0 * js::cos(tilt);
        let y = cy + x0 * js::sin(tilt) + z * rr * 0.28;
        let dir = if i % 2 != 0 { 1.0 } else { -1.0 };
        p.dot(x, y, if near { WHITE } else { c[5] }, 1.0);
        p.dot(x - dir, y, if near { c[6] } else { c[4] }, if near { 1.0 } else { 0.6 });
        if near {
            p.dot(x - 2.0 * dir, y, c[4], 0.6);
            p.glow(x, y, 5.0, c[6], 0.35);
        }
    }
    if !near {
        return;
    }
    cycle(ph * D, D, 10, sd * 3.0 + 1.0, |g: &Rng| g.range(0.6, 1.0), |age, life, r, _| {
        let a = r.range(0.0, TAU);
        let q = age / life;
        let d = RAD + 1.0 + q * r.range(8.0, 18.0);
        let x = cx + js::cos(a) * d;
        let y = cy + js::sin(a) * d - q * 10.0;
        mote(p, x, y, js::cos(a) * 25.0, js::sin(a) * 25.0 - 12.0, if r.chance(0.5) { c[6] } else { c[5] }, 0.6, 1.0 - q, 0.3);
    });
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let s = setup(t);
    let lift = (s.cy - Y0) / 2.0;
    // the light it throws on the floor, stronger as it bobs down
    p.glow(0.0, -1.0, 36.0, c[4], 0.26 - 0.04 * lift);
    for x in -20..=20 {
        let x = x as f64;
        let u = (x + 0.5).abs() / 20.0;
        p.dot(x, 0.0, if u < 0.3 { c[6] } else { c[5] }, (1.1 - u) * (0.9 - 0.15 * lift));
    }
    p.glow(s.cx, s.cy, 60.0, c[4], 0.36);
    for rg in &RINGS {
        ring(p, &c, &s, rg, false);
    }
    motes(p, &c, &s, o.num("seed"), false);
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let s = setup(t);
    orb(p, &c, &s);
    for rg in &RINGS {
        ring(p, &c, &s, rg, true);
    }
    motes(p, &c, &s, o.num("seed"), true);
    sparkle(p, s.cx - RAD * 0.42, s.cy - RAD * 0.5, 1.5 + js::max(0.0, js::sin(s.ph * TAU * 2.0)) * 2.0, c[6], c[5], 0.3);
}
