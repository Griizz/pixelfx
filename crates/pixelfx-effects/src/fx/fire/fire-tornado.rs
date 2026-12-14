// The flame-puff, smoke and ember recipe is adapted from Sprite Fusion's open-source fire
// (https://www.spritefusion.com/pixel-art-vfx/fire), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{between, drift, fire_puff, flame_tongue, flight, floor_light, floor_light_reach, hot_first, looped, pnoise, puff_r, smoke_puff, smoke_r, tongue_box, NoiseFor, Span, BACK_LAYERS, LAYERS};
use pixelfx::core::bounds::{ellipse_reach, halo_reach};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Fire tornado",
        desc: "A spinning funnel of fire: spiral bands turning round it, licks flung off its sides, a ring of flame whirling at its foot, embers orbiting it in and out of view.",
        tags: &["fire", "tornado", "vortex", "spell", "aoe", "loop"],
        canvas: reach!(extent),
        duration: 2.0,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "funnel_glow": 1,
            "flames_glow": 1,
            "sparks_glow": 1,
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
            Control::glow("funnel_glow", "Funnel"),
            Control { key: "flames", label: "Flung flames", group: "Flames", help: "Licks of flame flung off the sides.", kind: ControlKind::Count { min: 0, max: 160 } },
            Control { key: "ring", label: "Foot flames", group: "Flames", help: "Tongues of flame whirling round the foot.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control::glow("flames_glow", "Flames"),
            Control { key: "embers", label: "Orbiting embers", group: "Sparks", help: "Embers orbiting the funnel.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control::glow("sparks_glow", "Sparks"),
            Control { key: "smoke", label: "Smoke puffs", group: "Smoke", help: "Smoke spiralling off the top.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "palette", label: "Fire palette", group: "Colour", help: "Fire colours, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const D: f64 = 2.0;
const NL: NoiseFor = NoiseFor(D);
// the spine snakes by up to `CX.0 + CX.2`; the radius is `RAD.0 + RAD.1 v^RAD.2` times the width option
const CX: (f64, f64, f64) = (3.2, 4.2, 2.0);
const RAD: (f64, f64, f64) = (3.5, 15.0, 1.35);
// the column is drawn `EDGE` radii either side of the spine (licks reach it) and up to `TOP` of the height; the pixels
// of the column per unit of its height and width, of the flames and of the embers that can sit in one block of the
// halo's cells; the floor pool, which has no drawn source (x, y, rx, ry, strength)
const EDGE: f64 = 1.35;
const TOP: f64 = 1.2;
const FUNNEL_PX: f64 = 16.0;
const FLAME_PX: f64 = 120.0;
const EMBER_PX: f64 = 40.0;
const FLOOR: (f64, f64, f64, f64, f64) = (0.0, 0.5, 40.0, 8.0, 0.4);
// orbiting embers: start height, rise, spin, distance out (start, growth a second), life, how flat the orbit lies;
// the reach of an ember's streak
const ORB_V0: Span = [0.02, 0.7];
const ORB_RISE: Span = [0.12, 0.3];
const ORB_W: Span = [4.0, 7.0];
const ORB_OUT: Span = [4.0, 12.0];
const ORB_OUT_GROW: f64 = 4.0;
const ORB_LIFE: Span = [1.2, 2.4];
const ORB_SQ: f64 = 0.28;
const EMBER_TAIL: f64 = 10.0;
// the foot ring: distance (base, wander), how flat, height (base, wander), dimmer behind, width, lean
const RING_R: (f64, f64) = (12.0, 2.0);
const RING_SQ: f64 = 0.25;
const RING_H: (f64, f64) = (5.0, 5.0);
const RING_BACK: f64 = 0.8;
const RING_W: f64 = 1.6;
const RING_LEAN: f64 = 3.0;
// smoke: life, size, rise speed, orbit radius (base, growth a second), how flat, height over the top
const SMOKE_LIFE: Span = [1.2, 2.0];
const SMOKE_SIZE: Span = [2.5, 4.0];
const SMOKE_VY: Span = [12.0, 22.0];
const SMOKE_RR: (f64, f64) = (0.8, 0.5);
const SMOKE_SQ: f64 = 0.25;
const SMOKE_TOP: f64 = 2.0;
// flung flames: where up the column, speed, life, size, how steeply they rise, drift (rise, drag x, drag y)
const FLING_V: Span = [0.05, 0.95];
const FLING_SP: Span = [20.0, 50.0];
const FLING_LIFE: Span = [0.25, 0.5];
const FLING_SIZE: Span = [1.4, 2.8];
const FLING_RISE: f64 = 0.6;
const FLING_PULL: (f64, f64, f64) = (-60.0, 3.0, 3.0);

// the column and everything round it: the spine and the widest radius, in its width and height
fn extent(o: &Opts) -> Extent {
    let (ht, w) = (o.num("height"), o.num("width"));
    let (fg, cg, sg) = (o.num("flames_glow"), o.num("funnel_glow"), o.num("sparks_glow"));
    let on = |key: &str| o.num(key) > 0.0;
    let (spine, wide) = (CX.0 + CX.2, rad(1.0, w));
    let half = spine + EDGE * wide + 1.0;
    let column = Extent::new(half, ht * TOP + 1.0, half, 1.0);
    let mut e = column.union(halo_reach(column, FUNNEL_PX * ht * w, cg));
    e = e.union(floor_light_reach(FLOOR.0, FLOOR.1, FLOOR.2, FLOOR.3, FLOOR.4 * cg));
    if on("ring") {
        let r = RING_R.0 + RING_R.1;
        let ring = ellipse_reach(0.0, 0.0, r, r * RING_SQ).plus(tongue_box(0.0, 0.0, RING_H.0 + RING_H.1, RING_W, RING_LEAN, 0.5, 1.1));
        e = e.union(ring).union(halo_reach(ring, FLAME_PX, fg));
    }
    if on("embers") {
        let vmax = ORB_V0[1] + ORB_RISE[1] * ORB_LIFE[1];
        let rr = wide + ORB_OUT[1] + ORB_OUT_GROW * ORB_LIFE[1];
        let e0 = Extent::new(spine + rr, vmax * ht + rr * ORB_SQ, spine + rr, rr * ORB_SQ);
        e = e.union(e0.grow(EMBER_TAIL)).union(halo_reach(e0.grow(EMBER_TAIL), EMBER_PX, sg));
    }
    if on("smoke") {
        let rr = wide * (SMOKE_RR.0 + SMOKE_RR.1 * SMOKE_LIFE[1]);
        let e0 = Extent::new(spine + rr, ht + SMOKE_TOP + SMOKE_VY[1] * SMOKE_LIFE[1] + rr * SMOKE_SQ, spine + rr, rr * SMOKE_SQ - ht - SMOKE_TOP);
        e = e.union(e0.grow(smoke_r(SMOKE_SIZE[1], false)));
    }
    if on("flames") {
        let x = spine + wide;
        let b = flight([-x, x], [-FLING_V[1] * ht, -FLING_V[0] * ht], [-FLING_SP[1], FLING_SP[1]], [-FLING_SP[1] * FLING_RISE, -FLING_SP[0] * FLING_RISE], FLING_LIFE[1], FLING_PULL);
        e = e.union(b.grow(puff_r(FLING_SIZE[1]))).union(halo_reach(b.grow(puff_r(FLING_SIZE[1])), FLAME_PX, fg));
    }
    e
}

// the funnel: narrow at the foot, flaring at the top, its spine snaking as it turns
fn cx(v: f64, tt: f64) -> f64 {
    CX.0 * js::sin(v * CX.1 - (tt / D) * TAU * 2.0) * v + CX.2 * js::sin((tt / D) * TAU) * v
}
fn rad(v: f64, w: f64) -> f64 {
    (RAD.0 + RAD.1 * js::pow(v, RAD.2)) * w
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
    // one scope round it all, so the light is spread once
    p.glowing(1.0, |p| draw_in(p, t, o));
}

fn draw_in(p: &mut Painter, t: f64, o: &Opts) {
    let f = fit(&o.ramp("palette"), 9);
    let h = hot_first(&f);
    let s = o.num("seed");
    let ht = o.num("height");
    let (w, turns, n_ring) = (o.num("width"), o.num("spin"), o.num("ring") as i64);
    let ph = t / D;
    let nf = |rate: f64, seed: f64, off: f64| NL.at(t, rate, seed, off);
    let glow = mix(mix(h[3], h[4], 0.5), WHITE, 0.25);
    let (fg, cg, sg) = (o.num("flames_glow"), o.num("funnel_glow"), o.num("sparks_glow"));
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
            let v0 = between(r, ORB_V0);
            let rise = between(r, ORB_RISE);
            let a = r.range(0.0, TAU);
            let w = between(r, ORB_W);
            let out = between(r, ORB_OUT);
            let life = between(r, ORB_LIFE);
            r.chance(0.2); // big: unused by the drawing
            Orb { v0, rise, a, w, out, life }
        },
        |q| q.life,
        |q, age, _| {
            let v = q.v0 + q.rise * age;
            let rr = rad(js::min(1.0, v), w) + q.out + age * ORB_OUT_GROW;
            let a = q.a + q.w * age;
            let k = 1.0 - age / q.life;
            let x = cx(js::min(1.0, v), t) + js::cos(a) * rr;
            let y = -v * ht + js::sin(a) * rr * ORB_SQ;
            let z = js::sin(a);
            orbit.push(OrbAt { x, y, z, k, vx: -js::sin(a) * rr * q.w, vy: js::cos(a) * rr * q.w * ORB_SQ });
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
            let rr = RING_R.0 + RING_R.1 * nf(2.0, n, 0.0);
            let x = js::cos(a) * rr;
            let y = z * rr * RING_SQ;
            let hh = (RING_H.0 + RING_H.1 * (0.5 + 0.5 * nf(5.0, n + 1.0, 0.0))) * (if front { 1.0 } else { RING_BACK });
            flame_tongue(p, x, y, hh, RING_W, -js::cos(a + PI / 2.0) * RING_LEAN, &nf, n, &h, if front { LAYERS } else { BACK_LAYERS }, 0.5, 1.1);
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
            let life = between(r, SMOKE_LIFE);
            let sz = between(r, SMOKE_SIZE);
            let vy = -between(r, SMOKE_VY);
            Puff { a, life, s: sz, vy }
        },
        |q| q.life,
        |q, age, _| {
            let rr = rad(1.0, w) * (SMOKE_RR.0 + age * SMOKE_RR.1);
            let a = q.a + age * 3.0;
            let x = cx(1.0, t - age) + js::cos(a) * rr;
            let y = -ht - SMOKE_TOP + q.vy * age + js::sin(a) * rr * SMOKE_SQ;
            smoke_puff(p, x, y, 1.0 - age / q.life, q.s, smoke, false, 1.0);
        },
    );
    floor_light(p, FLOOR.0, FLOOR.1, FLOOR.2, FLOOR.3, glow, FLOOR.4 * cg);
    p.on(Layer::Back);
    p.glowing(sg, |p| embers(p, false));
    p.glowing(fg, |p| ring(p, false));

    p.on(Layer::Base);
    // the column: each pixel's place round the funnel picks its heat; spiral bands turn up it; licks at its edges
    let fl = 0.85 + 0.15 * nf(7.0, s + 1.0, 0.0);
    p.glowing(cg, |p| {
        let mut y = 0.0;
        while y >= -ht * TOP {
            let v = -y / ht;
            let vv = js::min(1.0, v);
            let c = cx(vv, t);
            let r = rad(vv, w) * (1.0 + 0.08 * nf(3.0, s + 2.0, y * 0.1));
            let sp = spin(v, t, turns);
            // near the top the funnel comes apart into spiral strands of flame climbing past its rim
            let cut = clamp01((v - 0.72) / 0.42);
            let lick_l = 0.3 * js::max(0.0, pnoise(-y * 0.22 + ph * 18.0, 18.0, s + 3.0));
            let lick_r = 0.3 * js::max(0.0, pnoise(-y * 0.22 + ph * 18.0 + 9.0, 18.0, s + 4.0));
            let mut x = (c - r * EDGE).floor();
            while x <= (c + r * EDGE).ceil() {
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
            y -= 1.0;
        }
    });

    // flame flung off the spinning sides, cooling as it flies, some into smoke
    p.glowing(fg, |p| looped(
        t,
        D,
        o.num("flames") as usize,
        s + 200.0,
        |r, _| {
            let v = between(r, FLING_V);
            let side = r.sign();
            let sp = between(r, FLING_SP);
            let life = between(r, FLING_LIFE);
            let sz = between(r, FLING_SIZE);
            let ff = r.next();
            Fling { v, side, sp, life, s: sz, f: ff }
        },
        |q| q.life,
        |q, age, _| {
            let tb = t - age;
            let x0 = cx(q.v, tb) + q.side * rad(q.v, w);
            let y0 = -q.v * ht;
            let [x, y, _, _] = drift(x0, y0, q.side * q.sp, -q.sp * FLING_RISE, age, 0.0, FLING_PULL.0, FLING_PULL.1, FLING_PULL.2);
            fire_puff(p, x, y, 1.0 - age / q.life, q.s, q.f, &h, -q.side * 0.6, -0.8);
        },
    ));
    p.glowing(fg, |p| ring(p, true));
    p.glowing(sg, |p| embers(p, true));
}
