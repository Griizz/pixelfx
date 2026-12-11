// The flame-puff, smoke and spark recipe is adapted from Sprite Fusion's open-source explosion
// (https://www.spritefusion.com/pixel-art-vfx/explosion), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{between, drift, fire_puff, flame_tongue, hot_first, looped, pnoise, puff_r, smoke_puff, smoke_r, solid, spark, tongue_box, NoiseFor, Span, LAYERS, SPARK_R};
use pixelfx::core::bounds::{self, box_reach, glow_radius, reach, Fly};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Flamethrower",
        desc: "A pressurised jet shooting right: a blue pilot at the nozzle, a tight stream with surges racing down it, a sputter, burning drops falling off, a tip that curls up into smoke.",
        tags: &["fire", "flamethrower", "stream", "weapon", "directional", "loop"],
        geometry,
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
    1.0 - smooth(COUGH, COUGH + 0.04, u) * (1.0 - smooth(COUGH + 0.1, COUGH + 0.16, u)) + SURGE * js::exp(-js::pow((u - COUGH - 0.2) / 0.05, 2.0))
}
// the flow surges to `1 + SURGE` once the cough is over
const SURGE: f64 = 0.25;
// the centre line sags by `SAG` and wavers by `WAVER` by the tip; the stream is `WIDTH.0 + WIDTH.1 (x / reach)^WIDTH.2`
// wide, its skin ragged by `SKIN`
const SAG: f64 = 5.0;
const WAVER: f64 = 2.2;
const WIDTH: (f64, f64, f64) = (2.1, 5.0, 0.7);
const SKIN: f64 = 0.15;
// licks: where they start and how far short of the reach they stop, height (base, by how far along), how much it varies,
// width (base, by how far along), lean, how far down the stream's width they root
const LICK_X0: f64 = 10.0;
const LICK_END: f64 = 14.0;
const LICK_H: (f64, f64) = (2.0, 11.0);
const LICK_VAR: (f64, f64) = (0.55, 0.6);
const LICK_W: (f64, f64) = (1.1, 1.6);
const LICK_LEAN: f64 = 0.55;
const LICK_ROOT: f64 = 0.6;
// the curl at the tip: start angle, radius, turn rate, rise, how far from the reach, life as fire, as smoke, size, life,
// swell of the fire (base, by life), what the smoke drifts back and up by and how much bigger it is drawn
const CURL_A0: Span = [-0.3, 0.5];
const CURL_R: Span = [9.0, 15.0];
const CURL_W: Span = [5.0, 7.5];
const CURL_UP: Span = [4.0, 12.0];
const CURL_DX: Span = [-6.0, 2.0];
const CURL_FL: Span = [0.38, 0.62];
const CURL_SL: Span = [0.6, 1.0];
const CURL_SIZE: Span = [2.4, 4.4];
const CURL_LIFE: f64 = 1.6;
const CURL_SWELL: (f64, f64) = (0.8, 1.1);
const CURL_SMOKE: (f64, f64, f64) = (6.0, 16.0, 1.2);
// drops: how far along they leave, speed share, sideways speed, life, drift (fall, drag x, drag y), light
const DROP_D: Span = [20.0, 95.0];
const DROP_VX: Span = [0.3, 0.6];
const DROP_VY: Span = [-25.0, 15.0];
const DROP_LIFE: Span = [0.35, 0.6];
const DROP_PULL: (f64, f64, f64) = (260.0, 1.2, 0.5);
const DROP_GLOW: f64 = 6.0;
// the cough's sparks (where they leave, aim, speed, life, drift, how late after the cough) and blobs (speed, sideways
// speed, life, size, drift)
const COUGH_X: f64 = 4.0;
const COUGH_A: f64 = 0.8;
const COUGH_V: Span = [120.0, 240.0];
const COUGH_LIFE: Span = [0.2, 0.45];
const COUGH_BORN: f64 = 0.08;
const COUGH_PULL: (f64, f64, f64) = (300.0, 2.5, 2.5);
const BLOB_V: Span = [90.0, 170.0];
const BLOB_VY: Span = [-30.0, 10.0];
const BLOB_LIFE: Span = [0.25, 0.4];
const BLOB_SIZE: Span = [1.6, 2.6];
const BLOB_PULL: (f64, f64, f64) = (200.0, 2.0, 1.0);
// the smoke spat at the cough: how long, where, how far it drifts (across, up), size
const SPIT: (f64, f64, f64, f64, f64) = (0.7, 8.0, 20.0, 18.0, 3.0);
// the light: the pilot's (x, radius, strength), its core (radius, strength), along the stream (from, base radius, radius
// per distance, strength, step), the tip (above the stream, radius, strength)
const LIGHT_PILOT: (f64, f64, f64) = (2.0, 34.0, 0.8);
const LIGHT_CORE: (f64, f64) = (9.0, 0.45);
const LIGHT_ALONG: (f64, f64, f64, f64, f64) = (8.0, 12.0, 0.16, 0.3, 8.0);
const LIGHT_TIP: (f64, f64, f64) = (-10.0, 52.0, 0.34);
// the flow is at most this
const FLOW_MAX: f64 = 1.0 + SURGE;

// the nozzle, the stream along its sagging, wavering line, the curl at its tip, drops, sparks and the light along it
fn geometry(o: &Opts) -> Geometry {
    let (l, v, gl) = (o.num("reach"), o.num("speed"), o.num("glow"));
    let on = |key: &str| o.num(key) > 0.0;
    let line = |u: f64| [-WAVER * js::pow(u, 1.5), SAG * u * u + WAVER * js::pow(u, 1.5)];
    // the stream, drawn within a width of its line
    let wide = (WIDTH.0 + WIDTH.1) * FLOW_MAX * (1.0 + SKIN) + 2.0;
    let end = line(1.0);
    let mut e = Extent::new(1.0, -end[0] + wide, l + 1.0, end[1] + wide);
    e = e.union(box_reach(0.0, -2.0, 6.0, 2.0));
    if on("licks") {
        let hh = (LICK_H.0 + LICK_H.1) * (LICK_VAR.0 + LICK_VAR.1) * FLOW_MAX;
        let root = Extent::new(-LICK_X0, -end[0] + LICK_ROOT * wide, l, end[1]);
        e = e.union(root.plus(tongue_box(0.0, 0.0, hh, LICK_W.0 + LICK_W.1, LICK_LEAN * hh, 0.5, 1.1)));
    }
    if on("puffs") {
        let k = FLOW_MAX;
        let size = CURL_SIZE[1] * (CURL_SWELL.0 + CURL_SWELL.1) * k;
        let sweep = [-CURL_R[1], CURL_R[1]];
        let (x0, y0) = ([l + CURL_DX[0], l + CURL_DX[1]], line(1.0));
        let (y0lo, y0hi) = (y0[0], y0[1]);
        let up = CURL_UP[1];
        let fire = Extent::new(-(x0[0] + sweep[0]), -(y0lo - 2.0 * CURL_R[1] - up * CURL_FL[1]), x0[1] + sweep[1], y0hi);
        e = e.union(fire.grow(puff_r(size, 0.1)));
        let out = CURL_SL[1];
        let smoke = Extent::new(-(x0[0] + sweep[0] - CURL_SMOKE.0 * out), -(y0lo - 2.0 * CURL_R[1] - up * CURL_LIFE - CURL_SMOKE.1 * out), x0[1] + sweep[1], y0hi);
        e = e.union(smoke.grow(smoke_r(CURL_SIZE[1] * CURL_SMOKE.2, true)));
    }
    if on("drops") {
        let u = DROP_D[1] / l;
        let (ylo, yhi) = (-WAVER * js::pow(u, 1.5), SAG * u * u + WAVER * js::pow(u, 1.5));
        let b = bounds::drift(&Fly::over(DROP_D, [ylo, yhi], [v * DROP_VX[0], v * DROP_VX[1]], DROP_VY, DROP_LIFE[1]), [0.0; 2], [DROP_PULL.0; 2], DROP_PULL.1, DROP_PULL.2);
        e = e.union(b.grow(puff_r(1.8, 0.06).max(DROP_GLOW) + 1.0));
    }
    if on("cough") {
        let b = bounds::drift(&Fly::over([COUGH_X; 2], [0.0; 2], [js::cos(COUGH_A) * COUGH_V[0], COUGH_V[1]], [-js::sin(COUGH_A) * COUGH_V[1], js::sin(COUGH_A) * COUGH_V[1]], COUGH_LIFE[1]), [0.0; 2], [COUGH_PULL.0; 2], COUGH_PULL.1, COUGH_PULL.2);
        e = e.union(b.grow(SPARK_R));
    }
    let blob = bounds::drift(&Fly::over([COUGH_X; 2], [0.0; 2], BLOB_V, BLOB_VY, BLOB_LIFE[1]), [0.0; 2], [BLOB_PULL.0; 2], BLOB_PULL.1, BLOB_PULL.2);
    e = e.union(blob.grow(puff_r(BLOB_SIZE[1], 0.1)));
    e = e.union(Extent::new(-SPIT.1, SPIT.0 * SPIT.3, SPIT.1 + SPIT.0 * SPIT.2, 0.0).grow(smoke_r(SPIT.4, false)));
    // the light
    let lit = |r: f64, k: f64| glow_radius(r, k * FLOW_MAX * gl);
    e = e.union(reach(LIGHT_PILOT.0, 0.0, lit(LIGHT_PILOT.1 * FLOW_MAX, LIGHT_PILOT.2))).union(reach(LIGHT_PILOT.0, 0.0, lit(LIGHT_CORE.0, LIGHT_CORE.1)));
    let mut d = LIGHT_ALONG.0;
    while d <= l {
        let [ylo, yhi] = line(d / l);
        let r = lit(LIGHT_ALONG.1 + d * LIGHT_ALONG.2, LIGHT_ALONG.3);
        e = e.union(reach(d, ylo, r)).union(reach(d, yhi, r));
        d += LIGHT_ALONG.4;
    }
    let tip = line(1.0);
    let r = lit(LIGHT_TIP.1, LIGHT_TIP.2);
    e = e.union(reach(l, tip[0] + LIGHT_TIP.0, r)).union(reach(l, tip[1] + LIGHT_TIP.0, r));
    e.slack().geometry()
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
    let cy = |x: f64| SAG * js::pow(x / l_, 2.0) + nf(1.2, s + 9.0, x * 0.02) * WAVER * js::pow(x / l_, 1.5);
    let width = |x: f64| (WIDTH.0 + WIDTH.1 * js::pow(x / l_, WIDTH.2)) * flow(t - x / v_);

    // the curl: where the stream runs out of push, burning fuel rolls up and back on itself and turns to smoke
    let mut fire: Vec<(f64, f64, f64, Curl, f64)> = Vec::new();
    let mut smoke: Vec<(f64, f64, f64, Curl)> = Vec::new();
    looped(
        t,
        D,
        o.num("puffs") as usize,
        s + 100.0,
        |r, _| {
            let a0 = between(r, CURL_A0);
            let rr = between(r, CURL_R);
            let w = between(r, CURL_W);
            let up = between(r, CURL_UP);
            let dx = between(r, CURL_DX);
            let fl = between(r, CURL_FL);
            let sl = between(r, CURL_SL);
            let sz = between(r, CURL_SIZE);
            let ff = r.next();
            Curl { a0, r: rr, w, up, dx, fl, sl, s: sz, f: ff, life: CURL_LIFE }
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
                smoke.push(((age - q.fl) / q.sl, x - (age - q.fl) * CURL_SMOKE.0, y - (age - q.fl) * CURL_SMOKE.1, *q));
            }
        },
    );
    for &(u, x, y, q) in &smoke {
        smoke_puff(p, x, y, 1.0 - u, q.s * CURL_SMOKE.2, smoke_c, true, 0.85);
    }
    fire.sort_by(|a, b| (b.0 - a.0).partial_cmp(&0.0).unwrap());
    for &(u, x, y, q, k) in &fire {
        fire_puff(p, x, y, 1.0 - u, q.s * (CURL_SWELL.0 + CURL_SWELL.1 * u) * k, q.f, &h, 0.1, 0.0, -1.0);
    }

    // flames licking up off the burning fuel, riding along the stream, swept back by the wind of it
    for i in 0..o.num("licks") as i64 {
        let fi = i as f64;
        let n = (s * 3.0 + fi) * 19.0;
        let ph = (fi * 0.618 + t / D) % 1.0;
        let x = LICK_X0 + ph * (l_ - LICK_END);
        let k = flow(t - x / v_);
        if k < 0.35 {
            continue;
        }
        let hh = (LICK_H.0 + LICK_H.1 * (x / l_)) * (LICK_VAR.0 + LICK_VAR.1 * (0.5 + 0.5 * nf(5.0, n + 1.0, 0.0))) * k * js::min(1.0, (1.0 - ph) * 6.0);
        flame_tongue(p, x, cy(x) - width(x) * LICK_ROOT, hh, LICK_W.0 + LICK_W.1 * (x / l_), -hh * LICK_LEAN, &nf, n, &h, LAYERS, 0.5, 1.1);
    }
    // the stream: a white core in yellow, orange and a red skin, surges racing down it
    let pp = js::round(D * 3.0);
    let lvl_c = [h[0], h[2], h[4], h[6], h[7]];
    let mut x = 0.0;
    while x <= l_ {
        let c = cy(x);
        let w = width(x) * (1.0 + SKIN * pnoise(x * 0.4 - (t / D) * 24.0, 24.0, s + 4.0));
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
            let d = between(r, DROP_D);
            let vx = between(r, DROP_VX);
            let vy = between(r, DROP_VY);
            let life = between(r, DROP_LIFE);
            Drop { d, vx, vy, life }
        },
        |q| q.life,
        |q, age, _| {
            let tb = t - age;
            if flow(tb - q.d / v_) < 0.5 {
                return;
            }
            let cyd = cy(q.d);
            let at = |a: f64| drift(q.d, cyd, v_ * q.vx, q.vy, a, 0.0, DROP_PULL.0, DROP_PULL.1, DROP_PULL.2);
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
            p.glow(x, y, DROP_GLOW, h[3], 0.45 * k);
        },
    );
    // the cough: when the jet sputters the nozzle spits sparks and a puff of smoke
    looped(
        t,
        D,
        o.num("cough") as usize,
        s + 300.0,
        |r, _| {
            let born = COUGH + r.range(0.0, COUGH_BORN);
            let a = r.range(-COUGH_A, COUGH_A);
            let v = between(r, COUGH_V);
            let life = between(r, COUGH_LIFE);
            Cough { born, a, v, life }
        },
        |q| q.life,
        |q, age, _| {
            let u = ((t - age) % D + D) % D;
            if (u - q.born).abs() > 0.06 {
                return;
            }
            let [x, y, vx, vy] = drift(COUGH_X, 0.0, js::cos(q.a) * q.v, js::sin(q.a) * q.v, age, 0.0, COUGH_PULL.0, COUGH_PULL.1, COUGH_PULL.2);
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
            let v = between(r, BLOB_V);
            let vy = between(r, BLOB_VY);
            let life = between(r, BLOB_LIFE);
            let sz = between(r, BLOB_SIZE);
            Blob { born, v, vy, life, s: sz }
        },
        |q| q.life,
        |q, age, _| {
            let u = ((t - age) % D + D) % D;
            if (u - q.born).abs() > 0.05 {
                return;
            }
            let [x, y, _, _] = drift(COUGH_X, 0.0, q.v, q.vy, age, 0.0, BLOB_PULL.0, BLOB_PULL.1, BLOB_PULL.2);
            fire_puff(p, x, y, 1.0 - age / q.life, q.s, 0.2, &h, 0.1, -0.86, -0.5);
        },
    );
    {
        let u = ((t % D) + D) % D;
        let a = u - COUGH;
        if a > 0.0 && a < SPIT.0 {
            smoke_puff(p, SPIT.1 + a * SPIT.2, -a * SPIT.3, 1.0 - a / SPIT.0, SPIT.4, smoke_c, false, 0.8);
        }
    }

    // light: the pilot, the stream, the burning tip
    let gl = o.num("glow");
    p.glow(LIGHT_PILOT.0, 0.0, LIGHT_PILOT.1 * pk, glow, LIGHT_PILOT.2 * gl * pk);
    p.glow(LIGHT_PILOT.0, 0.0, LIGHT_CORE.0, pl[2], LIGHT_CORE.1 * gl * pk);
    let mut d = LIGHT_ALONG.0;
    while d <= l_ {
        p.glow(d, cy(d), LIGHT_ALONG.1 + d * LIGHT_ALONG.2, glow, LIGHT_ALONG.3 * gl * flow(t - d / v_));
        d += LIGHT_ALONG.4;
    }
    p.glow(l_, cy(l_) + LIGHT_TIP.0, LIGHT_TIP.1, glow, LIGHT_TIP.2 * gl * flow(t - l_ / v_));
}
