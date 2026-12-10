// The tangent spark streaks are adapted from Sprite Fusion's open-source energy and impact effects
// (https://www.spritefusion.com/pixel-art-vfx/energy), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{beat, spark, wake};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Energy disc",
        desc: "A sawblade of crackling energy spinning flat out as it flies: hooked teeth bright on their leading edges, a white hub, spiral arms churning, sparks flung off the teeth.",
        tags: &["projectile", "disc", "saw", "energy", "sci-fi", "directional", "loop"],
        size: [120.0, 52.0],
        origin: [ORIGIN_X, 26.0],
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
        layers: &[Layer::Base, Layer::Front, Layer::Light],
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
        layers_fn: Some(layers),
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const D: f64 = 0.5;
const ORIGIN_X: f64 = 92.0;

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
    beat(t, D, o.num("speed_lines") as usize, s + 4.0, |r: &Rng| r.range(0.12, 0.22), |age, life, r, _| {
        let k = age / life;
        let side = if r.chance(0.5) { -1.0 } else { 1.0 };
        let x0 = -2.0 - age * r.range(180.0, 260.0);
        let len = r.range(8.0, 16.0) * (0.5 + k);
        let y = side * (rr_ + r.range(0.5, 3.0));
        if x0 - len < left {
            return;
        }
        p.line(x0, y, x0 - len, y, if k < 0.35 { c[5] } else if k < 0.7 { c[4] } else { c[3] }, |u: f64| if u < 0.65 { 1.0 } else { (1.0 - u) / 0.35 });
    });
    p.glow_line(-2.0, 0.0, -26.0, 0.0, 8.0, c[3], 0.35);

    // sparks flung off the tooth tips along the spin, then left behind in the air
    let sp = [WHITE, c[5], c[4], c[3]];
    beat(t, D, o.num("sparks") as usize, s, |r: &Rng| r.range(0.12, 0.3), |age, life, r, _| {
        let a = rot - r.range(0.0, TAU) * 0.0 + r.range(0.0, TAU);
        let tip = rr_ + 3.5;
        let x0 = js::cos(a) * tip;
        let y0 = js::sin(a) * tip;
        let vv = r.range(120.0, 230.0);
        let [x, y, vx, vy] = wake(x0, y0, -js::sin(a) * vv, js::cos(a) * vv, age, v * 0.6, 2.4, 60.0);
        if x > left + 8.0 && y.abs() < 23.0 {
            spark(p, x, y, vx, vy, 1.0 - age / life, &sp, 0.45, 0.014, 7.0);
        }
    });

    // the disc: a white hub in a dark collar, spiral arms of energy churning, a bright rim; past the rim, hooked
    // teeth that run white on their leading faces, and a dim blur ring where the teeth have just been
    p.shade(-rr_ - 0.8 - tl, -rr_ - 0.8 - tl, rr_ + 0.8 + tl, rr_ + 0.8 + tl, |x, y, _| {
        let r = js::hypot(x, y);
        let th = js::atan2(y, x);
        if r > rr_ + tl + 0.4 {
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
    p.glow(0.0, 0.0, 30.0, c[3], 0.4);
    p.glow(0.0, 0.0, 6.0, c[5], 0.35);
    p.glow(js::cos(rot) * rr_, js::sin(rot) * rr_, 5.0, c[6], 0.4);
}

// the sparks are the only thing on Front
fn layers(o: &Opts) -> &'static [Layer] {
    if o.num("sparks") >= 1.0 {
        &[Layer::Base, Layer::Front, Layer::Light]
    } else {
        &[Layer::Base, Layer::Light]
    }
}
