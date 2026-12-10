// Rocks torn out of the floor with a puff of dust, then hauled up spinning, and matter drawn in as streaks,
// follow Sprite Fusion's open-source black hole (https://www.spritefusion.com/pixel-art-vfx/black-hole),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{flash, since, Ghosts, GhostsOpts};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;
use std::sync::Arc;

const D: f64 = 3.0;

// the beam's shape: the lens (negative, up) and the cone's half width there and at the floor
struct K {
    lens: f64,
    topw: f64,
    botw: f64,
}
fn knobs(o: &Opts) -> K {
    K { lens: -o.num("height"), topw: o.num("top"), botw: o.num("floor") }
}

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Tractor beam",
        desc: "A hovering pod projects a cone of light to the floor; rocks tear loose in puffs of dust and spiral up spinning into the lens while rings of light climb the beam.",
        tags: &["scifi", "beam", "tractor", "lift", "abduct", "debris", "ground", "loop"],
        size: [120.0, 132.0],
        origin: [60.0, 114.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#06161a", "#0b2e33", "#11505a", "#1a7f84", "#2bb5a8", "#7ef0c8", "#d6fff0", "#ffffff"],
            "hull": ["#0d0f17", "#1c2030", "#2e3448", "#4a5470", "#7a86a8", "#b8c4e0"],
            "stone": ["#1a1622", "#2e2838", "#4a4258", "#6d6480", "#9a90aa"],
            "height": 84,
            "floor": 32,
            "top": 5.5,
            "rocks": 7,
            "dust": 16,
            "motes": 46,
            "streaks": 22,
            "rings": 5,
            "glow": 1,
            "seed": 9
        }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        steps: &[("top", Step::Num(0.5)), ("glow", Step::Num(0.05))],
        controls: &[
            Control { key: "height", label: "Beam height", group: "Beam", help: "How high the pod hovers above the floor.", kind: ControlKind::Num { min: 50.0, max: 92.0, step: 1.0 } },
            Control { key: "floor", label: "Floor width", group: "Beam", help: "Half width of the beam where it meets the floor.", kind: ControlKind::Num { min: 20.0, max: 44.0, step: 1.0 } },
            Control { key: "top", label: "Lens width", group: "Beam", help: "Half width of the beam at the lens.", kind: ControlKind::Num { min: 3.0, max: 12.0, step: 0.5 } },
            Control { key: "rings", label: "Climbing rings", group: "Beam", help: "Rings of light climbing the beam.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "streaks", label: "Light streaks", group: "Beam", help: "Streaks of light drawn up the beam.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "rocks", label: "Rocks", group: "Debris", help: "Rocks torn loose and hauled up each loop.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "motes", label: "Grit and motes", group: "Debris", help: "Grit and light motes spiralling up the beam.", kind: ControlKind::Count { min: 0, max: 120 } },
            Control { key: "dust", label: "Floor dust", group: "Debris", help: "Dust swirling round the foot of the beam.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "glow", label: "Glow", group: "Light", help: "Strength of the beam's light.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control { key: "palette", label: "Beam colours", group: "Colour", help: "Ramp of the beam's light.", kind: ControlKind::Palette },
            Control { key: "hull", label: "Pod hull", group: "Colour", help: "Ramp of the pod's hull.", kind: ControlKind::Palette },
            Control { key: "stone", label: "Rock colours", group: "Colour", help: "Ramp of the rocks and grit.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};


// the cone's half width at height y
fn half(kn: &K, y: f64) -> f64 {
    lerp(kn.botw, kn.topw, clamp01(y / kn.lens))
}

// where something hauled up the beam is at progress k (0 on the floor, 1 in the lens): quickening as it
// rises, winding round the axis and in toward it. [x, y, depth (> 0 on the near side)]
fn haul(kn: &K, r0: f64, th0: f64, dir: f64, turns: f64, k: f64) -> [f64; 3] {
    let s = js::pow(clamp01(k), 1.8);
    let y = lerp(-2.0, kn.lens + 5.0, s);
    let th = th0 + dir * TAU * turns * s;
    let rr = r0 * (half(kn, y) / kn.botw) * (1.0 - 0.5 * s);
    [js::cos(th) * rr, y, js::sin(th)]
}

// a rock's life: it pops out of the floor, wobbles a beat, then spirals up into the lens
const POP: f64 = 0.1;
const HOVER: f64 = 0.32;
const RISE: f64 = 1.4;
const LIFE: f64 = POP + HOVER + RISE;

struct RockDef {
    id: f64,
    born: f64,
    r0: f64,
    th0: f64,
    dir: f64,
    s: f64,
    a0: f64,
    va: f64,
}
struct RockAt {
    x: f64,
    y: f64,
    z: f64,
    px: f64,
    py: f64,
    size: f64,
    a: f64,
    lift: f64,
}

fn rock_at(kn: &K, r: &RockDef, age: f64) -> RockAt {
    let lift = clamp01((age - POP - HOVER) / RISE);
    if lift > 0.0 {
        let [x, y, z] = haul(kn, r.r0, r.th0, r.dir, 1.3, lift);
        let [x1, y1, _] = haul(kn, r.r0, r.th0, r.dir, 1.3, lift - 0.07);
        return RockAt { x, y, z, px: x1, py: y1, size: r.s * (1.0 - 0.6 * js::pow(lift, 2.5)), a: r.a0 + r.va * age * (0.3 + lift * 2.0), lift };
    }
    let y = if age < POP { lerp(3.0, -2.0, age / POP) } else { -2.0 - 2.0 * smooth(0.0, HOVER, age - POP) };
    let wob = if age > POP { js::sin(age * 55.0 + r.th0 * 9.0) * 0.7 } else { 0.0 };
    RockAt { x: js::cos(r.th0) * r.r0 + wob, y, z: 1.0, px: f64::NAN, py: f64::NAN, size: r.s, a: r.a0 + r.va * age * 0.3, lift: 0.0 }
}

// a tumbling chunk of stone: an uneven outline, lit from above by the lens, shaded underneath
#[allow(clippy::too_many_arguments)]
fn rock(p: &mut Painter, q: &RockAt, r: &RockDef, s: &[u32], c: &[u32], back: bool) {
    let n = 6.0;
    let rr = js::max(0.9, q.size);
    let ca = js::cos(q.a);
    let sa = js::sin(q.a);
    let lit = mix(s[4], c[6], 0.3 + 0.6 * q.lift);
    let id = r.id;
    let rad = |ang: f64| {
        let f = ((((ang / TAU) * n) % n) + n) % n;
        let i = f.floor();
        let k = f - i;
        rr * (0.75 + 0.35 * lerp(rand!(id, i), rand!(id, (i + 1.0) % n), k))
    };
    // a faint trail of its rush up the beam
    if q.lift > 0.15 && !back {
        p.line(q.px, q.py, q.x, q.y, |u: f64| if u > 0.6 { c[5] } else { c[3] }, |u: f64| 0.7 * u);
        for i in 1..=3 {
            let fi = i as f64;
            p.disc(lerp(q.x, q.px, fi / 3.0), lerp(q.y, q.py, fi / 3.0) + 1.0, rr * (0.5 + 0.25 * fi), mix(s[3], c[5], 0.4), 0.22 * (1.0 - fi / 4.0) * q.lift);
        }
    }
    let (qx, qy, ql) = (q.x, q.y, q.lift);
    p.shade(qx - rr - 2.0, qy - rr - 2.0, qx + rr + 2.0, qy + rr + 2.0, |x, y, out| {
        let dx = x - qx;
        let dy = y - qy;
        let u = dx * ca + dy * sa;
        let v = -dx * sa + dy * ca;
        let d = js::hypot(u, v);
        let e = rad(js::atan2(v, u));
        if d > e + 0.8 {
            return 0;
        }
        out.c = if d > e {
            s[0]
        } else if back {
            if dy < -0.3 * rr { s[3] } else { s[1] }
        } else if dy < -0.45 * rr {
            if ql > 0.35 && d > e - 1.0 { c[6] } else { lit }
        } else if dy < -0.1 * rr {
            if dx < 0.0 { s[4] } else { s[3] }
        } else if dy > 0.35 * rr {
            s[1]
        } else {
            s[2]
        };
        0
    });
    if !back && q.lift > 0.0 {
        p.glow(q.x, q.y - rr, 5.0 + rr, c[5], 0.25 * q.lift);
    }
}

// the hovering pod: a cockpit dome on a wide hull, a rim of running lights, the lens underneath
fn pod(p: &mut Painter, t: f64, c: &[u32], h: &[u32], y0: f64) {
    let y = js::round(y0);
    p.shade(-21.0, y - 12.0, 21.0, y + 6.0, |x, yy, out| {
        let dy = yy - y;
        // the cockpit: a small glassy dome, a hot glint top left
        let cx = x / 8.5;
        let cy = (dy + 5.0) / 6.0;
        if cy < 0.0 && cx * cx + cy * cy <= 1.0 {
            let d = cx * cx + cy * cy;
            let l = -cx * 0.6 - cy * 0.8;
            out.c = if d > 0.8 {
                h[0]
            } else if l > 0.85 {
                WHITE
            } else if l > 0.6 {
                c[6]
            } else if l > 0.2 {
                c[4]
            } else {
                c[3]
            };
            return 0;
        }
        // the hull: a flat lens shape, lit on its upper face, a dark seam, the rim
        let hx = x / 20.0;
        let hy = (dy + 0.5) / 4.5;
        if dy <= 0.0 && hx * hx + hy * hy <= 1.0 {
            let d = hx * hx + hy * hy;
            let l = -hx * 0.55 - hy * 0.7;
            out.c = if d > 0.88 {
                h[0]
            } else if dy == -2.0 {
                h[1]
            } else if l > 0.55 {
                h[5]
            } else if l > 0.25 {
                h[4]
            } else if l > -0.1 {
                h[3]
            } else {
                h[2]
            };
            return 0;
        }
        // the underside, tapering in toward the lens housing, lit from below by its own beam
        let w = 19.5 - dy * 2.4;
        if dy > 0.0 && dy <= 5.0 && x.abs() <= w {
            out.c = if x.abs() > w - 1.0 {
                h[0]
            } else if dy == 1.0 {
                h[2]
            } else if dy >= 4.0 && x.abs() < 9.0 {
                c[3]
            } else {
                h[1]
            };
        }
        0
    });
    // running lights chase round the rim
    for i in 0..6 {
        let fi = i as f64;
        let lx = -15.0 + fi * 6.0;
        let k = 0.5 + 0.5 * js::cos(TAU * (4.0 * (t / D) - fi / 6.0));
        p.px(lx, y + 1.0, if k > 0.7 { WHITE } else if k > 0.35 { c[5] } else { c[2] });
        if k > 0.5 {
            p.glow(lx, y + 1.0, 5.0, c[5], 0.35 * k);
        }
    }
    // the lens: a white-hot eye in a ring of light
    p.ellipse(0.0, y + 5.5, 7.5, 2.2, |d: f64, _: f64| if d < 0.45 { WHITE } else if d < 0.75 { c[6] } else if d < 0.9 { c[5] } else { c[3] }, 1.0);
}

// a ring of light round the beam at height y: a hard line in front, a fainter one for the far side
fn hoop(p: &mut Painter, y: f64, rx: f64, c: u32, back: bool) {
    let ry = rx * 0.17;
    let n = (rx * 7.0).ceil();
    let mut i = 0.0;
    while i < n {
        let g = (i / n) * TAU;
        let s = js::sin(g);
        if (s >= 0.0) != back {
            p.px(js::cos(g) * rx, y + s * ry, c);
        }
        i += 1.0;
    }
}

// the rocks and the ghosts, worked out from the seed (JS caches them per seed, palette and stone)
fn setup(o: &Opts, c: &[u32], s: &[u32]) -> (Vec<RockDef>, Ghosts) {
    let seed = o.num("seed");
    let rn = Rng::new(seed);
    let n = o.num("rocks") as usize;
    let sc = o.num("floor") / 32.0;
    // rocks torn up one after another, from spots left and right of the middle
    let rocks: Vec<RockDef> = (0..n)
        .map(|i| {
            let fi = i as f64;
            let born = (fi / n as f64) * D + rn.range(-0.06, 0.06);
            let r0 = rn.range(8.0, 25.0) * sc;
            let th0 = (if i % 2 != 0 { 0.0 } else { PI }) + rn.range(-0.45, 0.45);
            let dir = rn.sign();
            let sz = rn.range(2.4, 4.4);
            let a0 = rn.range(0.0, TAU);
            let va = rn.range(-7.0, 7.0);
            RockDef { id: fi + seed * 31.0, born, r0, th0, dir, s: sz, a0, va }
        })
        .collect();
    let mut g = Ghosts::new(D, GhostsOpts { ground: Some(Arc::new(|_| 0.0)), box_: Some([-58.0, -112.0, 58.0, 14.0]), ..Default::default() });
    // each rock leaves the floor in a puff of dust and a spray of grit
    for r in &rocks {
        let x = js::cos(r.th0) * r.r0;
        for _ in 0..5 {
            let xx = x + rn.range(-3.0, 3.0);
            let vx = rn.range(-34.0, 34.0);
            let vy = -rn.range(8.0, 26.0);
            let life = rn.range(0.5, 0.9);
            let size = rn.range(2.2, 3.6);
            g.add(r.born + 0.02, P::DUST, xx, -1.0, vx, vy, life, mix(s[3], c[4], 0.3), size, 0);
        }
        for _ in 0..6 {
            let xx = x + rn.range(-2.0, 2.0);
            let vx = rn.range(-45.0, 45.0);
            let vy = -rn.range(60.0, 150.0);
            let life = rn.range(0.5, 0.9);
            let col = rn.pick(&[s[2], s[3], s[4]]);
            let size = if rn.chance(0.3) { 2.0 } else { 1.0 };
            g.add(r.born + 0.02, P::GRIT, xx, -2.0, vx, vy, life, col, size, 0);
        }
    }
    // dust always swirling round the foot of the beam
    for _ in 0..o.num("dust") as usize {
        let sg = rn.sign();
        let born = rn.range(0.0, D);
        let x = sg * rn.range(14.0, 34.0) * sc;
        let y = -rn.range(0.0, 3.0);
        let vx = -sg * rn.range(6.0, 22.0);
        let vy = -rn.range(4.0, 14.0);
        let life = rn.range(0.9, 1.5);
        let size = rn.range(2.6, 4.4);
        g.add(born, P::DUST, x, y, vx, vy, life, mix(s[3], c[5], 0.3), size, 0);
    }
    (rocks, g)
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let s = fit(&o.ramp("stone"), 5);
    let kn = &knobs(o);
    let (rocks, mut g) = setup(o, &c, &s);
    // the pool of light where the beam meets the floor, and the far half of its rim
    for y in -6..=6 {
        let y = y as f64;
        let mut x = -kn.botw;
        while x <= kn.botw {
            let d = js::hypot((x + 0.5) / kn.botw, (y + 0.5) / 5.5);
            if d <= 1.0 {
                p.blend(x + 0.5, y + 0.5, if d < 0.35 { c[6] } else { c[5] }, 0.2 + 0.55 * js::pow(1.0 - d, 1.5));
            }
            x += 1.0;
        }
    }
    hoop(p, 0.0, kn.botw + 1.0, c[5], true);
    p.on(Layer::Base);
    g.at(t).draw(p, Some(Pass::Back));
    // rocks on the far side of the beam, seen through it
    for r in &rocks {
        let age = since(t, r.born, D);
        if age >= LIFE {
            continue;
        }
        let q = rock_at(kn, r, age);
        if q.z < 0.0 && q.lift > 0.0 {
            rock(p, &q, r, &s, &c, true);
        }
    }
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let s = fit(&o.ramp("stone"), 5);
    let kn = &knobs(o);
    let (gw, rings) = (o.num("glow"), o.num("rings"));
    let (rocks, mut g) = setup(o, &c, &s);
    let seed = o.num("seed");
    let h = fit(&o.ramp("hull"), 6);
    let ph = t / D;
    let pod_y = kn.lens - 5.0 + 1.5 * js::sin(TAU * 2.0 * ph);
    // the beam: a glassy cone, white-hot at the lens, hard bright edges with a soft fringe, light drifting in it
    let mut y = (kn.lens + 3.0).ceil();
    while y < 0.0 {
        let w = half(kn, y);
        let v = (y - kn.lens) / -kn.lens;
        let pulse = if (((v * 3.2 + ph * 6.0) % 1.0) + 1.0) % 1.0 < 0.08 { 1.0 } else { 0.0 };
        let mut x = (-w).floor() - 1.0;
        while x <= w.ceil() {
            let q = (x + 0.5).abs() / w;
            if q > 1.0 + 1.2 / w {
                x += 1.0;
                continue;
            }
            if q > 1.0 {
                p.dot(x, y, c[4], 0.6 - 0.3 * v);
            } else if q > 1.0 - 1.0 / w {
                p.px(x, y, if v < 0.2 { WHITE } else if v < 0.45 { c[6] } else { c[5] });
            } else {
                let mut curtain = 0.0;
                for s in 0..4 {
                    let sf = s as f64;
                    if ((x + 0.5) / w - (rand!(seed, sf, 7) - 0.5) * 1.4 - 0.12 * js::sin(TAU * ph + sf * 1.7)).abs() < 0.045 {
                        curtain = 1.0;
                    }
                }
                let core = js::pow(1.0 - q, 2.0) * js::pow(1.0 - v, 1.6);
                let a = 0.08 + 0.22 * js::pow(q, 4.0) + 0.6 * core + 0.12 * pulse + 0.18 * curtain;
                p.blend(x + 0.5, y + 0.5, if core > 0.45 { WHITE } else if curtain != 0.0 || pulse != 0.0 || v < 0.35 { c[5] } else { c[4] }, clamp01(a));
            }
            x += 1.0;
        }
        if (js::i32(y) & 3) == 0 {
            for sg in [-1.0, 1.0] {
                p.glow(sg * w, y, 8.0, c[4], 0.18 * gw);
            }
        }
        y += 1.0;
    }
    // rings climbing the beam, quickening and narrowing with it
    for i in 0..rings as usize {
        let k = since(t, (i as f64 / rings) * D, D) / 1.1;
        if k >= 1.0 {
            continue;
        }
        let y = lerp(0.0, kn.lens + 5.0, ease::in_quad(k));
        let w = half(kn, y) + 1.0;
        hoop(p, y, w, c[3], true);
        hoop(p, y, w, if k < 0.12 { WHITE } else { c[6] }, false);
        p.glow(0.0, y + w * 0.17, w + 4.0, c[5], 0.12);
    }
    // light streaks drawn up the beam
    cycle(t, D, o.num("streaks") as usize, seed + 1.0, |r: &Rng| r.range(0.6, 1.0), |age, life, r, _| {
        let k = age / life;
        let y = lerp(-2.0, kn.lens + 5.0, k * k);
        let w = half(kn, y);
        let x = r.range(-0.85, 0.85) * w;
        let l = 2.0 + 6.0 * k;
        p.line(x, y, x, y + l, |u: f64| if u < 0.3 { WHITE } else { c[5] }, js::min(1.0, (1.0 - k) * 3.0));
    });
    // dust drawn up in soft puffs, thinning as it goes
    p.on(Layer::Front);
    cycle(t, D, 9, seed + 3.0, |r: &Rng| r.range(1.4, 2.0), |age, life, r, _| {
        let k = age / life;
        let [x, y, _] = haul(kn, r.range(8.0, 26.0), r.range(0.0, TAU), r.sign(), 0.8, k);
        p.disc(x, y, lerp(4.0, 1.5, k), mix(s[3], c[5], 0.25 + 0.5 * k), 0.4 * js::min(1.0, k * 6.0) * (1.0 - k));
    });
    p.on(Layer::Base);
    // grit and motes of light hauled up in a quick spiral, streaking as they go
    cycle(t, D, o.num("motes") as usize, seed + 2.0, |r: &Rng| r.range(0.8, 1.3), |age, life, r, _| {
        let k = age / life;
        let r0 = r.range(6.0, 30.0);
        let th0 = r.range(0.0, TAU);
        let dir = r.sign();
        let turns = r.range(1.0, 1.8);
        let mote = r.chance(0.45);
        let [x, y, z] = haul(kn, r0, th0, dir, turns, k);
        let [x1, y1, _] = haul(kn, r0, th0, dir, turns, k - if mote { 0.13 } else { 0.06 });
        let col = if mote {
            if r.chance(0.5) { WHITE } else { c[6] }
        } else {
            r.pick(&[s[3], s[4], s[4]])
        };
        p.line(x1, y1, x, y, |u: f64| if u > 0.5 { if z > 0.0 { col } else { scale(col, 0.7) } } else if mote { c[4] } else { s[2] }, 1.0);
        if mote {
            p.px(x, y, WHITE);
            p.glow(x, y, 4.0, c[5], 0.45);
        }
    });
    // twinkles caught in the light
    cycle(t, D, 8, seed + 4.0, 0.5, |age, life, r, _| {
        let k = age / life;
        let [x, y, _] = haul(kn, r.range(4.0, 24.0), r.range(0.0, TAU), r.sign(), 0.6, r.range(0.1, 0.7) + k * 0.15);
        let arm = js::round(2.0 * js::sin(PI * k));
        if arm > 0.0 {
            sparkle(p, x, y, arm, c[6], c[5], 0.4);
        }
    });
    // the rocks on the near side and those still on the floor
    for r in &rocks {
        let age = since(t, r.born, D);
        if age >= LIFE {
            continue;
        }
        let q = rock_at(kn, r, age);
        if q.z >= 0.0 || q.lift <= 0.0 {
            rock(p, &q, r, &s, &c, false);
        }
        // swallowed: a glint at the lens
        if age > LIFE - 0.1 {
            sparkle(p, q.x, kn.lens + 3.0, 5.0, c[6], c[5], 0.5);
        }
    }
    for r in &rocks {
        flash(p, t, r.born + LIFE - 0.08, 0.0, kn.lens + 3.0, 30.0, c[5], 0.7, 0.28);
    }
    g.at(t).draw(p, Some(Pass::Front));
    hoop(p, 0.0, kn.botw + 1.0, WHITE, false);
    hoop(p, 1.0, kn.botw, c[5], false);
    // light: the lens, the beam's body, the pool on the floor
    pod(p, t, &c, &h, pod_y);
    let fl = 0.85 + 0.15 * js::sin(TAU * 6.0 * ph);
    p.glow(0.0, kn.lens + 6.0, 36.0, c[5], 0.7 * fl * gw);
    p.glow(0.0, kn.lens + 6.0, 12.0, WHITE, 0.7 * fl * gw);
    let mut y = kn.lens + 16.0;
    while y < -8.0 {
        p.glow(0.0, y, half(kn, y) + 10.0, c[4], 0.16 * gw);
        y += 14.0;
    }
    for x in [-20.0, 0.0, 20.0] {
        p.glow(x, -2.0, 22.0, c[4], 0.26 * gw);
    }
}
