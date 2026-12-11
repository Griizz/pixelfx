// The tangent spark streaks are adapted from Sprite Fusion's open-source energy and impact effects
// (https://www.spritefusion.com/pixel-art-vfx/energy), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{beat, spark, spark_r, wake, wake_reach};
use pixelfx::core::bounds::{glow_radius, glow_reach, reach, rect};
use pixelfx::core::fx::{Geometry, Step};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Energy disc",
        desc: "A sawblade of crackling energy spinning flat out as it flies: hooked teeth bright on their leading edges, a white hub, spiral arms churning, sparks flung off the teeth.",
        tags: &["projectile", "disc", "saw", "energy", "sci-fi", "directional", "loop"],
        geometry,
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "sky",
        options: r##"{
            "palette": ["#0a0f2e", "#172a78", "#2550d0", "#3f8cff", "#7cc8ff", "#c8f0ff", "#ffffff"],
            "size": 9,
            "teeth": 8,
            "tooth_len": 4.2,
            "spin": 3,
            "speed": 220,
            "speed_lines": 8,
            "sparks": 20,
            "seed": 5
        }"##,
        steps: &[("tooth_len", Step::Num(0.1))],
        controls: &[
            Control { key: "size", label: "Disc radius", group: "Disc", help: "Radius of the disc body in pixels.", kind: ControlKind::Num { min: 4.0, max: 14.0, step: 1.0 } },
            Control { key: "teeth", label: "Teeth", group: "Disc", help: "Number of hooked teeth on the rim.", kind: ControlKind::Count { min: 3, max: 16 } },
            Control { key: "tooth_len", label: "Tooth length", group: "Disc", help: "How far the teeth reach past the rim.", kind: ControlKind::Num { min: 1.0, max: 7.0, step: 0.1 } },
            Control { key: "spin", label: "Spin", group: "Disc", help: "Turns the disc makes per loop.", kind: ControlKind::Count { min: 1, max: 6 } },
            Control { key: "speed", label: "Flight speed", group: "Motion", help: "How fast it flies; sparks drift back accordingly.", kind: ControlKind::Num { min: 80.0, max: 400.0, step: 10.0 } },
            Control { key: "speed_lines", label: "Speed lines", group: "Motion", help: "Lines of air peeling off the rim.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "sparks", label: "Sparks", group: "Sparks", help: "Sparks flung off the tooth tips.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "palette", label: "Disc colours", group: "Colour", help: "Ramp of the energy, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const D: f64 = 0.5;
const ORIGIN_X: f64 = 92.0;

// what reaches: the speed lines (speed, life, length, gap off the rim), the light along them, the sparks (tip past
// the rim, speed, life, share of the flight speed, drag, fall, row limit and left limit, streak, glow), the disc's
// margin and the lights
const LINES_V: [f64; 2] = [180.0, 260.0];
const LINES_LIFE: [f64; 2] = [0.12, 0.22];
const LINES_LEN: [f64; 2] = [8.0, 16.0];
const LINES_STRETCH: [f64; 2] = [0.5, 1.0];
const LINES_GAP: [f64; 2] = [0.5, 3.0];
// (end, radius, strength)
const TRAIL_GLOW: [f64; 3] = [-26.0, 8.0, 0.35];
const SPARK_TIP: f64 = 3.5;
const SPARK_V: [f64; 2] = [120.0, 230.0];
const SPARK_LIFE: [f64; 2] = [0.12, 0.3];
const SPARK_FLY: f64 = 0.6;
const SPARK_DRAG: f64 = 2.4;
const SPARK_FALL: f64 = 60.0;
const SPARK_ROW: f64 = 23.0;
const SPARK_LEFT: f64 = 8.0;
const SPARK_LEN: f64 = 7.0;
const SPARK_GLOW: f64 = 0.45;
const DISC_RIM: f64 = 0.4;
const POOL_GLOW: [f64; 2] = [30.0, 0.4];
const HUB_GLOW: [f64; 2] = [6.0, 0.35];
const RIM_GLOW: [f64; 2] = [5.0, 0.4];

// the disc (its teeth too) and its rim, the speed lines and sparks (held to the old canvas's left edge, the sparks to
// their row), the lights
fn geometry(o: &Opts) -> Geometry {
    let (rr, tl, v) = (o.num("size"), o.num("tooth_len"), o.num("speed"));
    let left = -ORIGIN_X + 2.0;
    let mut e = reach(0.0, 0.0, (rr + tl + DISC_RIM).max(rr + 1.5)).union(glow_reach(0.0, 0.0, POOL_GLOW[0], POOL_GLOW[1])).union(glow_reach(0.0, 0.0, HUB_GLOW[0], HUB_GLOW[1]));
    e = e.union(reach(0.0, 0.0, rr + glow_radius(RIM_GLOW[0], RIM_GLOW[1])));
    e = e.union(glow_reach(-2.0, 0.0, TRAIL_GLOW[1], TRAIL_GLOW[2])).union(glow_reach(TRAIL_GLOW[0], 0.0, TRAIL_GLOW[1], TRAIL_GLOW[2]));
    if o.num("speed_lines") > 0.0 {
        let row = rr + LINES_GAP[1];
        let far = -2.0 - LINES_V[1] * LINES_LIFE[1] - LINES_LEN[1] * (LINES_STRETCH[0] + LINES_STRETCH[1]);
        e = e.union(rect([far.max(left), -2.0], [-row, row]).grow(1.0));
    }
    if o.num("sparks") > 0.0 {
        let tip = rr + SPARK_TIP;
        let sparks = wake_reach([-tip, tip], [-tip, tip], [-SPARK_V[1], SPARK_V[1]], [-SPARK_V[1], SPARK_V[1]], SPARK_LIFE[1], v * SPARK_FLY, SPARK_DRAG, SPARK_FALL);
        e = e.union(sparks.intersect(Extent::new(-(left + SPARK_LEFT), SPARK_ROW, f64::INFINITY, SPARK_ROW)).grow(spark_r(SPARK_LEN, SPARK_GLOW)));
    }
    e.slack().geometry()
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 7);
    let rr_ = o.num("size");
    let n = o.num("teeth");
    let tl = o.num("tooth_len");
    let v = o.num("speed");
    let s = o.num("seed");
    let left = -ORIGIN_X + 2.0;
    let rot = (TAU * o.num("spin") * t) / D;
    let seg = TAU / n;
    let frac = |x: f64| x - x.floor();

    // speed lines peeling off the rim, top and bottom, stretching back and cooling
    beat(t, D, o.num("speed_lines") as usize, s + 4.0, |r: &Rng| r.range(LINES_LIFE[0], LINES_LIFE[1]), |age, life, r, _| {
        let k = age / life;
        let side = if r.chance(0.5) { -1.0 } else { 1.0 };
        let x0 = -2.0 - age * r.range(LINES_V[0], LINES_V[1]);
        let len = r.range(LINES_LEN[0], LINES_LEN[1]) * (LINES_STRETCH[0] + k);
        let y = side * (rr_ + r.range(LINES_GAP[0], LINES_GAP[1]));
        if x0 - len < left {
            return;
        }
        p.line(x0, y, x0 - len, y, if k < 0.35 { c[5] } else if k < 0.7 { c[4] } else { c[3] }, |u: f64| if u < 0.65 { 1.0 } else { (1.0 - u) / 0.35 });
    });
    p.glow_line(-2.0, 0.0, TRAIL_GLOW[0], 0.0, TRAIL_GLOW[1], c[3], TRAIL_GLOW[2]);

    // sparks flung off the tooth tips along the spin, then left behind in the air
    let sp = [WHITE, c[5], c[4], c[3]];
    beat(t, D, o.num("sparks") as usize, s, |r: &Rng| r.range(SPARK_LIFE[0], SPARK_LIFE[1]), |age, life, r, _| {
        let a = rot - r.range(0.0, TAU) * 0.0 + r.range(0.0, TAU);
        let tip = rr_ + SPARK_TIP;
        let x0 = js::cos(a) * tip;
        let y0 = js::sin(a) * tip;
        let vv = r.range(SPARK_V[0], SPARK_V[1]);
        let [x, y, vx, vy] = wake(x0, y0, -js::sin(a) * vv, js::cos(a) * vv, age, v * SPARK_FLY, SPARK_DRAG, SPARK_FALL);
        if x > left + SPARK_LEFT && y.abs() < SPARK_ROW {
            spark(p, x, y, vx, vy, 1.0 - age / life, &sp, SPARK_GLOW, 0.014, SPARK_LEN);
        }
    });

    // the disc: a white hub in a dark collar, spiral arms of energy churning, a bright rim; past the rim, hooked
    // teeth that run white on their leading faces, and a dim blur ring where the teeth have just been
    p.shade(-rr_ - 0.8 - tl, -rr_ - 0.8 - tl, rr_ + 0.8 + tl, rr_ + 0.8 + tl, |x, y, _| {
        let r = js::hypot(x, y);
        let th = js::atan2(y, x);
        if r > rr_ + tl + DISC_RIM {
            return 0;
        }
        if r <= rr_ {
            if r < 1.8 {
                return WHITE;
            }
            if r < 2.9 {
                return c[1];
            }
            if r > rr_ - 1.1 {
                return c[5];
            }
            let arm = js::sin(3.0 * (th - rot * 0.5) - r * 0.85);
            return if arm > 0.65 {
                c[5]
            } else if arm > 0.2 {
                c[4]
            } else if arm > -0.3 {
                c[3]
            } else {
                c[2]
            };
        }
        let ph = frac((th - rot) / seg);
        let h = tl * js::pow(ph, 1.4);
        if r - rr_ < h {
            return if ph > 0.86 {
                WHITE
            } else if ph > 0.6 {
                c[6]
            } else if ph > 0.35 {
                c[5]
            } else {
                c[4]
            };
        }
        if r - rr_ < 1.6 {
            return c[2];
        }
        0
    });
    // filaments of energy crackling from the hub to the rim, new every frame
    let fr = (t * 30.0 + 1e-6).floor();
    for j in 0..3 {
        let g = rng!(fr, j, s);
        let a0 = g.range(0.0, TAU);
        let mut pts = Vec::with_capacity(5);
        for i in 0..=4 {
            let fi = i as f64;
            let rr = 2.5 + ((rr_ - 3.0) * fi) / 4.0;
            let a = a0 + fi * 0.25 + (if i != 0 { g.range(-0.35, 0.35) } else { 0.0 });
            pts.push([js::cos(a) * rr, js::sin(a) * rr]);
        }
        p.polyline(&pts, if j != 0 { c[6] } else { WHITE }, 1.0);
    }
    p.ring(0.0, 0.0, rr_ + 0.5, 1.0, c[6], 1.0);
    // light: a soft pool, a hot hub, a glint riding the top of the rim
    p.glow(0.0, 0.0, POOL_GLOW[0], c[3], POOL_GLOW[1]);
    p.glow(0.0, 0.0, HUB_GLOW[0], c[5], HUB_GLOW[1]);
    p.glow(js::cos(rot) * rr_, js::sin(rot) * rr_, RIM_GLOW[0], c[6], RIM_GLOW[1]);
}

