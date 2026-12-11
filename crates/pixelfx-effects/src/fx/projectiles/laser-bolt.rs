// The banded body, travelling pulses and spiralling sparks follow Sprite Fusion's open-source energy beam
// (https://www.spritefusion.com/pixel-art-vfx/energy), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::beat;
use pixelfx::core::bounds::{box_reach, glow_radius, glow_reach, rect};
use pixelfx::core::js;
use pixelfx::core::fx::{Geometry, Step};
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Laser bolt",
        desc: "A red laser bolt: a white-hot core in a rounded head, red bands tapering back, pulses racing down it, a tail that shimmers apart into wavering dashes.",
        tags: &["projectile", "laser", "energy", "sci-fi", "directional", "loop"],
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
        geometry,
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
// the old canvas reached this far behind the head at the default length; what lies past it is not drawn
const ORIGIN_X: f64 = 108.0;

// what reaches: the tail's dashes (where they start as a share of the length, how fast they leave, how long they
// live, how long they are, how far they waver and jitter, the glow on a young one), the body, the spirals round
// it, the head's glint (arm and light), the lights
const TAIL_X: f64 = 0.8;
const TAIL_LIFE: [f64; 2] = [0.18, 0.3];
const TAIL_V: [f64; 2] = [150.0, 230.0];
const TAIL_LEN: [f64; 2] = [3.0, 7.0];
const TAIL_WAVE: [f64; 2] = [0.5, 1.5];
const TAIL_JITTER: f64 = 0.6;
const TAIL_GLOW: [f64; 3] = [4.0, 0.3, 0.4];
const BODY_W: [f64; 2] = [3.4, 0.5];
const BODY_RIPPLE: f64 = 0.08;
const BODY_EDGE: f64 = 1.2;
const SPIRAL: [f64; 3] = [2.2, 0.6, 0.7];
const GLINT_ARM: [f64; 2] = [3.0, 2.0];
// (radius, strength)
const LINE_GLOW: [f64; 2] = [9.0, 0.4];
// (x, radius, strength)
const POOL_GLOW: [f64; 3] = [-2.0, 20.0, 0.5];
const HEAD_GLOW: [f64; 3] = [1.0, 6.0, 0.25];

// how far the canvas reaches behind the head: the tail's dashes start at 0.8 of the length and trail on behind it
fn origin_x(o: &Opts) -> f64 {
    ORIGIN_X + (0.8 * (o.num("length").round() - 40.0)).round()
}

// the dashes of the tail (held to the old canvas's left edge, with the glow on a young one), the body (a band
// round the core, cut to its box), the spirals, the glint and the lights
fn geometry(o: &Opts) -> Geometry {
    let (l, th, gl) = (o.num("length"), o.num("width"), o.num("glow"));
    let left = -origin_x(o) + 2.0;
    let wave = TAIL_WAVE[0] + TAIL_WAVE[1] + TAIL_JITTER;
    let tail = rect([(-l * TAIL_X - TAIL_V[1] * TAIL_LIFE[1] - TAIL_LEN[1]).max(left), -l * TAIL_X], [0.5 - wave, 0.5 + wave]).grow(1.0);
    let mut e = tail.grow(glow_radius(TAIL_GLOW[0], TAIL_GLOW[1]) + 0.5);
    let half = BODY_EDGE * (BODY_W[0] * th + BODY_W[1]) * (1.0 + BODY_RIPPLE);
    e = e.union(rect([-l, 3.0], [0.5 - half, 0.5 + half]).grow(1.0).intersect(box_reach(-l - 1.0, -5.0 * th.max(1.0), 4.0, 6.0 * th.max(1.0))));
    let spiral = SPIRAL[0] + SPIRAL[1];
    e = e.union(rect([-l * SPIRAL[2], -2.0], [0.5 - spiral, 0.5 + spiral]).grow(1.0));
    e = e.union(glow_reach(1.0, 0.5, 4.0 + 2.0 * (GLINT_ARM[0] + GLINT_ARM[1]), 0.5));
    e = e.union(glow_reach(1.0, 0.5, LINE_GLOW[0], LINE_GLOW[1] * gl)).union(glow_reach(-l, 0.5, LINE_GLOW[0], LINE_GLOW[1] * gl));
    e = e.union(glow_reach(POOL_GLOW[0], 0.5, POOL_GLOW[1], POOL_GLOW[2] * gl)).union(glow_reach(HEAD_GLOW[0], 0.5, HEAD_GLOW[1], HEAD_GLOW[2] * gl));
    e.slack().geometry()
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
    beat(t, D, o.num("tail") as usize, s, |r: &Rng| r.range(TAIL_LIFE[0], TAIL_LIFE[1]), |age, life, r, _| {
        let k = age / life;
        let x0 = -l * TAIL_X - age * r.range(TAIL_V[0], TAIL_V[1]);
        let len = r.range(TAIL_LEN[0], TAIL_LEN[1]) * (1.0 - k * 0.5);
        let y = 0.5 + js::sin(x0 * 0.25 + ph * TAU * 2.0) * (TAIL_WAVE[0] + k * TAIL_WAVE[1]) + r.range(-TAIL_JITTER, TAIL_JITTER) * k;
        if x0 - len < left || rand!(fr, r.int(0.0, 999.0)) < k * 0.5 {
            return;
        }
        p.line(x0, y, x0 - len, y, if k < 0.3 { c[5] } else if k < 0.6 { c[4] } else { c[3] }, 1.0);
        if k < 0.4 {
            p.glow(x0 - len / 2.0, y, TAIL_GLOW[0], c[4], TAIL_GLOW[1] * (1.0 - k));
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
        let w = (BODY_W[0] * th * js::pow(1.0 - u, 0.9) + BODY_W[1]) * head * (1.0 + BODY_RIPPLE * js::sin(d * 0.9 - ph * TAU * 4.0));
        let v = (y - 0.5).abs() / w;
        if v > BODY_EDGE {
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
        while d < l * SPIRAL[2] {
            let a = d * 0.45 - ph * TAU * 3.0 + sh;
            let y = 0.5 + js::sin(a) * (SPIRAL[0] * (1.0 - d / l) + SPIRAL[1]);
            if js::cos(a) > 0.3 {
                p.dot(-d, y, if js::cos(a) > 0.8 { WHITE } else { c[6] }, 1.0);
            }
            d += 1.0;
        }
    }
    // the head's glint, flickering, and the light
    let g = 0.75 + 0.25 * js::sin(ph * TAU * 2.0);
    sparkle(p, 1.0, 0.5, GLINT_ARM[0] + js::round(g * GLINT_ARM[1]), c[6], c[4], 0.5);
    p.glow_line(1.0, 0.5, -l, 0.5, LINE_GLOW[0], c[3], LINE_GLOW[1] * gl);
    p.glow(POOL_GLOW[0], 0.5, POOL_GLOW[1], c[3], POOL_GLOW[2] * g * gl);
    p.glow(HEAD_GLOW[0], 0.5, HEAD_GLOW[1], WHITE, HEAD_GLOW[2] * gl);
}
