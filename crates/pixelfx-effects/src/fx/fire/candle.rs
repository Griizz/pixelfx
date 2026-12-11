// The layered flame tongue is adapted from Sprite Fusion's open-source fire
// (https://www.spritefusion.com/pixel-art-vfx/fire), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{between, drift, flame_tongue, floor_light, floor_light_reach, hot_first, looped, neg, smoke_puff, smoke_r, tongue_box, widen, Layers, NoiseFor, Span};
use pixelfx::core::bounds::{self, box_reach, glow_radius, reach, Fly};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Candle",
        desc: "A wax candle in a brass dish: a calm flame with a blue root that sways and stretches, a halo of light, motes drifting in it, a bead of wax running down a drip.",
        tags: &["fire", "candle", "prop", "light", "calm", "ambient", "loop"],
        geometry,
        duration: 4.0,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "root": ["#1b2a8a", "#3a62e0", "#7fb4ff"],
            "wax": ["#2e201e", "#5e4436", "#8e6e58", "#b8957a", "#d8b896", "#f0dcc0"],
            "brass": ["#2a1a10", "#6a4a1e", "#b4862e", "#e8c060", "#fff0b0"],
            "height": 12,
            "sway": 1.6,
            "stretch": 0.6,
            "glow": 1,
            "smoke": 6,
            "motes": 10,
            "seed": 2
        }"##,
        controls: &[
            Control { key: "height", label: "Flame height", group: "Flame", help: "How tall the calm flame stands.", kind: ControlKind::Num { min: 6.0, max: 20.0, step: 0.5 } },
            Control { key: "stretch", label: "Stretch", group: "Flame", help: "How far the flame now and then stretches tall.", kind: ControlKind::Num { min: 0.0, max: 1.5, step: 0.05 } },
            Control { key: "sway", label: "Sway", group: "Flame", help: "How far the flame leans from side to side.", kind: ControlKind::Num { min: 0.0, max: 4.0, step: 0.1 } },
            Control { key: "smoke", label: "Smoke threads", group: "Smoke", help: "Threads of smoke now and then off the tip.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "motes", label: "Dust motes", group: "Light", help: "Motes drifting in the candlelight.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "glow", label: "Glow strength", group: "Light", help: "Strength of the halo and the pool of light.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "palette", label: "Flame palette", group: "Colour", help: "Flame colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "root", label: "Blue root", group: "Colour", help: "Colours of the blue root of the flame.", kind: ControlKind::Palette },
            Control { key: "wax", label: "Wax palette", group: "Colour", help: "Colours of the wax, dark to bright.", kind: ControlKind::Palette },
            Control { key: "brass", label: "Brass palette", group: "Colour", help: "Colours of the brass dish, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const D: f64 = 4.0;
const NL: NoiseFor = NoiseFor(D);
const TOP: f64 = -16.0;
const WICK: f64 = TOP - 3.0;
// a calm flame: an orange rim round gold, yellow, a pale heart and a small white core low down
const CALM: Layers = &[[1.0, 1.0, 5.0], [0.8, 0.88, 3.0], [0.6, 0.72, 2.0], [0.38, 0.52, 1.0], [0.18, 0.3, 0.0]];
// the bead runs down this drip, from the rim to its bulb
const DRIP_X: f64 = 4.0;
const DRIP_Y0: f64 = TOP + 2.0;
const DRIP_Y1: f64 = -7.0;

fn dish(p: &mut Painter, b: &[u32], h: &[u32], fl: f64) {
    p.ellipse(
        0.0,
        1.0,
        10.0,
        2.6,
        |d: f64, a: f64| {
            if d > 0.82 {
                b[0]
            } else if js::sin(a) < -0.2 {
                if d > 0.6 {
                    mix(b[3], h[3], 0.3 * fl)
                } else {
                    b[2]
                }
            } else if d > 0.55 {
                b[1]
            } else {
                b[2]
            }
        },
        1.0,
    );
    p.rect(-8.0, 2.0, 17.0, 1.0, b[1], 1.0);
    p.rect(-7.0, 3.0, 15.0, 1.0, b[0], 1.0);
}

// the candle: a wax pillar with a dark outline, a highlight band on the lit side, a shadow side, a pool of
// melted wax lit by the flame, a long glossy drip down the right ending in a bulb and a short one on the left
fn candle(p: &mut Painter, x: &[u32], h: &[u32], fl: f64) {
    let l = TOP;
    let cols = [x[1], x[4], x[5], x[4], x[4], x[3], x[3], x[2], x[0]];
    for (i, &col) in cols.iter().enumerate() {
        let px = i as f64 - 4.0;
        p.rect(px, l + 1.0, 1.0, -l - 2.0, col, 1.0);
        if i == 2 {
            p.rect(px, -8.0, 1.0, 7.0, x[4], 1.0);
        }
    }
    p.rect(-3.0, -1.0, 7.0, 1.0, x[2], 1.0);
    p.px(-4.0, -1.0, x[0]);
    p.px(4.0, -1.0, x[0]);
    // the rim and the pool of melted wax round the wick, lit by the flame
    p.rect(-3.0, l, 7.0, 1.0, mix(x[5], h[2], 0.25 * fl), 1.0);
    p.px(-4.0, l, x[1]);
    p.px(4.0, l, x[1]);
    p.rect(-2.0, l + 1.0, 5.0, 1.0, mix(x[5], h[1], 0.5 * fl), 1.0);
    p.rect(-1.0, l + 1.0, 3.0, 1.0, mix(x[4], h[2], 0.45 * fl), 1.0);
    // the long drip: a lighter, glossy run down the right that bulges past the side into a bulb
    let y1 = DRIP_Y1;
    p.rect(3.0, l + 1.0, 1.0, y1 - l - 1.0, x[4], 1.0);
    p.rect(4.0, l + 2.0, 1.0, y1 - l - 2.0, x[3], 1.0);
    p.px(5.0, l + 3.0, x[0]);
    p.rect(5.0, l + 4.0, 1.0, y1 - l - 4.0, x[0], 1.0);
    p.rect(3.0, y1, 2.0, 2.0, x[4], 1.0);
    p.px(5.0, y1, x[3]);
    p.px(5.0, y1 + 1.0, x[2]);
    p.px(6.0, y1, x[0]);
    p.px(6.0, y1 + 1.0, x[0]);
    p.rect(3.0, y1 + 2.0, 3.0, 1.0, x[0], 1.0);
    p.px(3.0, l + 2.0, x[5]);
    // the short drip on the left
    p.rect(-4.0, l + 1.0, 1.0, 4.0, x[4], 1.0);
    p.px(-5.0, l + 3.0, x[1]);
    p.px(-5.0, l + 4.0, x[1]);
    p.px(-4.0, l + 5.0, x[3]);
}

struct Thread {
    vx: f64,
    vy: f64,
    life: f64,
    s: f64,
}
struct Mote {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    life: f64,
    ph: f64,
}

// the flame: half-width, edge tear, edge sway, and how far its tip may sway beyond the `sway` option
const FLAME_W: f64 = 2.6;
const FLAME_JIT: f64 = 0.25;
const FLAME_WOB: f64 = 0.6;
const SWAY_EXTRA: f64 = 0.5;
// the light: floor pool (x, y, rx, ry, strength), halo (radius, strength) rising `HALO_RISE` of the flame and following
// the sway by `LEAN`, the ring (radius, width, strength), the core (follow, rise, radius, strength)
const FLOOR: (f64, f64, f64, f64, f64) = (0.0, 1.0, 26.0, 5.0, 0.3);
const HALO: (f64, f64) = (38.0, 0.42);
const HALO_RISE: f64 = 0.4;
const LEAN: f64 = 0.3;
const RING: (f64, f64, f64) = (10.0, 4.0, 0.12);
const CORE: (f64, f64, f64, f64) = (0.5, 0.3, 10.0, 0.35);
// smoke threads: sideways and upward speed, life, size, drift (wind, rise, x drag, y drag), sway (base, per second)
const THREAD_VX: Span = [-1.5, 1.5];
const THREAD_VY: Span = [8.0, 12.0];
const THREAD_LIFE: Span = [1.4, 2.2];
const THREAD_SIZE: Span = [0.8, 1.2];
const THREAD_PULL: (f64, f64, f64, f64) = (1.0, -6.0, 1.0, 0.8);
const THREAD_SWAY: (f64, f64) = (1.0, 2.0);
// motes: where they start, drift, live; their sway, the lit range (reach shrink, distance), the least light drawn, glow
const MOTE_X: Span = [-20.0, 20.0];
const MOTE_Y: Span = [-44.0, -8.0];
const MOTE_VX: Span = [-3.0, 3.0];
const MOTE_VY: Span = [-4.0, 2.0];
const MOTE_LIFE: Span = [2.5, 4.0];
const MOTE_SWAY: f64 = 2.0;
const MOTE_NEAR: (f64, f64) = (1.2, 26.0);
const MOTE_MIN: f64 = 0.15;
const MOTE_GLOW: (f64, f64) = (3.0, 0.2);
// the dish and the candle with its drips, as boxes (x0, y0, x1, y1)
const DISH: [f64; 4] = [-10.0, -2.0, 10.0, 4.0];
const WAX: [f64; 4] = [-5.0, TOP, 7.0, 0.0];

// the dish, the candle, the flame at its tallest and widest, the smoke, the motes round the flame, and the light
fn geometry(o: &Opts) -> Geometry {
    let (gl, sway) = (o.num("glow"), o.num("sway") + SWAY_EXTRA);
    let hh = o.num("height") * (1.0 + 0.7 * o.num("stretch"));
    let cy = [WICK - hh * HALO_RISE, WICK];
    let mut e = box_reach(DISH[0], DISH[1], DISH[2], DISH[3]).union(box_reach(WAX[0], WAX[1], WAX[2], WAX[3]));
    e = e.union(tongue_box(0.0, WICK + 1.0, hh, FLAME_W, sway, FLAME_JIT, FLAME_WOB)).union(box_reach(-2.0, WICK, 2.0, WICK + 2.0));
    if o.num("smoke") > 0.0 {
        let b = bounds::drift(&Fly::over([-sway, sway], [WICK - hh, WICK], THREAD_VX, neg(THREAD_VY), THREAD_LIFE[1]), [THREAD_PULL.0; 2], [THREAD_PULL.1; 2], THREAD_PULL.2, THREAD_PULL.3);
        e = e.union(widen(b, THREAD_SWAY.0 + THREAD_SWAY.1 * THREAD_LIFE[1], 0.0).grow(smoke_r(THREAD_SIZE[1], false)));
    }
    if o.num("motes") > 0.0 {
        let near = MOTE_NEAR.1 * (MOTE_NEAR.0 - MOTE_MIN) + MOTE_GLOW.0 + 1.0;
        e = e.union(reach(0.0, cy[0], near)).union(reach(0.0, cy[1], near));
    }
    e = e.union(floor_light_reach(FLOOR.0, FLOOR.1, FLOOR.2, FLOOR.3, FLOOR.4 * gl));
    let lean = sway * LEAN;
    for y in cy {
        e = e.union(widen(reach(0.0, y, glow_radius(HALO.0, HALO.1 * gl)), lean, 0.0));
        e = e.union(widen(reach(0.0, y, RING.0 + RING.1 + 0.5), lean, 0.0));
    }
    e = e.union(widen(reach(0.0, WICK, glow_radius(CORE.2, CORE.3 * gl)), sway * CORE.0, 0.0));
    e.slack().geometry()
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let f = fit(&o.ramp("palette"), 9);
    let h = hot_first(&f);
    let rt = fit(&o.ramp("root"), 3);
    let x = fit(&o.ramp("wax"), 6);
    let b = fit(&o.ramp("brass"), 5);
    let s = o.num("seed");
    // calm: everything moves slowly, the flame now and then stretches tall
    let nf = |rate: f64, seed: f64, off: f64| NL.at(t, rate * 0.35, seed, off);
    let fl = 0.86 + 0.08 * NL.at(t, 2.0, s + 1.0, 0.0) + 0.06 * NL.at(t, 7.0, s + 2.0, 0.0);
    let stretch = js::max(0.0, NL.at(t, 0.75, s + 3.0, 0.0) - 0.3) * o.num("stretch");
    let hh = o.num("height") * (1.0 + stretch) * (0.94 + 0.06 * fl);
    let sway = NL.at(t, 0.5, s + 4.0, 0.0) * o.num("sway") + NL.at(t, 1.5, s + 5.0, 0.0) * SWAY_EXTRA;
    let gl = o.num("glow");
    let glow = mix(mix(h[3], h[4], 0.5), WHITE, 0.3);
    let cy = WICK - hh * HALO_RISE;

    // a pool of warm light on the floor and the halo behind the flame
    floor_light(p, FLOOR.0, FLOOR.1, FLOOR.2, FLOOR.3, glow, FLOOR.4 * gl * fl);
    p.glow(sway * LEAN, cy, HALO.0 * fl, glow, HALO.1 * gl * fl);
    p.glow_ring(sway * LEAN, cy, RING.0, RING.1, h[2], RING.2 * gl * fl);
    dish(p, &b, &h, fl);
    candle(p, &x, &h, fl);
    // the bead of wax: it swells at the rim, runs down the drip and sets into its bulb
    let run = (t % D) / D;
    let swell = smooth(0.0, 0.3, run);
    let slide = smooth(0.3, 0.85, run);
    let set = smooth(0.85, 1.0, run);
    if set < 1.0 && swell > 0.15 {
        let by = js::round(DRIP_Y0 + (DRIP_Y1 - DRIP_Y0) * slide);
        p.px(DRIP_X, by, mix(x[5], h[1], 0.4 * fl));
        if swell > 0.6 && set < 0.5 {
            p.px(DRIP_X + 1.0, by, x[4]);
            p.px(DRIP_X + 1.0, by + 1.0, x[2]);
        }
    }
    // the wick, glowing at its tip
    p.line(0.0, TOP, 0.0, WICK + 1.0, x[0], 1.0);
    p.px(0.0, WICK + 1.0, h[4]);
    // the flame and its blue root
    flame_tongue(p, 0.0, WICK + 1.0, hh, FLAME_W, sway, &nf, s * 31.0, &h, CALM, FLAME_JIT, FLAME_WOB);
    for dx in -2..=2 {
        let dx = dx as f64;
        let a = 1.0 - dx.abs() * 0.2;
        p.dot(dx, WICK + 1.0, if dx.abs() == 2.0 { rt[0] } else { rt[1] }, a);
        if dx.abs() <= 1.0 {
            p.dot(dx, WICK + 2.0, rt[0], 0.7);
        }
    }
    p.px(0.0, WICK, rt[2]);
    // a thread of smoke now and then off the tip
    looped(
        t,
        D,
        o.num("smoke") as usize,
        s + 300.0,
        |r, _| {
            let vx = between(r, THREAD_VX);
            let vy = -between(r, THREAD_VY);
            let life = between(r, THREAD_LIFE);
            let sz = between(r, THREAD_SIZE);
            Thread { vx, vy, life, s: sz }
        },
        |q| q.life,
        |q, age, _| {
            let [px, py, _, _] = drift(sway, WICK - hh, q.vx, q.vy, age, THREAD_PULL.0, THREAD_PULL.1, THREAD_PULL.2, THREAD_PULL.3);
            smoke_puff(p, px + NL.at(t - age, 0.6, s + 60.0, 0.0) * (THREAD_SWAY.0 + age * THREAD_SWAY.1), py, 1.0 - age / q.life, q.s, 0, false, 0.6);
        },
    );
    // motes drifting in the candlelight, catching it as they pass close
    p.on(Layer::Front);
    looped(
        t,
        D,
        o.num("motes") as usize,
        s + 400.0,
        |r, _| {
            let x = between(r, MOTE_X);
            let y = between(r, MOTE_Y);
            let vx = between(r, MOTE_VX);
            let vy = between(r, MOTE_VY);
            let life = between(r, MOTE_LIFE);
            let ph = r.range(0.0, 6.3);
            Mote { x, y, vx, vy, life, ph }
        },
        |q| q.life,
        |q, age, _| {
            let mx = q.x + q.vx * age + js::sin(age * 1.3 + q.ph) * MOTE_SWAY;
            let my = q.y + q.vy * age;
            let d = js::hypot(mx, my - cy);
            let k = js::min_n(&[1.0, age * 2.0, (q.life - age) * 2.0]) * clamp01(MOTE_NEAR.0 - d / MOTE_NEAR.1);
            if k > MOTE_MIN {
                p.dot(mx, my, if k > 0.6 { h[1] } else { h[3] }, k);
                p.glow(mx, my, MOTE_GLOW.0, h[2], MOTE_GLOW.1 * k);
            }
        },
    );
    // the hot core of the light
    p.glow(sway * CORE.0, WICK - hh * CORE.1, CORE.2, h[1], CORE.3 * gl * fl);
}
