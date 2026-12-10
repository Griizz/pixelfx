// The spark and streak recipes are adapted from Sprite Fusion's open-source impact ricochet
// (https://www.spritefusion.com/pixel-art-vfx/impact), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{beat, cloud, spark, wake, CloudOpts, CloudPuff};
use pixelfx::core::js;
use pixelfx::core::fx::{Geometry, Step};
use pixelfx::core::render::frame_count;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Bullet tracer",
        desc: "A white-hot slug tearing along, its tracer burning behind it in a long streak that sputters and cools from white through gold to red, shedding sparks and a thread of smoke.",
        tags: &["projectile", "bullet", "tracer", "gun", "directional", "loop"],
        size: [200.0, 40.0],
        origin: [ORIGIN_X, 18.0],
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
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        geometry: Some(geometry),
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
const ORIGIN_X: f64 = 184.0;

// how far the canvas reaches behind the slug: the trace's length plus room for the smoke and sparks it sheds
fn origin_x(o: &Opts) -> f64 {
    ORIGIN_X - 120.0 + o.num("length").round()
}

fn geometry(o: &Opts) -> Geometry {
    let ox = origin_x(o);
    Geometry { size: [ox + EFFECT.meta.size[0] - ORIGIN_X, EFFECT.meta.size[1]], origin: [ox, EFFECT.meta.origin[1]], frames: frame_count(&EFFECT.meta, EFFECT.meta.fps) }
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
    beat(t, D, o.num("smoke_puffs") as usize, s + 7.0, |r: &Rng| r.range(0.5, 0.7), |age, life, r, _| {
        let k = age / life;
        let x = -l * r.range(0.45, 0.8) - age * 90.0;
        let y = 0.5 + js::sin(age * 6.0 + r.range(0.0, TAU)) * age * 3.0 - age * age * 8.0;
        if x < left + 6.0 {
            return;
        }
        puffs.push(CloudPuff { x, y, r: 1.2 + age * 4.0, a: 0.55 * (1.0 - k) * js::min(1.0, age * 8.0) * smooth(left, left + 30.0, x), b: 0.95 - k * 0.4, w: 0.0 });
    });
    cloud(p, &puffs, &sm, &sm, CloudOpts { dens: 1.2, max: 0.6, ..Default::default() });

    // the trace: a tapering body of burning gas near the slug; past it a one-pixel line cooling to red
    let heat = |d: f64| 1.0 - js::pow(d / l, 0.8) + noise(d * 0.12 - t * 40.0, s) * 0.12 + 0.08 * js::sin(d * 0.35 - ph * 9.0);
    let y_at = |d: f64| 0.5 + js::sin(d * 0.09 + ph * 2.0) * (d / l) * 0.8;
    let hot = l * o.num("hot_core");
    p.shade(-hot - 1.0, -4.0 * th.max(1.0), 1.0, 5.0 * th.max(1.0), |x, y, _| {
        let d = -x;
        let u = d / hot;
        if u < 0.0 || u > 1.0 {
            return 0;
        }
        let w = 0.7 + 2.3 * th * js::pow(1.0 - u, 1.4) * (0.9 + 0.1 * js::sin(d * 0.8 - ph * 12.0));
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
    p.glow_line(-2.0, 1.0, -l * 0.45, 1.0, 6.0, f[4], 0.35 * gl);
    p.glow_line(-2.0, 1.0, -l * 0.2, 1.0, 3.0, f[7], 0.3 * gl);

    // sparks of burning compound shed off the trace, dropping and cooling as they fall behind
    let sp = [f[7], f[6], f[4], f[3]];
    beat(t, D, o.num("sparks") as usize, s + 2.0, |r: &Rng| r.range(0.1, 0.28), |age, life, r, _| {
        let [x, y, vx, vy] = wake(-r.range(4.0, l * 0.5), 0.5 + r.range(-0.5, 1.0), -r.range(10.0, 80.0), r.range(-60.0, 50.0), age, v * 0.35, 3.0, 260.0);
        if x > left + 8.0 {
            spark(p, x, y, vx, vy, 1.0 - age / life, &sp, 0.45, 0.012, 6.0);
        }
    });

    // the slug: a white-hot pointed round, pale-rimmed, its nose a point of light
    p.sprite(SLUG, &[('w', WHITE), ('p', f[7]), ('y', f[6]), ('o', f[5])], -1.0, -1.0, &SpriteOpts::default());
    p.glow(2.0, 1.0, 24.0, f[4], 0.5 * gl);
    p.glow(3.0, 1.0, 8.0, WHITE, 0.55 * gl);
}
