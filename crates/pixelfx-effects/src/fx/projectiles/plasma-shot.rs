// The layered head, rim rays and trail light follow Sprite Fusion's open-source energy bolt and orb
// (https://www.spritefusion.com/pixel-art-vfx/energy), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{beat, spark, spark_r, wake, wake_reach};
use pixelfx::core::bounds::{box_reach, glow_radius, glow_reach, reach, rect, times, trig_range};
use pixelfx::core::js;
use pixelfx::core::fx::{Geometry, Step};
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Plasma shot",
        desc: "A glowing plasma blob: hot knots churning in its core, a corona crackling over its skin, its tail necking into droplets that tear off, cool and wink out behind.",
        tags: &["projectile", "plasma", "energy", "sci-fi", "directional", "loop"],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "sky",
        options: r##"{
            "palette": ["#061a1c", "#0b3b34", "#0f6a4a", "#18a05a", "#3fd46a", "#8cf57e", "#d6ffc4", "#ffffff"],
            "size": 6,
            "speed": 200,
            "droplets": 11,
            "arcs": 3,
            "rays": 4,
            "motes": 14,
            "glow": 1,
            "seed": 3
        }"##,
        geometry,
        steps: &[("size", Step::Num(1.0)), ("glow", Step::Num(0.1))],
        controls: &[
            Control { key: "size", label: "Blob size", group: "Blob", help: "Radius of the plasma blob in pixels.", kind: ControlKind::Num { min: 3.0, max: 12.0, step: 1.0 } },
            Control { key: "droplets", label: "Droplets", group: "Tail", help: "Droplets tearing off the tail.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "speed", label: "Speed", group: "Tail", help: "Flight speed; motes are left further behind when it is fast.", kind: ControlKind::Num { min: 80.0, max: 500.0, step: 10.0 } },
            Control { key: "arcs", label: "Corona arcs", group: "Corona", help: "Jagged arcs leaping off the skin.", kind: ControlKind::Count { min: 0, max: 8 } },
            Control { key: "rays", label: "Corona rays", group: "Corona", help: "Short rays flickering round the rim.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "motes", label: "Motes", group: "Corona", help: "Motes flung off the corona.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "glow", label: "Glow", group: "Light", help: "Strength of the green light.", kind: ControlKind::Num { min: 0.0, max: 1.5, step: 0.1 } },
            Control { key: "palette", label: "Plasma colours", group: "Colour", help: "Ramp of the plasma, dark to bright.", kind: ControlKind::Palette },
        ],
        free_angle: true,
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const D: f64 = 0.8;
// the old canvas reached this far behind the blob at size 6; what lies past it is not drawn
const ORIGIN_X: f64 = 108.0;

// what reaches: the ion streak (how far behind, how long, how far it ripples), the skin's box (x: behind, margin,
// ahead, in blob radii; y: radii, margin), the corona (arcs: reach, height, jitter, gap; rays: reach, length, gap),
// the motes (angle, speed, life, drag, share of the flight speed, row limit, glow, streak), the droplets (how far
// behind, how hard they are pulled, how fast they are blown off, life, wave and spread, size, glow) and the lights
const ION_AT: f64 = 3.2;
const ION_LEN: f64 = 44.0;
const ION_WAVE: [f64; 2] = [0.3, 1.8];
const SKIN_X: [f64; 3] = [2.6, 60.0, 1.6];
const SKIN_Y: [f64; 2] = [2.0, 8.0];
const ARC_A: f64 = 2.3;
const ARC_SPAN: [f64; 2] = [0.45, 0.9];
const ARC_H: [f64; 2] = [1.5, 3.5];
const ARC_JITTER: f64 = 0.5;
const ARC_GAP: f64 = 0.6;
const ARC_GLOW: [f64; 2] = [6.0, 0.4];
const RAY_A: f64 = 2.2;
const RAY_LEN: [f64; 2] = [1.5, 4.0];
const RAY_GAP: f64 = 1.0;
const MOTE_A: f64 = 2.4;
const MOTE_V: [f64; 2] = [60.0, 130.0];
const MOTE_LIFE: [f64; 2] = [0.12, 0.3];
const MOTE_DRAG: f64 = 4.0;
const MOTE_FLY: f64 = 0.7;
const MOTE_ROW: f64 = 26.0;
const MOTE_GLOW: f64 = 0.4;
const MOTE_LEN: f64 = 6.0;
const DROP_AT: f64 = 2.9;
const DROP_PULL: [f64; 2] = [450.0, 800.0];
const DROP_BLOW: f64 = 16.0;
const DROP_LIFE: [f64; 2] = [0.34, 0.5];
const DROP_WAVE: [f64; 3] = [2.0, 30.0, 0.4];
const DROP_R: [f64; 2] = [0.3, 0.48];
const DROP_GLOW: [f64; 3] = [3.0, 2.0, 0.6];
// (x, radius, strength); the line's ends in blob radii
const POOL_GLOW: [f64; 3] = [-2.0, 34.0, 0.8];
const HEART_GLOW: [f64; 3] = [0.0, 16.0, 0.35];
const CORE_GLOW: [f64; 3] = [1.0, 7.0, 0.3];
const LINE_GLOW: [f64; 3] = [4.6, 7.0, 0.3];

// the old canvas round a blob of this size: the tail and droplets behind it, the corona ahead and either side
fn old_canvas(o: &Opts) -> [f64; 3] {
    let r = o.num("size").round();
    // behind, ahead, either side; at size 6, the fixed 144 x 60 canvas
    [ORIGIN_X + 3.0 * (r - 6.0), 36.0 + 2.0 * (r - 6.0), 30.0 + (r - 6.0)]
}

// the ion streak, the skin (its shade box), the corona's arcs (and the glow at their middle) and rays, the motes
// and the droplets (both held to the old canvas's left edge, the motes to their row), and the lights
fn geometry(o: &Opts) -> Geometry {
    let (rr, v, gl) = (o.num("size"), o.num("speed"), o.num("glow"));
    let left = -old_canvas(o)[0] + 2.0;
    let t0 = -rr * ION_AT;
    let wave = ION_WAVE[0] + ION_WAVE[1];
    let mut e = rect([t0 - ION_LEN, t0], [-wave, wave + 1.0]).grow(1.0);
    e = e.union(box_reach(-rr * SKIN_X[0] - SKIN_X[1], -rr * SKIN_Y[0] - SKIN_Y[1], rr * SKIN_X[2], rr * SKIN_Y[0] + SKIN_Y[1]));
    let arc = rr + ARC_GAP + ARC_H[1] + ARC_JITTER + 0.4;
    e = e.union(reach(0.0, 0.0, arc + glow_radius(ARC_GLOW[0], ARC_GLOW[1] * gl)));
    e = e.union(reach(0.0, 0.0, arc.max(rr + RAY_GAP + RAY_LEN[1] + 0.4)));
    let (c, s) = trig_range([-MOTE_A, MOTE_A]);
    let at = rr + 1.0;
    let motes = wake_reach([at * c[0], at * c[1]], [at * s[0], at * s[1]], times(c, MOTE_V), times(s, MOTE_V), MOTE_LIFE[1], v * MOTE_FLY, MOTE_DRAG, 0.0);
    e = e.union(motes.intersect(Extent::new(-(left + 4.0), MOTE_ROW, f64::INFINITY, MOTE_ROW)).grow(spark_r(MOTE_LEN, MOTE_GLOW)));
    let life = DROP_LIFE[1];
    let down = DROP_WAVE[0] + DROP_WAVE[1] * life * (DROP_WAVE[2] + life);
    let drops = rect([(-rr * DROP_AT - 0.5 * DROP_PULL[1] * life * life - DROP_BLOW * life).max(left + 4.0), -rr * DROP_AT], [-down, down]);
    e = e.union(drops.grow(glow_radius(DROP_GLOW[0] + DROP_GLOW[1] * rr * DROP_R[1], DROP_GLOW[2] * gl) + 1.0));
    for [x, r, k] in [POOL_GLOW, HEART_GLOW, CORE_GLOW] {
        e = e.union(glow_reach(x, 0.0, r, k * gl));
    }
    for x in [-rr, -rr * LINE_GLOW[0]] {
        e = e.union(glow_reach(x, 0.0, LINE_GLOW[1], LINE_GLOW[2] * gl));
    }
    e.slack().geometry()
}

#[derive(Clone, Copy)]
struct Ball {
    x: f64,
    y: f64,
    r: f64,
    h: f64,
    core: f64,
    k: f64,
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let rr_ = o.num("size");
    let v = o.num("speed");
    let gl = o.num("glow");
    let s = o.num("seed");
    let w = (TAU * t) / D;
    let fr = (t * 30.0 + 1e-6).floor();
    let left = -old_canvas(o)[0] + 2.0;

    // an ion streak left in the air behind it, rippling and cooling in steps
    let t0 = -rr_ * ION_AT;
    let tail = |x: f64| js::sin(x * 0.2 + w * 2.0) * (ION_WAVE[0] + ((t0 - x) / ION_LEN) * ION_WAVE[1]);
    let mut x = t0;
    while x > t0 - ION_LEN {
        let u = (t0 - x) / ION_LEN;
        let y = tail(x);
        p.dot(x, y, if u < 0.2 { c[6] } else if u < 0.45 { c[5] } else { c[4] }, if u < 0.55 { 1.0 } else { (1.0 - u) / 0.45 });
        if u < 0.3 {
            p.px(x, y + 1.0, if u < 0.15 { c[5] } else { c[4] });
        }
        x -= 1.0;
    }

    // the blob as a field of balls: a body, three hot knots churning round inside it, a wagging tail, and droplets
    let mut all = vec![Ball { x: 0.0, y: 0.0, r: rr_, h: 1.0, core: 0.8, k: 0.0 }];
    for i in 0..3 {
        let fi = i as f64;
        let a = w * [2.0, -3.0, 5.0][i] + (fi * TAU) / 3.0;
        let d = rr_ * (0.5 + 0.1 * js::sin(w * 3.0 + fi * 2.0));
        all.push(Ball { x: js::cos(a) * d - 0.4, y: js::sin(a) * d * 0.8, r: rr_ * 0.32, h: 1.0, core: 1.0, k: 0.0 });
    }
    // the tail: thick and hot where it leaves the body, tapering and cooling to a point, its axis still glowing
    for i in 1..=6 {
        let fi = i as f64;
        let x = -rr_ * (0.5 + fi * 0.42);
        let wag = js::sin(w * 2.0 - fi * 0.9) * (0.3 + fi * 0.28);
        let r = rr_ * (0.62 - fi * 0.08);
        all.push(Ball { x, y: wag, r, h: 0.96 - fi * 0.05, core: ((5.2 - fi * 0.65) * 0.3).sqrt() / r, k: 0.0 });
    }
    let n_balls = all.len();
    cycle(t, D, o.num("droplets") as usize, s, |r: &Rng| r.range(DROP_LIFE[0], DROP_LIFE[1]), |age, life, r, _| {
        let k = age / life;
        let pull = r.range(DROP_PULL[0], DROP_PULL[1]);
        let x = -rr_ * DROP_AT - 0.5 * pull * age * age - r.range(0.0, DROP_BLOW) * age;
        let y = js::sin(w * 2.0 - 5.4 + age * 12.0) * DROP_WAVE[0] + r.range(-DROP_WAVE[1], DROP_WAVE[1]) * age * (DROP_WAVE[2] + age);
        let rad = rr_ * r.range(DROP_R[0], DROP_R[1]) * (1.0 - k * 0.6);
        all.push(Ball { x, y, r: rad, h: 0.97 * (1.0 - k * 0.75), core: (js::max(0.0, 1.0 - k * 1.3) * 7.0 * 0.3).sqrt() / rad, k });
    });
    // the skin comes from a compact field; the hot bands inside come only from the body and its churning knots
    p.shade(-rr_ * SKIN_X[0] - SKIN_X[1], -rr_ * SKIN_Y[0] - SKIN_Y[1], rr_ * SKIN_X[2], rr_ * SKIN_Y[0] + SKIN_Y[1], |x, y, _| {
        let mut f = 0.0;
        let mut heat = 0.0;
        let mut hh = 0.0;
        for b in &all {
            let dx = x - b.x;
            let dy = y - b.y;
            let d2 = dx * dx + dy * dy;
            let q = d2 / (4.0 * b.r * b.r);
            if q < 1.0 {
                let cc = ((1.0 - q) * (1.0 - q)) / 0.5625;
                f += cc;
                heat += cc * b.h;
            }
            if b.core != 0.0 && !b.core.is_nan() {
                hh += (b.core * b.core * b.r * b.r) / (d2 + 0.3);
            }
        }
        if f < 1.0 {
            return 0;
        }
        let lvl = if hh > 10.0 {
            7.0
        } else if hh > 4.6 {
            6.0
        } else if hh > 2.2 {
            5.0
        } else if f > 1.4 {
            4.0
        } else {
            3.0
        };
        let cap = js::round(2.0 + (heat / f) * 5.4);
        c[js::max(2.0, js::min(if x > rr_ * 0.3 && lvl < 5.0 { lvl + 1.0 } else { lvl }, cap)) as usize]
    });

    // the corona: jagged arcs leaping off the skin and back, and rays flickering round the rim, new every frame
    for j in 0..o.num("arcs") as usize {
        let g = rng!(fr, j, s);
        let a0 = g.range(-ARC_A, ARC_A);
        let span = g.range(ARC_SPAN[0], ARC_SPAN[1]) * g.sign();
        let n = 6;
        let hgt = g.range(ARC_H[0], ARC_H[1]);
        let mut pts = Vec::with_capacity(n + 1);
        for i in 0..=n {
            let fi = i as f64;
            let a = a0 + (span * fi) / n as f64;
            let rr = rr_ + ARC_GAP + hgt * js::sin((PI * fi) / n as f64) + (if i % n != 0 { g.range(-ARC_JITTER, ARC_JITTER) } else { 0.0 });
            pts.push([js::cos(a) * rr - 0.4, js::sin(a) * rr * 0.92]);
        }
        p.polyline(&pts, if j != 0 { c[5] } else { c[6] }, 1.0);
        p.px(pts[3][0], pts[3][1], WHITE);
        p.glow(pts[3][0], pts[3][1], ARC_GLOW[0], c[5], ARC_GLOW[1] * gl);
    }
    for j in 0..o.num("rays") as usize {
        let g = rng!(fr, j + 9, s);
        let a = g.range(-RAY_A, RAY_A);
        let l = g.range(RAY_LEN[0], RAY_LEN[1]);
        let r0 = rr_ + RAY_GAP;
        let x0 = js::cos(a) * r0 - 0.4;
        let y0 = js::sin(a) * r0 * 0.92;
        p.line(x0, y0, x0 + js::cos(a) * l, y0 + js::sin(a) * l, if j % 2 == 1 { c[4] } else { c[5] }, 1.0);
    }
    // motes flung off the corona, streaking back
    let sp = [WHITE, c[6], c[5], c[3]];
    beat(t, D, o.num("motes") as usize, s + 5.0, |r: &Rng| r.range(MOTE_LIFE[0], MOTE_LIFE[1]), |age, life, r, _| {
        let a = r.range(-MOTE_A, MOTE_A);
        let spd = r.range(MOTE_V[0], MOTE_V[1]);
        let [x, y, vx, vy] = wake(js::cos(a) * (rr_ + 1.0), js::sin(a) * (rr_ + 1.0), js::cos(a) * spd, js::sin(a) * spd, age, v * MOTE_FLY, MOTE_DRAG, 0.0);
        if x > left + 4.0 && y.abs() < MOTE_ROW {
            spark(p, x, y, vx, vy, 1.0 - age / life, &sp, MOTE_GLOW, 0.015, MOTE_LEN);
        }
    });

    // light: a big soft pool, a hot heart that pulses with the churn, a point on every droplet
    let pulse = 0.85 + 0.15 * js::sin(w * 4.0);
    p.glow(POOL_GLOW[0], 0.0, POOL_GLOW[1], c[3], POOL_GLOW[2] * pulse * gl);
    p.glow(HEART_GLOW[0], 0.0, HEART_GLOW[1], c[4], HEART_GLOW[2] * pulse * gl);
    p.glow(CORE_GLOW[0], 0.0, CORE_GLOW[1], c[6], CORE_GLOW[2] * pulse * gl);
    p.glow_line(-rr_, 0.0, -rr_ * LINE_GLOW[0], 0.0, LINE_GLOW[1], c[3], LINE_GLOW[2] * gl);
    for d in &all[n_balls..] {
        if d.x < left + 4.0 {
            continue;
        }
        if d.k < 0.6 && d.x < -rr_ * 3.5 {
            p.px(d.x, d.y, if d.k < 0.3 { c[7] } else { c[6] });
        }
        p.glow(d.x, d.y, DROP_GLOW[0] + d.r * DROP_GLOW[1], c[2], DROP_GLOW[2] * (1.0 - d.k) * gl);
    }
}

