// The hover, floor shadow and glints follow Sprite Fusion's open-source pickup
// (https://www.spritefusion.com/pixel-art-vfx/pickup), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{blob_shadow, glint, heart_sdf, pillow, Offscreen, PillowOpts};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 1.2;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Heart pickup",
        desc: "A plump glossy heart hovering over its shadow beats lub-dub: a big squash and stretch, a smaller echo, light and a thin ring pulsing out, tiny hearts drifting off.",
        tags: &["pickup", "heart", "health", "life", "loop"],
        size: [56.0, 60.0],
        origin: [28.0, 52.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#1a0408", "#4a0a14", "#8a1222", "#d02436", "#ff4a56", "#ff8a8e", "#ffd0cc", "#ffffff"],
            "hover": 18,
            "bob": 1.2,
            "size": 7.2,
            "squash": 1,
            "ring": 8,
            "hearts": 4,
            "seed": 4
        }"##,
        controls: &[
            Control { key: "size", label: "Heart size", group: "Heart", help: "Size of the heart.", kind: ControlKind::Num { min: 5.0, max: 8.0, step: 0.2 } },
            Control { key: "squash", label: "Beat squash", group: "Heart", help: "How hard the heart squashes and stretches on each beat.", kind: ControlKind::Num { min: 0.0, max: 1.6, step: 0.1 } },
            Control { key: "hover", label: "Hover height", group: "Motion", help: "How high the heart floats, in pixels.", kind: ControlKind::Num { min: 12.0, max: 24.0, step: 1.0 } },
            Control { key: "bob", label: "Bob", group: "Motion", help: "How far the heart bobs up and down.", kind: ControlKind::Num { min: 0.0, max: 4.0, step: 0.2 } },
            Control { key: "ring", label: "Pulse ring", group: "Light", help: "How far the thin ring of light snaps out on the big beat.", kind: ControlKind::Num { min: 3.0, max: 14.0, step: 1.0 } },
            Control { key: "hearts", label: "Tiny hearts", group: "Light", help: "Tiny hearts drifting off.", kind: ControlKind::Count { min: 0, max: 8 } },
            Control { key: "palette", label: "Heart colours", group: "Colour", help: "Red ramp, dark to light.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Back, Layer::Base, Layer::Light],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const MINI: &[&str] = &[".a.a.", "abbba", ".aba.", "..a.."];
const LUB: f64 = 0.04; // the two beats, as loop phase
const DUB: f64 = 0.24;

// a beat: a sharp squash that springs back through a stretch
fn beat(ph: f64, at: f64, s: f64) -> f64 {
    let u = ph - at;
    if !(0.0..=0.3).contains(&u) {
        return 0.0;
    }
    s * js::exp(-u * 16.0) * js::cos(u * 34.0)
}
fn pulse(ph: f64) -> f64 {
    beat(ph, LUB, 1.0) + beat(ph, DUB, 0.55) + beat(ph + 1.0, LUB, 1.0)
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ph = t / D;
    let y = -o.num("hover") - o.num("bob") * js::sin(ph * TAU);
    blob_shadow(p, 0.0, 8.0 + 1.5 * pulse(ph), 0.8, 0.0);
    // tiny hearts float off from behind it, wobbling, and fade
    p.on(Layer::Base);
    cycle(t, D, o.num("hearts") as usize, o.num("seed"), 0.95, |age, life, r, i| {
        let side = if i % 2 != 0 { 1.0 } else { -1.0 };
        let k = age / life;
        let a0 = r.range(2.0, 5.0);
        let a1 = r.range(9.0, 15.0);
        let x = side * (a0 + age * a1) + js::sin(age * 7.0 + r.range(0.0, TAU)) * 1.5;
        let yy = y - 5.0 - age * r.range(14.0, 19.0);
        let a = js::min(1.0, age / 0.12) * (1.0 - k * k);
        let pal = [('a', if k < 0.5 { c[5] } else { c[4] }), ('b', if k < 0.3 { WHITE } else { c[6] })];
        p.sprite(MINI, &pal, js::round(x - 2.5), js::round(yy - 2.0), &SpriteOpts { a: a * 1.3, ..SpriteOpts::default() });
        p.glow(x, yy, 5.0, c[4], 0.3 * a);
    });
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ink = hex("#12060c");
    let ph = t / D;
    let y = -o.num("hover") - o.num("bob") * js::sin(ph * TAU);
    let b = pulse(ph);
    // squash wide on the beat, then spring back through a stretch
    let sq = o.num("squash");
    let sx = 1.0 + 0.16 * sq * b;
    let sy = 1.0 - 0.13 * sq * b;
    let ww = o.num("size");
    let cy = js::round(y);
    // light swells on each beat
    p.glow(0.0, cy, 22.0 + 6.0 * js::max(0.0, b), c[4], 0.26 + 0.3 * js::max(0.0, b));
    let mut l = Offscreen::new(40, 40);
    l.begin(-20.0, cy - 20.0);
    pillow(
        &mut l,
        -12.0,
        cy - 11.0,
        12.0,
        cy + 11.0,
        |x, yy| heart_sdf(x, yy, 0.0, cy, ww * sx, ww * sy),
        |lt, e, _, _| {
            if lt > 0.92 && e > 1.2 {
                return WHITE;
            }
            if lt > 0.8 {
                c[6]
            } else if lt > 0.6 {
                c[5]
            } else if lt > 0.38 {
                c[4]
            } else if lt > 0.12 {
                c[3]
            } else {
                c[2]
            }
        },
        &PillowOpts { bevel: 3.6, ..PillowOpts::default() },
    );
    l.outline(ink, false).draw(p, 0.0, 0.0, 1.0, None);
    // a thin ring of light snaps out on the big beat
    let u = (((ph - LUB) % 1.0) + 1.0) % 1.0;
    if u < 0.28 {
        let k = u / 0.28;
        let r = 9.0 + o.num("ring") * (1.0 - js::pow(1.0 - k, 3.0));
        p.ring(0.0, cy, r, 1.0, if k < 0.2 { c[6] } else { c[5] }, 0.85 * (1.0 - k));
        p.glow_ring(0.0, cy, r, 4.0, c[4], 0.25 * (1.0 - k));
    }
    // a glint on its shoulder after each beat
    let g = (((ph - LUB - 0.08) % 0.5) + 0.5) % 0.5;
    if g < 0.12 {
        glint(p, -3.5, cy - 4.0, 2.6 * js::sin((g / 0.12) * PI), WHITE, 0.45, scale(WHITE, 0.8));
    }
}
