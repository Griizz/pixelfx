// The flame-puff, smoke and spark recipe is adapted from Sprite Fusion's open-source explosion
// (https://www.spritefusion.com/pixel-art-vfx/explosion), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{drift, ember, fire_puff, flame_blade, flame_tongue, hot_first, looped, smoke_puff, spark, Layers, NoiseFor, BACK_LAYERS, LAYERS};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Fire breath",
        desc: "A roaring cone of fire streaming right from the mouth: white-hot at the lips, billowing out and cooling to red and smoke at its edges, sparks thrown out ahead.",
        tags: &["fire", "breath", "dragon", "stream", "cone", "directional", "loop"],
        size: [160.0, 116.0],
        origin: [12.0, 72.0],
        duration: 1.5,
        loop_: true,
        fps: 30.0,
        bg: "dark",
        options: r##"{
            "palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "spread": 0.24,
            "speed": 320,
            "puffs": 260,
            "streaks": 70,
            "sparks": 40,
            "embers": 18,
            "licks": 6,
            "glow": 1,
            "seed": 6
        }"##,
        controls: &[
            Control { key: "spread", label: "Cone spread", group: "Cone", help: "How widely the cone opens.", kind: ControlKind::Num { min: 0.05, max: 0.4, step: 0.01 } },
            Control { key: "speed", label: "Breath speed", group: "Cone", help: "How fast the stream is blown out.", kind: ControlKind::Num { min: 150.0, max: 380.0, step: 10.0 } },
            Control { key: "puffs", label: "Flame puffs", group: "Cone", help: "Puffs of flame blown out of the mouth.", kind: ControlKind::Count { min: 60, max: 500 } },
            Control { key: "licks", label: "Edge licks", group: "Cone", help: "Licks curling off the edges of the cone.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "streaks", label: "Roar streaks", group: "Sparks", help: "Bright streaks racing through the heart.", kind: ControlKind::Count { min: 0, max: 200 } },
            Control { key: "sparks", label: "Sparks", group: "Sparks", help: "Sparks flung out ahead and falling.", kind: ControlKind::Count { min: 0, max: 120 } },
            Control { key: "embers", label: "Embers", group: "Sparks", help: "Embers lifting off the far end.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "glow", label: "Glow strength", group: "Light", help: "Strength of the light along the cone.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "palette", label: "Fire palette", group: "Colour", help: "Fire colours, dark to bright.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const D: f64 = 1.5;
const NL: NoiseFor = NoiseFor(D);
// the dying licks: red and deep orange, no white heart
const COOL_LAYERS: Layers = &[[1.0, 1.0, 7.0], [0.72, 0.82, 6.0], [0.44, 0.58, 5.0]];
// the jet at the lips: [length, half-width, angle]
const JET: [[f64; 3]; 4] = [[42.0, 4.2, 0.0], [32.0, 3.8, -0.08], [30.0, 3.8, 0.08], [20.0, 4.6, 0.0]];

#[derive(Clone, Copy)]
struct Puff {
    e: f64,
    sp: f64,
    fl: f64,
    sm: bool,
    sl: f64,
    s: f64,
    f: f64,
    ox: f64,
    life: f64,
}
struct Streak {
    e: f64,
    v: f64,
    life: f64,
    l: f64,
}
struct Spk {
    d: f64,
    e: f64,
    v: f64,
    life: f64,
}
struct Emb {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    life: f64,
    s: f64,
    ph: f64,
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let f = fit(&o.ramp("palette"), 9);
    let h = hot_first(&f);
    let s = o.num("seed");
    let a_ = o.num("spread");
    let v_ = o.num("speed");
    let nf = |rate: f64, seed: f64, off: f64| NL.at(t, rate, seed, off);
    let glow = mix(mix(h[3], h[4], 0.5), WHITE, 0.25);
    let smoke_c = mix(hex("#5b5566"), h[6], 0.3);
    let sparks = [h[1], h[2], h[4], h[5]];
    let emb = [h[1], h[2], h[4], h[6]];
    // the roar: the stream surges and the cone sways a little
    let roar = |tt: f64| 0.85 + 0.15 * NL.at(tt, 3.0, s + 1.0, 0.0);
    let sway = |tt: f64| NL.at(tt, 1.3, s + 2.0, 0.0) * 0.05;

    // the cone: puffs of flame blown out of the mouth that slow, swell, rise and cool
    let mut fire: Vec<(f64, f64, f64, Puff)> = Vec::new();
    let mut smoke: Vec<(f64, f64, f64, Puff)> = Vec::new();
    looped(
        t,
        D,
        o.num("puffs") as usize,
        s + 100.0,
        |r, _| {
            let e = r.range(-1.0, 1.0);
            let fl = r.range(0.42, 0.8) * (1.0 - 0.3 * e.abs());
            let sm = r.chance(0.2 + 0.4 * e.abs());
            let sp = r.range(0.75, 1.1);
            let sl = r.range(0.5, 0.85);
            let sz = r.range(3.0, 5.2);
            let ff = r.next();
            let ox = r.range(4.0, 10.0);
            Puff { e, sp, fl, sm, sl, s: sz, f: ff, ox, life: fl + (if sm { 0.85 } else { 0.0 }) }
        },
        |q| q.life,
        |q, age, _| {
            let tb = t - age;
            let a = q.e * a_ + sway(tb) - 0.04;
            let v = v_ * q.sp * roar(tb);
            let ta = js::min(age, q.fl);
            let [x, y, vx, vy] = drift(q.ox, q.e * 1.5, js::cos(a) * v, js::sin(a) * v, ta, 0.0, -100.0, 2.0, 2.4);
            if age < q.fl {
                fire.push((age, x, y, *q));
                return;
            }
            if !q.sm || age - q.fl > q.sl {
                return;
            }
            let sa = age - q.fl;
            let [sx, sy, _, _] = drift(x, y, vx * 0.5, vy * 0.6 - 8.0, sa, 0.0, -26.0, 1.8, 1.2);
            smoke.push((sa, sx, sy, *q));
        },
    );
    for &(sa, x, y, q) in &smoke {
        smoke_puff(p, x, y, 1.0 - sa / q.sl, q.s * 1.1, smoke_c, true, 0.7);
    }
    fire.sort_by(|a, b| (b.0 - a.0).partial_cmp(&0.0).unwrap());
    for &(age, x, y, q) in &fire {
        let u = age / q.fl;
        let edge = q.e.abs();
        let size = q.s * (0.75 + 1.6 * u);
        // the heart of the stream stays hot longer than its edges
        let heat = js::min(0.999, js::pow(u, 1.5) * (0.85 + 0.2 * edge) + 0.3 * edge * edge);
        let tear = clamp01((u - 0.32) / 0.2);
        fire_puff(p, x, y, 1.0 - heat, size * (1.0 - 0.55 * tear), q.f, &h, 0.1, -0.5, -0.86);
        if tear > 0.0 {
            let n = (q.f * 1e5).floor();
            let hh = size * (1.5 + 0.5 * nf(4.0, n, 0.0)) * (1.2 - heat * 0.6) * tear;
            let layers = if heat < 0.45 {
                LAYERS
            } else if heat < 0.72 {
                BACK_LAYERS
            } else {
                COOL_LAYERS
            };
            flame_tongue(p, x, y + size * 0.3, hh, size * 0.5 * (1.1 - heat * 0.5), -hh * 0.4 + nf(2.5, n + 1.0, 0.0) * 2.0, &nf, n, &h, layers, 0.5, 1.1);
        }
    }
    // licks curling off the edges of the cone
    for i in 0..o.num("licks") as usize {
        let n = (s * 3.0 + i as f64) * 19.0;
        let side = if i % 2 != 0 { 1.0 } else { -1.0 };
        let d = 18.0 + (i >> 1) as f64 * 16.0 + nf(2.0, n, 0.0) * 4.0;
        let l = (9.0 + 5.0 * (0.5 + 0.5 * nf(5.0, n + 1.0, 0.0))) * (1.0 - d / 120.0);
        let ex = d;
        let ey = side * d * a_ * 0.85 - d * 0.06;
        flame_blade(p, ex, ey, 0.75, side * 0.45 - 0.48, l, 1.6 + l * 0.08, -side * 3.0, &nf, n, &h, LAYERS, 0.5, 1.1);
    }
    // the roar: bright streaks racing out through the heart of the cone
    looped(
        t,
        D,
        o.num("streaks") as usize,
        s + 250.0,
        |r, _| {
            let e = r.range(-0.6, 0.6);
            let v = r.range(330.0, 470.0);
            let life = r.range(0.12, 0.26);
            let l = r.range(4.0, 9.0);
            Streak { e, v, life, l }
        },
        |q| q.life,
        |q, age, _| {
            let a = q.e * a_ - 0.03;
            let [x, y, vx, vy] = drift(6.0, q.e * 2.0, js::cos(a) * q.v, js::sin(a) * q.v, age, 0.0, -60.0, 2.0, 2.0);
            let sp = js::hypot(vx, vy);
            let k = 1.0 - age / q.life;
            let l = q.l * (sp / 400.0);
            let (h0, h1, h2, h3) = (h[0], h[1], h[2], h[3]);
            p.line(
                x - (vx / sp) * l,
                y - (vy / sp) * l,
                x,
                y,
                move |u: f64| {
                    if u > 0.6 {
                        if k > 0.5 {
                            h0
                        } else {
                            h1
                        }
                    } else if k > 0.5 {
                        h2
                    } else {
                        h3
                    }
                },
                1.0,
            );
        },
    );
    // the jet at the lips: white-hot, overlapping tongues that flutter as the breath roars
    for (i, &[len, w, a]) in JET.iter().enumerate() {
        let n = (s * 5.0 + i as f64) * 17.0;
        let l = len * roar(t) * (0.85 + 0.2 * nf(5.0, n, 0.0));
        let aa = a + sway(t);
        flame_blade(p, 0.0, 0.0, js::cos(aa), js::sin(aa), l, w, nf(3.0, n + 3.0, 0.0) * 3.0, &nf, n, &h, LAYERS, 0.5, 1.5);
    }

    // sparks flung out ahead and falling; embers lifting off the far end
    looped(
        t,
        D,
        o.num("sparks") as usize,
        s + 300.0,
        |r, _| {
            let d = r.range(4.0, 60.0);
            let e = r.range(-1.0, 1.0);
            let v = r.range(140.0, 280.0);
            let life = r.range(0.25, 0.55);
            Spk { d, e, v, life }
        },
        |q| q.life,
        |q, age, _| {
            let a = q.e * a_ * 1.8 - 0.12;
            let [x, y, vx, vy] = drift(q.d, q.e * q.d * a_, js::cos(a) * q.v, js::sin(a) * q.v - 30.0, age, 0.0, 190.0, 2.0, 2.0);
            spark(p, x, y, vx, vy, 1.0 - age / q.life, &sparks);
        },
    );
    looped(
        t,
        D,
        o.num("embers") as usize,
        s + 400.0,
        |r, _| {
            let x = r.range(50.0, 100.0);
            let y = r.range(-14.0, 6.0);
            let vx = r.range(10.0, 40.0);
            let vy = -r.range(20.0, 50.0);
            let life = r.range(0.8, 1.4);
            let sz = if r.chance(0.2) { 2.0 } else { 1.0 };
            let ph = r.range(0.0, 6.3);
            Emb { x, y, vx, vy, life, s: sz, ph }
        },
        |q| q.life,
        |q, age, _| {
            let [x, y, _, _] = drift(q.x, q.y, q.vx, q.vy, age, 0.0, -30.0, 1.6, 1.6);
            ember(p, x + 5.0 * (js::sin(age * 2.3 + q.ph) - js::sin(q.ph)), y, 1.0 - age / q.life, q.s, &emb, age * 40.0 + q.ph);
        },
    );

    // light: a flare at the lips, light all along the cone widening with it, a broad halo
    let k = roar(t);
    let gl = o.num("glow");
    p.glow(3.0, 0.0, 34.0 * k, glow, 0.75 * gl * k);
    p.glow(3.0, 0.0, 10.0, h[0], 0.55 * gl);
    let mut d = 10.0;
    while d < 126.0 {
        p.glow(d, -d * 0.1, 10.0 + d * 0.2, glow, 0.32 * gl * k * (1.0 - d / 150.0));
        d += 8.0;
    }
    p.glow(64.0, -12.0, 96.0, glow, 0.16 * gl * k);
}
