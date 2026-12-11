// The flame tail, puffs and embers are adapted from Sprite Fusion's open-source fire
// (https://www.spritefusion.com/pixel-art-vfx/fire), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{fire_puff, lnoise, shadow, shift, tongue, tongue_reach, Swarm};
use pixelfx::core::bounds::{flown, rect, sweep};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Wisp",
        desc: "A will-o'-the-wisp loops a figure-eight over the floor: a little soul-flame with a face, its flame tail licking up and streaming behind, shedding puffs and sparks.",
        tags: &["critter", "wisp", "spirit", "flame", "magic", "flying", "loop"],
        geometry,
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#0a1f2e", "#0f3d52", "#14707e", "#1fa8a8", "#4fe0c8", "#a8fff0", "#ffffff"], "hover": 36, "sweep": 34, "bob": 10, "flame": 1, "puffs": 30, "sparks": 26, "glow": 1, "seed": 1 }"##,
        controls: &[
            Control { key: "hover", label: "Hover height", group: "Flight", help: "How high the wisp floats above the floor.", kind: ControlKind::Num { min: 24.0, max: 64.0, step: 1.0 } },
            Control { key: "sweep", label: "Flight width", group: "Flight", help: "How wide the figure-eight swings.", kind: ControlKind::Num { min: 0.0, max: 48.0, step: 1.0 } },
            Control { key: "bob", label: "Flight height", group: "Flight", help: "How far it rises and dips along the eight.", kind: ControlKind::Num { min: 0.0, max: 16.0, step: 0.5 } },
            Control { key: "flame", label: "Tail length", group: "Flame", help: "How long the flame tail is.", kind: ControlKind::Num { min: 0.4, max: 1.8, step: 0.05 } },
            Control { key: "puffs", label: "Flame puffs", group: "Flame", help: "Puffs shed along its path.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "sparks", label: "Sparks", group: "Flame", help: "Sparks wandering up off it.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "glow", label: "Glow strength", group: "Light", help: "Strength of the cold glow round it.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "palette", label: "Flame palette", group: "Colour", help: "Soul-fire colours, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const D: f64 = 3.2;
// it leans up to LEAN and stretches up to STRETCH (and down to -0.3) with its flight; its tail is three tongues
// [x, height at tail length 1, half-width, noise seed] flickering by TAIL_FLICK of their height; a cold glow of
// GLOW round it shifted up GLOW_UP and sideways GLOW_LEAN of its lean, the floor glow FLOOR_GLOW [radius, reach]
const LEAN: f64 = 0.9;
const STRETCH: f64 = 0.4;
const TAILS: [[f64; 4]; 3] = [[-3.5, 13.0, 2.5, 3.0], [3.5, 14.0, 2.5, 7.0], [0.0, 20.0, 3.2, 11.0]];
const TAIL_FLICK: f64 = 0.25;
const GLOW: f64 = 46.0;
const GLOW_UP: f64 = 6.0;
const GLOW_LEAN: f64 = 3.0;
const FLOOR_GLOW: [f64; 2] = [16.0, 24.0];
// puffs: spread, rise above the path, sideways speed, rise speed, gravity, drag, life, size; sparks the same
const PUFF_X: f64 = 3.0;
const PUFF_UP: [f64; 2] = [0.0, 4.0];
const PUFF_VX: f64 = 8.0;
const PUFF_VY: [f64; 2] = [6.0, 16.0];
const PUFF_G: f64 = -40.0;
const PUFF_DRAG: f64 = 2.5;
const PUFF_LIFE: [f64; 2] = [0.3, 0.6];
const PUFF_SIZE: f64 = 2.6;
const SPARK_X: f64 = 5.0;
const SPARK_UP: [f64; 2] = [4.0, 12.0];
const SPARK_VX: f64 = 20.0;
const SPARK_VY: [f64; 2] = [20.0, 45.0];
const SPARK_G: f64 = -15.0;
const SPARK_DRAG: f64 = 1.6;
const SPARK_LIFE: [f64; 2] = [0.8, 1.6];
const SPARK_SWAY: f64 = 3.0;

// the eight it flies, the tail and glows riding it, the puffs and sparks it sheds and the light on the floor
fn geometry(o: &Opts) -> Geometry {
    let (hover, sw, bob, fk) = (o.num("hover"), o.num("sweep"), o.num("bob"), o.num("flame"));
    let (px, py) = ([-sw, sw], [-hover - bob, -hover + bob]);
    let mut e = sweep(rect([0.0; 2], [0.0; 2]), px, py);
    for [dx, h, w, _] in TAILS {
        let hh = h * fk * (1.0 + TAIL_FLICK) * (1.0 + STRETCH);
        e = e.union(sweep(tongue_reach(dx, -2.0, hh, w, 1.5 + LEAN * hh * 0.9), px, py));
    }
    e = e.union(sweep(rect([-LEAN * GLOW_LEAN, LEAN * GLOW_LEAN], [-GLOW_UP; 2]), px, py).grow(GLOW + 0.5));
    let puffs = flown([px[0] - PUFF_X, px[1] + PUFF_X], [py[0] - PUFF_UP[1], py[1] - PUFF_UP[0]], [-PUFF_VX, PUFF_VX], [-PUFF_VY[1], -PUFF_VY[0]], PUFF_G, PUFF_DRAG, PUFF_LIFE[1]);
    e = e.union(puffs.grow(PUFF_SIZE * 2.4 + 2.5));
    let sparks = flown([px[0] - SPARK_X, px[1] + SPARK_X], [py[0] - SPARK_UP[1], py[1] - SPARK_UP[0]], [-SPARK_VX, SPARK_VX], [-SPARK_VY[1], -SPARK_VY[0]], SPARK_G, SPARK_DRAG, SPARK_LIFE[1]);
    e = e.union(sparks.grow(SPARK_SWAY + 5.5));
    // the floor: its shadow and glows from 24 either side
    let fx = FLOOR_GLOW[1];
    e.union(sweep(rect([-fx, fx], [-1.0; 2]), px, [0.0; 2]).grow(FLOOR_GLOW[0] + 0.5)).slack().geometry()
}
struct At {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
}
fn at(t: f64, hover: f64, sw: f64, bob: f64) -> At {
    let a = (t / D) * TAU;
    At { x: sw * js::sin(a), y: -hover - bob * js::sin(2.0 * a), vx: ((sw * TAU) / D) * js::cos(a), vy: ((-2.0 * bob * TAU) / D) * js::cos(2.0 * a) }
}

pub fn draw(p: &mut Painter, time: f64, o: &Opts) {
    let seed = o.num("seed");
    let hover = o.num("hover");
    let t = shift(time, D, seed);
    let c = fit(&o.ramp("palette"), 7);
    let (sw0, bob, gl) = (o.num("sweep"), o.num("bob"), o.num("glow"));
    let s = at(t, hover, sw0, bob);
    let heat = [c[6], c[6], c[5], c[5], c[4], c[4], c[3], c[3], c[3]];
    let lean = clamp(-s.vx / 80.0, -LEAN, LEAN);
    let stretch = clamp(s.vy / 120.0, -0.3, STRETCH);
    let x = s.x;
    let y = s.y;
    // flame puffs shed along its path, cooling down the ramp as they drift up
    cycle(t, D, o.num("puffs") as usize, seed * 7.0 + 1.0, |r: &Rng| r.range(PUFF_LIFE[0], PUFF_LIFE[1]), |age, l, r, _| {
        let s0 = at(wrap(t - age, D), hover, sw0, bob);
        let x0 = s0.x + r.range(-PUFF_X, PUFF_X);
        let y0 = s0.y - r.range(PUFF_UP[0], PUFF_UP[1]);
        let vx = r.range(-PUFF_VX, PUFF_VX);
        let vy = -r.range(PUFF_VY[0], PUFF_VY[1]);
        let [px, py] = fly(x0, y0, vx, vy, age, PUFF_G, PUFF_DRAG);
        let size = r.range(1.2, 2.6);
        let sd = r.next() * 100.0;
        fire_puff(p, px, py, 1.0 - age / l, size, sd, &heat);
    });
    // the tail: three tongues off the top of its head, streaming back as it flies
    let fk = o.num("flame");
    let tails = TAILS.map(|[dx, h, w, n]| [dx, h * fk, w, n]);
    for li in 0..4 {
        for [dx, h, w, n] in tails {
            let hh = (h + TAIL_FLICK * h * lnoise(t, D, 9.0, n, 5.0)) * (1.0 + stretch);
            tongue(p, x + dx, y - 2.0, hh, w, lnoise(t, D, 6.0, n, 40.0) * 1.5 + lean * hh * 0.9, t, D, n, &heat, li as f64);
        }
    }
    // the head: a ball of cold fire, white at the heart, its rim flickering
    let rh = 7.5;
    p.shade(x - rh - 2.0, y - rh - 2.0, x + rh + 2.0, y + rh + 2.0, |px, py, _| {
        let dx = px - x;
        let dy = py - y;
        let ang = js::atan2(dy, dx);
        let rr = rh + 0.7 * lnoise(t, D, 16.0, ang * 1.6 + 10.0, 3.0) + (if dy > 0.0 { -0.6 } else { 0.0 });
        let d = js::hypot(dx, dy) / rr;
        if d > 1.0 {
            return 0;
        }
        if d < 0.42 {
            c[6]
        } else if d < 0.68 {
            c[5]
        } else if d < 0.88 {
            c[4]
        } else {
            c[3]
        }
    });
    // its face: eyes looking where it's going, a blink, a little mouth
    let look = js::round(clamp(s.vx / 60.0, -1.0, 1.0));
    let blink = wrap(t, D) > 2.2 && wrap(t, D) < 2.28;
    for sd in [-1.0, 1.0] {
        let ex = js::round(x) + sd * 2.0 - (if sd > 0.0 { 0.0 } else { 1.0 }) + look;
        let ey = js::round(y) - 1.0;
        if blink {
            p.px(ex, ey + 1.0, c[1]);
            p.px(ex + 1.0, ey + 1.0, c[1]);
        } else {
            for k in 0..3 {
                let k = k as f64;
                p.px(ex, ey + k, c[1]);
                p.px(ex + 1.0, ey + k, c[1]);
            }
            p.px(ex + (if look > 0.0 { 1.0 } else { 0.0 }), ey, c[6]);
        }
    }
    p.px(js::round(x) + look, js::round(y) + 3.0, c[2]);
    p.px(js::round(x) - 1.0 + look, js::round(y) + 3.0, c[2]);
    // sparks wander up off it
    let mut sw = Swarm::new();
    sw.begin(t);
    sw.ps.sparks = vec![c[6], c[5], c[4], c[3]];
    cycle(t, D, o.num("sparks") as usize, seed * 7.0 + 2.0, |r: &Rng| r.range(SPARK_LIFE[0], SPARK_LIFE[1]), |age, l, r, _| {
        let s0 = at(wrap(t - age, D), hover, sw0, bob);
        let sd = r.next() * 100.0;
        let x0 = s0.x + r.range(-SPARK_X, SPARK_X);
        let y0 = s0.y - r.range(SPARK_UP[0], SPARK_UP[1]);
        let vx = r.range(-SPARK_VX, SPARK_VX);
        let vy = -r.range(SPARK_VY[0], SPARK_VY[1]);
        let [px, py] = fly(x0, y0, vx, vy, age, SPARK_G, SPARK_DRAG);
        let size = if r.chance(0.3) { 2.0 } else { 1.0 };
        sw.add(P::EMBER, px + js::sin(age * 2.3 + sd) * 3.0 * js::min(1.0, age), py, 0.0, 0.0, age, l, c[4], size, 0, sd);
    });
    sw.draw(p, None);
    // light: a cold glow round it, a hot heart
    let fl = 0.85 + 0.15 * lnoise(t, D, 22.0, 0.0, 9.0);
    p.glow(x + lean * GLOW_LEAN, y - GLOW_UP, GLOW * fl, c[4], 0.38 * gl);
    p.glow(x, y - 1.0, 13.0, c[5], 0.35 * gl * fl);
}

pub fn draw_back(p: &mut Painter, time: f64, o: &Opts) {
    let t = shift(time, D, o.num("seed"));
    let c = fit(&o.ramp("palette"), 7);
    let s = at(t, o.num("hover"), o.num("sweep"), o.num("bob"));
    let near = clamp01(1.0 - (-s.y - 24.0) / 30.0);
    // the floor lit cold beneath it, brighter as it dips
    shadow(p, s.x, 0.0, 7.0, 1.2, c[0], 0.4);
    let mut x = -24.0;
    while x <= 24.0 {
        p.glow(s.x + x, -1.0, FLOOR_GLOW[0], c[4], (0.08 + 0.1 * near) * o.num("glow") * (1.0 - f64::abs(x) / 32.0));
        x += 6.0;
    }
}
