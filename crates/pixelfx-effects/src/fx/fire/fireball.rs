// The flame-puff, smoke and spark recipe is adapted from Sprite Fusion's open-source explosion
// (https://www.spritefusion.com/pixel-art-vfx/explosion), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{between, blade_box, drift, ember, ember_r, fire_puff, flame_blade, hot_first, looped, plus, pnoise, puff_r, smoke_puff, smoke_r, spark, times, xs, ys, NoiseFor, Span, LAYERS, SPARK_R};
use pixelfx::core::bounds::{self, box_reach, glow_radius, reach, Fly};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Fireball",
        desc: "A fireball flying right: a churning white-hot head with a corona of flame, a long torn tail of flame puffs cooling into smoke, embers shed behind.",
        tags: &["fire", "fireball", "projectile", "magic", "directional", "loop"],
        geometry,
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

// the head bobs by up to `BOB` (x, y) and its ball is drawn in a box `HEAD_BOX` radii (back, front, up and down) wide
const BOB: (f64, f64) = (0.5, 0.7);
const HEAD_BOX: (f64, f64, f64) = (2.4, 1.5, 1.7);
// the body: length (base, noise, extra), where the tongues root (across, down share of their offset, slant), bend, wobble (base, per length)
const BODY_STRETCH: (f64, f64, f64) = (0.82, 0.25, 0.3);
const BODY_ROOT: (f64, f64, f64) = (1.0, 0.5, 0.02);
const BODY_BEND: f64 = 3.0;
const BODY_WOB: (f64, f64) = (1.1, 0.05);
// the corona: length (base, noise), where on the head, how far back it leans, bend
const CORONA_L: (f64, f64) = (0.7, 0.4);
const CORONA_RING: f64 = 0.85;
const CORONA_DIR: f64 = 0.55;
const CORONA_BEND: f64 = 1.5;
// the tail puffs: life, chance of smoke, how far behind the head they start, taper of where across, speed share, sideways
// speed, smoke life, size, swell, drift (rise, drag x, drag y); the smoke: size share, speed share (across, lift), wind
// share of the flight speed, drift
const PUFF_FL: Span = [0.22, 0.55];
const PUFF_SMOKE: f64 = 0.55;
const PUFF_X: Span = [2.0, 24.0];
const PUFF_TAPER: f64 = 0.1;
const PUFF_V: Span = [0.3, 0.6];
const PUFF_VY: Span = [-16.0, 16.0];
const PUFF_SL: Span = [0.25, 0.45];
const PUFF_SIZE: Span = [1.3, 2.9];
const PUFF_SWELL: f64 = 1.3;
const PUFF_PULL: (f64, f64, f64) = (-70.0, 4.5, 3.0);
const SMOKE_SHRINK: f64 = 0.9;
const CURL: (f64, f64) = (0.6, -6.0);
const WIND: f64 = 2.0;
const CURL_PULL: (f64, f64, f64) = (-30.0, 2.0, 1.2);
// the motes: angle, speed, life, start (share of the radius), how far the head's draught drags them back, streak length
// (base, by life left), its slip back, glow (radius, strength)
const MOTE_A: f64 = 2.4;
const MOTE_V: Span = [30.0, 70.0];
const MOTE_LIFE: Span = [0.08, 0.18];
const MOTE_D: f64 = 0.9;
const MOTE_DRAG: f64 = 0.4;
const MOTE_LEN: (f64, f64) = (1.0, 2.0);
const MOTE_SHIFT: f64 = 0.02;
const MOTE_GLOW: (f64, f64) = (3.0, 0.4);
// the embers: how far behind they start, how far across, speed share, sideways speed, life, drift (fall, drag x, drag y)
const EMBER_X: Span = [2.0, 16.0];
const EMBER_Y: f64 = 3.0;
const EMBER_V: Span = [0.3, 0.8];
const EMBER_VY: f64 = 20.0;
const EMBER_LIFE: Span = [0.25, 0.55];
const EMBER_PULL: (f64, f64, f64) = (50.0, 3.0, 2.0);
// the light: along the tail (start behind the head, end x, end y, radius, strength), the halo (behind the head, radius,
// strength), the heart (radius, strength)
const LINE: (f64, f64, f64, f64, f64) = (-6.0, -50.0, -2.0, 12.0, 0.2);
const HALO: (f64, f64, f64) = (-2.0, 42.0, 0.42);
const HEART: (f64, f64) = (13.0, 0.3);

// the head, its body and corona, the puffs and embers it leaves behind and its light; everything trails to the left
fn geometry(o: &Opts) -> Geometry {
    let (r0, v, tail, gl) = (o.num("radius"), o.num("speed"), o.num("tail"), o.num("glow"));
    let on = |key: &str| o.num(key) > 0.0;
    // the head bobs, so everything is drawn off it by up to `BOB`
    let bob = BOB.0.max(BOB.1);
    let mut e = box_reach(-HEAD_BOX.0 * r0, -HEAD_BOX.2 * r0, HEAD_BOX.1 * r0, HEAD_BOX.2 * r0).grow(bob);
    for &[len, w, dy] in &BODY {
        let l = len * tail * (BODY_STRETCH.0 + BODY_STRETCH.1) * (1.0 + BODY_STRETCH.2);
        let a = js::atan2(dy * BODY_ROOT.2, -1.0);
        let b = blade_box(BODY_ROOT.0, dy * BODY_ROOT.1, [a; 2], l * js::hypot(1.0, dy * BODY_ROOT.2), w * r0 / 5.0, BODY_BEND + dy.abs(), 0.5, BODY_WOB.0 + l * BODY_WOB.1);
        e = e.union(b.grow(bob));
    }
    for &[a, len, w] in &CORONA {
        let l = len * (CORONA_L.0 + CORONA_L.1);
        let (dx, dy) = (js::cos(a) * CORONA_DIR - 1.0, js::sin(a) * CORONA_DIR);
        let b = blade_box(js::cos(a) * r0 * CORONA_RING, js::sin(a) * r0 * CORONA_RING, [js::atan2(dy, dx); 2], l, w, CORONA_BEND, 0.5, 1.1);
        e = e.union(b.grow(bob));
    }
    if on("puffs") {
        // the flight carries everything back by the speed times the time it has lived
        let behind = |b: Extent, life: f64| Extent { l: b.l + v * life, ..b };
        let swell = PUFF_SIZE[1] * (1.0 + PUFF_SWELL);
        let reach_y = r0.max((r0 - PUFF_TAPER * PUFF_X[0]).abs()).max((r0 - PUFF_TAPER * PUFF_X[1]).abs());
        let fire = behind(bounds::drift(&Fly::over([-PUFF_X[1], -PUFF_X[0]], [-reach_y, reach_y], times(PUFF_V, v), PUFF_VY, PUFF_FL[1]), [0.0; 2], [PUFF_PULL.0; 2], PUFF_PULL.1, PUFF_PULL.2), PUFF_FL[1]);
        e = e.union(fire.grow(puff_r(swell, 0.07)));
        // the smoke leaves from where the fire ended, blown back by the flight and pushed on by `WIND`
        let lift = PUFF_PULL.0.abs() / PUFF_PULL.2 * (1.0 - js::exp(-PUFF_PULL.2 * PUFF_FL[1]));
        let vy = times([PUFF_VY[0] - lift, PUFF_VY[1] + lift], CURL.0);
        let smoke = bounds::drift(&Fly::over(xs(&fire), ys(&fire), [-v, v * PUFF_V[1] - v], plus(vy, [CURL.1; 2]), PUFF_SL[1]), [v * WIND; 2], [CURL_PULL.0; 2], CURL_PULL.1, CURL_PULL.2);
        e = e.union(smoke.grow(smoke_r(PUFF_SIZE[1] * SMOKE_SHRINK, false)));
    }
    if on("motes") {
        let r = r0 * MOTE_D + MOTE_V[1] * MOTE_LIFE[1] + MOTE_LEN.0 + MOTE_LEN.1 + 1.0;
        let b = reach(0.0, 0.0, r.max(MOTE_GLOW.0));
        e = e.union(Extent { l: b.l + v * (MOTE_DRAG * MOTE_LIFE[1] + MOTE_SHIFT), ..b }.grow(bob));
    }
    if on("embers") {
        let b = bounds::drift(&Fly::over([-EMBER_X[1], -EMBER_X[0]], [-EMBER_Y, EMBER_Y], times(EMBER_V, v), [-EMBER_VY, EMBER_VY], EMBER_LIFE[1]), [0.0; 2], [EMBER_PULL.0; 2], EMBER_PULL.1, EMBER_PULL.2);
        e = e.union(Extent { l: b.l + v * EMBER_LIFE[1], ..b }.grow(SPARK_R.max(ember_r() + 1.0)));
    }
    let lit = |r: f64, k: f64| glow_radius(r, k * gl);
    e = e.union(reach(LINE.0, 0.0, lit(LINE.3, LINE.4))).union(reach(LINE.1, LINE.2, lit(LINE.3, LINE.4)));
    e = e.union(reach(HALO.0, 0.0, lit(HALO.1, HALO.2))).union(reach(0.0, 0.0, lit(HEART.0, HEART.1)));
    e.slack().geometry()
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
    let hx = nf(3.0, s + 50.0, 0.0) * BOB.0;
    let hy = nf(2.5, s + 51.0, 0.0) * BOB.1;

    // the tail: flame puffs thrown off the back that the head leaves behind
    let mut fire: Vec<(f64, f64, f64, Puff)> = Vec::new();
    let mut smoke: Vec<(f64, f64, f64, Puff)> = Vec::new();
    looped(
        t,
        D,
        o.num("puffs") as usize,
        s + 100.0,
        |r, _| {
            let fl = between(r, PUFF_FL);
            let sm = r.chance(PUFF_SMOKE);
            let x = -between(r, PUFF_X);
            let y = r.range(-1.0, 1.0) * (r0 - PUFF_TAPER * -x);
            let v = v_ * between(r, PUFF_V);
            let vy = between(r, PUFF_VY);
            let sl = between(r, PUFF_SL);
            let sz = between(r, PUFF_SIZE);
            let ff = r.next() * 0.5 + 0.5 * (-x / PUFF_X[1]);
            Puff { x, y, v, vy, fl, sm, sl, s: sz, f: ff, life: fl + (if sm { PUFF_SL[1] } else { 0.0 }) }
        },
        |q| q.life,
        |q, age, _| {
            let ta = js::min(age, q.fl);
            let [wx, y, wvx, vy] = drift(0.0, q.y, q.v, q.vy, ta, 0.0, PUFF_PULL.0, PUFF_PULL.1, PUFF_PULL.2);
            let x = q.x + wx - v_ * ta;
            if age < q.fl {
                fire.push((age, x, y, *q));
                return;
            }
            if !q.sm || age - q.fl > q.sl {
                return;
            }
            let sa = age - q.fl;
            let [sx, sy, _, _] = drift(x, y, wvx - v_, vy * CURL.0 + CURL.1, sa, v_ * WIND, CURL_PULL.0, CURL_PULL.1, CURL_PULL.2);
            smoke.push((sa, sx, sy, *q));
        },
    );
    for &(sa, x, y, q) in &smoke {
        smoke_puff(p, x, y, 1.0 - sa / q.sl, q.s * SMOKE_SHRINK, smoke_c, false, 1.0);
    }
    fire.sort_by(|a, b| (b.0 - a.0).partial_cmp(&0.0).unwrap());
    for &(age, x, y, q) in &fire {
        let u = age / q.fl;
        fire_puff(p, x, y, 1.0 - u, q.s * (1.0 + PUFF_SWELL * u), q.f, &h, 0.07, -0.86, -0.5);
    }

    // the body: tongues of flame rooted in the head streaming back, and a corona licking round it
    for (i, &[len, w, dy]) in BODY.iter().enumerate() {
        let n = (s * 5.0 + i as f64) * 17.0;
        let l = len * o.num("tail") * (BODY_STRETCH.0 + BODY_STRETCH.1 * nf(4.0, n, 0.0)) * (1.0 + BODY_STRETCH.2 * js::max(0.0, nf(2.4, n + 3.0, 0.0)));
        flame_blade(p, hx + BODY_ROOT.0, hy + dy * BODY_ROOT.1, -1.0, dy * BODY_ROOT.2, l, w * r0 / 5.0, nf(3.0, n + 5.0, 0.0) * BODY_BEND + dy, &nf, n, &h, LAYERS, 0.5, BODY_WOB.0 + l * BODY_WOB.1);
    }
    for (i, &[a, len, w]) in CORONA.iter().enumerate() {
        let n = (s * 5.0 + i as f64 + 20.0) * 17.0;
        let l = len * (CORONA_L.0 + CORONA_L.1 * (0.5 + 0.5 * nf(6.0, n, 0.0)));
        let ox = js::cos(a) * r0 * CORONA_RING;
        let oy = js::sin(a) * r0 * CORONA_RING;
        let dx = js::cos(a) * CORONA_DIR - 1.0;
        let dy = js::sin(a) * CORONA_DIR;
        let ll = js::hypot(dx, dy);
        flame_blade(p, hx + ox, hy + oy, dx / ll, dy / ll, l, w, -js::sign(a) * CORONA_BEND, &nf, n, &h, LAYERS, 0.5, 1.1);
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
            let a = r.range(-MOTE_A, MOTE_A);
            let v = between(r, MOTE_V);
            let life = between(r, MOTE_LIFE);
            Mote { a, v, life }
        },
        |q| q.life,
        |q, age, _| {
            let ca = js::cos(q.a);
            let sa = js::sin(q.a);
            let d = r0 * MOTE_D + q.v * age;
            let x = hx + ca * d - v_ * MOTE_DRAG * age;
            let y = hy + sa * d;
            let k = 1.0 - age / q.life;
            let l = MOTE_LEN.0 + MOTE_LEN.1 * k;
            p.line(x - ca * l + v_ * MOTE_SHIFT, y - sa * l, x, y, if k > 0.5 { h[1] } else { h[3] }, 1.0);
            p.glow(x, y, MOTE_GLOW.0, h[2], MOTE_GLOW.1 * k);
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
            let x = -between(r, EMBER_X);
            let y = r.range(-EMBER_Y, EMBER_Y);
            let v = v_ * between(r, EMBER_V);
            let vy = r.range(-EMBER_VY, EMBER_VY);
            let life = between(r, EMBER_LIFE);
            let big = r.chance(0.25);
            let ph = r.range(0.0, 6.3);
            Emb { x, y, v, vy, life, big, ph }
        },
        |q| q.life,
        |q, age, _| {
            let [wx, y, wvx, vy] = drift(0.0, q.y, q.v, q.vy, age, 0.0, EMBER_PULL.0, EMBER_PULL.1, EMBER_PULL.2);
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
    p.glow_line(hx + LINE.0, hy, LINE.1, LINE.2, LINE.3, glow, LINE.4 * gl * fl);
    p.glow(hx + HALO.0, hy, HALO.1, glow, HALO.2 * gl * fl);
    p.glow(hx, hy, HEART.0, h[1], HEART.1 * gl * fl);
}
