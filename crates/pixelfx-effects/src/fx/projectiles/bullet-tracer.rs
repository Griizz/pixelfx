// The spark and streak recipes are adapted from Sprite Fusion's open-source impact ricochet
// (https://www.spritefusion.com/pixel-art-vfx/impact), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{beat, cloud, spark, spark_r, wake, wake_reach, CloudOpts, CloudPuff};
use pixelfx::core::bounds::{box_reach, glow_reach, rect};
use pixelfx::core::js;
use pixelfx::core::fx::{Geometry, Step};
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Bullet tracer",
        desc: "A white-hot slug tearing along, its tracer burning behind it in a long streak that sputters and cools from white through gold to red, shedding sparks and a thread of smoke.",
        tags: &["projectile", "bullet", "tracer", "gun", "directional", "loop"],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "sky",
        options: r##"{
            "palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "smoke": ["#2e2a36", "#46404f", "#625b6b", "#817a8a", "#a39caa"],
            "length": 120,
            "hot_core": 0.32,
            "thickness": 1,
            "speed": 520,
            "sparks": 16,
            "smoke_puffs": 18,
            "glow": 1,
            "seed": 4
        }"##,
        geometry,
        steps: &[("length", Step::Num(1.0)), ("hot_core", Step::Num(0.02)), ("thickness", Step::Num(0.1)), ("glow", Step::Num(0.1))],
        controls: &[
            Control { key: "length", label: "Trace length", group: "Trace", help: "How far the burning tracer reaches back from the slug.", kind: ControlKind::Num { min: 40.0, max: 160.0, step: 1.0 } },
            Control { key: "hot_core", label: "Hot section", group: "Trace", help: "Share of the trace that burns as a thick white-hot body.", kind: ControlKind::Num { min: 0.1, max: 0.6, step: 0.02 } },
            Control { key: "thickness", label: "Thickness", group: "Trace", help: "Width of the burning body near the slug.", kind: ControlKind::Num { min: 0.4, max: 1.5, step: 0.1 } },
            Control { key: "sparks", label: "Sparks", group: "Sparks", help: "Sparks of burning compound shed off the trace.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "speed", label: "Speed", group: "Sparks", help: "Flight speed; sparks are left further behind when it is fast.", kind: ControlKind::Num { min: 200.0, max: 900.0, step: 10.0 } },
            Control { key: "smoke_puffs", label: "Smoke puffs", group: "Smoke", help: "Puffs in the thread of smoke.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "smoke", label: "Smoke colours", group: "Smoke", help: "Ramp of the smoke.", kind: ControlKind::Palette },
            Control { key: "glow", label: "Glow", group: "Light", help: "Strength of the light along the trace and at the slug.", kind: ControlKind::Num { min: 0.0, max: 1.5, step: 0.1 } },
            Control { key: "palette", label: "Fire colours", group: "Colour", help: "Ramp of the tracer, dark to bright.", kind: ControlKind::Palette },
        ],
        free_angle: true,
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const D: f64 = 0.6;
// the old canvas reached this far behind the slug at the default length; what lies past it is not drawn
const ORIGIN_X: f64 = 184.0;

// what reaches: the thread of smoke (how far back it starts, how fast the air takes it, how long it lives, how it
// wavers and lifts, how big its puffs are), the trace's wave and body, the lights along it and at the head, the sparks
const SMOKE_X: [f64; 2] = [0.45, 0.8];
const SMOKE_BLOW: f64 = 90.0;
const SMOKE_LIFE: [f64; 2] = [0.5, 0.7];
const SMOKE_WAVE: f64 = 3.0;
const SMOKE_LIFT: f64 = 8.0;
const SMOKE_R: [f64; 2] = [1.2, 4.0];
const TRACE_WAVE: f64 = 0.8;
const BODY_W: [f64; 2] = [0.7, 2.3];
// (end of the light as a share of the length, radius, strength)
const TRACE_GLOWS: [[f64; 3]; 2] = [[0.45, 6.0, 0.35], [0.2, 3.0, 0.3]];
// (x, radius, strength): both at y 1
const HEAD_GLOWS: [[f64; 3]; 2] = [[2.0, 24.0, 0.5], [3.0, 8.0, 0.55]];
const SPARK_X: [f64; 2] = [4.0, 0.5];
const SPARK_Y: [f64; 2] = [-0.5, 1.0];
const SPARK_VX: [f64; 2] = [10.0, 80.0];
const SPARK_VY: [f64; 2] = [-60.0, 50.0];
const SPARK_LIFE: [f64; 2] = [0.1, 0.28];
const SPARK_DRAG: f64 = 3.0;
const SPARK_FALL: f64 = 260.0;
const SPARK_LEN: f64 = 6.0;
const SPARK_GLOW: f64 = 0.45;

// how far the canvas reaches behind the slug: the trace's length plus room for the smoke and sparks it sheds
fn origin_x(o: &Opts) -> f64 {
    ORIGIN_X - 120.0 + o.num("length").round()
}

// the slug's cells, its light, the trace's light, the body (a tapering band round the wave), the dots of the line
// behind it, the smoke and the sparks (both held to the old canvas's left edge)
fn geometry(o: &Opts) -> Geometry {
    let (l, v, th, gl) = (o.num("length"), o.num("speed"), o.num("thickness"), o.num("glow"));
    let left = -origin_x(o) + 2.0;
    let hot = l * o.num("hot_core");
    let mut e = rect([-1.0, 7.0], [-1.0, 4.0]);
    for [x, r, k] in HEAD_GLOWS {
        e = e.union(glow_reach(x, 1.0, r, k * gl));
    }
    for [to, r, k] in TRACE_GLOWS {
        e = e.union(glow_reach(-2.0, 1.0, r, k * gl)).union(glow_reach(-to * l, 1.0, r, k * gl));
    }
    let w = BODY_W[0] + BODY_W[1] * th;
    let amp = TRACE_WAVE * o.num("hot_core");
    e = e.union(rect([-hot, 0.0], [0.5 - amp - w, 0.5 + amp + w]).grow(1.0).intersect(box_reach(-hot - 1.0, -4.0 * th.max(1.0), 1.0, 5.0 * th.max(1.0))));
    e = e.union(rect([-l, 0.0], [0.5 - TRACE_WAVE, 0.5 + TRACE_WAVE]).grow(1.0));
    let life = SMOKE_LIFE[1];
    let reach = rect([(-l * SMOKE_X[1] - SMOKE_BLOW * life).max(left + 6.0), -l * SMOKE_X[0]], [0.5 - SMOKE_WAVE * life - SMOKE_LIFT * life * life, 0.5 + SMOKE_WAVE * life]);
    e = e.union(reach.grow(SMOKE_R[0] + SMOKE_R[1] * life + 1.0));
    let sparks = wake_reach([-l * SPARK_X[1], -SPARK_X[0]], [0.5 + SPARK_Y[0], 0.5 + SPARK_Y[1]], [-SPARK_VX[1], -SPARK_VX[0]], SPARK_VY, SPARK_LIFE[1], v * 0.35, SPARK_DRAG, SPARK_FALL);
    e = e.union(sparks.intersect(Extent::new(-(left + 8.0), f64::INFINITY, f64::INFINITY, f64::INFINITY)).grow(spark_r(SPARK_LEN, SPARK_GLOW)));
    e.slack().geometry()
}

const SLUG: &[&str] = &["..oyyp..", ".ypwwwwp", "ywwwwwww", ".ypwwwwp", "..oyyp.."];

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let f = fit(&o.ramp("palette"), 9);
    let sm = fit(&o.ramp("smoke"), 5);
    let s = o.num("seed");
    let l = o.num("length");
    let v = o.num("speed");
    let th = o.num("thickness");
    let gl = o.num("glow");
    let fr = (t * 30.0 + 1e-6).floor();
    let ph = (TAU * t) / D;
    let left = -origin_x(o) + 2.0;

    // a thread of smoke off the cool end of the trace, wavering as it thins
    let mut puffs = Vec::new();
    beat(t, D, o.num("smoke_puffs") as usize, s + 7.0, |r: &Rng| r.range(SMOKE_LIFE[0], SMOKE_LIFE[1]), |age, life, r, _| {
        let k = age / life;
        let x = -l * r.range(SMOKE_X[0], SMOKE_X[1]) - age * SMOKE_BLOW;
        let y = 0.5 + js::sin(age * 6.0 + r.range(0.0, TAU)) * age * SMOKE_WAVE - age * age * SMOKE_LIFT;
        if x < left + 6.0 {
            return;
        }
        puffs.push(CloudPuff { x, y, r: SMOKE_R[0] + age * SMOKE_R[1], a: 0.55 * (1.0 - k) * js::min(1.0, age * 8.0) * smooth(left, left + 30.0, x), b: 0.95 - k * 0.4, w: 0.0 });
    });
    cloud(p, &puffs, &sm, &sm, CloudOpts { dens: 1.2, max: 0.6, ..Default::default() });

    // the trace: a tapering body of burning gas near the slug; past it a one-pixel line cooling to red
    let heat = |d: f64| 1.0 - js::pow(d / l, 0.8) + noise(d * 0.12 - t * 40.0, s) * 0.12 + 0.08 * js::sin(d * 0.35 - ph * 9.0);
    let y_at = |d: f64| 0.5 + js::sin(d * 0.09 + ph * 2.0) * (d / l) * TRACE_WAVE;
    let hot = l * o.num("hot_core");
    p.shade(-hot - 1.0, -4.0 * th.max(1.0), 1.0, 5.0 * th.max(1.0), |x, y, _| {
        let d = -x;
        let u = d / hot;
        if u < 0.0 || u > 1.0 {
            return 0;
        }
        let w = BODY_W[0] + BODY_W[1] * th * js::pow(1.0 - u, 1.4) * (0.9 + 0.1 * js::sin(d * 0.8 - ph * 12.0));
        let vv = (y - y_at(d)).abs() / w;
        if vv > 1.0 {
            return 0;
        }
        let h = heat(d);
        if vv < 0.38 {
            if h > 0.8 {
                WHITE
            } else {
                f[7]
            }
        } else if vv < 0.7 {
            if h > 0.75 {
                f[7]
            } else if h > 0.6 {
                f[6]
            } else {
                f[5]
            }
        } else if u < 0.5 {
            f[5]
        } else {
            f[4]
        }
    });
    let mut d = hot;
    while d <= l {
        let u = d / l;
        let h = heat(d);
        if !(u > 0.55 && rand!((d / 3.0).floor(), fr, s) < (u - 0.55) * 1.6) {
            let c = if h > 0.55 {
                f[6]
            } else if h > 0.42 {
                f[5]
            } else if h > 0.3 {
                f[4]
            } else if h > 0.18 {
                f[3]
            } else if h > 0.08 {
                f[2]
            } else {
                f[1]
            };
            p.dot(-d, y_at(d), c, if u < 0.85 { 1.0 } else { (1.0 - u) / 0.15 });
        }
        d += 0.5;
    }
    p.glow_line(-2.0, 1.0, -l * TRACE_GLOWS[0][0], 1.0, TRACE_GLOWS[0][1], f[4], TRACE_GLOWS[0][2] * gl);
    p.glow_line(-2.0, 1.0, -l * TRACE_GLOWS[1][0], 1.0, TRACE_GLOWS[1][1], f[7], TRACE_GLOWS[1][2] * gl);

    // sparks of burning compound shed off the trace, dropping and cooling as they fall behind
    let sp = [f[7], f[6], f[4], f[3]];
    beat(t, D, o.num("sparks") as usize, s + 2.0, |r: &Rng| r.range(SPARK_LIFE[0], SPARK_LIFE[1]), |age, life, r, _| {
        let [x, y, vx, vy] = wake(-r.range(SPARK_X[0], l * SPARK_X[1]), 0.5 + r.range(SPARK_Y[0], SPARK_Y[1]), -r.range(SPARK_VX[0], SPARK_VX[1]), r.range(SPARK_VY[0], SPARK_VY[1]), age, v * 0.35, SPARK_DRAG, SPARK_FALL);
        if x > left + 8.0 {
            spark(p, x, y, vx, vy, 1.0 - age / life, &sp, SPARK_GLOW, 0.012, SPARK_LEN);
        }
    });

    // the slug: a white-hot pointed round, pale-rimmed, its nose a point of light
    p.sprite(SLUG, &[('w', WHITE), ('p', f[7]), ('y', f[6]), ('o', f[5])], -1.0, -1.0, &SpriteOpts::default());
    p.glow(HEAD_GLOWS[0][0], 1.0, HEAD_GLOWS[0][1], f[4], HEAD_GLOWS[0][2] * gl);
    p.glow(HEAD_GLOWS[1][0], 1.0, HEAD_GLOWS[1][1], WHITE, HEAD_GLOWS[1][2] * gl);
}
