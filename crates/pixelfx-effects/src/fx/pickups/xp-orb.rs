// The orb's shading and its glow follow Sprite Fusion's open-source pickup orb
// (https://www.spritefusion.com/pixel-art-vfx/pickup), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{blob_shadow, blob_shadow_reach, glint, glint_reach, pool};
use pixelfx::core::bounds::{box_reach, halo_reach, reach, sweep};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 1.8;
// what reaches: the path's wobble (up and down), the orb's radius, the glint's arm, the tail's ribbon radius, the
// flecks' life, start spread, drift sideways and down, the shadow's half-width and the light pool's (half-width,
// half-height, centre, strength), and the pixels one block of the halo's cells holds: the orb and its glint, the tail
const ORB_PX: f64 = 70.0;
const TAIL_PX: f64 = 100.0;
const WOBBLE: f64 = 1.2;
const ORB_R: f64 = 4.4;
const GLINT_ARM: f64 = 2.4;
const TAIL_R: f64 = 3.1;
const FLECK_LIFE: [f64; 2] = [0.35, 0.7];
const FLECK_SPREAD: f64 = 2.0;
const FLECK_DRIFT: f64 = 6.0;
const FLECK_FALL: [f64; 2] = [4.0, 10.0];
const SHADOW_RX: f64 = 3.5;
const POOL: [f64; 4] = [14.0, 3.0, 0.5, 0.3];

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "XP orb",
        desc: "A small glowing orb races a figure-eight, a comet tail tapering behind it along its path, flecks shed from the tail winking out, its light following it over the floor.",
        tags: &["pickup", "xp", "orb", "experience", "energy", "loop"],
        canvas: reach!(extent),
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
            "orb_glow": 1,
            "tail_glow": 1,
            "seed": 2
        }"##,
        controls: &[
            Control { key: "width", label: "Orbit width", group: "Path", help: "How far the orb swings sideways, in pixels.", kind: ControlKind::Num { min: 8.0, max: 22.0, step: 1.0 } },
            Control { key: "height", label: "Orbit height", group: "Path", help: "How far the orb swings up and down, in pixels.", kind: ControlKind::Num { min: 3.0, max: 12.0, step: 1.0 } },
            Control { key: "hover", label: "Hover height", group: "Path", help: "How high the path floats, in pixels.", kind: ControlKind::Num { min: 12.0, max: 26.0, step: 1.0 } },
            Control { key: "tail", label: "Tail length", group: "Tail", help: "Seconds of path the comet tail trails behind.", kind: ControlKind::Num { min: 0.2, max: 0.8, step: 0.02 } },
            Control { key: "flecks", label: "Flecks", group: "Tail", help: "Flecks shed from the tail.", kind: ControlKind::Count { min: 0, max: 32 } },
            Control::glow("tail_glow", "Tail"),
            Control { key: "pulses", label: "Pulses per loop", group: "Orb", help: "How many times the orb's light pulses per cycle.", kind: ControlKind::Count { min: 1, max: 5 } },
            Control::glow("orb_glow", "Orb"),
            Control { key: "palette", label: "Orb colours", group: "Colour", help: "Green ramp, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

// the orb races the figure-eight: `width` out each way, `hover` up and, from the lift and fall, up and down by
// `hypot(height / 2, WOBBLE)`; round every point of it go the orb, the glint, the tail (a ribbon), the flecks it
// sheds (spread, then drifting out and down for their life) and, on the floor, the shadow and the light pool, which
// slide with it
fn extent(o: &Opts) -> Extent {
    let (w, hover) = (o.num("width"), o.num("hover"));
    let amp = js::hypot(o.num("height") / 2.0, WOBBLE);
    let on_path = |e: Extent| sweep(e, [-w, w], [-hover - amp, -hover + amp]);
    let orb = on_path(reach(0.0, 0.0, ORB_R + 0.5).union(sweep(glint_reach(GLINT_ARM), [-2.0, -2.0], [-2.0, -2.0])));
    let mut tail = on_path(reach(0.0, 0.0, TAIL_R));
    let mut flecks = 0.0;
    if o.num("flecks") > 0.0 {
        let x = FLECK_SPREAD + FLECK_DRIFT * FLECK_LIFE[1];
        tail = tail.union(on_path(sweep(Extent::ZERO.grow(1.0), [-x, x], [-FLECK_SPREAD, FLECK_SPREAD + FLECK_FALL[1] * FLECK_LIFE[1]])));
        flecks = o.num("flecks") / 2.0;
    }
    orb.union(tail)
        .union(sweep(blob_shadow_reach([0.0, 0.0], SHADOW_RX, 0.0), [-w, w], [0.0, 0.0]))
        .union(sweep(box_reach(-POOL[0], POOL[2] - POOL[1], POOL[0], POOL[2] + POOL[1]), [-w, w], [0.0, 0.0]))
        .union(halo_reach(orb, ORB_PX, o.num("orb_glow")))
        .union(halo_reach(tail, TAIL_PX + flecks, o.num("tail_glow")))
}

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
        [self.a * js::sin(a), -self.hover + self.b * js::sin(a) * js::cos(a) - WOBBLE * js::cos(a * 2.0)]
    }
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let pa = Path::new(o);
    let [x, _] = pa.at(t);
    // its shadow and its light slide over the floor beneath it
    blob_shadow(p, x, SHADOW_RX, 0.55, 0.0);
    // the light pool has no drawn source: the orb's glow scales it
    pool(p, x, POOL[2], POOL[0], POOL[1], c[5], POOL[3] * o.num("orb_glow"));
    // flecks shed from the tail drift down and wink out
    p.on(Layer::Base);
    p.glowing(o.num("tail_glow"), |p| cycle(t, D, o.num("flecks") as usize, o.num("seed"), |g: &Rng| g.range(FLECK_LIFE[0], FLECK_LIFE[1]), |age, life, r, _| {
        let [fx, fy] = pa.at(t - age);
        let k = 1.0 - age / life;
        let f = r.range(20.0, 30.0);
        let tw = js::sin(age * f + r.range(0.0, TAU));
        let a0 = r.range(-FLECK_SPREAD, FLECK_SPREAD);
        let x2 = fx + a0 + age * r.range(-FLECK_DRIFT, FLECK_DRIFT);
        let b0 = r.range(-FLECK_SPREAD, FLECK_SPREAD);
        let y2 = fy + b0 + age * r.range(FLECK_FALL[0], FLECK_FALL[1]);
        if tw * k > -0.2 {
            p.px(x2, y2, if tw > 0.6 && k > 0.5 { WHITE } else if k > 0.5 { c[6] } else { c[5] });
        }
    }));
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let pa = Path::new(o);
    let (tail, pulses) = (o.num("tail"), o.num("pulses"));
    let [x, y] = pa.at(t);
    let beat = 0.5 + 0.5 * js::sin((t / D) * TAU * pulses);
    // the tail: the orb's own path just behind it, tapering and cooling down the ramp
    let n = 60;
    let tail_glow = o.num("tail_glow");
    p.glowing(tail_glow, |p| {
    // an outer ribbon cooling down the ramp, then a bright core line down its middle
    for i in (1..=n).rev() {
        let u = i as f64 / n as f64;
        let [tx, ty] = pa.at(t - u * tail);
        let r = TAIL_R * js::pow(1.0 - u, 1.1);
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
    }
    for i in (1..=(n as f64 * 0.6).floor() as usize).rev() {
        let u = i as f64 / n as f64;
        let [tx, ty] = pa.at(t - u * tail);
        p.dot(tx, ty, if u < 0.2 { WHITE } else { c[6] }, (0.6 - u) * 4.0);
    }
    });
    // the orb: a dark rim, a bright body, a white heart and a highlight, pulsing with light
    let xx = js::round(x);
    let yy = js::round(y);
    // the light pulses with the beat; the dark rim throws none
    p.glowing(o.num("orb_glow") * (0.72 + 0.28 * beat), |p| {
    p.glowing(0.0, |p| p.circle(xx, yy, ORB_R, hex("#0a1406"), 1.0));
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
    // a glint now and then
    let g = ((t / D) * pulses) % 1.0;
    if g < 0.12 {
        glint(p, xx - 2.0, yy - 2.0, GLINT_ARM * js::sin((g / 0.12) * PI), WHITE, scale(WHITE, 0.8));
    }
    });
}
