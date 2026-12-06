// The rising band and the column of light it rides in follow Sprite Fusion's open-source heal
// (https://www.spritefusion.com/pixel-art-vfx/heal), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{since, Ghosts, GhostsOpts};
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
            "seed": 26
        }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Light],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const RX: f64 = 31.0;
const RY: f64 = 7.0;
const PY: f64 = -3.0;
const IN: f64 = 0.78;
const HIGH: f64 = -84.0;

// motes and sparkles drifting up through the column (JS caches them per seed and palette)
fn ghosts(o: &Opts, c: &[u32]) -> Ghosts {
    let rn = Rng::new(o.num("seed"));
    let mut g = Ghosts::new(D, GhostsOpts { box_: Some([-46.0, -90.0, 46.0, 10.0]), ..Default::default() });
    for i in 0..40 {
        let a = rn.range(0.0, TAU);
        let r = rn.next().sqrt() * RX * IN * 0.9;
        let star = i % 3 == 0;
        let born = rn.range(0.0, D);
        let vx = rn.range(-4.0, 4.0);
        let vy = -rn.range(30.0, 75.0);
        let life = rn.range(0.7, 1.3);
        let col = rn.pick(&[WHITE, c[6], c[5]]);
        let size = if star { rn.range(1.8, 3.4) } else { rn.range(0.6, 1.2) };
        g.add(born, if star { P::STAR } else { P::MOTE }, js::cos(a) * r, PY + js::sin(a) * r * (RY / RX), vx, vy, life, col, size, 0);
    }
    g
}

// the pad: a steel rim with a lit far edge, a recessed disc of light whose rings ripple outward, a hot middle
fn pad(p: &mut Painter, t: f64, c: &[u32], h: &[u32]) {
    let ph = t / D;
    p.shade(-RX - 1.0, PY - RY - 1.0, RX + 1.0, 2.0, |x, y, out| {
        let u = x / RX;
        let v = (y - PY) / RY;
        let d = (u * u + v * v).sqrt();
        // the drum's side, below the top face
        if d > 1.0 {
            if x.abs() <= RX && y > PY && y <= 1.0 && (u * u + js::pow((y - 3.0 - PY) / RY, 2.0)).sqrt() <= 1.0 {
                out.c = if y == 1.0 || x.abs() > RX - 1.0 {
                    h[0]
                } else if x < -RX * 0.4 {
                    h[3]
                } else if x > RX * 0.4 {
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
    for i in 0..10 {
        let fi = i as f64;
        let a = (fi / 10.0) * TAU + 0.15;
        let x = js::cos(a) * RX * 0.885;
        let y = PY + js::sin(a) * RY * 0.885;
        let k = 0.5 + 0.5 * js::cos(TAU * (2.0 * ph - fi / 10.0));
        p.px(x, y, if k > 0.7 { WHITE } else if k > 0.4 { c[5] } else { c[2] });
        if k > 0.5 {
            p.glow(x, y, 4.0, c[4], 0.35 * k);
        }
    }
}

// a ring of light lifting off the pad: crisp lines stepping down the ramp as it climbs, a glint running round it;
// its far half or its near half
fn lift(p: &mut Painter, t: f64, c: &[u32], near: bool) {
    for i in 0..4 {
        let fi = i as f64;
        let k = since(t, (fi / 4.0) * D, D) / 1.25;
        if k >= 1.0 {
            continue;
        }
        let y = lerp(PY, HIGH + 12.0, js::pow(k, 0.85));
        let rx = RX * IN * (1.0 + 0.08 * k);
        let ry = rx * (RY / RX);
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
            p.glow(0.0, y + ry * 0.5, rx + 8.0, c[4], 0.22 * (1.0 - k));
        }
    }
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let h = fit(&o.ramp("metal"), 6);
    pad(p, t, &c, &h);
    p.on(Layer::Base);
    // the column: a soft tube of light standing on the well, fading as it rises, light drawn up it
    let w = RX * IN;
    let mut y = HIGH;
    while y < PY {
        let v = (y - PY) / (HIGH - PY);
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
    cycle(t, D, 30, o.num("seed") + 3.0, |r: &Rng| r.range(0.6, 1.1), |age, life, r, _| {
        let k = age / life;
        let x = r.range(-0.9, 0.9) * w;
        let y = lerp(PY - 2.0, HIGH + 10.0, k);
        let l = 3.0 + 7.0 * k;
        p.line(x, y, x, y + l, |u: f64| if u < 0.3 { c[6] } else { c[4] }, (1.0 - k) * 1.2);
    });
    p.on(Layer::Back);
    lift(p, t, &c, false);
    let mut y = PY - 6.0;
    while y > HIGH + 20.0 {
        p.glow(0.0, y, w + 8.0, c[4], 0.16 * (1.0 - (y - PY) / (HIGH - PY)));
        y -= 12.0;
    }
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ph = t / D;
    lift(p, t, &c, true);
    ghosts(o, &c).at(t).draw(p, None);
    // the light: a pool on the floor, a hot heart to the well, pulsing
    let k = 0.85 + 0.15 * js::sin(TAU * 2.0 * ph);
    for x in [-RX * 0.6, 0.0, RX * 0.6] {
        p.glow(x, PY, 20.0, c[4], 0.25 * k);
    }
    p.glow(0.0, PY, 10.0, WHITE, 0.3 * k);
}
