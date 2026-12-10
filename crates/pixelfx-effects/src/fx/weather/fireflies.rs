// The firefly (a wandering point that glows up and fades on its own rhythm, close ones drawn with a dark body,
// beating wings and a lantern that throws a big soft light, grass blades swaying underneath) is adapted from
// Sprite Fusion's open-source fireflies (https://www.spritefusion.com/pixel-art-vfx/fireflies), MIT License,
// Copyright (c) 2026 Hugo Duprez.
use super::lib_::{clip, rows, Clip};
use pixelfx::core::fx::Step;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Fireflies",
        desc: "Fireflies wander over a meadow at night, each glowing up and fading on its own rhythm, trailing light and lighting the grass tips beneath them.",
        tags: &["weather", "fireflies", "night", "glow", "meadow", "nature", "ambient", "loop"],
        size: [320.0, 180.0],
        origin: [160.0, 170.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "sky",
        options: r##"{
            "palette": ["#2a3a10", "#5a7a1a", "#9ad02a", "#d6ff5a", "#f4ffb8", "#ffffff"],
            "grass": ["#070f0b", "#0c1a12", "#13281a", "#1d3a24", "#2b5232", "#3f6e40"],
            "far": 14,
            "mid": 12,
            "near": 6,
            "wander": 1,
            "glow": 1,
            "blades": 230,
            "blades_front": 150,
            "haze": 1,
            "seed": 2
        }"##,
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        layers_fn: Some(layers),
        steps: &[("wander", Step::Num(0.05)), ("glow", Step::Num(0.05)), ("haze", Step::Num(0.05))],
        controls: &[
            Control { key: "far", label: "Far fireflies", group: "Fireflies", help: "Tiny distant fireflies.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "mid", label: "Mid fireflies", group: "Fireflies", help: "Fireflies at middle depth, trailing light.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "near", label: "Near fireflies", group: "Fireflies", help: "Close fireflies with wings and a big lantern glow.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "wander", label: "Wander range", group: "Fireflies", help: "How far each firefly roams.", kind: ControlKind::Num { min: 0.3, max: 2.0, step: 0.05 } },
            Control { key: "glow", label: "Glow", group: "Light", help: "How strongly the fireflies glow.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control { key: "haze", label: "Night haze", group: "Light", help: "How strongly the cool night haze tints the sky.", kind: ControlKind::Num { min: 0.0, max: 1.5, step: 0.05 } },
            Control { key: "blades", label: "Back grass", group: "Meadow", help: "Blades of grass in the back row.", kind: ControlKind::Count { min: 0, max: 600 } },
            Control { key: "blades_front", label: "Front grass", group: "Meadow", help: "Blades of grass in the front row.", kind: ControlKind::Count { min: 0, max: 400 } },
            Control { key: "palette", label: "Firefly colours", group: "Colour", help: "Ramp of the firefly light.", kind: ControlKind::Palette },
            Control { key: "grass", label: "Grass colours", group: "Colour", help: "Ramp of the meadow and night sky.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const D: f64 = 12.0;
fn cyc(t: f64, n: f64, ph: f64) -> f64 {
    (TAU * n * t) / D + ph
}

// a firefly's path and glow, both whole cycles a loop. depth 0 far .. 2 near
struct Fly {
    s: f64,
    i: usize,
    depth: u8,
    glow: f64,
    k: f64,
    cx: f64,
    cy: f64,
    ax: f64,
    ay: f64,
    n1: f64,
    n2: f64,
}
impl Fly {
    fn r(&self, n: f64) -> f64 {
        rand!(self.s, self.i, n)
    }
    fn pos(&self, tt: f64) -> [f64; 2] {
        let i = self.i as f64;
        [
            self.cx + self.ax * js::sin(cyc(tt, self.n1, self.r(7.0) * TAU)) + 10.0 * self.k * loop_noise(tt / D, 1.5, i * 3.0),
            self.cy + self.ay * js::sin(cyc(tt, self.n2, self.r(8.0) * TAU)) + 6.0 * self.k * loop_noise(tt / D, 1.5, i * 3.0 + 1.0),
        ]
    }
}
fn fly(s: f64, i: usize, t: f64, far: usize, mid: usize, wd: f64) -> Fly {
    let r = |n: f64| rand!(s, i, n);
    let depth: u8 = if i < far { 0 } else if i < far + mid { 1 } else { 2 };
    let k = [0.5, 0.8, 1.0][depth as usize];
    let cx = -150.0 + r(1.0) * 300.0;
    let cy = -16.0 - r(2.0) * (if depth == 2 { 70.0 } else { 130.0 });
    let ax = (14.0 + r(3.0) * 26.0) * k * wd;
    let ay = (8.0 + r(4.0) * 14.0) * k * wd;
    let n1 = 1.0 + (r(5.0) * 2.0).floor();
    let n2 = 1.0 + (r(6.0) * 3.0).floor();
    // its rhythm: a quick rise, a hold, a slow fade, dark; some flash twice
    let per = D / (3.0 + (r(9.0) * 4.0).floor());
    let u = (((t / per + r(10.0)) % 1.0) + 1.0) % 1.0;
    let two = r(11.0) < 0.35;
    let pulse = |v: f64| {
        if v < 0.06 {
            v / 0.06
        } else if v < 0.14 {
            1.0
        } else if v < 0.4 {
            1.0 - (v - 0.14) / 0.26
        } else {
            0.0
        }
    };
    let glow = js::max(pulse(u), if two { pulse(u - 0.22) * 0.8 } else { 0.0 });
    Fly { s, i, depth, glow, k, cx, cy, ax, ay, n1, n2 }
}

// every firefly, far ones first
fn flies(o: &Opts, t: f64) -> Vec<Fly> {
    let [far, mid, near] = ["far", "mid", "near"].map(|k| o.num(k) as usize);
    (0..far + mid + near).map(|i| fly(o.num("seed"), i, t, far, mid, o.num("wander"))).collect()
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let s = o.num("seed");
    let c = fit(&o.ramp("palette"), 6);
    let g = fit(&o.ramp("grass"), 6);
    let (haze, gl) = (o.num("haze"), o.num("glow"));
    // a cool night haze, so the sky's stars don't read as fireflies
    p.on(Layer::Front);
    rows(p, &EFFECT.meta, -170.0, 9.0, |y, r| {
        let k = (y + 170.0) / 180.0;
        r.c.fill(mix(g[0], g[1], k));
        r.a.fill(((0.48 + 0.14 * k) * haze) as f32);
        r.b.fill(1);
    });
    let mut q = clip(p, &EFFECT.meta);
    q.p.on(Layer::Base);
    let flies = flies(o, t);
    grass(&mut q, t, s, &g, &c, &flies, false, o.num("blades") as usize);
    for f in &flies {
        if f.depth < 2 {
            firefly(&mut q, t, f, &c, gl);
        }
    }
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let mut q = clip(p, &EFFECT.meta);
    let s = o.num("seed");
    let c = fit(&o.ramp("palette"), 6);
    let g = fit(&o.ramp("grass"), 6);
    let gl = o.num("glow");
    let flies = flies(o, t);
    grass(&mut q, t, s, &g, &c, &flies, true, o.num("blades_front") as usize);
    for f in &flies {
        if f.depth == 2 {
            firefly(&mut q, t, f, &c, gl);
        }
    }
}

fn firefly(q: &mut Clip, t: f64, f: &Fly, c: &[u32], gl: f64) {
    let [x, y] = f.pos(t);
    let g = f.glow;
    let xx = js::round(x);
    let yy = js::round(y);
    if f.depth == 0 {
        if g < 0.08 {
            return;
        }
        q.dot(xx, yy, if g > 0.6 { c[4] } else { c[3] }, js::min(1.0, g * 1.6));
        q.glow(x, y, 6.0, c[2], 0.45 * g * gl);
        return;
    }
    // a short trail of light where it has just been, while it's lit
    if g > 0.3 {
        for j in 1..=4 {
            let jf = j as f64;
            let [tx, ty] = f.pos(t - jf * 0.05);
            q.dot(tx, ty, c[2], (g - 0.3) * (1.0 - jf / 5.0) * 1.3);
        }
    }
    if f.depth == 1 {
        q.px(xx, yy, if g > 0.5 { c[5] } else if g > 0.15 { c[3] } else { c[1] });
        if g > 0.4 {
            q.px(xx, yy + 1.0, c[2]);
        }
        q.glow(x, y, 9.0, c[2], 0.5 * g * gl);
        q.glow(x, y, 3.0, c[4], 0.5 * g * gl);
        return;
    }
    // a close one: a dark body, wings a blur above it, a lantern at its tail; a glint at the peak
    let [nx, _] = f.pos(t + 0.05);
    let dir = if nx >= x { 1.0 } else { -1.0 };
    let beat = (t * 30.0).floor() % 2.0;
    q.px(xx + dir, yy, c[0]);
    q.px(xx + dir * 2.0, yy, c[0]);
    q.dot(xx, yy - 1.0 - beat, mix(c[1], WHITE, 0.4), 0.7);
    q.dot(xx + dir, yy - 1.0 - beat, mix(c[1], WHITE, 0.4), 0.7);
    q.px(xx, yy, if g > 0.3 { c[5] } else { c[1] });
    q.px(xx - dir, yy, if g > 0.5 { c[4] } else if g > 0.15 { c[3] } else { c[1] });
    if g > 0.6 {
        q.px(xx - dir, yy + 1.0, c[3]);
    }
    if g > 0.7 {
        for [dx, dy] in [[0.0, -2.0], [0.0, 2.0], [-2.0, 0.0], [2.0, 0.0]] {
            q.dot(xx - dir + dx, yy + dy, c[3], (g - 0.7) * 3.0);
        }
    }
    q.glow(x, y, 28.0, c[2], 0.45 * g * gl);
    q.glow(x, y, 10.0, c[4], 0.5 * g * gl);
    q.glow(x, y, 4.0, c[5], 0.5 * g * gl);
}

// the meadow: blades in two rows (the front row drawn over the low fireflies), swaying as the breeze rolls
// across, a few seed heads; blade tips near a lit firefly catch its light
#[allow(clippy::too_many_arguments)]
fn grass(q: &mut Clip, t: f64, s: f64, g: &[u32], c: &[u32], flies: &[Fly], front: bool, n: usize) {
    let lit: Vec<[f64; 3]> = flies
        .iter()
        .filter(|f| f.glow > 0.25 && f.depth > 0)
        .map(|f| {
            let [x, y] = f.pos(t);
            [x, y, f.glow]
        })
        .collect();
    for i in 0..n {
        let r = |k: f64| rand!(s * 3.0 + (if front { 1.0 } else { 0.0 }), i, k);
        let x = -162.0 + (i as f64 + r(1.0)) * (324.0 / n as f64);
        let h = (if front { 4.0 } else { 5.0 }) + r(2.0) * (if front { 8.0 } else { 11.0 }) + (if r(3.0) < 0.1 { 6.0 } else { 0.0 });
        let base = (if front { 9.0 } else { 2.0 }) - r(4.0) * 3.0;
        let sway = (1.2 + r(5.0)) * js::sin(cyc(t, 2.0, -x * 0.03) + r(6.0)) + 0.6 * js::sin(cyc(t, 5.0, x * 0.07));
        let tone = if front { 1 + (r(7.0) * 3.0).floor() as usize } else { 1 + (r(7.0) * 2.0).floor() as usize };
        let mut tip_light = 0.0;
        for &[fx, fy, gl] in &lit {
            let d = js::hypot(fx - (x + sway), fy - (base - h));
            if d < 28.0 {
                tip_light = js::max(tip_light, gl * (1.0 - d / 28.0));
            }
        }
        let mut rr = 0.0;
        while rr < h {
            let u = rr / h;
            let cc = if u > 0.8 && tip_light > 0.2 {
                if tip_light > 0.55 && u > 0.9 {
                    c[3]
                } else {
                    c[2]
                }
            } else if u > 0.7 {
                g[5.min(tone + 1)]
            } else {
                g[tone]
            };
            q.px(x + sway * u * u, base - rr, cc);
            rr += 1.0;
        }
        if r(8.0) < 0.07 {
            let sx = x + sway;
            let sy = base - h;
            q.px(sx, sy - 1.0, if tip_light > 0.2 { c[3] } else { g[5] });
            q.px(sx - 1.0, sy, g[4]);
            q.px(sx + 1.0, sy, g[4]);
        }
    }
}

// the glow draws on Light, the night haze on Front
fn layers(o: &Opts) -> &'static [Layer] {
    match (o.num("glow") > 0.0, o.num("haze") > 0.0) {
        (true, true) => &[Layer::Base, Layer::Front, Layer::Light],
        (true, false) => &[Layer::Base, Layer::Light],
        (false, true) => &[Layer::Base, Layer::Front],
        (false, false) => &[Layer::Base],
    }
}
