// Things that flutter down (a fall timed to land as their time in the air runs out, a flip by squashing across,
// a rest on the ground and a fade) after Sprite Fusion's open-source falling leaves
// (https://www.spritefusion.com/pixel-art-vfx/falling-leaves), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{clip, rows, trips, Clip};
use pixelfx::core::fx::Step;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Cherry blossoms",
        desc: "Pink petals flutter down on a spring breeze, tumbling in little spirals and flashing as they catch the light, with a few whole blossoms spinning among them.",
        tags: &["weather", "cherry blossom", "sakura", "petals", "spring", "wind", "ambient", "loop"],
        size: [320.0, 180.0],
        origin: [160.0, 170.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "sky",
        options: r##"{
            "palette": ["#4a1832", "#8e3460", "#d26a94", "#f2a2c0", "#ffd2e2", "#fff4f8"],
            "far": 90,
            "near": 54,
            "size": 1,
            "blossoms": 7,
            "fallen": 46,
            "breeze": 1,
            "dusk": 1,
            "seed": 12
        }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        layers_fn: Some(layers),
        steps: &[("size", Step::Num(0.05)), ("breeze", Step::Num(0.05)), ("dusk", Step::Num(0.05))],
        controls: &[
            Control { key: "far", label: "Far petals", group: "Petals", help: "Small petals drifting down in the distance.", kind: ControlKind::Count { min: 0, max: 250 } },
            Control { key: "near", label: "Near petals", group: "Petals", help: "Larger petals tumbling close up.", kind: ControlKind::Count { min: 0, max: 150 } },
            Control { key: "size", label: "Petal size", group: "Petals", help: "How big each petal is.", kind: ControlKind::Num { min: 0.5, max: 2.0, step: 0.05 } },
            Control { key: "blossoms", label: "Whole blossoms", group: "Blossoms", help: "Whole five-petal blossoms spinning as they sink.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "fallen", label: "Fallen petals", group: "Ground", help: "Petals already lying scattered on the ground.", kind: ControlKind::Count { min: 0, max: 150 } },
            Control { key: "breeze", label: "Breeze", group: "Wind", help: "How hard the spring breeze sways the petals.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control { key: "dusk", label: "Dusk tint", group: "Sky", help: "How strongly the plum dusk tints the sky.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control { key: "palette", label: "Petal colours", group: "Colour", help: "Ramp of the petals, dark to pale.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const D: f64 = 10.0;
const FLOOR: f64 = 1.0;
fn gust(t: f64, br: f64) -> f64 {
    22.0 * br * js::sin((TAU * t) / D + 0.4) + 7.0 * br * js::sin((TAU * 2.0 * t) / D - 1.0)
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let s = o.num("seed");
    let c = fit(&o.ramp("palette"), 6);
    let dusk = o.num("dusk");
    // a soft plum dusk, so the sky's stars don't read as petals
    let top = hex("#0e0a14");
    let low = mix(hex("#1a0e1a"), c[0], 0.4);
    p.on(Layer::Front);
    rows(p, &EFFECT.meta, -170.0, 9.0, |y, r| {
        let k = (y + 170.0) / 180.0;
        r.c.fill(mix(top, low, k * k));
        r.a.fill(((0.3 + 0.12 * k) * dusk) as f32);
        r.b.fill(1);
    });
    let mut q = clip(p, &EFFECT.meta);
    q.p.on(Layer::Back);
    scatter(&mut q, s, &c, o.num("fallen") as usize);
    q.p.on(Layer::Base);
    petals(&mut q, t, s, &c, false, o);
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let mut q = clip(p, &EFFECT.meta);
    let s = o.num("seed");
    let c = fit(&o.ramp("palette"), 6);
    petals(&mut q, t, s, &c, true, o);
    blossoms(&mut q, t, s, &c, o);
}

// petals: each tumbles in a little spiral as it falls and drifts on the breeze, flipping fast; turned full face
// to the light it flashes
fn petals(q: &mut Clip, t: f64, s: f64, c: &[u32], near: bool, o: &Opts) {
    let n = o.num(if near { "near" } else { "far" }) as usize;
    let (br, sz) = (o.num("breeze"), o.num("size"));
    let sd = s * 7.0 + (if near { 1.0 } else { 0.0 });
    trips(t, D, n, sd, 1.0, 2.0, |u, k, m, i| {
        let j = wrap(k, m);
        let r = |cc: f64| rand!(sd, i, j, cc);
        let dur = D / m;
        let tf = dur * 0.84;
        let a = js::min(u * dur, tf);
        let rest = u * dur - tf;
        let born = t - u * dur;
        let x0 = -200.0 + r(1.0) * 330.0;
        let y0 = -184.0;
        let vy = (FLOOR + (if near { 2.0 } else { 0.0 }) - y0) / tf;
        let vx = 9.0 + r(2.0) * 10.0;
        let rho = (if near { 3.0 } else { 2.0 }) + r(3.0) * 3.0;
        let w = 2.2 + r(4.0) * 2.8;
        let ph = r(5.0) * TAU;
        let gk = if near { 1.0 } else { 0.6 };
        let at = |aa: f64| -> [f64; 2] {
            [
                x0 + vx * aa + (gust(born + aa, br) - gust(born, br)) * gk + rho * js::cos(w * aa + ph),
                y0 + vy * aa + rho * 0.6 * js::sin(w * aa + ph),
            ]
        };
        let len = ((if near { 3.6 } else { 2.6 }) + r(6.0) * 1.1) * sz;
        if rest > 0.0 {
            let [x, y] = at(tf);
            // a landed petal settles and shrinks away (no dither, so the ground stays clean)
            let fade = 1.0 - rest / (dur - tf);
            if fade > 0.15 {
                petal(q, x, y, len * (0.35 + 0.65 * fade), (r(7.0) - 0.5) * 1.2, 0.5, c, 1.0);
            }
            return;
        }
        let [x, y] = at(a);
        let flip = js::cos(r(8.0) * TAU + a * (3.0 + r(9.0) * 5.0));
        let ang = r(10.0) * TAU + a * (r(11.0) - 0.5) * 3.0;
        petal(q, x, y, len, ang, flip, c, 1.0);
        if flip > 0.9 {
            let g = (flip - 0.9) / 0.1;
            q.px(x, y - 1.0, WHITE);
            q.glow(x, y, if near { 7.0 } else { 5.0 }, c[4], (if near { 0.32 } else { 0.22 }) * g);
        }
    });
}

// a petal: a little notched teardrop, squashed across as it flips; its pale face or its deeper back
struct Petal {
    x: f64,
    y: f64,
    len: f64,
    fs: f64,
    c: f64,
    s: f64,
    face: [u32; 3],
    tip: u32,
    a: f64,
}
impl Petal {
    #[allow(clippy::too_many_arguments)]
    fn new(x: f64, y: f64, len: f64, ang: f64, flip: f64, c: &[u32], a: f64) -> Petal {
        let fs = 0.3 + 0.7 * flip.abs();
        let back = flip < -0.2;
        // deeper at the base, palest at the tip, lit on one side; the back is a step deeper all over
        let face = if back { [c[1], c[2], c[3]] } else { [c[2], c[3], c[4]] };
        let tip = if back { c[3] } else { c[5] };
        Petal { x, y, len, fs, c: js::cos(ang), s: js::sin(ang), face, tip, a }
    }
    fn e(&self) -> f64 {
        self.len + 1.0
    }
    // the shade callback: sets out.c / out.a or leaves it alone
    fn at(&self, px: f64, py: f64, out_c: &mut u32, out_a: &mut f64) {
        let dx = px - self.x;
        let dy = py - self.y;
        let u = (dx * self.c + dy * self.s) / self.len;
        let v = (-dx * self.s + dy * self.c) / (self.len * self.fs);
        if u < -1.0 || u > 1.0 {
            return;
        }
        let hw = 0.55 * (1.0 - u * u).sqrt() * (1.0 + 0.35 * u);
        if v.abs() > hw || (u > 0.7 && v.abs() < 0.12) {
            return;
        }
        *out_c = if u > 0.45 && v < 0.1 {
            self.tip
        } else if u < -0.45 {
            self.face[0]
        } else if v < 0.0 {
            self.face[2]
        } else {
            self.face[1]
        };
        *out_a = self.a;
    }
}
#[allow(clippy::too_many_arguments)]
fn petal(q: &mut Clip, x: f64, y: f64, len: f64, ang: f64, flip: f64, c: &[u32], a: f64) {
    let pt = Petal::new(x, y, len, ang, flip, c, a);
    let e = pt.e();
    q.shade(x - e, y - e, x + e, y + e, |px, py, out| {
        pt.at(px, py, &mut out.c, &mut out.a);
        0
    });
}

// a whole blossom: five petals round a gold heart, spinning slowly as it sinks
fn blossoms(q: &mut Clip, t: f64, s: f64, c: &[u32], o: &Opts) {
    let br = o.num("breeze");
    trips(t, D, o.num("blossoms") as usize, s * 31.0, 1.0, 1.0, |u, _k, _m, i| {
        let r = |cc: f64| rand!(s * 31.0, i, cc);
        let y = -190.0 + (FLOOR + 2.0 + 190.0) * js::min(1.0, u / 0.9);
        let born = t - u * D;
        if u > 0.9 {
            return;
        }
        let x = -190.0 + r(1.0) * 330.0 + 14.0 * u * D * 0.1 + (gust(t, br) - gust(born, br)) + 6.0 * js::sin(u * TAU * 2.0 + r(2.0) * 6.0);
        let rot = r(3.0) * TAU + u * D * (r(4.0) - 0.5) * 2.0;
        let rr = 3.6 + r(5.0) * 1.2;
        for p in 0..5 {
            let an = rot + (p as f64 * TAU) / 5.0;
            petal(q, x + js::cos(an) * rr * 0.75, y + js::sin(an) * rr * 0.75, rr * 0.7, an, 1.0, c, 1.0);
        }
        q.px(x, y, hex("#ffe08a"));
        q.glow(x, y, 8.0, c[4], 0.2);
    });
}

// petals already fallen, scattered along the floor; they never move (JS shades them once into a recording and
// replays it: recomputed here, with the recorder's own loop)
fn scatter(q: &mut Clip, s: f64, c: &[u32], n: usize) {
    let mut px: Vec<(f64, f64, u32, f64)> = Vec::new();
    // the recorder's out: c reset per pixel, a kept from the last pixel that set it
    let mut oa = 1.0;
    for i in 0..n {
        let pt = Petal::new(
            -164.0 + rand!(s, i, 71) * 328.0,
            FLOOR + (rand!(s, i, 72) * 3.0).floor() * 2.0,
            2.6 + rand!(s, i, 73),
            (rand!(s, i, 74) - 0.5) * 1.2,
            0.5,
            c,
            1.0,
        );
        let e = pt.e();
        let (x0, y0, x1, y1) = (pt.x - e, pt.y - e, pt.x + e, pt.y + e);
        let mut y = y0.floor();
        while y <= y1.ceil() {
            let mut x = x0.floor();
            while x <= x1.ceil() {
                let mut oc = 0;
                pt.at(x + 0.5, y + 0.5, &mut oc, &mut oa);
                if oc != 0 {
                    px.push((x + 0.5, y + 0.5, oc, oa));
                }
                x += 1.0;
            }
            y += 1.0;
        }
    }
    for (x, y, cc, a) in px {
        q.dot(x, y, cc, a);
    }
}

// the ground petals sit on Back, the dusk tint on Front
fn layers(o: &Opts) -> &'static [Layer] {
    match (o.num("fallen") > 0.0, o.num("dusk") > 0.0) {
        (true, true) => &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        (true, false) => &[Layer::Back, Layer::Base, Layer::Light],
        (false, true) => &[Layer::Base, Layer::Front, Layer::Light],
        (false, false) => &[Layer::Base, Layer::Light],
    }
}
