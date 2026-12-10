// The orb's shading and its glow follow Sprite Fusion's open-source pickup orb
// (https://www.spritefusion.com/pixel-art-vfx/pickup), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{blob_shadow, glint, pool};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 1.8;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "XP orb",
        desc: "A small glowing orb races a figure-eight, a comet tail tapering behind it along its path, flecks shed from the tail winking out, its light following it over the floor.",
        tags: &["pickup", "xp", "orb", "experience", "energy", "loop"],
        size: [72.0, 56.0],
        origin: [36.0, 48.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#0c1806", "#1e3a0a", "#36620e", "#5c9614", "#8cd024", "#c4f060", "#effcc0", "#ffffff"],
            "width": 16,
            "height": 9,
            "hover": 20,
            "tail": 0.48,
            "flecks": 16,
            "pulses": 3,
            "seed": 2
        }"##,
        controls: &[
            Control { key: "width", label: "Orbit width", group: "Path", help: "How far the orb swings sideways, in pixels.", kind: ControlKind::Num { min: 8.0, max: 22.0, step: 1.0 } },
            Control { key: "height", label: "Orbit height", group: "Path", help: "How far the orb swings up and down, in pixels.", kind: ControlKind::Num { min: 3.0, max: 12.0, step: 1.0 } },
            Control { key: "hover", label: "Hover height", group: "Path", help: "How high the path floats, in pixels.", kind: ControlKind::Num { min: 12.0, max: 26.0, step: 1.0 } },
            Control { key: "tail", label: "Tail length", group: "Tail", help: "Seconds of path the comet tail trails behind.", kind: ControlKind::Num { min: 0.2, max: 0.8, step: 0.02 } },
            Control { key: "flecks", label: "Flecks", group: "Tail", help: "Flecks shed from the tail.", kind: ControlKind::Count { min: 0, max: 32 } },
            Control { key: "pulses", label: "Pulses per loop", group: "Light", help: "How many times the orb's light pulses per cycle.", kind: ControlKind::Count { min: 1, max: 5 } },
            Control { key: "palette", label: "Orb colours", group: "Colour", help: "Green ramp, dark to light.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Back, Layer::Base, Layer::Light],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};


// the figure-eight, as a function of time (one lap a loop), with a little lift and fall
struct Path {
    a: f64,
    b: f64,
    hover: f64,
}
impl Path {
    fn new(o: &Opts) -> Self {
        Path { a: o.num("width"), b: o.num("height"), hover: o.num("hover") }
    }
    fn at(&self, t: f64) -> [f64; 2] {
        let a = (t / D) * TAU;
        [self.a * js::sin(a), -self.hover + self.b * js::sin(a) * js::cos(a) - 1.2 * js::cos(a * 2.0)]
    }
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let pa = Path::new(o);
    let [x, _] = pa.at(t);
    // its shadow and its light slide over the floor beneath it
    blob_shadow(p, x, 3.5, 0.55, 0.0);
    pool(p, x, 0.5, 14.0, 3.0, c[5], 0.3);
    // flecks shed from the tail drift down and wink out
    p.on(Layer::Base);
    cycle(t, D, o.num("flecks") as usize, o.num("seed"), |g: &Rng| g.range(0.35, 0.7), |age, life, r, _| {
        let [fx, fy] = pa.at(t - age);
        let k = 1.0 - age / life;
        let f = r.range(20.0, 30.0);
        let tw = js::sin(age * f + r.range(0.0, TAU));
        let a0 = r.range(-2.0, 2.0);
        let x2 = fx + a0 + age * r.range(-6.0, 6.0);
        let b0 = r.range(-2.0, 2.0);
        let y2 = fy + b0 + age * r.range(4.0, 10.0);
        if tw * k > -0.2 {
            p.px(x2, y2, if tw > 0.6 && k > 0.5 { WHITE } else if k > 0.5 { c[6] } else { c[5] });
        }
        p.glow(x2 + 0.5, y2 + 0.5, 3.0, c[5], 0.3 * k);
    });
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let pa = Path::new(o);
    let (tail, pulses) = (o.num("tail"), o.num("pulses"));
    let [x, y] = pa.at(t);
    let beat = 0.5 + 0.5 * js::sin((t / D) * TAU * pulses);
    // the tail: the orb's own path just behind it, tapering and cooling down the ramp
    let n = 60;
    // an outer ribbon cooling down the ramp, then a bright core line down its middle
    for i in (1..=n).rev() {
        let u = i as f64 / n as f64;
        let [tx, ty] = pa.at(t - u * tail);
        let r = 3.1 * js::pow(1.0 - u, 1.1);
        let col = if u < 0.25 {
            c[5]
        } else if u < 0.55 {
            c[4]
        } else {
            c[3]
        };
        if r > 0.6 {
            p.circle(tx, ty, r, col, if u < 0.7 { 1.0 } else { (1.0 - u) * 3.3 });
        } else {
            p.dot(tx, ty, col, (1.0 - u) * 3.0);
        }
        if i % 6 == 0 {
            p.glow(tx, ty, 7.0 * (1.0 - u) + 2.0, c[5], 0.24 * (1.0 - u));
        }
    }
    for i in (1..=(n as f64 * 0.6).floor() as usize).rev() {
        let u = i as f64 / n as f64;
        let [tx, ty] = pa.at(t - u * tail);
        p.dot(tx, ty, if u < 0.2 { WHITE } else { c[6] }, (0.6 - u) * 4.0);
    }
    // the orb: a dark rim, a bright body, a white heart and a highlight, pulsing with light
    let xx = js::round(x);
    let yy = js::round(y);
    p.circle(xx, yy, 4.4, hex("#0a1406"), 1.0);
    p.circle(
        xx,
        yy,
        3.6,
        |d: f64, a: f64| {
            if d > 0.72 {
                if js::cos(a + 2.4) > 0.3 {
                    c[5]
                } else {
                    c[3]
                }
            } else if d > 0.4 {
                if js::cos(a + 2.4) > -0.2 {
                    c[6]
                } else {
                    c[5]
                }
            } else {
                WHITE
            }
        },
        1.0,
    );
    p.px(xx - 2.0, yy - 2.0, WHITE);
    p.px(xx - 1.0, yy - 2.0, c[7]);
    p.glow(x, y, 16.0 + 3.0 * beat, c[5], 0.36 + 0.14 * beat);
    // a glint now and then
    let g = ((t / D) * pulses) % 1.0;
    if g < 0.12 {
        glint(p, xx - 2.0, yy - 2.0, 2.4 * js::sin((g / 0.12) * PI), WHITE, 0.4, scale(WHITE, 0.8));
    }
}
