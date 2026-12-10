// Banded volumes with a lit crest (light on the top edge, tones stepping down into the body, Bayer at the steps)
// after Sprite Fusion's open-source fog (https://www.spritefusion.com/pixel-art-vfx/fog), MIT License,
// Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bayer, clip, Clip};
use pixelfx::core::fx::Step;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Clouds",
        desc: "Layers of clouds drift past a bright moon at night: silver-lit tops, dark bellies, edges that flare where they cross the moon, forming and thinning as they go.",
        tags: &["weather", "clouds", "moon", "night", "sky", "ambient", "loop"],
        screen: true,
        geometry: fixed!(size: [320.0, 180.0], origin: [160.0, 180.0]),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "sky",
        options: r##"{
            "palette": ["#0c0c18", "#16172a", "#232540", "#363a5a", "#545a80", "#8088ae", "#bcc4e2", "#f2f4ff"],
            "far": 7,
            "mid": 6,
            "near": 5,
            "size": 1,
            "thickness": 1,
            "drift": 1,
            "moon": true,
            "moonlight": 1,
            "seed": 7
        }"##,
        steps: &[("size", Step::Num(0.05)), ("thickness", Step::Num(0.05)), ("drift", Step::Num(0.1)), ("moonlight", Step::Num(0.05))],
        controls: &[
            Control { key: "far", label: "Far clouds", group: "Clouds", help: "Small high clouds in the distance.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "mid", label: "Mid clouds", group: "Clouds", help: "Clouds at middle height.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "near", label: "Near clouds", group: "Clouds", help: "Big low clouds sliding past.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "size", label: "Cloud width", group: "Clouds", help: "How wide each cloud is.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "thickness", label: "Cloud thickness", group: "Clouds", help: "How tall the heaped puffs stand.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "drift", label: "Drift speed", group: "Wind", help: "How fast the clouds slide across the sky.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "moon", label: "Moon", group: "Moon", help: "Show the moon behind the clouds.", kind: ControlKind::Flag },
            Control { key: "moonlight", label: "Moonlight", group: "Moon", help: "Strength of the halo round the moon.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control { key: "palette", label: "Colours", group: "Colour", help: "Ramp of the night sky and clouds.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const D: f64 = 12.0;
const MX: f64 = 92.0;
const MY: f64 = -128.0;
const MR: f64 = 12.0;
// far to near: how many clouds, how wide, how tall their puffs, how high, drift speed, how long they live,
// tones [belly, body, upper, top], how see-through
#[derive(Clone, Copy)]
struct Layer_ {
    n: usize,
    w: [f64; 2],
    h: [f64; 2],
    y: [f64; 2],
    v: f64,
    life: [f64; 2],
    tone: [usize; 4],
    alpha: f64,
}
const LAYERS: [Layer_; 3] = [
    Layer_ { n: 7, w: [40.0, 70.0], h: [6.0, 11.0], y: [-150.0, -110.0], v: 3.0, life: [8.0, 11.0], tone: [2, 3, 4, 5], alpha: 0.7 },
    Layer_ { n: 6, w: [60.0, 100.0], h: [9.0, 15.0], y: [-120.0, -70.0], v: 6.0, life: [8.0, 11.0], tone: [1, 2, 4, 6], alpha: 0.88 },
    Layer_ { n: 5, w: [90.0, 140.0], h: [12.0, 20.0], y: [-80.0, -30.0], v: 10.0, life: [9.0, 12.0], tone: [1, 2, 3, 6], alpha: 1.0 },
];

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let mut q = clip(p, &EFFECT.meta);
    let s = o.num("seed");
    let c = fit(&o.ramp("palette"), 8);
    if o.flag("moon") {
        moon(&mut q, &c);
    }
    let (sz, th, dr, ml) = (o.num("size"), o.num("thickness"), o.num("drift"), o.num("moonlight"));
    for (j, l) in LAYERS.iter().enumerate() {
        let n = o.num(["far", "mid", "near"][j]) as usize;
        let l = Layer_ { n, w: l.w.map(|w| w * sz), h: l.h.map(|h| h * th), v: l.v * dr, ..*l };
        for i in 0..l.n {
            cloud(&mut q, t, s, &c, &l, j, i);
        }
    }
    // the moon's light over everything: a halo, brightest close in, catching any cloud that passes
    q.glow(MX, MY, 110.0, c[4], 0.14 * ml);
    q.glow(MX, MY, 40.0, c[5], 0.25 * ml);
    q.glow(MX, MY, 18.0, c[6], 0.3 * ml);
}

fn moon(q: &mut Clip, c: &[u32]) {
    q.shade(MX - MR - 1.0, MY - MR - 1.0, MX + MR + 1.0, MY + MR + 1.0, |x, y, out| {
        let dx = x - MX;
        let dy = y - MY;
        let d = js::hypot(dx, dy) / MR;
        if d > 1.0 {
            return 0;
        }
        // a pale disc with darker seas, a bright limb on the lit side
        let sea = js::pow(dx + 4.0, 2.0) + js::pow(dy + 2.0, 2.0) < 14.0
            || js::pow(dx - 3.0, 2.0) + js::pow(dy - 4.0, 2.0) < 9.0
            || js::pow(dx - 5.0, 2.0) + js::pow(dy + 5.0, 2.0) < 4.0;
        out.c = if d > 0.86 {
            if dx + dy < 0.0 {
                c[6]
            } else {
                WHITE
            }
        } else if sea {
            c[5]
        } else if d < 0.5 && dx + dy < 0.0 {
            WHITE
        } else {
            c[7]
        };
        0
    });
}

// one cloud: born once a loop, it swells into shape, drifts, and thins away. Its outline is a row of puffs on a
// flat base; shading steps down from a silver top to a dark belly, and edges near the moon flare
#[allow(clippy::too_many_arguments)]
fn cloud(q: &mut Clip, t: f64, s: f64, c: &[u32], l: &Layer_, j: usize, i: usize) {
    let r = |k: f64| rand!(s, j, i, k);
    let life = l.life[0] + r(1.0) * (l.life[1] - l.life[0]);
    let age = wrap(t - r(2.0) * D, D);
    if age >= life {
        return;
    }
    let u = age / life;
    let grow = js::min(1.0, u * 4.0) * js::min(1.0, (1.0 - u) * 4.0);
    let w = (l.w[0] + r(3.0) * (l.w[1] - l.w[0])) * (0.6 + 0.4 * grow);
    let x0 = -200.0 + r(4.0) * 330.0 + l.v * age;
    let base = l.y[0] + r(5.0) * (l.y[1] - l.y[0]);
    let hh = (l.h[0] + r(6.0) * (l.h[1] - l.h[0])) * grow;
    if hh < 1.5 {
        return;
    }
    let fi = i as f64;
    // a row of puffs along the base, and a tier of bigger ones heaped in the middle
    let n = 4 + (r(7.0) * 4.0).floor() as usize;
    let mut puffs: Vec<[f64; 3]> = Vec::new();
    for k in 0..n {
        let kf = k as f64;
        let f = (kf + 0.5) / n as f64;
        let rr = hh * (0.5 + 0.35 * js::sin(PI * f)) * (0.75 + 0.5 * r(10.0 + kf)) * (1.0 + 0.06 * js::sin((TAU * t) / D + kf + fi));
        puffs.push([x0 + w * (f - 0.5) + (r(20.0 + kf) - 0.5) * 6.0, base - rr * 0.3 - r(30.0 + kf) * hh * 0.15, rr]);
    }
    let m = 1 + (r(8.0) * 3.0).floor() as usize;
    for k in 0..m {
        let kf = k as f64;
        let f = 0.3 + r(40.0 + kf) * 0.4;
        let rr = hh * (0.75 + 0.35 * r(50.0 + kf)) * (1.0 + 0.05 * js::sin((TAU * t) / D + kf * 2.0 + fi));
        puffs.push([x0 + w * (f - 0.5), base - hh * 0.55 - rr * 0.2, rr]);
    }
    let x1 = x0 - w / 2.0 - hh;
    let x2 = x0 + w / 2.0 + hh;
    let b = q.b;
    let mut x = js::max(b.x0, x1.floor());
    let xe = js::min(b.x1 - 1.0, x2.ceil());
    while x <= xe {
        let cx = x + 0.5;
        let mut top = f64::INFINITY;
        let mut top2 = f64::INFINITY;
        for &[px, py, rr] in &puffs {
            let dx = cx - px;
            if dx * dx >= rr * rr {
                continue;
            }
            let y = py - (rr * rr - dx * dx).sqrt();
            if y < top {
                top2 = top;
                top = y;
            } else if y < top2 {
                top2 = y;
            }
        }
        if top == f64::INFINITY {
            x += 1.0;
            continue;
        }
        // a belly that's nearly flat, lifting at the ends and rippling a little
        let end = js::min(cx - x1, x2 - cx) / hh;
        let bot = base + 1.5 + js::sin(cx * 0.21 + fi) * 0.8 - (if end < 1.0 { (1.0 - end) * 4.0 } else { 0.0 });
        if bot <= top {
            x += 1.0;
            continue;
        }
        let h = bot - top;
        let inner = if top2 - top > 2.5 && top2 < bot - 2.0 { top2.floor() } else { -999.0 };
        let mut y = top.floor();
        while y < bot {
            let d = y + 0.5 - top;
            let v = d / h;
            let th = bayer(x, y) * 0.12;
            let md = js::hypot(cx - MX, y - MY);
            let mut ci = if d < 1.0 {
                l.tone[3]
            } else if v < 0.25 + th {
                l.tone[2]
            } else if v < 0.62 + th {
                l.tone[1]
            } else {
                l.tone[0]
            };
            // the top of a lower puff shows inside the body as a lit line: the cloud's lobes
            if y == inner {
                ci = ci.max(l.tone[2]);
            }
            if bot - y - 0.5 < 1.0 && v > 0.5 {
                ci = l.tone[0].saturating_sub(1);
            }
            // the silver lining: near the moon the edges light right up
            if md < 46.0 && (d < 2.0 || y == inner || v < 0.3) {
                ci = 7.min(ci + (if md < 24.0 { 2 } else { 1 }));
            }
            let a = l.alpha * js::min(1.0, grow * 1.5);
            if a >= 1.0 {
                q.px(x, y, c[ci]);
            } else {
                q.blend(x, y, c[ci], a);
            }
            if d < 1.0 && md < 46.0 {
                q.light(x, y, c[6], 0.35 * (1.0 - md / 46.0));
            }
            y += 1.0;
        }
        x += 1.0;
    }
}
