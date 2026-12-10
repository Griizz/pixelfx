// The flame-puff, smoke and spark recipe is adapted from Sprite Fusion's open-source explosion
// (https://www.spritefusion.com/pixel-art-vfx/explosion), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{drift, ember, fire_puff, flame_blade, hot_first, looped, pnoise, smoke_puff, spark, NoiseFor, LAYERS};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Fireball",
        desc: "A fireball flying right: a churning white-hot head with a corona of flame, a long torn tail of flame puffs cooling into smoke, embers shed behind.",
        tags: &["fire", "fireball", "projectile", "magic", "directional", "loop"],
        size: [136.0, 56.0],
        origin: [112.0, 28.0],
        duration: 1.2,
        loop_: true,
        fps: 30.0,
        bg: "dark",
        options: r##"{
            "palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "radius": 5,
            "speed": 120,
            "tail": 1,
            "puffs": 130,
            "motes": 26,
            "embers": 30,
            "glow": 1,
            "seed": 5
        }"##,
        controls: &[
            Control { key: "radius", label: "Head size", group: "Head", help: "Radius of the fireball's head.", kind: ControlKind::Num { min: 2.0, max: 8.0, step: 0.5 } },
            Control { key: "speed", label: "Flight speed", group: "Tail", help: "How fast it flies, and so how far the tail trails.", kind: ControlKind::Num { min: 60.0, max: 220.0, step: 5.0 } },
            Control { key: "tail", label: "Tail length", group: "Tail", help: "Length of the flame streaming off the head.", kind: ControlKind::Num { min: 0.4, max: 1.6, step: 0.05 } },
            Control { key: "puffs", label: "Tail puffs", group: "Tail", help: "Flame puffs thrown off the back.", kind: ControlKind::Count { min: 20, max: 300 } },
            Control { key: "motes", label: "Skin motes", group: "Sparks", help: "Hot streaks flicked off the head.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "embers", label: "Embers", group: "Sparks", help: "Embers and sparks left behind.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "glow", label: "Glow strength", group: "Light", help: "Strength of the halo round the head.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "palette", label: "Fire palette", group: "Colour", help: "Fire colours, dark to bright.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const D: f64 = 1.2;
const NL: NoiseFor = NoiseFor(D);
// the comet body: tongues rooted in the head streaming back, the longest behind [length, half-width, y offset]
const BODY: [[f64; 3]; 4] = [[30.0, 4.2, 0.0], [23.0, 4.4, -1.6], [22.0, 4.4, 1.6], [15.0, 4.6, 0.0]];
// the corona: thin licks peeling back off the head [angle on the head (0 is the nose), length, half-width]
const CORONA: [[f64; 3]; 6] = [[-1.3, 6.0, 1.1], [-1.8, 8.0, 1.2], [-2.3, 7.0, 1.1], [1.3, 6.0, 1.1], [1.8, 8.0, 1.2], [2.3, 7.0, 1.1]];

// the head: a ball whose outline churns and whose heat swirls in a spiral, white at the heart, swept back
#[allow(clippy::too_many_arguments)]
fn head(p: &mut Painter, h: &[u32], t: f64, r0: f64, s: f64, hx: f64, hy: f64) {
    let ph = t / D;
    p.shade(hx - r0 * 2.4, hy - r0 * 1.7, hx + r0 * 1.5, hy + r0 * 1.7, |x, y, _| {
        let x = x - hx;
        let y = y - hy;
        let d = js::hypot(x, y);
        let th = js::atan2(y, x);
        let back = js::max(0.0, -js::cos(th));
        let a = th / TAU;
        let bump = 0.55 * pnoise(a * 9.0 + ph * 9.0, 9.0, s) + 0.35 * pnoise(a * 5.0 - ph * 10.0, 5.0, s + 1.0);
        let rim = r0 * (1.0 + 0.55 * back * back) + bump;
        if d > rim {
            return 0;
        }
        let swirl = pnoise(a * 5.0 - ph * 10.0 + d * 0.45, 5.0, s + 2.0);
        let hh = 1.0 - d / rim + 0.26 * swirl + 0.1 * (1.0 - back);
        // the leading edge: a crisp hot rim where it cuts the air
        if rim - d < 1.0 && back < 0.3 {
            return if hh > 0.3 { h[3] } else { h[5] };
        }
        if hh > 0.74 {
            h[0]
        } else if hh > 0.58 {
            h[1]
        } else if hh > 0.42 {
            h[2]
        } else if hh > 0.27 {
            h[4]
        } else if hh > 0.13 {
            h[5]
        } else {
            h[6]
        }
    });
}

#[derive(Clone, Copy)]
struct Puff {
    x: f64,
    y: f64,
    v: f64,
    vy: f64,
    fl: f64,
    sm: bool,
    sl: f64,
    s: f64,
    f: f64,
    life: f64,
}
struct Mote {
    a: f64,
    v: f64,
    life: f64,
}
struct Emb {
    x: f64,
    y: f64,
    v: f64,
    vy: f64,
    life: f64,
    big: bool,
    ph: f64,
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let f = fit(&o.ramp("palette"), 9);
    let h = hot_first(&f);
    let s = o.num("seed");
    let r0 = o.num("radius");
    let v_ = o.num("speed");
    let nf = |rate: f64, seed: f64, off: f64| NL.at(t, rate, seed, off);
    let glow = mix(mix(h[3], h[4], 0.5), WHITE, 0.25);
    let smoke_c = mix(hex("#5b5566"), h[6], 0.3);
    let sparks = [h[1], h[2], h[4], h[5]];
    let emb = [h[1], h[2], h[4], h[6]];
    // the head bobs a hair as it flies
    let hx = nf(3.0, s + 50.0, 0.0) * 0.5;
    let hy = nf(2.5, s + 51.0, 0.0) * 0.7;

    // the tail: flame puffs thrown off the back that the head leaves behind
    let mut fire: Vec<(f64, f64, f64, Puff)> = Vec::new();
    let mut smoke: Vec<(f64, f64, f64, Puff)> = Vec::new();
    looped(
        t,
        D,
        o.num("puffs") as usize,
        s + 100.0,
        |r, _| {
            let fl = r.range(0.22, 0.55);
            let sm = r.chance(0.55);
            let x = -r.range(2.0, 24.0);
            let y = r.range(-1.0, 1.0) * (r0 - 0.1 * -x);
            let v = v_ * r.range(0.3, 0.6);
            let vy = r.range(-16.0, 16.0);
            let sl = r.range(0.25, 0.45);
            let sz = r.range(1.3, 2.9);
            let ff = r.next() * 0.5 + 0.5 * (-x / 24.0);
            Puff { x, y, v, vy, fl, sm, sl, s: sz, f: ff, life: fl + (if sm { 0.45 } else { 0.0 }) }
        },
        |q| q.life,
        |q, age, _| {
            let ta = js::min(age, q.fl);
            let [wx, y, wvx, vy] = drift(0.0, q.y, q.v, q.vy, ta, 0.0, -70.0, 4.5, 3.0);
            let x = q.x + wx - v_ * ta;
            if age < q.fl {
                fire.push((age, x, y, *q));
                return;
            }
            if !q.sm || age - q.fl > q.sl {
                return;
            }
            let sa = age - q.fl;
            let [sx, sy, _, _] = drift(x, y, wvx - v_, vy * 0.6 - 6.0, sa, v_ * 2.0, -30.0, 2.0, 1.2);
            smoke.push((sa, sx, sy, *q));
        },
    );
    for &(sa, x, y, q) in &smoke {
        smoke_puff(p, x, y, 1.0 - sa / q.sl, q.s * 0.9, smoke_c, false, 1.0);
    }
    fire.sort_by(|a, b| (b.0 - a.0).partial_cmp(&0.0).unwrap());
    for &(age, x, y, q) in &fire {
        let u = age / q.fl;
        fire_puff(p, x, y, 1.0 - u, q.s * (1.0 + 1.3 * u), q.f, &h, 0.07, -0.86, -0.5);
    }

    // the body: tongues of flame rooted in the head streaming back, and a corona licking round it
    for (i, &[len, w, dy]) in BODY.iter().enumerate() {
        let n = (s * 5.0 + i as f64) * 17.0;
        let l = len * o.num("tail") * (0.82 + 0.25 * nf(4.0, n, 0.0)) * (1.0 + 0.3 * js::max(0.0, nf(2.4, n + 3.0, 0.0)));
        flame_blade(p, hx + 1.0, hy + dy * 0.5, -1.0, dy * 0.02, l, w * r0 / 5.0, nf(3.0, n + 5.0, 0.0) * 3.0 + dy, &nf, n, &h, LAYERS, 0.5, 1.1 + l * 0.05);
    }
    for (i, &[a, len, w]) in CORONA.iter().enumerate() {
        let n = (s * 5.0 + i as f64 + 20.0) * 17.0;
        let l = len * (0.7 + 0.4 * (0.5 + 0.5 * nf(6.0, n, 0.0)));
        let ox = js::cos(a) * r0 * 0.85;
        let oy = js::sin(a) * r0 * 0.85;
        let dx = js::cos(a) * 0.55 - 1.0;
        let dy = js::sin(a) * 0.55;
        let ll = js::hypot(dx, dy);
        flame_blade(p, hx + ox, hy + oy, dx / ll, dy / ll, l, w, -js::sign(a) * 1.5, &nf, n, &h, LAYERS, 0.5, 1.1);
    }
    head(p, &h, t, r0, s, hx, hy);

    // motes flicked off the head's skin: short hot streaks that die at once
    p.on(Layer::Front);
    looped(
        t,
        D,
        o.num("motes") as usize,
        s + 200.0,
        |r, _| {
            let a = r.range(-2.4, 2.4);
            let v = r.range(30.0, 70.0);
            let life = r.range(0.08, 0.18);
            Mote { a, v, life }
        },
        |q| q.life,
        |q, age, _| {
            let ca = js::cos(q.a);
            let sa = js::sin(q.a);
            let d = r0 * 0.9 + q.v * age;
            let x = hx + ca * d - v_ * 0.4 * age;
            let y = hy + sa * d;
            let k = 1.0 - age / q.life;
            let l = 1.0 + 2.0 * k;
            p.line(x - ca * l + v_ * 0.02, y - sa * l, x, y, if k > 0.5 { h[1] } else { h[3] }, 1.0);
            p.glow(x, y, 3.0, h[2], 0.4 * k);
        },
    );
    // embers left behind: streaks that the head outruns, falling as they cool
    p.on(Layer::Base);
    looped(
        t,
        D,
        o.num("embers") as usize,
        s + 300.0,
        |r, _| {
            let x = -r.range(2.0, 16.0);
            let y = r.range(-3.0, 3.0);
            let v = v_ * r.range(0.3, 0.8);
            let vy = r.range(-20.0, 20.0);
            let life = r.range(0.25, 0.55);
            let big = r.chance(0.25);
            let ph = r.range(0.0, 6.3);
            Emb { x, y, v, vy, life, big, ph }
        },
        |q| q.life,
        |q, age, _| {
            let [wx, y, wvx, vy] = drift(0.0, q.y, q.v, q.vy, age, 0.0, 50.0, 3.0, 2.0);
            let x = q.x + wx - v_ * age;
            let k = 1.0 - age / q.life;
            if q.big {
                ember(p, x, y, k, 2.0, &emb, age * 40.0 + q.ph);
            } else {
                spark(p, x, y, wvx - v_, vy, k, &sparks);
            }
        },
    );

    // light: a hot heart, a warm halo, light running down the tail
    let fl = 0.85 + 0.15 * nf(9.0, s + 7.0, 0.0);
    let gl = o.num("glow");
    p.glow_line(hx - 6.0, hy, -50.0, -2.0, 12.0, glow, 0.2 * gl * fl);
    p.glow(hx - 2.0, hy, 42.0, glow, 0.42 * gl * fl);
    p.glow(hx, hy, 13.0, h[1], 0.3 * gl * fl);
}
