// The flame-puff, smoke and spark recipe is adapted from Sprite Fusion's open-source explosion
// (https://www.spritefusion.com/pixel-art-vfx/explosion), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{
    between, blade_box, drift, ember, ember_r, fire_puff, flame_blade, flame_tongue, hot_first, looped, neg, plus, puff_r, smoke_puff, smoke_r, spark, tongue_box, times, widen, xs, ys, Layers, NoiseFor, Span, BACK_LAYERS, LAYERS, SPARK_R,
};
use pixelfx::core::bounds::{self, glow_radius, reach, Fly};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Fire breath",
        desc: "A roaring cone of fire streaming right from the mouth: white-hot at the lips, billowing out and cooling to red and smoke at its edges, sparks thrown out ahead.",
        tags: &["fire", "breath", "dragon", "stream", "cone", "directional", "loop"],
        geometry,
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

// the roar: the stream surges to `ROAR.0 + ROAR.1`, the cone sways by up to `SWAY`
const ROAR: (f64, f64) = (0.85, 0.15);
const SWAY: f64 = 0.05;
// the puffs: life (fire), cut of it at the edge, chance to turn smoke (base, at the edge), speed share, smoke life, size,
// where they leave, how far apart across the mouth, aim below the cone's axis; drift (rise, drag x, drag y)
const PUFF_FL: Span = [0.42, 0.8];
const PUFF_EDGE: f64 = 0.3;
const PUFF_SMOKE: (f64, f64) = (0.2, 0.4);
const PUFF_SP: Span = [0.75, 1.1];
const PUFF_SL: Span = [0.5, 0.85];
const PUFF_SIZE: Span = [3.0, 5.2];
const PUFF_OX: Span = [4.0, 10.0];
const PUFF_OY: f64 = 1.5;
const PUFF_TILT: f64 = 0.04;
const PUFF_PULL: (f64, f64, f64) = (-100.0, 2.0, 2.4);
// the smoke: keeps this share of the puff's speed (across, along, lift) and drifts on; drawn bigger by `SMOKE_GROW`
const CURL: (f64, f64, f64) = (0.5, 0.6, -8.0);
const CURL_PULL: (f64, f64, f64) = (-26.0, 1.8, 1.2);
const SMOKE_GROW: f64 = 1.1;
// a puff swells by `SIZE_GROW`, then from `TEAR` of its life shrinks by `SHRINK` as a tongue tears off it:
// tongue = (height base, height noise, height cut, heat cut, drop, lean, noise lean, jit, wob)
const SIZE_GROW: (f64, f64) = (0.75, 1.6);
const SHRINK: f64 = 0.55;
const TEAR: (f64, f64) = (0.32, 0.2);
const TORN: (f64, f64, f64, f64, f64, f64, f64, f64, f64) = (1.5, 0.5, 1.2, 0.6, 0.3, 0.4, 2.0, 0.5, 1.1);
const JET_TEAR: (f64, f64) = (0.5, 1.1);
// how hot a puff is at `u` of its fire life and how far it has torn
fn heat(u: f64, edge: f64) -> f64 {
    js::min(0.999, js::pow(u, 1.5) * (0.85 + 0.2 * edge) + 0.3 * edge * edge)
}
fn tear(u: f64) -> f64 {
    clamp01((u - TEAR.0) / TEAR.1)
}
fn torn_height(size: f64, n: f64, heat: f64, tear: f64) -> f64 {
    size * (TORN.0 + TORN.1 * n) * (TORN.2 - heat * TORN.3) * tear
}
fn torn_width(size: f64, heat: f64) -> f64 {
    size * 0.5 * (1.1 - heat * 0.5)
}
// the licks: where along the cone (first, each pair further, noise), length (base, noise, fade out at), aim (spread share,
// rise per distance), direction (along, across, down), width (base, per length), bend
const LICK_D: (f64, f64, f64) = (18.0, 16.0, 4.0);
const LICK_L: (f64, f64, f64) = (9.0, 5.0, 120.0);
const LICK_AIM: (f64, f64) = (0.85, 0.06);
const LICK_DIR: (f64, f64, f64) = (0.75, 0.45, 0.48);
const LICK_W: (f64, f64) = (1.6, 0.08);
const LICK_BEND: f64 = 3.0;
// the streaks: spread share, speed, life, length (at speed `STREAK_REF`), aim, where they leave, drift
const STREAK_E: f64 = 0.6;
const STREAK_V: Span = [330.0, 470.0];
const STREAK_LIFE: Span = [0.12, 0.26];
const STREAK_L: Span = [4.0, 9.0];
const STREAK_REF: f64 = 400.0;
const STREAK_AIM: f64 = 0.03;
const STREAK_ROOT: (f64, f64) = (6.0, 2.0);
const STREAK_PULL: (f64, f64, f64) = (-60.0, 2.0, 2.0);
// the jet's flutter of length, bend and edge
const JET_FLUTTER: (f64, f64) = (0.85, 0.2);
const JET_BEND: f64 = 3.0;
const JET_WOB: f64 = 1.5;
// the sparks: where along the cone, speed, life, fan of the cone, aim, lift, drift (fall, drag x, drag y)
const SPARK_D: Span = [4.0, 60.0];
const SPARK_V: Span = [140.0, 280.0];
const SPARK_LIFE: Span = [0.25, 0.55];
const SPARK_FAN: f64 = 1.8;
const SPARK_AIM: f64 = 0.12;
const SPARK_LIFT: f64 = 30.0;
const SPARK_PULL: (f64, f64, f64) = (190.0, 2.0, 2.0);
// the embers: start, speed, life, drift, sway
const EMBER_X: Span = [50.0, 100.0];
const EMBER_Y: Span = [-14.0, 6.0];
const EMBER_VX: Span = [10.0, 40.0];
const EMBER_VY: Span = [20.0, 50.0];
const EMBER_LIFE: Span = [0.8, 1.4];
const EMBER_PULL: (f64, f64, f64) = (-30.0, 1.6, 1.6);
const EMBER_SWAY: f64 = 5.0;
// the light: lips flare (x, radius, strength), the heart's light (radius, strength), along the cone (from, to, step, rise,
// base radius, radius per distance, strength, fade out at), the halo (x, y, radius, strength)
const LIPS: (f64, f64, f64) = (3.0, 34.0, 0.75);
const CORE: (f64, f64) = (10.0, 0.55);
const ALONG: (f64, f64, f64, f64, f64, f64, f64, f64) = (10.0, 126.0, 8.0, 0.1, 10.0, 0.2, 0.32, 150.0);
const HALO: (f64, f64, f64, f64) = (64.0, -12.0, 96.0, 0.16);

// the cone with everything blown out of it, and the light along it; it points right
fn geometry(o: &Opts) -> Geometry {
    const SLICES: usize = 6;
    let (sp, v, gl) = (o.num("spread"), o.num("speed"), o.num("glow"));
    let on = |key: &str| o.num(key) > 0.0;
    let aim = [-(sp + SWAY + PUFF_TILT), sp + SWAY - PUFF_TILT];
    let mut e = Extent::ZERO;
    if on("puffs") {
        // the puff, how big it gets and the tongue it tears, over its whole fire life
        let (mut size, mut hh, mut tw) = (0.0f64, 0.0f64, 0.0f64);
        for i in 0..=100 {
            let u = i as f64 / 100.0;
            let (tr, ht) = (tear(u), heat(u, 0.0));
            let s = PUFF_SIZE[1] * (SIZE_GROW.0 + SIZE_GROW.1 * u);
            size = size.max(s * (1.0 - SHRINK * tr));
            if tr > 0.0 {
                hh = hh.max(torn_height(s, 1.0, ht, tr));
                tw = tw.max(torn_width(s, ht));
            }
        }
        let sp_v = [PUFF_SP[0] * (ROAR.0 - ROAR.1) * v, PUFF_SP[1] * (ROAR.0 + ROAR.1) * v];
        let vx = [sp_v[0] * js::cos(aim[0].abs().max(aim[1].abs())), sp_v[1]];
        let vy = [sp_v[1] * js::sin(aim[0]), sp_v[1] * js::sin(aim[1])];
        let fire = bounds::drift(&Fly::over(PUFF_OX, [-PUFF_OY, PUFF_OY], vx, vy, PUFF_FL[1]), [0.0; 2], [PUFF_PULL.0; 2], PUFF_PULL.1, PUFF_PULL.2);
        e = e.union(fire.grow(puff_r(size, 0.1)));
        if hh > 0.0 {
            let tb = tongue_box(0.0, TORN.4 * PUFF_SIZE[1] * (SIZE_GROW.0 + SIZE_GROW.1), hh, tw, TORN.5 * hh + TORN.6, TORN.7, TORN.8);
            e = e.union(fire.plus(tb));
        }
        // the smoke carries on from where the fire ended, at the speed the drag left it, in slices of the fire's life
        let (lo, hi) = (PUFF_FL[0] * (1.0 - PUFF_EDGE), PUFF_FL[1]);
        for i in 0..SLICES {
            let (a, b) = (lo + (hi - lo) * i as f64 / SLICES as f64, lo + (hi - lo) * (i + 1) as f64 / SLICES as f64);
            let start = bounds::drift(&Fly::over(PUFF_OX, [-PUFF_OY, PUFF_OY], vx, vy, b), [0.0; 2], [PUFF_PULL.0; 2], PUFF_PULL.1, PUFF_PULL.2);
            let lift = PUFF_PULL.0.abs() / PUFF_PULL.2 * (1.0 - js::exp(-PUFF_PULL.2 * b));
            let (dx, dy) = (js::exp(-PUFF_PULL.1 * a), js::exp(-PUFF_PULL.2 * a));
            let cvx = times([vx[0].min(0.0) * dx, vx[1] * dx], CURL.0);
            let cvy = plus(times([vy[0] * dy - lift, vy[1] * dy + lift], CURL.1), [CURL.2; 2]);
            let smoke = bounds::drift(&Fly::over(xs(&start), ys(&start), cvx, cvy, PUFF_SL[1]), [0.0; 2], [CURL_PULL.0; 2], CURL_PULL.1, CURL_PULL.2);
            e = e.union(smoke.grow(smoke_r(PUFF_SIZE[1] * SMOKE_GROW, true)));
        }
    }
    for &[len, w, a] in &JET {
        e = e.union(blade_box(0.0, 0.0, [a - SWAY, a + SWAY], len * (ROAR.0 + ROAR.1) * (JET_FLUTTER.0 + JET_FLUTTER.1), w, JET_BEND, JET_TEAR.0, JET_WOB));
    }
    let licks = o.num("licks") as usize;
    for i in 0..licks {
        let side = if i % 2 != 0 { 1.0 } else { -1.0 };
        let d = LICK_D.0 + (i >> 1) as f64 * LICK_D.1 + LICK_D.2;
        let l = (LICK_L.0 + LICK_L.1) * (1.0 - d / LICK_L.2);
        let (ex, ey) = (d, side * d * sp * LICK_AIM.0 - d * LICK_AIM.1);
        let (ux, uy) = (LICK_DIR.0, side * LICK_DIR.1 - LICK_DIR.2);
        let a = js::atan2(uy, ux);
        e = e.union(blade_box(ex, ey, [a; 2], l * js::hypot(ux, uy), LICK_W.0 + l * LICK_W.1, LICK_BEND, JET_TEAR.0, JET_TEAR.1));
    }
    if on("streaks") {
        let a = [-STREAK_E * sp - STREAK_AIM, STREAK_E * sp - STREAK_AIM];
        let vx = [STREAK_V[0] * js::cos(a[0].abs().max(a[1].abs())), STREAK_V[1]];
        let vy = [STREAK_V[1] * js::sin(a[0]), STREAK_V[1] * js::sin(a[1])];
        let b = bounds::drift(&Fly::over([STREAK_ROOT.0; 2], [-STREAK_ROOT.1 * STREAK_E, STREAK_ROOT.1 * STREAK_E], vx, vy, STREAK_LIFE[1]), [0.0; 2], [STREAK_PULL.0; 2], STREAK_PULL.1, STREAK_PULL.2);
        e = e.union(b.grow(STREAK_L[1] * (STREAK_V[1] / STREAK_REF) + 1.0));
    }
    if on("sparks") {
        let a = [-SPARK_FAN * sp - SPARK_AIM, SPARK_FAN * sp - SPARK_AIM];
        let vx = [SPARK_V[0] * js::cos(a[0].abs().max(a[1].abs())), SPARK_V[1]];
        let vy = [SPARK_V[1] * js::sin(a[0]) - SPARK_LIFT, SPARK_V[1] * js::sin(a[1]) - SPARK_LIFT];
        let b = bounds::drift(&Fly::over(SPARK_D, [-SPARK_D[1] * sp, SPARK_D[1] * sp], vx, vy, SPARK_LIFE[1]), [0.0; 2], [SPARK_PULL.0; 2], SPARK_PULL.1, SPARK_PULL.2);
        e = e.union(b.grow(SPARK_R));
    }
    if on("embers") {
        let b = bounds::drift(&Fly::over(EMBER_X, EMBER_Y, EMBER_VX, neg(EMBER_VY), EMBER_LIFE[1]), [0.0; 2], [EMBER_PULL.0; 2], EMBER_PULL.1, EMBER_PULL.2);
        e = e.union(widen(b, 2.0 * EMBER_SWAY, 0.0).grow(ember_r()));
    }
    e = e.union(reach(LIPS.0, 0.0, glow_radius(LIPS.1, LIPS.2 * gl))).union(reach(LIPS.0, 0.0, glow_radius(CORE.0, CORE.1 * gl)));
    let mut d = ALONG.0;
    while d < ALONG.1 {
        e = e.union(reach(d, -d * ALONG.3, glow_radius(ALONG.4 + d * ALONG.5, ALONG.6 * gl * (1.0 - d / ALONG.7))));
        d += ALONG.2;
    }
    e = e.union(reach(HALO.0, HALO.1, glow_radius(HALO.2, HALO.3 * gl)));
    e.slack().geometry()
}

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
    let roar = |tt: f64| ROAR.0 + ROAR.1 * NL.at(tt, 3.0, s + 1.0, 0.0);
    let sway = |tt: f64| NL.at(tt, 1.3, s + 2.0, 0.0) * SWAY;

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
            let fl = between(r, PUFF_FL) * (1.0 - PUFF_EDGE * e.abs());
            let sm = r.chance(PUFF_SMOKE.0 + PUFF_SMOKE.1 * e.abs());
            let sp = between(r, PUFF_SP);
            let sl = between(r, PUFF_SL);
            let sz = between(r, PUFF_SIZE);
            let ff = r.next();
            let ox = between(r, PUFF_OX);
            Puff { e, sp, fl, sm, sl, s: sz, f: ff, ox, life: fl + (if sm { PUFF_SL[1] } else { 0.0 }) }
        },
        |q| q.life,
        |q, age, _| {
            let tb = t - age;
            let a = q.e * a_ + sway(tb) - PUFF_TILT;
            let v = v_ * q.sp * roar(tb);
            let ta = js::min(age, q.fl);
            let [x, y, vx, vy] = drift(q.ox, q.e * PUFF_OY, js::cos(a) * v, js::sin(a) * v, ta, 0.0, PUFF_PULL.0, PUFF_PULL.1, PUFF_PULL.2);
            if age < q.fl {
                fire.push((age, x, y, *q));
                return;
            }
            if !q.sm || age - q.fl > q.sl {
                return;
            }
            let sa = age - q.fl;
            let [sx, sy, _, _] = drift(x, y, vx * CURL.0, vy * CURL.1 + CURL.2, sa, 0.0, CURL_PULL.0, CURL_PULL.1, CURL_PULL.2);
            smoke.push((sa, sx, sy, *q));
        },
    );
    for &(sa, x, y, q) in &smoke {
        smoke_puff(p, x, y, 1.0 - sa / q.sl, q.s * SMOKE_GROW, smoke_c, true, 0.7);
    }
    fire.sort_by(|a, b| (b.0 - a.0).partial_cmp(&0.0).unwrap());
    for &(age, x, y, q) in &fire {
        let u = age / q.fl;
        let edge = q.e.abs();
        let size = q.s * (SIZE_GROW.0 + SIZE_GROW.1 * u);
        // the heart of the stream stays hot longer than its edges
        let heat = heat(u, edge);
        let tear = tear(u);
        fire_puff(p, x, y, 1.0 - heat, size * (1.0 - SHRINK * tear), q.f, &h, 0.1, -0.5, -0.86);
        if tear > 0.0 {
            let n = (q.f * 1e5).floor();
            let hh = torn_height(size, nf(4.0, n, 0.0), heat, tear);
            let layers = if heat < 0.45 {
                LAYERS
            } else if heat < 0.72 {
                BACK_LAYERS
            } else {
                COOL_LAYERS
            };
            flame_tongue(p, x, y + size * TORN.4, hh, torn_width(size, heat), -hh * TORN.5 + nf(2.5, n + 1.0, 0.0) * TORN.6, &nf, n, &h, layers, TORN.7, TORN.8);
        }
    }
    // licks curling off the edges of the cone
    for i in 0..o.num("licks") as usize {
        let n = (s * 3.0 + i as f64) * 19.0;
        let side = if i % 2 != 0 { 1.0 } else { -1.0 };
        let d = LICK_D.0 + (i >> 1) as f64 * LICK_D.1 + nf(2.0, n, 0.0) * LICK_D.2;
        let l = (LICK_L.0 + LICK_L.1 * (0.5 + 0.5 * nf(5.0, n + 1.0, 0.0))) * (1.0 - d / LICK_L.2);
        let ex = d;
        let ey = side * d * a_ * LICK_AIM.0 - d * LICK_AIM.1;
        flame_blade(p, ex, ey, LICK_DIR.0, side * LICK_DIR.1 - LICK_DIR.2, l, LICK_W.0 + l * LICK_W.1, -side * LICK_BEND, &nf, n, &h, LAYERS, JET_TEAR.0, JET_TEAR.1);
    }
    // the roar: bright streaks racing out through the heart of the cone
    looped(
        t,
        D,
        o.num("streaks") as usize,
        s + 250.0,
        |r, _| {
            let e = r.range(-STREAK_E, STREAK_E);
            let v = between(r, STREAK_V);
            let life = between(r, STREAK_LIFE);
            let l = between(r, STREAK_L);
            Streak { e, v, life, l }
        },
        |q| q.life,
        |q, age, _| {
            let a = q.e * a_ - STREAK_AIM;
            let [x, y, vx, vy] = drift(STREAK_ROOT.0, q.e * STREAK_ROOT.1, js::cos(a) * q.v, js::sin(a) * q.v, age, 0.0, STREAK_PULL.0, STREAK_PULL.1, STREAK_PULL.2);
            let sp = js::hypot(vx, vy);
            let k = 1.0 - age / q.life;
            let l = q.l * (sp / STREAK_REF);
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
        let l = len * roar(t) * (JET_FLUTTER.0 + JET_FLUTTER.1 * nf(5.0, n, 0.0));
        let aa = a + sway(t);
        flame_blade(p, 0.0, 0.0, js::cos(aa), js::sin(aa), l, w, nf(3.0, n + 3.0, 0.0) * JET_BEND, &nf, n, &h, LAYERS, JET_TEAR.0, JET_WOB);
    }

    // sparks flung out ahead and falling; embers lifting off the far end
    looped(
        t,
        D,
        o.num("sparks") as usize,
        s + 300.0,
        |r, _| {
            let d = between(r, SPARK_D);
            let e = r.range(-1.0, 1.0);
            let v = between(r, SPARK_V);
            let life = between(r, SPARK_LIFE);
            Spk { d, e, v, life }
        },
        |q| q.life,
        |q, age, _| {
            let a = q.e * a_ * SPARK_FAN - SPARK_AIM;
            let [x, y, vx, vy] = drift(q.d, q.e * q.d * a_, js::cos(a) * q.v, js::sin(a) * q.v - SPARK_LIFT, age, 0.0, SPARK_PULL.0, SPARK_PULL.1, SPARK_PULL.2);
            spark(p, x, y, vx, vy, 1.0 - age / q.life, &sparks);
        },
    );
    looped(
        t,
        D,
        o.num("embers") as usize,
        s + 400.0,
        |r, _| {
            let x = between(r, EMBER_X);
            let y = between(r, EMBER_Y);
            let vx = between(r, EMBER_VX);
            let vy = -between(r, EMBER_VY);
            let life = between(r, EMBER_LIFE);
            let sz = if r.chance(0.2) { 2.0 } else { 1.0 };
            let ph = r.range(0.0, 6.3);
            Emb { x, y, vx, vy, life, s: sz, ph }
        },
        |q| q.life,
        |q, age, _| {
            let [x, y, _, _] = drift(q.x, q.y, q.vx, q.vy, age, 0.0, EMBER_PULL.0, EMBER_PULL.1, EMBER_PULL.2);
            ember(p, x + EMBER_SWAY * (js::sin(age * 2.3 + q.ph) - js::sin(q.ph)), y, 1.0 - age / q.life, q.s, &emb, age * 40.0 + q.ph);
        },
    );

    // light: a flare at the lips, light all along the cone widening with it, a broad halo
    let k = roar(t);
    let gl = o.num("glow");
    p.glow(LIPS.0, 0.0, LIPS.1 * k, glow, LIPS.2 * gl * k);
    p.glow(LIPS.0, 0.0, CORE.0, h[0], CORE.1 * gl);
    let mut d = ALONG.0;
    while d < ALONG.1 {
        p.glow(d, -d * ALONG.3, ALONG.4 + d * ALONG.5, glow, ALONG.6 * gl * k * (1.0 - d / ALONG.7));
        d += ALONG.2;
    }
    p.glow(HALO.0, HALO.1, HALO.2, glow, HALO.3 * gl * k);
}
