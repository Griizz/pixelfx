// The rising band and the column of light it rides in follow Sprite Fusion's open-source heal
// (https://www.spritefusion.com/pixel-art-vfx/heal), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{since, Ghosts, GhostsOpts};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 2.4;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Teleporter pad",
        desc: "A steel pad glows on the floor, its rings rippling outward; a soft column of light rises off it and rings of light lift away, sparkles drifting up through them.",
        tags: &["scifi", "teleporter", "pad", "portal", "beam", "spawn", "ground", "loop"],
        size: [96.0, 104.0],
        origin: [48.0, 92.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#120a26", "#26145a", "#3c2296", "#5a3ad2", "#7f66f0", "#b4a2ff", "#e6deff", "#ffffff"],
            "metal": ["#0e0d14", "#1e1c27", "#312e3e", "#4b4759", "#6f6a82", "#9d98b0"],
            "radius": 31,
            "height": 84,
            "rings": 4,
            "emitters": 10,
            "motes": 40,
            "streaks": 30,
            "glow": 1,
            "seed": 26
        }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Light],
        steps: &[("glow", Step::Num(0.05))],
        controls: &[
            Control { key: "radius", label: "Pad radius", group: "Pad", help: "Radius of the steel pad and its column.", kind: ControlKind::Num { min: 20.0, max: 40.0, step: 1.0 } },
            Control { key: "emitters", label: "Rim lights", group: "Pad", help: "Lights chasing round the pad's rim.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "height", label: "Column height", group: "Column", help: "How high the column of light climbs.", kind: ControlKind::Num { min: 40.0, max: 84.0, step: 1.0 } },
            Control { key: "streaks", label: "Light streaks", group: "Column", help: "Streaks of light drawn up the column.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "rings", label: "Lifting rings", group: "Rings", help: "Rings of light lifting off the pad.", kind: ControlKind::Count { min: 0, max: 8 } },
            Control { key: "motes", label: "Sparkles", group: "Rings", help: "Motes and sparkles drifting up through the rings.", kind: ControlKind::Count { min: 0, max: 100 } },
            Control { key: "glow", label: "Glow", group: "Light", help: "Strength of the light over the pad.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control { key: "palette", label: "Light colours", group: "Colour", help: "Ramp of the pad's light.", kind: ControlKind::Palette },
            Control { key: "metal", label: "Pad steel", group: "Colour", help: "Ramp of the pad's steel.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const PY: f64 = -3.0;
const IN: f64 = 0.78;

// the pad's size, the column's height, and the counts of its parts
struct K {
    rx: f64,
    ry: f64,
    high: f64,
    rings: usize,
    emitters: usize,
    glow: f64,
}
fn knobs(o: &Opts) -> K {
    let rx = o.num("radius");
    K { rx, ry: 7.0 * rx / 31.0, high: -o.num("height"), rings: o.num("rings") as usize, emitters: o.num("emitters") as usize, glow: o.num("glow") }
}
// motes and sparkles drifting up through the column (JS caches them per seed and palette)
fn ghosts(o: &Opts, c: &[u32]) -> Ghosts {
    let rn = Rng::new(o.num("seed"));
    let mut g = Ghosts::new(D, GhostsOpts { box_: Some([-46.0, -90.0, 46.0, 10.0]), ..Default::default() });
    let kn = knobs(o);
    for i in 0..o.num("motes") as usize {
        let a = rn.range(0.0, TAU);
        let r = rn.next().sqrt() * kn.rx * IN * 0.9;
        let star = i % 3 == 0;
        let born = rn.range(0.0, D);
        let vx = rn.range(-4.0, 4.0);
        let vy = -rn.range(30.0, 75.0);
        let life = rn.range(0.7, 1.3);
        let col = rn.pick(&[WHITE, c[6], c[5]]);
        let size = if star { rn.range(1.8, 3.4) } else { rn.range(0.6, 1.2) };
        g.add(born, if star { P::STAR } else { P::MOTE }, js::cos(a) * r, PY + js::sin(a) * r * (kn.ry / kn.rx), vx, vy, life, col, size, 0);
    }
    g
}

// the pad: a steel rim with a lit far edge, a recessed disc of light whose rings ripple outward, a hot middle
fn pad(p: &mut Painter, t: f64, c: &[u32], h: &[u32], kn: &K) {
    let ph = t / D;
    p.shade(-kn.rx - 1.0, PY - kn.ry - 1.0, kn.rx + 1.0, 2.0, |x, y, out| {
        let u = x / kn.rx;
        let v = (y - PY) / kn.ry;
        let d = (u * u + v * v).sqrt();
        // the drum's side, below the top face
        if d > 1.0 {
            if x.abs() <= kn.rx && y > PY && y <= 1.0 && (u * u + js::pow((y - 3.0 - PY) / kn.ry, 2.0)).sqrt() <= 1.0 {
                out.c = if y == 1.0 || x.abs() > kn.rx - 1.0 {
                    h[0]
                } else if x < -kn.rx * 0.4 {
                    h[3]
                } else if x > kn.rx * 0.4 {
                    h[1]
                } else {
                    h[2]
                };
            }
            return 0;
        }
        if d > 0.97 {
            return h[0];
        }
        if d > IN {
            // the rim: lit along its far edge, shadowed on the near one, a seam round it
            out.c = if (d - (IN + 0.1)).abs() < 0.03 {
                h[1]
            } else if d < IN + 0.03 {
                c[3]
            } else if v < -0.3 {
                h[5]
            } else if v < 0.2 {
                h[4]
            } else {
                h[3]
            };
            return 0;
        }
        // the light well: rings rolling outward, brighter toward the middle
        let r = d / IN;
        let ring = ((((r * 3.0 - ph * 3.0) % 1.0) + 1.0) % 1.0) < 0.16;
        let heat = js::pow(1.0 - r, 1.5);
        out.c = if r > 0.94 {
            c[3]
        } else if ring {
            if heat > 0.3 { WHITE } else { c[6] }
        } else if heat > 0.55 {
            c[6]
        } else if heat > 0.25 {
            c[5]
        } else if r > 0.8 {
            c[3]
        } else {
            c[4]
        };
        0
    });
    // emitters round the rim, chasing
    for i in 0..kn.emitters {
        let fi = i as f64;
        let a = (fi / kn.emitters as f64) * TAU + 0.15;
        let x = js::cos(a) * kn.rx * 0.885;
        let y = PY + js::sin(a) * kn.ry * 0.885;
        let k = 0.5 + 0.5 * js::cos(TAU * (2.0 * ph - fi / 10.0));
        p.px(x, y, if k > 0.7 { WHITE } else if k > 0.4 { c[5] } else { c[2] });
        if k > 0.5 {
            p.glow(x, y, 4.0, c[4], 0.35 * k);
        }
    }
}

// a ring of light lifting off the pad: crisp lines stepping down the ramp as it climbs, a glint running round it;
// its far half or its near half
fn lift(p: &mut Painter, t: f64, c: &[u32], near: bool, kn: &K) {
    for i in 0..kn.rings {
        let fi = i as f64;
        let k = since(t, (fi / kn.rings as f64) * D, D) / 1.25;
        if k >= 1.0 {
            continue;
        }
        let y = lerp(PY, kn.high + 12.0, js::pow(k, 0.85));
        let rx = kn.rx * IN * (1.0 + 0.08 * k);
        let ry = rx * (kn.ry / kn.rx);
        let col = if k < 0.12 {
            WHITE
        } else if k < 0.4 {
            c[6]
        } else if k < 0.65 {
            c[5]
        } else if k < 0.85 {
            c[4]
        } else {
            c[3]
        };
        let glint = ((fi * 0.37 + k * 1.5) % 1.0) * TAU;
        let n = (rx * 7.0).ceil();
        let mut j = 0.0;
        while j < n {
            let g = (j / n) * TAU;
            let sg = js::sin(g);
            if (sg >= 0.0) == near {
                let x = js::cos(g) * rx;
                let yy = y + sg * ry;
                let hot = (((g - glint + PI * 3.0) % TAU) - PI).abs() < 0.25;
                if !(k > 0.85 && (js::i32(j) & 1) != 0) {
                    p.px(x, yy, if hot && k < 0.8 { WHITE } else if near { col } else if k < 0.4 { c[5] } else { c[3] });
                    if k < 0.3 {
                        p.px(x, yy + 1.0, if near { c[5] } else { c[3] });
                    }
                }
            }
            j += 1.0;
        }
        if near {
            p.glow(0.0, y + ry * 0.5, rx + 8.0, c[4], 0.22 * (1.0 - k) * kn.glow);
        }
    }
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let h = fit(&o.ramp("metal"), 6);
    let kn = knobs(o);
    pad(p, t, &c, &h, &kn);
    p.on(Layer::Base);
    // the column: a soft tube of light standing on the well, fading as it rises, light drawn up it
    let w = kn.rx * IN;
    let mut y = kn.high;
    while y < PY {
        let v = (y - PY) / (kn.high - PY);
        let fade = js::pow(1.0 - v, 1.6);
        let mut x = (-w).floor();
        while x <= w.ceil() {
            let q = (x + 0.5).abs() / w;
            if q <= 1.0 {
                p.blend(x + 0.5, y + 0.5, if q > 0.9 { c[6] } else { c[5] }, fade * (0.07 + 0.26 * js::pow(q, 4.0) + 0.12 * js::pow(1.0 - v, 4.0)));
            }
            x += 1.0;
        }
        y += 1.0;
    }
    cycle(t, D, o.num("streaks") as usize, o.num("seed") + 3.0, |r: &Rng| r.range(0.6, 1.1), |age, life, r, _| {
        let k = age / life;
        let x = r.range(-0.9, 0.9) * w;
        let y = lerp(PY - 2.0, kn.high + 10.0, k);
        let l = 3.0 + 7.0 * k;
        p.line(x, y, x, y + l, |u: f64| if u < 0.3 { c[6] } else { c[4] }, (1.0 - k) * 1.2);
    });
    p.on(Layer::Back);
    lift(p, t, &c, false, &kn);
    let mut y = PY - 6.0;
    while y > kn.high + 20.0 {
        p.glow(0.0, y, w + 8.0, c[4], 0.16 * (1.0 - (y - PY) / (kn.high - PY)) * kn.glow);
        y -= 12.0;
    }
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ph = t / D;
    let kn = knobs(o);
    lift(p, t, &c, true, &kn);
    ghosts(o, &c).at(t).draw(p, None);
    // the light: a pool on the floor, a hot heart to the well, pulsing
    let k = 0.85 + 0.15 * js::sin(TAU * 2.0 * ph);
    for x in [-kn.rx * 0.6, 0.0, kn.rx * 0.6] {
        p.glow(x, PY, 20.0, c[4], 0.25 * k * kn.glow);
    }
    p.glow(0.0, PY, 10.0, WHITE, 0.3 * k * kn.glow);
}
