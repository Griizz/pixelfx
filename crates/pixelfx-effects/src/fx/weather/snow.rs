// The snow recipe (depth layers falling at their own speeds with a sway, a gusty wind, flakes that settle on a
// drift for a while) is adapted from Sprite Fusion's open-source snow (https://www.spritefusion.com/pixel-art-vfx/snow),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{clip, pass, trips, Clip};
use pixelfx::core::fx::Step;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Snow",
        desc: "Snow at three depths in a gusty breeze: far specks, drifting flakes, big near crystals that spin and glow; they settle on a sparkling drift and melt away.",
        tags: &["weather", "snow", "winter", "cold", "ambient", "loop"],
        size: [320.0, 180.0],
        origin: [160.0, 170.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "sky",
        options: r##"{
            "palette": ["#0c1020", "#161d36", "#24304f", "#3a4a72", "#5f74a3", "#93abd6", "#cfe0fa", "#ffffff"],
            "far": 230,
            "mid": 140,
            "near": 24,
            "wind": 1,
            "gusts": 1,
            "sway": 1,
            "haze": 1,
            "sparkles": 18,
            "seed": 6
        }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        layers_fn: Some(layers),
        steps: &[("wind", Step::Num(0.05)), ("gusts", Step::Num(0.05)), ("sway", Step::Num(0.05)), ("haze", Step::Num(0.05))],
        controls: &[
            Control { key: "far", label: "Far specks", group: "Snow", help: "Tiny specks of snow in the distance.", kind: ControlKind::Count { min: 0, max: 600 } },
            Control { key: "mid", label: "Drifting flakes", group: "Snow", help: "Flakes drifting at middle depth.", kind: ControlKind::Count { min: 0, max: 400 } },
            Control { key: "near", label: "Near crystals", group: "Snow", help: "Big crystals that spin and glow close up.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "wind", label: "Wind", group: "Wind", help: "How steadily the wind pushes the snow sideways.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.05 } },
            Control { key: "gusts", label: "Gusts", group: "Wind", help: "How hard the gusts sway the whole snowfall.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.05 } },
            Control { key: "sway", label: "Flake sway", group: "Wind", help: "How widely each flake swings as it falls.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control { key: "sparkles", label: "Drift sparkles", group: "Ground", help: "Glints twinkling on the snow drift.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "haze", label: "Cold haze", group: "Sky", help: "How thick the cold haze hanging in the sky is.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control { key: "palette", label: "Colours", group: "Colour", help: "Ramp of the snow and the night, dark to white.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const D: f64 = 12.0;
// the drift's top edge, and the gusts: a sway of the whole snowfall, periodic so the loop closes
fn bank(x: f64) -> f64 {
    -3.0 + 1.6 * js::sin(x * 0.045 + 1.3) + 1.1 * js::sin(x * 0.12 + 0.4) + 0.6 * js::sin(x * 0.31 + 2.0)
}
fn gust(t: f64, gv: f64) -> f64 {
    10.0 * gv * js::sin((TAU * t) / D + 0.6) + 4.0 * gv * js::sin((TAU * 2.0 * t) / D + 2.1)
}
// far to near: falls a loop, share of a fall spent in the air (the rest lying on the drift), sway, wind
struct Layer_ {
    m: [f64; 2],
    air: f64,
    sway: [f64; 2],
    wind: f64,
    gust: f64,
}
const LAYERS: [Layer_; 3] = [
    Layer_ { m: [1.0, 2.0], air: 1.0, sway: [1.0, 3.0], wind: 3.0, gust: 0.4 },
    Layer_ { m: [2.0, 3.0], air: 0.8, sway: [3.0, 7.0], wind: 6.0, gust: 0.7 },
    Layer_ { m: [2.0, 3.0], air: 0.74, sway: [8.0, 15.0], wind: 9.0, gust: 1.0 },
];

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let s = o.num("seed");
    let c = fit(&o.ramp("palette"), 8);
    // a cold haze, thicker low down, so the sky's stars don't read as snow
    let haze = mix(c[1], c[2], 0.4);
    let hz = o.num("haze");
    p.on(Layer::Front);
    pass(p, &EFFECT.meta, -170.0, 9.0, |_x, y, out| {
        out.c = haze;
        out.a = (0.26 + 0.22 * smooth(-170.0, 0.0, y)) * hz;
        out.b = true;
    });
    let mut q = clip(p, &EFFECT.meta);
    q.p.on(Layer::Base);
    layer(&mut q, t, s, &c, 0, o);
    q.p.on(Layer::Back);
    drift(&mut q, t, s, &c, o.num("sparkles") as usize);
    q.p.on(Layer::Base);
    layer(&mut q, t, s, &c, 1, o);
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let mut q = clip(p, &EFFECT.meta);
    let s = o.num("seed");
    let c = fit(&o.ramp("palette"), 8);
    layer(&mut q, t, s, &c, 2, o);
}

fn layer(q: &mut Clip, t: f64, s: f64, c: &[u32], l: usize, o: &Opts) {
    let ly = &LAYERS[l];
    let sd = s * 13.0 + l as f64;
    let (wd, gv, sy) = (o.num("wind"), o.num("gusts"), o.num("sway"));
    trips(t, D, o.num(["far", "mid", "near"][l]) as usize, sd, ly.m[0], ly.m[1], |u, k, m, i| {
        let j = wrap(k, m);
        let dur = D / m;
        let r = |n: f64| rand!(sd, i, j, n);
        let tf = dur * ly.air;
        let age = js::min(u * dur, tf);
        let sw = (ly.sway[0] + r(3.0) * (ly.sway[1] - ly.sway[0])) * sy;
        let f = 0.25 + r(4.0) * 0.35;
        let ph = r(5.0) * TAU;
        let x_at = |a: f64| -175.0 + r(2.0) * 350.0 + ly.wind * wd * a + (gust(t - u * dur + a, gv) - gust(t - u * dur, gv)) * ly.gust + sw * js::sin(TAU * f * a + ph);
        let x = x_at(age);
        let xl = x_at(tf);
        let y0 = -176.0;
        let y1 = if l != 0 { bank(xl) - 0.5 } else { -110.0 + r(1.0) * 106.0 };
        let y = y0 + (y1 - y0) * (age / tf);
        let rest = u * dur - tf;
        if l == 0 {
            // far: a speck, thinning out before it's gone
            let a = js::min(1.0, (1.0 - u) * 6.0);
            q.dot(x, y, if r(6.0) < 0.5 { c[4] } else { c[5] }, a);
            return;
        }
        let fade = if rest > 0.0 { 1.0 - rest / (dur - tf) } else { 1.0 };
        if l == 1 {
            // a drifting flake: a point with a smaller one beside it, a plus when it's big
            let big = r(6.0) < 0.3;
            if rest > 0.0 {
                q.dot(xl, y1, c[7], fade * 0.9);
                return;
            }
            q.px(x, y, if big { WHITE } else { c[7] });
            if big {
                for [dx, dy] in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]] {
                    q.px(x + dx, y + dy, c[5]);
                }
            } else {
                q.px(x + 1.0, y, c[6]);
                q.px(x, y + 1.0, c[6]);
                q.px(x + 1.0, y + 1.0, c[5]);
            }
            return;
        }
        // a near crystal: six arms with side branches, spinning, a white heart, a cold glow; it lies down on the drift
        let rr = if r(6.0) < 0.4 { 3.0 } else if r(6.0) < 0.8 { 4.0 } else { 5.0 };
        let spin = 1.5 + r(7.0) * 2.5;
        if rest > 0.0 {
            q.dot(xl - 1.0, y1, c[6], fade);
            q.dot(xl, y1, WHITE, fade);
            q.dot(xl + 1.0, y1, c[6], fade);
            q.glow(xl, y1, 5.0, c[5], 0.25 * fade);
            return;
        }
        crystal(q, x, y, rr, (age * spin + r(8.0) * 2.0).floor() % 2.0 != 0.0, c);
    });
}

// a near crystal, kept crisp: long arms on one set of four directions, short ones on the other, nubs near the
// tips; turning means trading which set is long. Plates are a ring round a bright heart.
const AXIS: [[f64; 2]; 4] = [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]];
const DIAG: [[f64; 2]; 4] = [[1.0, 1.0], [-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0]];
fn crystal(q: &mut Clip, x: f64, y: f64, r: f64, turn: bool, c: &[u32]) {
    let xx = js::round(x);
    let yy = js::round(y);
    let (long, short) = if turn { (DIAG, AXIS) } else { (AXIS, DIAG) };
    let rr = if turn { r - 1.0 } else { r };
    // long arms with a white-blue tip; nubs only where they can't touch the next arm, so the gaps stay open
    for [dx, dy] in long {
        let mut d = 1.0;
        while d <= rr {
            q.px(xx + dx * d, yy + dy * d, if d == rr { WHITE } else { c[6] });
            d += 1.0;
        }
        let nubs: &[f64] = if turn {
            if rr >= 3.0 { &[rr - 1.0] } else { &[] }
        } else if rr >= 5.0 {
            &[rr - 1.0, rr - 2.0]
        } else if rr >= 4.0 {
            &[rr - 1.0]
        } else {
            &[]
        };
        for &n in nubs {
            let ox = if turn { dx } else { dy };
            let oy = if turn { -dy } else { -dx };
            q.px(xx + dx * n + (if turn { 0.0 } else { ox }), yy + dy * n + oy, c[4]);
            q.px(xx + dx * n + (if turn { -dx } else { -ox }) + (if turn { dx } else { 0.0 }), yy + dy * n + (if turn { dy * 0.0 } else { -oy }), c[4]);
        }
    }
    let lim = if turn { 1.0 } else { js::max(1.0, (rr / 2.0).floor()) };
    for [dx, dy] in short {
        let mut d = 1.0;
        while d <= lim {
            q.px(xx + dx * d, yy + dy * d, if d == 1.0 { c[6] } else { c[5] });
            d += 1.0;
        }
    }
    q.px(xx, yy, WHITE);
    // a faint halo, wide enough not to fill the gaps between the arms
    q.glow(xx + 0.5, yy + 0.5, r * 2.5 + 5.0, c[5], 0.13);
    q.light(xx, yy, c[6], 0.4);
}

// the drift on the floor: a lumpy bank with a white crest, blue shade below, and glints that twinkle
fn drift(q: &mut Clip, t: f64, s: f64, c: &[u32], n: usize) {
    pass(q.p, &EFFECT.meta, -7.0, 9.0, |x, y, out| {
        let top = bank(x);
        let d = y - top;
        if d < 0.0 {
            return;
        }
        out.c = if d < 1.0 { WHITE } else if d < 2.0 { c[7] } else if d < 3.5 { c[6] } else if d < 6.0 { c[5] } else { c[4] };
        if d < 1.0 {
            out.l = c[6];
            out.k = 0.12;
        }
    });
    for i in 0..n {
        let x = -156.0 + rand!(s, i, 81) * 312.0;
        let cc = 1.0 + (rand!(s, i, 82) * 3.0).floor();
        let tw = js::sin((TAU * cc * t) / D + rand!(s, i, 83) * TAU);
        if tw < 0.55 {
            continue;
        }
        let y = bank(x).ceil() + (rand!(s, i, 84) * 3.0).floor();
        let k = (tw - 0.55) / 0.45;
        q.px(x, y, WHITE);
        if k > 0.5 {
            for [dx, dy] in [[1.0, 0.0], [-1.0, 0.0], [0.0, -1.0]] {
                q.px(x + dx, y + dy, c[6]);
            }
        }
        q.glow(x + 0.5, y + 0.5, 6.0, c[6], 0.35 * k);
    }
}

// the cold haze draws on Front
fn layers(o: &Opts) -> &'static [Layer] {
    if o.num("haze") > 0.0 {
        &[Layer::Back, Layer::Base, Layer::Front, Layer::Light]
    } else {
        &[Layer::Back, Layer::Base, Layer::Light]
    }
}
