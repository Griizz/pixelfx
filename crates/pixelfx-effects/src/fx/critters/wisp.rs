// The flame tail, puffs and embers are adapted from Sprite Fusion's open-source fire
// (https://www.spritefusion.com/pixel-art-vfx/fire), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{fire_puff, lnoise, shadow, shift, tongue, Swarm};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Wisp",
        desc: "A will-o'-the-wisp loops a figure-eight over the floor: a little soul-flame with a face, its flame tail licking up and streaming behind, shedding puffs and sparks.",
        tags: &["critter", "wisp", "spirit", "flame", "magic", "flying", "loop"],
        size: [128.0, 104.0],
        origin: [64.0, 96.0],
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
        layers: &[Layer::Back, Layer::Base, Layer::Light],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const D: f64 = 3.2;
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
    let lean = clamp(-s.vx / 80.0, -0.9, 0.9);
    let stretch = clamp(s.vy / 120.0, -0.3, 0.4);
    let x = s.x;
    let y = s.y;
    // flame puffs shed along its path, cooling down the ramp as they drift up
    cycle(t, D, o.num("puffs") as usize, seed * 7.0 + 1.0, |r: &Rng| r.range(0.3, 0.6), |age, l, r, _| {
        let s0 = at(wrap(t - age, D), hover, sw0, bob);
        let x0 = s0.x + r.range(-3.0, 3.0);
        let y0 = s0.y - r.range(0.0, 4.0);
        let vx = r.range(-8.0, 8.0);
        let vy = -r.range(6.0, 16.0);
        let [px, py] = fly(x0, y0, vx, vy, age, -40.0, 2.5);
        let size = r.range(1.2, 2.6);
        let sd = r.next() * 100.0;
        fire_puff(p, px, py, 1.0 - age / l, size, sd, &heat);
    });
    // the tail: three tongues off the top of its head, streaming back as it flies
    let fk = o.num("flame");
    let tails = [[-3.5, 13.0 * fk, 2.5, 3.0], [3.5, 14.0 * fk, 2.5, 7.0], [0.0, 20.0 * fk, 3.2, 11.0]];
    for li in 0..4 {
        for [dx, h, w, n] in tails {
            let hh = (h + 0.25 * h * lnoise(t, D, 9.0, n, 5.0)) * (1.0 + stretch);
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
    cycle(t, D, o.num("sparks") as usize, seed * 7.0 + 2.0, |r: &Rng| r.range(0.8, 1.6), |age, l, r, _| {
        let s0 = at(wrap(t - age, D), hover, sw0, bob);
        let sd = r.next() * 100.0;
        let x0 = s0.x + r.range(-5.0, 5.0);
        let y0 = s0.y - r.range(4.0, 12.0);
        let vx = r.range(-20.0, 20.0);
        let vy = -r.range(20.0, 45.0);
        let [px, py] = fly(x0, y0, vx, vy, age, -15.0, 1.6);
        let size = if r.chance(0.3) { 2.0 } else { 1.0 };
        sw.add(P::EMBER, px + js::sin(age * 2.3 + sd) * 3.0 * js::min(1.0, age), py, 0.0, 0.0, age, l, c[4], size, 0, sd);
    });
    sw.draw(p, None);
    // light: a cold glow round it, a hot heart
    let fl = 0.85 + 0.15 * lnoise(t, D, 22.0, 0.0, 9.0);
    p.glow(x + lean * 3.0, y - 6.0, 46.0 * fl, c[4], 0.38 * gl);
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
        p.glow(s.x + x, -1.0, 16.0, c[4], (0.08 + 0.1 * near) * o.num("glow") * (1.0 - f64::abs(x) / 32.0));
        x += 6.0;
    }
}
