// The flame-puff, smoke and spark recipe is adapted from Sprite Fusion's open-source explosion
// (https://www.spritefusion.com/pixel-art-vfx/explosion), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{drift, fire_puff, flame_tongue, hot_first, looped, pnoise, smoke_puff, solid, spark, NoiseFor, LAYERS};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Flamethrower",
        desc: "A pressurised jet shooting right: a blue pilot at the nozzle, a tight stream with surges racing down it, a sputter, burning drops falling off, a tip that curls up into smoke.",
        tags: &["fire", "flamethrower", "stream", "weapon", "directional", "loop"],
        size: [184.0, 104.0],
        origin: [30.0, 60.0],
        duration: 1.6,
        loop_: true,
        fps: 30.0,
        bg: "dark",
        options: r##"{
            "palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "pilot": ["#1b2a8a", "#3a62e0", "#a8d4ff"],
            "reach": 112,
            "speed": 280,
            "puffs": 80,
            "licks": 13,
            "drops": 10,
            "cough": 12,
            "glow": 1,
            "seed": 3
        }"##,
        controls: &[
            Control { key: "reach", label: "Jet reach", group: "Jet", help: "How far the stream shoots before it curls up.", kind: ControlKind::Num { min: 50.0, max: 140.0, step: 2.0 } },
            Control { key: "speed", label: "Jet speed", group: "Jet", help: "How fast the fuel travels down the stream.", kind: ControlKind::Num { min: 150.0, max: 420.0, step: 10.0 } },
            Control { key: "licks", label: "Stream licks", group: "Jet", help: "Flames licking up off the burning fuel.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "puffs", label: "Tip puffs", group: "Tip", help: "Burning fuel curling up into smoke at the tip.", kind: ControlKind::Count { min: 0, max: 200 } },
            Control { key: "drops", label: "Burning drops", group: "Tip", help: "Drops shaken off the stream that arc down.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "cough", label: "Sputter sparks", group: "Sparks", help: "Sparks the nozzle spits when the jet coughs.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "glow", label: "Glow strength", group: "Light", help: "Strength of the light along the stream.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "palette", label: "Fire palette", group: "Colour", help: "Fire colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "pilot", label: "Pilot flame", group: "Colour", help: "Colours of the blue pilot at the nozzle.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const D: f64 = 1.6;
const NL: NoiseFor = NoiseFor(D);
// the sputter: the jet coughs once a loop, then surges back
const COUGH: f64 = 0.55;
fn flow(te: f64) -> f64 {
    let u = ((te % D) + D) % D;
    1.0 - smooth(COUGH, COUGH + 0.04, u) * (1.0 - smooth(COUGH + 0.1, COUGH + 0.16, u)) + 0.25 * js::exp(-js::pow((u - COUGH - 0.2) / 0.05, 2.0))
}

#[derive(Clone, Copy)]
struct Curl {
    a0: f64,
    r: f64,
    w: f64,
    up: f64,
    dx: f64,
    fl: f64,
    sl: f64,
    s: f64,
    f: f64,
    life: f64,
}
struct Drop {
    d: f64,
    vx: f64,
    vy: f64,
    life: f64,
}
struct Cough {
    born: f64,
    a: f64,
    v: f64,
    life: f64,
}
struct Blob {
    born: f64,
    v: f64,
    vy: f64,
    life: f64,
    s: f64,
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let f = fit(&o.ramp("palette"), 9);
    let h = hot_first(&f);
    let pl = fit(&o.ramp("pilot"), 3);
    let s = o.num("seed");
    let l_ = o.num("reach");
    let v_ = o.num("speed");
    let nf = |rate: f64, seed: f64, off: f64| NL.at(t, rate, seed, off);
    let glow = mix(mix(h[3], h[4], 0.5), WHITE, 0.25);
    let sparks = [h[1], h[2], h[4], h[5]];
    let smoke_c = mix(hex("#2a2430"), h[7], 0.3);
    // the stream's centre line: dead straight at the nozzle, sagging and wavering as it runs out
    let cy = |x: f64| 5.0 * js::pow(x / l_, 2.0) + nf(1.2, s + 9.0, x * 0.02) * 2.2 * js::pow(x / l_, 1.5);
    let width = |x: f64| (2.1 + 5.0 * js::pow(x / l_, 0.7)) * flow(t - x / v_);

    // the curl: where the stream runs out of push, burning fuel rolls up and back on itself and turns to smoke
    let mut fire: Vec<(f64, f64, f64, Curl, f64)> = Vec::new();
    let mut smoke: Vec<(f64, f64, f64, Curl)> = Vec::new();
    looped(
        t,
        D,
        o.num("puffs") as usize,
        s + 100.0,
        |r, _| {
            let a0 = r.range(-0.3, 0.5);
            let rr = r.range(9.0, 15.0);
            let w = r.range(5.0, 7.5);
            let up = r.range(4.0, 12.0);
            let dx = r.range(-6.0, 2.0);
            let fl = r.range(0.38, 0.62);
            let sl = r.range(0.6, 1.0);
            let sz = r.range(2.4, 4.4);
            let ff = r.next();
            Curl { a0, r: rr, w, up, dx, fl, sl, s: sz, f: ff, life: 1.6 }
        },
        |q| q.life,
        |q, age, _| {
            let tb = t - age;
            let k = flow(tb - l_ / v_);
            if k < 0.4 {
                return;
            }
            // round a curl: forward, up and back over the top, rising as it goes
            let x0 = l_ + q.dx;
            let y0 = cy(l_);
            let a = js::min(age, q.fl) * q.w + q.a0;
            let x = x0 + q.r * js::sin(a);
            let y = y0 - q.r * (1.0 - js::cos(a)) - q.up * age;
            if age < q.fl {
                fire.push((age / q.fl, x, y, *q, k));
                return;
            }
            if age - q.fl < q.sl {
                smoke.push(((age - q.fl) / q.sl, x - (age - q.fl) * 6.0, y - (age - q.fl) * 16.0, *q));
            }
        },
    );
    for &(u, x, y, q) in &smoke {
        smoke_puff(p, x, y, 1.0 - u, q.s * 1.2, smoke_c, true, 0.85);
    }
    fire.sort_by(|a, b| (b.0 - a.0).partial_cmp(&0.0).unwrap());
    for &(u, x, y, q, k) in &fire {
        fire_puff(p, x, y, 1.0 - u, q.s * (0.8 + 1.1 * u) * k, q.f, &h, 0.1, 0.0, -1.0);
    }

    // flames licking up off the burning fuel, riding along the stream, swept back by the wind of it
    for i in 0..o.num("licks") as i64 {
        let fi = i as f64;
        let n = (s * 3.0 + fi) * 19.0;
        let ph = (fi * 0.618 + t / D) % 1.0;
        let x = 10.0 + ph * (l_ - 14.0);
        let k = flow(t - x / v_);
        if k < 0.35 {
            continue;
        }
        let hh = (2.0 + 11.0 * (x / l_)) * (0.55 + 0.6 * (0.5 + 0.5 * nf(5.0, n + 1.0, 0.0))) * k * js::min(1.0, (1.0 - ph) * 6.0);
        flame_tongue(p, x, cy(x) - width(x) * 0.6, hh, 1.1 + 1.6 * (x / l_), -hh * 0.55, &nf, n, &h, LAYERS, 0.5, 1.1);
    }
    // the stream: a white core in yellow, orange and a red skin, surges racing down it
    let pp = js::round(D * 3.0);
    let lvl_c = [h[0], h[2], h[4], h[6], h[7]];
    let mut x = 0.0;
    while x <= l_ {
        let c = cy(x);
        let w = width(x) * (1.0 + 0.15 * pnoise(x * 0.4 - (t / D) * 24.0, 24.0, s + 4.0));
        if w < 0.4 {
            x += 1.0;
            continue;
        }
        let surge = if ((x * 0.035 - (t / D) * pp) % 1.0 + 1.0) % 1.0 < 0.12 { 1.0 } else { 0.0 };
        let mut y = (c - w - 1.0).floor();
        while y <= (c + w + 1.0).ceil() {
            let q = (y + 0.5 - c).abs() / w;
            if q <= 1.15 {
                // a white core near the nozzle cooling to yellow down the stream; ragged red skin
                let mut lvl = (if q < 0.3 {
                    0.0
                } else if q < 0.55 {
                    1.0
                } else if q < 0.78 {
                    2.0
                } else if q < 1.0 {
                    3.0
                } else {
                    4.0
                }) + (if x > l_ * 0.45 && q < 0.55 { 1.0 } else { 0.0 });
                lvl = js::max(0.0, js::min(4.0, lvl - surge));
                if !(lvl == 4.0 && pnoise(x * 0.5 + y * 7.3 - (t / D) * 40.0, 40.0, s + 6.0) < 0.0) {
                    p.px(x, y, lvl_c[lvl as usize]);
                }
            }
            y += 1.0;
        }
        // two hot strands twisting through the fuel, racing downstream
        for ph in [0.0, PI] {
            let a = x * 0.22 - (t / D) * PI * 2.0 * 9.0 + ph;
            let sy = c + js::sin(a) * w * 0.55;
            if js::cos(a) > -0.1 && w > 1.2 {
                p.px(x, sy, if js::cos(a) > 0.55 { h[0] } else { h[1] });
            }
        }
        x += 1.0;
    }
    // the pilot at the nozzle: a blue cone of gas where it lights
    let pk = flow(t);
    for xi in 0..6 {
        let x = xi as f64;
        for yi in -2..=2 {
            let y = yi as f64;
            if y.abs() <= 2.0 - x * 0.3 {
                p.px(
                    x,
                    y,
                    if y.abs() < 1.0 {
                        if x < 2.0 {
                            pl[2]
                        } else {
                            pl[1]
                        }
                    } else {
                        pl[0]
                    },
                );
            }
        }
    }
    solid(p, 1.0, 0.0, 1.6 * pk, WHITE);

    // burning drops shaken off the stream: they arc down trailing flame and burn out
    looped(
        t,
        D,
        o.num("drops") as usize,
        s + 200.0,
        |r, _| {
            let d = r.range(20.0, 95.0);
            let vx = r.range(0.3, 0.6);
            let vy = r.range(-25.0, 15.0);
            let life = r.range(0.35, 0.6);
            Drop { d, vx, vy, life }
        },
        |q| q.life,
        |q, age, _| {
            let tb = t - age;
            if flow(tb - q.d / v_) < 0.5 {
                return;
            }
            let cyd = cy(q.d);
            let at = |a: f64| drift(q.d, cyd, v_ * q.vx, q.vy, a, 0.0, 260.0, 1.2, 0.5);
            let mut j = 4.0;
            while j >= 1.0 {
                let a = age - j * 0.035;
                if a >= 0.0 {
                    let [x, y, _, _] = at(a);
                    fire_puff(p, x, y, 1.0 - js::min(0.99, j * 0.18 + age / q.life * 0.4), 1.8 - j * 0.25, 0.3, &h, 0.06, 0.0, -1.0);
                }
                j -= 1.0;
            }
            let [x, y, _, _] = at(age);
            let k = 1.0 - age / q.life;
            p.px(x, y, if k > 0.5 { h[0] } else { h[2] });
            p.px(x + 1.0, y, h[3]);
            p.glow(x, y, 6.0, h[3], 0.45 * k);
        },
    );
    // the cough: when the jet sputters the nozzle spits sparks and a puff of smoke
    looped(
        t,
        D,
        o.num("cough") as usize,
        s + 300.0,
        |r, _| {
            let born = COUGH + r.range(0.0, 0.08);
            let a = r.range(-0.8, 0.8);
            let v = r.range(120.0, 240.0);
            let life = r.range(0.2, 0.45);
            Cough { born, a, v, life }
        },
        |q| q.life,
        |q, age, _| {
            let u = ((t - age) % D + D) % D;
            if (u - q.born).abs() > 0.06 {
                return;
            }
            let [x, y, vx, vy] = drift(4.0, 0.0, js::cos(q.a) * q.v, js::sin(q.a) * q.v, age, 0.0, 300.0, 2.5, 2.5);
            spark(p, x, y, vx, vy, 1.0 - age / q.life, &sparks);
        },
    );
    // and spits a few blobs of burning fuel that fall short
    looped(
        t,
        D,
        5,
        s + 350.0,
        |r, _| {
            let born = COUGH + r.range(0.01, 0.1);
            let v = r.range(90.0, 170.0);
            let vy = r.range(-30.0, 10.0);
            let life = r.range(0.25, 0.4);
            let sz = r.range(1.6, 2.6);
            Blob { born, v, vy, life, s: sz }
        },
        |q| q.life,
        |q, age, _| {
            let u = ((t - age) % D + D) % D;
            if (u - q.born).abs() > 0.05 {
                return;
            }
            let [x, y, _, _] = drift(4.0, 0.0, q.v, q.vy, age, 0.0, 200.0, 2.0, 1.0);
            fire_puff(p, x, y, 1.0 - age / q.life, q.s, 0.2, &h, 0.1, -0.86, -0.5);
        },
    );
    {
        let u = ((t % D) + D) % D;
        let a = u - COUGH;
        if a > 0.0 && a < 0.7 {
            smoke_puff(p, 8.0 + a * 20.0, -a * 18.0, 1.0 - a / 0.7, 3.0, smoke_c, false, 0.8);
        }
    }

    // light: the pilot, the stream, the burning tip
    let gl = o.num("glow");
    p.glow(2.0, 0.0, 34.0 * pk, glow, 0.8 * gl * pk);
    p.glow(2.0, 0.0, 9.0, pl[2], 0.45 * gl * pk);
    let mut d = 8.0;
    while d <= l_ {
        p.glow(d, cy(d), 12.0 + d * 0.16, glow, 0.3 * gl * flow(t - d / v_));
        d += 8.0;
    }
    p.glow(l_, cy(l_) - 10.0, 52.0, glow, 0.34 * gl * flow(t - l_ / v_));
}
