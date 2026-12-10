// The flame-puff, smoke and ember recipe is adapted from Sprite Fusion's open-source fire
// (https://www.spritefusion.com/pixel-art-vfx/fire), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{drift, fire_puff, flame_tongue, floor_light, hot_first, looped, pnoise, smoke_puff, NoiseFor, BACK_LAYERS, LAYERS};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Fire tornado",
        desc: "A spinning funnel of fire: spiral bands turning round it, licks flung off its sides, a ring of flame whirling at its foot, embers orbiting it in and out of view.",
        tags: &["fire", "tornado", "vortex", "spell", "aoe", "loop"],
        size: [120.0, 152.0],
        origin: [60.0, 136.0],
        duration: 2.0,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "height": 80,
            "width": 1,
            "spin": 3,
            "flames": 70,
            "embers": 30,
            "ring": 12,
            "smoke": 20,
            "seed": 4
        }"##,
        controls: &[
            Control { key: "height", label: "Funnel height", group: "Funnel", help: "How tall the funnel stands.", kind: ControlKind::Num { min: 40.0, max: 130.0, step: 5.0 } },
            Control { key: "width", label: "Funnel width", group: "Funnel", help: "How wide the funnel flares.", kind: ControlKind::Num { min: 0.5, max: 1.4, step: 0.05 } },
            Control { key: "spin", label: "Spin turns", group: "Funnel", help: "Turns of the spiral bands in one loop; more is faster.", kind: ControlKind::Count { min: 1, max: 6 } },
            Control { key: "flames", label: "Flung flames", group: "Flames", help: "Licks of flame flung off the sides.", kind: ControlKind::Count { min: 0, max: 160 } },
            Control { key: "ring", label: "Foot flames", group: "Flames", help: "Tongues of flame whirling round the foot.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "embers", label: "Orbiting embers", group: "Sparks", help: "Embers orbiting the funnel.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "smoke", label: "Smoke puffs", group: "Smoke", help: "Smoke spiralling off the top.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "palette", label: "Fire palette", group: "Colour", help: "Fire colours, dark to bright.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        layers_fn: Some(layers),
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

// the smoke is all of Front, and from this height on it rises off the top of the canvas (y = -136): a sweep of
// 5,000 seeds found Front pixels up to 139.7 and none from 139.8; the cutoff keeps about 1 px of margin.
// With no smoke puffs Front is empty too.
fn layers(o: &Opts) -> &'static [Layer] {
    if o.num("height") >= 141.0 || o.num("smoke") < 1.0 {
        &[Layer::Back, Layer::Base, Layer::Light]
    } else {
        &[Layer::Back, Layer::Base, Layer::Front, Layer::Light]
    }
}

const D: f64 = 2.0;
const NL: NoiseFor = NoiseFor(D);

// the funnel: narrow at the foot, flaring at the top, its spine snaking as it turns
fn cx(v: f64, tt: f64) -> f64 {
    3.2 * js::sin(v * 4.2 - (tt / D) * TAU * 2.0) * v + 2.0 * js::sin((tt / D) * TAU) * v
}
fn rad(v: f64, w: f64) -> f64 {
    (3.5 + 15.0 * js::pow(v, 1.35)) * w
}
// the surface turns, twisted up the column
fn spin(v: f64, tt: f64, turns: f64) -> f64 {
    (tt / D) * TAU * turns + v * 5.5
}

struct Orb {
    v0: f64,
    rise: f64,
    a: f64,
    w: f64,
    out: f64,
    life: f64,
}
struct OrbAt {
    x: f64,
    y: f64,
    z: f64,
    k: f64,
    vx: f64,
    vy: f64,
}
struct Puff {
    a: f64,
    life: f64,
    s: f64,
    vy: f64,
}
struct Fling {
    v: f64,
    side: f64,
    sp: f64,
    life: f64,
    s: f64,
    f: f64,
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let f = fit(&o.ramp("palette"), 9);
    let h = hot_first(&f);
    let s = o.num("seed");
    let ht = o.num("height");
    let (w, turns, n_ring) = (o.num("width"), o.num("spin"), o.num("ring") as i64);
    let ph = t / D;
    let nf = |rate: f64, seed: f64, off: f64| NL.at(t, rate, seed, off);
    let glow = mix(mix(h[3], h[4], 0.5), WHITE, 0.25);
    let smoke = mix(hex("#5b5566"), h[6], 0.25);
    let emb = [h[1], h[2], h[4], h[6]];

    // embers orbiting: behind the column first, in front after it
    let mut orbit: Vec<OrbAt> = Vec::new();
    looped(
        t,
        D,
        o.num("embers") as usize,
        s + 500.0,
        |r, _| {
            let v0 = r.range(0.02, 0.7);
            let rise = r.range(0.12, 0.3);
            let a = r.range(0.0, TAU);
            let w = r.range(4.0, 7.0);
            let out = r.range(4.0, 12.0);
            let life = r.range(1.2, 2.4);
            r.chance(0.2); // big: unused by the drawing
            Orb { v0, rise, a, w, out, life }
        },
        |q| q.life,
        |q, age, _| {
            let v = q.v0 + q.rise * age;
            let rr = rad(js::min(1.0, v), w) + q.out + age * 4.0;
            let a = q.a + q.w * age;
            let k = 1.0 - age / q.life;
            let x = cx(js::min(1.0, v), t) + js::cos(a) * rr;
            let y = -v * ht + js::sin(a) * rr * 0.28;
            let z = js::sin(a);
            orbit.push(OrbAt { x, y, z, k, vx: -js::sin(a) * rr * q.w, vy: js::cos(a) * rr * q.w * 0.28 });
        },
    );
    let embers = |p: &mut Painter, front: bool| {
        for e in &orbit {
            if (e.z >= 0.0) != front || e.k <= 0.0 {
                continue;
            }
            let hs = js::hypot(e.vx, e.vy);
            let sp = if hs == 0.0 || hs.is_nan() { 1.0 } else { hs };
            let l = js::min(5.0, 1.0 + sp * 0.025);
            let c = if e.k > 0.6 {
                emb[0]
            } else if e.k > 0.3 {
                emb[1]
            } else {
                emb[2]
            };
            let tail = if front { emb[3] } else { h[7] };
            p.line(e.x - (e.vx / sp) * l, e.y - (e.vy / sp) * l, e.x, e.y, move |u: f64| if u > 0.6 { c } else { tail }, 1.0);
            if front {
                p.glow(e.x, e.y, 4.0, c, 0.4 * e.k);
            } else {
                p.glow(e.x, e.y, 3.0, c, 0.15 * e.k);
            }
        }
    };
    // the ring of flame whirling at the foot: tongues round an ellipse, the far half dimmer
    let ring = |p: &mut Painter, front: bool| {
        for i in 0..n_ring {
            let a = (i as f64 / n_ring as f64) * TAU + (t / D) * TAU * 2.0;
            let z = js::sin(a);
            if (z >= 0.0) != front {
                continue;
            }
            let n = (s * 3.0 + i as f64) * 19.0;
            let rr = 12.0 + 2.0 * nf(2.0, n, 0.0);
            let x = js::cos(a) * rr;
            let y = z * rr * 0.25;
            let hh = (5.0 + 5.0 * (0.5 + 0.5 * nf(5.0, n + 1.0, 0.0))) * (if front { 1.0 } else { 0.8 });
            flame_tongue(p, x, y, hh, 1.6, -js::cos(a + PI / 2.0) * 3.0, &nf, n, &h, if front { LAYERS } else { BACK_LAYERS }, 0.5, 1.1);
        }
    };

    // smoke spiralling off the top
    looped(
        t,
        D,
        o.num("smoke") as usize,
        s + 300.0,
        |r, _| {
            let a = r.range(0.0, TAU);
            let life = r.range(1.2, 2.0);
            let sz = r.range(2.5, 4.0);
            let vy = -r.range(12.0, 22.0);
            Puff { a, life, s: sz, vy }
        },
        |q| q.life,
        |q, age, _| {
            let rr = rad(1.0, w) * (0.8 + age * 0.5);
            let a = q.a + age * 3.0;
            let x = cx(1.0, t - age) + js::cos(a) * rr;
            let y = -ht - 2.0 + q.vy * age + js::sin(a) * rr * 0.25;
            smoke_puff(p, x, y, 1.0 - age / q.life, q.s, smoke, false, 1.0);
        },
    );
    floor_light(p, 0.0, 0.5, 40.0, 8.0, glow, 0.4);
    p.on(Layer::Back);
    embers(p, false);
    ring(p, false);

    p.on(Layer::Base);
    // the column: each pixel's place round the funnel picks its heat; spiral bands turn up it; licks at its edges
    let fl = 0.85 + 0.15 * nf(7.0, s + 1.0, 0.0);
    let mut y = 0.0;
    while y >= -ht * 1.2 {
        let v = -y / ht;
        let vv = js::min(1.0, v);
        let c = cx(vv, t);
        let r = rad(vv, w) * (1.0 + 0.08 * nf(3.0, s + 2.0, y * 0.1));
        let sp = spin(v, t, turns);
        // near the top the funnel comes apart into spiral strands of flame climbing past its rim
        let cut = clamp01((v - 0.72) / 0.42);
        let lick_l = 0.3 * js::max(0.0, pnoise(-y * 0.22 + ph * 18.0, 18.0, s + 3.0));
        let lick_r = 0.3 * js::max(0.0, pnoise(-y * 0.22 + ph * 18.0 + 9.0, 18.0, s + 4.0));
        let mut x = (c - r * 1.35).floor();
        while x <= (c + r * 1.35).ceil() {
            let dx = (x + 0.5 - c) / r;
            let edge = 1.0 + (if dx < 0.0 { lick_l } else { lick_r });
            if dx.abs() > edge {
                x += 1.0;
                continue;
            }
            let th = js::asin(clamp(dx, -1.0, 1.0));
            let depth = js::cos(th);
            let tear = 0.18 * pnoise(y * 0.45 + dx * 2.0 - ph * 30.0, 30.0, s + 6.0);
            let band = 0.5 + 0.5 * js::sin((th + sp + tear) * 3.0);
            let streak = band * band * band;
            if cut > 0.0 && band < 0.35 + cut * 0.6 + 0.1 * pnoise(x * 0.7 + ph * 20.0, 20.0, s + 5.0) {
                x += 1.0;
                continue;
            }
            // a darker body with thin bright streaks spiralling up it, hottest where it faces us, cooling up the column
            let mut heat = 0.22 + 0.36 * depth + 0.5 * streak - 0.22 * vv + 0.1 * (1.0 - vv) - 0.25 * cut;
            if dx.abs() > 1.0 {
                heat = 0.3 - (dx.abs() - 1.0) * 1.5;
            }
            heat *= fl;
            let col = if heat > 0.95 {
                h[0]
            } else if heat > 0.82 {
                h[1]
            } else if heat > 0.7 {
                h[2]
            } else if heat > 0.58 {
                h[3]
            } else if heat > 0.46 {
                h[4]
            } else if heat > 0.34 {
                h[5]
            } else if heat > 0.2 {
                h[6]
            } else {
                h[7]
            };
            p.px(x, y, col);
            x += 1.0;
        }
        if y % 10.0 == 0.0 && v <= 1.0 {
            p.glow(c, y, r * 2.0 + 8.0, glow, 0.22 * fl);
        }
        y -= 1.0;
    }

    // flame flung off the spinning sides, cooling as it flies, some into smoke
    looped(
        t,
        D,
        o.num("flames") as usize,
        s + 200.0,
        |r, _| {
            let v = r.range(0.05, 0.95);
            let side = r.sign();
            let sp = r.range(20.0, 50.0);
            let life = r.range(0.25, 0.5);
            let sz = r.range(1.4, 2.8);
            let ff = r.next();
            Fling { v, side, sp, life, s: sz, f: ff }
        },
        |q| q.life,
        |q, age, _| {
            let tb = t - age;
            let x0 = cx(q.v, tb) + q.side * rad(q.v, w);
            let y0 = -q.v * ht;
            let [x, y, _, _] = drift(x0, y0, q.side * q.sp, -q.sp * 0.6, age, 0.0, -60.0, 3.0, 3.0);
            fire_puff(p, x, y, 1.0 - age / q.life, q.s, q.f, &h, 0.1, -q.side * 0.6, -0.8);
        },
    );
    ring(p, true);
    embers(p, true);
    // light: the column's own glow and a wash round it
    p.glow(0.0, -ht * 0.5, 80.0, glow, 0.28 * fl);
    p.glow(0.0, -6.0, 18.0, h[2], 0.3 * fl);
}
