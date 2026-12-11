// The spark and fire-ball recipes are adapted from Sprite Fusion's open-source explosion
// (https://www.spritefusion.com/pixel-art-vfx/explosion), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{beat, cloud, pixel_shape, spark, spark_r, wake, wake_reach, CloudOpts, CloudPuff, PixelShape};
use pixelfx::core::bounds::{box_reach, glow_radius, glow_reach, rect, sweep};
use pixelfx::core::fx::{Geometry, Step};
use pixelfx::core::js;
use pixelfx::core::*;
use std::sync::LazyLock;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Rocket",
        desc: "A steel rocket roars along: a flickering jet with shock diamonds and a white-hot nozzle, a thick billowing smoke trail lit by the flame, sparks shed behind.",
        tags: &["projectile", "rocket", "missile", "smoke", "fire", "directional", "loop"],
        geometry,
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "sky",
        options: r##"{
            "palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "metal": ["#0f0d16", "#25243a", "#3e4058", "#61667f", "#8e97b0", "#c4cce0", "#f2f6ff"],
            "paint": ["#3a0d14", "#7c1a22", "#bd2f2c", "#ec5a45", "#ff9b7e"],
            "smoke": ["#26222e", "#3d3846", "#5a5463", "#7e7887", "#a7a1ad", "#d0cad2", "#f1ecee"],
            "speed": 120,
            "flame": 22,
            "smoke_puffs": 66,
            "smoke_density": 1.3,
            "embers": 9,
            "tongues": 30,
            "sparks": 30,
            "seed": 5
        }"##,
        steps: &[("smoke_density", Step::Num(0.1))],
        controls: &[
            Control { key: "speed", label: "Speed", group: "Rocket", help: "Flight speed; smoke and sparks are left further behind when it is fast.", kind: ControlKind::Num { min: 40.0, max: 300.0, step: 10.0 } },
            Control { key: "metal", label: "Body colours", group: "Rocket", help: "Steel ramp of the body and fins.", kind: ControlKind::Palette },
            Control { key: "paint", label: "Paint colours", group: "Rocket", help: "Ramp of the painted nose and band.", kind: ControlKind::Palette },
            Control { key: "flame", label: "Flame length", group: "Jet", help: "Mean length of the jet in pixels.", kind: ControlKind::Num { min: 10.0, max: 34.0, step: 1.0 } },
            Control { key: "tongues", label: "Flame tongues", group: "Jet", help: "Tongues of flame torn off the jet's tip.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "sparks", label: "Sparks", group: "Jet", help: "Sparks shed behind, streaking back and dropping.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "embers", label: "Embers", group: "Jet", help: "Embers carried off in the smoke.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "smoke_puffs", label: "Smoke puffs", group: "Smoke", help: "Puffs in the billowing trail.", kind: ControlKind::Count { min: 0, max: 120 } },
            Control { key: "smoke_density", label: "Smoke density", group: "Smoke", help: "How thick and opaque the trail is.", kind: ControlKind::Num { min: 0.4, max: 2.2, step: 0.1 } },
            Control { key: "smoke", label: "Smoke colours", group: "Smoke", help: "Ramp of the smoke.", kind: ControlKind::Palette },
            Control { key: "palette", label: "Fire colours", group: "Colour", help: "Ramp of the flame and sparks, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const D: f64 = 1.2;
// the old canvas reached this far behind the nose; what lies past it is not drawn
const ORIGIN_X: f64 = 252.0;
const NOZZLE: f64 = -14.0; // the bell's exit: the jet starts here

// what reaches: the jet (its length as a share of `flame`: floor, flicker), the rocket's bob, the smoke (where it
// leaves as a share of `flame`, speed, life, sideways speed, drag, how far it lifts and sways, size: start, then
// the big or the small puffs' end, and the dip the swell starts from), the embers (where, speed, life, drag, fall,
// light), the tongues (where, speed, life, drag, fall, size) and the sparks of the two sheddings
const JET: [f64; 2] = [0.84, 0.32];
const BOB: f64 = 1.0;
const SMOKE_X: [f64; 2] = [0.62, 0.8];
const SMOKE_LIFE: [f64; 2] = [1.1, 1.45];
const SMOKE_V: [f64; 2] = [75.0, 105.0];
const SMOKE_VY: f64 = 20.0;
const SMOKE_DRAG: f64 = 3.0;
const SMOKE_RISE: [f64; 2] = [6.0, 16.0];
const SMOKE_SWAY: f64 = 2.0;
const SMOKE_R: [f64; 2] = [2.2, 3.0];
const SMOKE_END: [f64; 4] = [14.0, 19.0, 8.0, 13.0];
const SMOKE_DIP: f64 = 2.6;
const SMOKE_ROW: f64 = 1.0;
const EMBER_X: f64 = 0.6;
const EMBER_V: [f64; 2] = [40.0, 120.0];
const EMBER_VY: [f64; 2] = [-40.0, 30.0];
const EMBER_LIFE: [f64; 2] = [0.6, 1.1];
const EMBER_DRAG: f64 = 2.5;
const EMBER_FALL: f64 = -8.0;
const EMBER_GLOW: [f64; 2] = [3.0, 0.35];
const TONGUE_X: [f64; 2] = [0.6, 0.9];
const TONGUE_ROW: f64 = 1.5;
const TONGUE_V: [f64; 2] = [10.0, 50.0];
const TONGUE_VY: f64 = 12.0;
const TONGUE_LIFE: [f64; 2] = [0.08, 0.16];
const TONGUE_DRAG: f64 = 4.0;
const TONGUE_FALL: f64 = -30.0;
const TONGUE_R: f64 = 2.2;
const TONGUE_GLOW: [f64; 3] = [2.4, 2.0, 0.2];

// one shedding of sparks: where they leave (from the nozzle, back to this share of `flame`), the row they leave
// in, speed, life, drag, fall, glow
struct Shed {
    x: [f64; 2],
    row: f64,
    vx: [f64; 2],
    vy: [f64; 2],
    life: [f64; 2],
    drag: f64,
    fall: f64,
    glow: f64,
}
const SHED: [Shed; 2] = [
    Shed { x: [2.0, 0.7], row: 1.5, vx: [20.0, 190.0], vy: [-80.0, 50.0], life: [0.18, 0.45], drag: 2.6, fall: 160.0, glow: 0.45 },
    Shed { x: [4.0, 0.8], row: 1.0, vx: [10.0, 80.0], vy: [-60.0, 10.0], life: [0.5, 0.8], drag: 1.8, fall: 170.0, glow: 0.5 },
];
const SHED_LONG: usize = 8;
const SPARK_LEN: f64 = 9.0;
// the lights: (x, row, radius, strength, how much of the jet's flicker it takes); the line's end in jets
const GLOWS: [[f64; 5]; 4] = [[-6.0, 0.0, 26.0, 0.24, 1.0], [-10.0, 0.0, 60.0, 0.28, 1.0], [-1.0, 0.5, 8.0, 0.45, 0.0], [3.0, 5.0, 12.0, 0.22, 1.0]];
const LINE_GLOW: [f64; 3] = [11.0, 0.2, 0.9];

// y -3..3 → the body, seam and paint characters
fn body(y: f64) -> char {
    ['4', '6', '5', '4', '3', '2', '1'][(y + 3.0) as usize]
}
fn seam(y: f64) -> char {
    ['3', '4', '4', '3', '2', '1', '1'][(y + 3.0) as usize]
}
fn paint(y: f64) -> char {
    ['d', 'e', 'e', 'd', 'c', 'b', 'a'][(y + 3.0) as usize]
}

// the rocket: a steel body lit from above with a specular line, a painted ogive nose and band, swept fins with
// lit leading edges, a dark bell with a glowing lip
static SHIP: LazyLock<PixelShape> = LazyLock::new(|| {
    pixel_shape(-15.0, -9.0, 30, 19, |set| {
        for yi in -3..=3 {
            for xi in -11..=5 {
                set(xi as f64, yi as f64, body(yi as f64));
            }
        }
        for yi in -3..=3 {
            let y = yi as f64;
            set(-3.0, y, seam(y));
            set(-9.0, y, paint(y));
            set(-8.0, y, paint(y));
        }
        for (xs, h) in [(6, 3), (7, 3), (8, 2), (9, 2), (10, 1), (11, 1), (12, 0), (13, 0)] {
            for yi in -h..=h {
                set(xs as f64, yi as f64, paint(yi as f64));
            }
        }
        set(7.0, -2.0, 'w');
        set(8.0, -2.0, 'w');
        set(9.0, -1.0, 'e');
        set(13.0, 0.0, 'e');
        // fins, the top one in the light, the bottom one in shadow; each leading edge catches a highlight
        for (i, [a, b]) in [[-13, -8], [-13, -9], [-13, -10], [-13, -11]].into_iter().enumerate() {
            let fi = i as f64;
            for x in a..=b {
                set(x as f64, -4.0 - fi, if x == b { '5' } else if i > 1 { '4' } else { '3' });
                set(x as f64, 4.0 + fi, if x == b { '3' } else if i > 1 { '1' } else { '2' });
            }
        }
        // the bell: a throat and a flared exit, its lip glowing
        for y in -2..=2 {
            set(-12.0, y as f64, if y < 0 { '3' } else { '2' });
        }
        for y in -3..=3 {
            set(-13.0, y as f64, if y < -1 { '2' } else { '1' });
        }
        set(-14.0, -3.0, 'h');
        set(-14.0, 3.0, 'h');
        for y in -2i32..=2 {
            set(-14.0, y as f64, if y.abs() < 2 { 'x' } else { 'h' });
        }
    })
});

// the jet: a cone of flame out of the bell in clean bands, white-hot at the nozzle, with a chain of shock
// diamonds down its middle; fr changes every frame so it flickers
fn jet(p: &mut Painter, f: &[u32], x0: f64, y0: f64, j: f64, wob: f64, fr: f64) {
    let dia: [f64; 4] = std::array::from_fn(|i| 3.6 + i as f64 * 4.3 + (rand!(fr, i, 41) - 0.5) * 0.7);
    p.shade(x0 - j - 2.0, y0 - 6.0, x0, y0 + 6.0, |x, y, _| {
        let u = x0 - x;
        if u < 0.0 {
            return 0;
        }
        let q = u / j;
        if q > 1.05 {
            return 0;
        }
        let ady = (y - y0).abs();
        let qq = js::min(q, 1.0);
        let w = (2.6 + 2.4 * js::pow(qq, 0.7)) * (1.0 - qq * qq) * wob;
        let m = w - ady + (rand!(x.floor() * 7.0 + y.floor() * 131.0, fr) - 0.5) * 0.9 * js::min(1.0, 0.25 + q * 2.0);
        if m < -0.5 {
            return 0;
        }
        if m < 0.5 {
            return f[if q < 0.45 { 3 } else { 2 }];
        }
        for (i, &di) in dia.iter().enumerate() {
            if di > j * 0.72 {
                break;
            }
            let fi = i as f64;
            let d = (u - di).abs() / (1.9 - fi * 0.15) + ady / (1.7 - fi * 0.25);
            if d < 1.0 {
                return if d < 0.55 && i < 3 { f[8] } else { f[7] };
            }
        }
        if u < 1.6 && ady < 1.6 {
            return f[8];
        }
        let lvl = (1.0 - ady / js::max(0.6, w)) * (1.0 - js::pow(qq, 1.5));
        if lvl > 0.62 {
            if u < 3.0 {
                f[7]
            } else {
                f[5]
            }
        } else if lvl > 0.38 {
            f[5]
        } else if lvl > 0.16 {
            f[4]
        } else {
            f[3]
        }
    });
}

fn bob(tt: f64) -> f64 {
    js::round(js::sin((tt / D) * TAU) * 0.62)
}

// the rocket and its jet (the shade box, at its longest), the smoke, embers and sparks (held to the old canvas's
// left edge) and tongues, the lights (at the jet's longest flicker, the rocket bobbing a row either way)
fn geometry(o: &Opts) -> Geometry {
    let (j0, v) = (o.num("flame"), o.num("speed"));
    let left = -ORIGIN_X + 2.0;
    let fl = JET[0] + JET[1];
    let cull = |from: f64| Extent::new(-from, f64::INFINITY, f64::INFINITY, f64::INFINITY);
    let (w, h) = (SHIP.rows[0].len() as f64, SHIP.rows.len() as f64);
    let mut e = rect([SHIP.x0, SHIP.x0 + w], [SHIP.y0 - BOB, SHIP.y0 + h + BOB]);
    e = e.union(box_reach(NOZZLE - j0 * fl - 2.0, -BOB + 0.5 - 6.0, NOZZLE, BOB + 0.5 + 6.0));
    if o.num("smoke_puffs") > 0.0 {
        let life = SMOKE_LIFE[1];
        let rows = [-BOB - SMOKE_ROW, BOB + SMOKE_ROW];
        let puffs = wake_reach([NOZZLE - j0 * SMOKE_X[1], NOZZLE - j0 * SMOKE_X[0]], rows, [-SMOKE_V[1], -SMOKE_V[0]], [-SMOKE_VY, SMOKE_VY], life, v, SMOKE_DRAG, 0.0);
        // lifted by up to half of 16 px/s² over its life, swayed by up to 2 px/s
        let lift = Extent::new(0.0, 0.5 * SMOKE_RISE[1] * life * life + SMOKE_SWAY * life, 0.0, SMOKE_SWAY * life);
        let big = SMOKE_R[1] + SMOKE_END[1] - SMOKE_DIP;
        e = e.union(puffs.plus(lift).intersect(cull(left + 1.0 + SMOKE_R[0])).grow(big + 1.0));
    }
    if o.num("embers") > 0.0 {
        let at = NOZZLE - j0 * EMBER_X;
        let embers = wake_reach([at, at], [-BOB, BOB], [-EMBER_V[1], -EMBER_V[0]], EMBER_VY, EMBER_LIFE[1], v, EMBER_DRAG, EMBER_FALL);
        e = e.union(embers.intersect(cull(left + 2.0)).grow(glow_radius(EMBER_GLOW[0], EMBER_GLOW[1]) + 1.0));
    }
    if o.num("tongues") > 0.0 {
        let tongues = wake_reach([NOZZLE - j0 * TONGUE_X[1], NOZZLE - j0 * TONGUE_X[0]], [-BOB - TONGUE_ROW, BOB + TONGUE_ROW], [-TONGUE_V[1], -TONGUE_V[0]], [-TONGUE_VY, TONGUE_VY], TONGUE_LIFE[1], v, TONGUE_DRAG, TONGUE_FALL);
        e = e.union(tongues.grow(glow_radius(TONGUE_R * TONGUE_GLOW[0] + TONGUE_GLOW[1], TONGUE_GLOW[2]) + 1.0));
    }
    for (i, sh) in SHED.iter().enumerate() {
        if i == 0 && o.num("sparks") <= 0.0 {
            continue;
        }
        let row = [-BOB - sh.row, BOB + sh.row];
        let sparks = wake_reach([NOZZLE - j0 * sh.x[1], NOZZLE - sh.x[0]], row, [-sh.vx[1], -sh.vx[0]], sh.vy, sh.life[1], v, sh.drag, sh.fall);
        e = e.union(sparks.intersect(cull(left + 10.0)).grow(spark_r(SPARK_LEN, sh.glow)));
    }
    for (i, [dx, y, r, k, flicker]) in GLOWS.into_iter().enumerate() {
        // the first light sits behind the jet's tail
        let x = NOZZLE + dx - if i == 0 { j0 } else { 0.0 };
        e = e.union(sweep(glow_reach(x, y, r, k * if flicker > 0.0 { fl } else { 1.0 }), [0.0, 0.0], [-BOB, BOB]));
    }
    let k = LINE_GLOW[1];
    for x in [NOZZLE - 3.0, NOZZLE - j0 * fl * LINE_GLOW[2]] {
        e = e.union(sweep(glow_reach(x, 0.5, LINE_GLOW[0], k), [0.0, 0.0], [-BOB, BOB]));
    }
    e.slack().geometry()
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let f = fit(&o.ramp("palette"), 9);
    let m = fit(&o.ramp("metal"), 7);
    let a_ = fit(&o.ramp("paint"), 5);
    let sm = fit(&o.ramp("smoke"), 7);
    let s = o.num("seed");
    let v = o.num("speed");
    let j0 = o.num("flame");
    let fr = (t * 30.0 + 1e-6).floor();
    let by = bob(t);
    let j = j0 * (0.84 + 0.32 * rand!(fr, s, 1));
    let wob = 0.92 + 0.16 * rand!(fr, s, 2);
    let fl = j / j0;
    let left = -ORIGIN_X + 2.0;
    let sp = [f[7], f[6], f[4], f[3]];

    // smoke: puffs leave the tail of the flame, stream back, swell and rise, lit by the fire while young
    let mut list = Vec::new();
    beat(t, D, o.num("smoke_puffs") as usize, s + 1.0, |r: &Rng| r.range(SMOKE_LIFE[0], SMOKE_LIFE[1]), |age, life, r, _| {
        let x0 = NOZZLE - j0 * r.range(SMOKE_X[0], SMOKE_X[1]);
        let y0 = bob(t - age) + r.range(-SMOKE_ROW, SMOKE_ROW);
        let vx = -r.range(SMOKE_V[0], SMOKE_V[1]);
        let vy = r.range(-SMOKE_VY, SMOKE_VY);
        let [x, y, _, _] = wake(x0, y0, vx, vy, age, v, SMOKE_DRAG, 0.0);
        let k = age / life;
        let rise = 0.5 * r.range(SMOKE_RISE[0], SMOKE_RISE[1]) * age * age;
        let sway = js::sin(age * 2.3 + r.range(0.0, TAU)) * age * SMOKE_SWAY;
        let rad = r.range(SMOKE_R[0], SMOKE_R[1]) + ((if r.chance(0.25) { r.range(SMOKE_END[0], SMOKE_END[1]) } else { r.range(SMOKE_END[2], SMOKE_END[3]) }) - SMOKE_DIP) * (1.0 - js::exp(-2.2 * age));
        if x - rad < left + 1.0 {
            return;
        }
        let a = js::min(1.0, age * 16.0) * js::pow(1.0 - k, 1.25) * 0.68 * smooth(left, left + 40.0, x - rad);
        let b = clamp01(0.95 - k * 0.75 + r.range(-0.08, 0.08));
        let w = js::exp(-age * r.range(3.5, 6.0));
        list.push(CloudPuff { x, y: y - rise + sway, r: rad, a, b, w });
    });
    let wr = [mix(f[0], sm[0], 0.5), mix(f[1], sm[1], 0.45), mix(f[2], sm[2], 0.35), f[3], f[4], f[6], f[7]];
    cloud(p, &list, &sm, &wr, CloudOpts { dens: o.num("smoke_density"), lit: 1.5, ..Default::default() });
    // the smoke right behind the flame glows from inside
    p.glow(NOZZLE - j0 - 6.0, by, GLOWS[0][2], f[4], GLOWS[0][3] * fl);

    // embers carried off in the smoke, cooling and winking out
    beat(t, D, o.num("embers") as usize, s + 4.0, |r: &Rng| r.range(EMBER_LIFE[0], EMBER_LIFE[1]), |age, life, r, _| {
        let k = 1.0 - age / life;
        let vx = -r.range(EMBER_V[0], EMBER_V[1]);
        let vy = r.range(EMBER_VY[0], EMBER_VY[1]);
        let [x, y, _, _] = wake(NOZZLE - j0 * EMBER_X, bob(t - age), vx, vy, age, v, EMBER_DRAG, EMBER_FALL);
        if x < left + 2.0 || (k < 0.3 && rand!(fr, r.int(0.0, 999.0)) < 0.5) {
            return;
        }
        let c = if k > 0.6 { f[6] } else if k > 0.3 { f[4] } else { f[2] };
        p.px(x, y, c);
        p.glow(x, y, EMBER_GLOW[0], c, EMBER_GLOW[1] * k);
    });

    // tongues of flame torn off the tip of the jet, cooling and shrinking as they fall behind
    beat(t, D, o.num("tongues") as usize, s + 3.0, |r: &Rng| r.range(TONGUE_LIFE[0], TONGUE_LIFE[1]), |age, life, r, _| {
        let k = age / life;
        let x0 = NOZZLE - j0 * r.range(TONGUE_X[0], TONGUE_X[1]);
        let y0 = bob(t - age) + r.range(-TONGUE_ROW, TONGUE_ROW);
        let vx = -r.range(TONGUE_V[0], TONGUE_V[1]);
        let vy = r.range(-TONGUE_VY, TONGUE_VY);
        let [x, y, _, _] = wake(x0, y0, vx, vy, age, v, TONGUE_DRAG, TONGUE_FALL);
        let idx = (7.0 - (js::pow(k, 0.7) * 4.0).floor()) as usize;
        let rad = r.range(1.2, TONGUE_R) * (1.0 - k * 0.6);
        p.circle(x, y, rad, f[idx - 2], 1.0);
        p.circle(x + rad * 0.25, y - rad * 0.1, rad * 0.65, f[idx], 1.0);
        p.glow(x, y, rad * TONGUE_GLOW[0] + TONGUE_GLOW[1], f[idx], TONGUE_GLOW[2] * (1.0 - k));
    });

    // sparks shed behind, streaking back and dropping
    let shed = |i: usize| &SHED[i];
    beat(t, D, o.num("sparks") as usize, s + 2.0, |r: &Rng| r.range(shed(0).life[0], shed(0).life[1]), |age, life, r, _| {
        let sh = shed(0);
        let x0 = NOZZLE - r.range(sh.x[0], j0 * sh.x[1]);
        let y0 = bob(t - age) + r.range(-sh.row, sh.row);
        let vx = -r.range(sh.vx[0], sh.vx[1]);
        let vy = r.range(sh.vy[0], sh.vy[1]);
        let [x, y, vx, vy] = wake(x0, y0, vx, vy, age, v, sh.drag, sh.fall);
        if x > left + 10.0 {
            spark(p, x, y, vx, vy, 1.0 - age / life, &sp, sh.glow, 0.022, SPARK_LEN);
        }
    });
    beat(t, D, SHED_LONG, s + 6.0, |r: &Rng| r.range(shed(1).life[0], shed(1).life[1]), |age, life, r, _| {
        let sh = shed(1);
        let x0 = NOZZLE - r.range(sh.x[0], j0 * sh.x[1]);
        let y0 = bob(t - age) + r.range(-sh.row, sh.row);
        let vx = -r.range(sh.vx[0], sh.vx[1]);
        let vy = r.range(sh.vy[0], sh.vy[1]);
        let [x, y, vx, vy] = wake(x0, y0, vx, vy, age, v, sh.drag, sh.fall);
        if x > left + 10.0 {
            spark(p, x, y, vx, vy, 1.0 - age / life, &sp, sh.glow, 0.022, SPARK_LEN);
        }
    });

    jet(p, &f, NOZZLE, by + 0.5, j, wob, fr + s * 31.0);
    let pal = [
        ('o', hex("#100d17")),
        ('1', m[1]),
        ('2', m[2]),
        ('3', m[3]),
        ('4', m[4]),
        ('5', m[5]),
        ('6', m[6]),
        ('a', a_[0]),
        ('b', a_[1]),
        ('c', a_[2]),
        ('d', a_[3]),
        ('e', a_[4]),
        ('w', WHITE),
        ('h', f[5]),
        ('x', f[8]),
    ];
    p.sprite(&SHIP.rows(), &pal, SHIP.x0, SHIP.y0 + by, &SpriteOpts::default());

    // light: a warm pool round the tail that breathes with the jet, the flame's own glow, a white-hot nozzle
    p.glow(NOZZLE + GLOWS[1][0], by, GLOWS[1][2], f[4], GLOWS[1][3] * fl);
    p.glow_line(NOZZLE - 3.0, by + 0.5, NOZZLE - j * LINE_GLOW[2], by + 0.5, LINE_GLOW[0], f[4], LINE_GLOW[1]);
    p.glow(NOZZLE + GLOWS[2][0], by + GLOWS[2][1], GLOWS[2][2], f[7], GLOWS[2][3]);
    p.glow(NOZZLE + GLOWS[3][0], by + GLOWS[3][1], GLOWS[3][2], f[4], GLOWS[3][3] * fl); // the flame lights the tail from below
}
