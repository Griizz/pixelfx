// The banded body, travelling pulses and spiralling sparks follow Sprite Fusion's open-source energy beam
// (https://www.spritefusion.com/pixel-art-vfx/energy), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::beat;
use pixelfx::core::js;
use pixelfx::core::fx::{Geometry, Step};
use pixelfx::core::render::frame_count;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Laser bolt",
        desc: "A red laser bolt: a white-hot core in a rounded head, red bands tapering back, pulses racing down it, a tail that shimmers apart into wavering dashes.",
        tags: &["projectile", "laser", "energy", "sci-fi", "directional", "loop"],
        size: [128.0, 32.0],
        origin: [ORIGIN_X, 16.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "sky",
        options: r##"{
            "palette": ["#2a0610", "#5c0d1c", "#9a1428", "#d8243a", "#ff4d5e", "#ff8a94", "#ffd0d4", "#ffffff"],
            "length": 40,
            "width": 1,
            "pulse_speed": 3,
            "sparks": 2,
            "tail": 14,
            "glow": 1,
            "seed": 2
        }"##,
        geometry: Some(geometry),
        steps: &[("length", Step::Num(1.0)), ("width", Step::Num(0.1)), ("pulse_speed", Step::Num(0.5)), ("glow", Step::Num(0.1))],
        controls: &[
            Control { key: "length", label: "Bolt length", group: "Bolt", help: "How far the bolt's body reaches back from the head.", kind: ControlKind::Num { min: 12.0, max: 100.0, step: 1.0 } },
            Control { key: "width", label: "Bolt width", group: "Bolt", help: "Thickness of the banded body.", kind: ControlKind::Num { min: 0.5, max: 1.6, step: 0.1 } },
            Control { key: "pulse_speed", label: "Pulse speed", group: "Bolt", help: "How fast pulses race down the body.", kind: ControlKind::Num { min: 0.0, max: 8.0, step: 0.5 } },
            Control { key: "sparks", label: "Spiral sparks", group: "Sparks", help: "How many sparks spiral round the core.", kind: ControlKind::Count { min: 0, max: 4 } },
            Control { key: "tail", label: "Tail dashes", group: "Tail", help: "Dashes shimmering off the bolt's end.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "glow", label: "Glow", group: "Light", help: "Strength of the light the bolt casts.", kind: ControlKind::Num { min: 0.0, max: 1.5, step: 0.1 } },
            Control { key: "palette", label: "Bolt colours", group: "Colour", help: "Ramp of the bolt, dark to bright.", kind: ControlKind::Palette },
        ],
        free_angle: true,
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const D: f64 = 0.5;
const ORIGIN_X: f64 = 108.0;

// how far the canvas reaches behind the head: the tail's dashes start at 0.8 of the length and trail on behind it
fn origin_x(o: &Opts) -> f64 {
    ORIGIN_X + (0.8 * (o.num("length").round() - 40.0)).round()
}

fn geometry(o: &Opts) -> Geometry {
    let ox = origin_x(o);
    Geometry { size: [ox + EFFECT.meta.size[0] - ORIGIN_X, EFFECT.meta.size[1]], origin: [ox, EFFECT.meta.origin[1]], frames: frame_count(&EFFECT.meta, EFFECT.meta.fps) }
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let l = o.num("length");
    let s = o.num("seed");
    let ph = t / D;
    let fr = (t * 30.0 + 1e-6).floor();
    let left = -origin_x(o) + 2.0;
    let th = o.num("width");
    let pulse_speed = o.num("pulse_speed");
    let sparks = o.num("sparks") as usize;
    let gl = o.num("glow");

    // the shimmering tail: dashes shed off the bolt's end, wavering, flickering and cooling as they fall behind
    beat(t, D, o.num("tail") as usize, s, |r: &Rng| r.range(0.18, 0.3), |age, life, r, _| {
        let k = age / life;
        let x0 = -l * 0.8 - age * r.range(150.0, 230.0);
        let len = r.range(3.0, 7.0) * (1.0 - k * 0.5);
        let y = 0.5 + js::sin(x0 * 0.25 + ph * TAU * 2.0) * (0.5 + k * 1.5) + r.range(-0.6, 0.6) * k;
        if x0 - len < left || rand!(fr, r.int(0.0, 999.0)) < k * 0.5 {
            return;
        }
        p.line(x0, y, x0 - len, y, if k < 0.3 { c[5] } else if k < 0.6 { c[4] } else { c[3] }, 1.0);
        if k < 0.4 {
            p.glow(x0 - len / 2.0, y, 4.0, c[4], 0.3 * (1.0 - k));
        }
    });

    // the body: bands round a white core, thickest just behind the rounded head and tapering to a thread, a
    // pulse running back down it every so often; the edge breaks up a little as the light shimmers
    p.shade(-l - 1.0, -5.0 * th.max(1.0), 4.0, 6.0 * th.max(1.0), |x, y, _| {
        let d = -x + 3.0;
        let u = d / (l + 3.0);
        if u < 0.0 || u > 1.0 {
            return 0;
        }
        let head = if d < 3.0 { js::max(0.0, 1.0 - js::pow((3.0 - d) / 3.0, 2.0)).sqrt() } else { 1.0 };
        let w = (3.4 * th * js::pow(1.0 - u, 0.9) + 0.5) * head * (1.0 + 0.08 * js::sin(d * 0.9 - ph * TAU * 4.0));
        let v = (y - 0.5).abs() / w;
        if v > 1.2 {
            return 0;
        }
        if v > 1.0 && (u > 0.5 || rand!(x.floor(), fr) > 0.6) {
            return 0;
        }
        let pulse = if (((d * 0.05 - ph * pulse_speed) % 1.0) + 1.0) % 1.0 < 0.12 { 1.0 } else { 0.0 };
        let lvl = if v < 0.22 {
            if u < 0.6 {
                7.0
            } else {
                6.0
            }
        } else if v < 0.45 {
            6.0 - (if u > 0.5 { 1.0 } else { 0.0 })
        } else if v < 0.72 {
            4.0
        } else if v <= 1.0 {
            3.0
        } else {
            2.0
        };
        c[js::min(7.0, lvl + (if v < 0.72 { pulse } else { 0.0 })) as usize]
    });
    // sparks spiralling round the core, a bright one on the near side and a dim one behind
    for i in 0..sparks {
        let sh = TAU * i as f64 / sparks as f64;
        let mut d = 2.0;
        while d < l * 0.7 {
            let a = d * 0.45 - ph * TAU * 3.0 + sh;
            let y = 0.5 + js::sin(a) * (2.2 * (1.0 - d / l) + 0.6);
            if js::cos(a) > 0.3 {
                p.dot(-d, y, if js::cos(a) > 0.8 { WHITE } else { c[6] }, 1.0);
            }
            d += 1.0;
        }
    }
    // the head's glint, flickering, and the light
    let g = 0.75 + 0.25 * js::sin(ph * TAU * 2.0);
    sparkle(p, 1.0, 0.5, 3.0 + js::round(g * 2.0), c[6], c[4], 0.5);
    p.glow_line(1.0, 0.5, -l, 0.5, 9.0, c[3], 0.4 * gl);
    p.glow(-2.0, 0.5, 20.0, c[3], 0.5 * g * gl);
    p.glow(1.0, 0.5, 6.0, WHITE, 0.25 * gl);
}
