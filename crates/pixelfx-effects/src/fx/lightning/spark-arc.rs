//! The arc's re-struck bowed shape, its halo-body-core inking, its flicker and the nodes where it roots follow
//! Sprite Fusion's open-source lightning (https://www.spritefusion.com/pixel-art-vfx/lightning),
//! MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bowed, crackle, flight, heat, puff, spark, stroke, zigzag, StrokeOpts, FLOOR0};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Spark arc",
        desc: "A climbing arc between two rods: it strikes white at their narrow foot, climbs on rising heat as it stretches and bows, sputters and snaps at the top, then strikes again.",
        tags: &["lightning", "electric", "arc", "jacobs-ladder", "machine", "prop", "loop"],
        size: [124.0, 120.0],
        origin: [62.0, 108.0],
        duration: 2.0,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        // palette: VOLT, sparks: PLASMA
        options: r##"{ "palette": ["#120a33", "#2a1b78", "#4630c0", "#5a62f0", "#58a6ff", "#9ed8ff", "#e4f6ff", "#ffffff"], "sparks": ["#ffffff", "#c8f8ff", "#7ff3ff", "#1ab8e6"], "climb": 1.42, "bow": 1, "glow": 1, "node": 1.8, "base_sparks": 12, "top_sparks": 14, "puffs": 3, "seed": 2 }"##,
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        controls: &[
            Control { key: "climb", label: "Climb time", group: "Arc", help: "Seconds the arc takes to climb to the top of the rods.", kind: ControlKind::Num { min: 0.8, max: 1.7, step: 0.02 } },
            Control { key: "bow", label: "Arc bow", group: "Arc", help: "How far the arc bows as it stretches.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "node", label: "Root size", group: "Arc", help: "Size of the bright spots where the arc roots on the rods.", kind: ControlKind::Num { min: 1.0, max: 3.5, step: 0.1 } },
            Control { key: "glow", label: "Arc glow", group: "Arc", help: "Strength of the glow round the arc and its roots.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "base_sparks", label: "Strike sparks", group: "Sparks", help: "Sparks thrown off where the arc strikes at the foot.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "top_sparks", label: "Snap sparks", group: "Sparks", help: "Sparks thrown off when the arc snaps at the top.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "puffs", label: "Ozone puffs", group: "Smoke", help: "Puffs of ozone drifting up from the arc.", kind: ControlKind::Count { min: 0, max: 6 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
            Control { key: "sparks", label: "Spark colours", group: "Colour", help: "Colours of the sparks, bright to dark.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const FPS: f64 = 30.0;
const N: f64 = 60.0;
const P: f64 = 2.0;
const H: f64 = 58.0;
// the rods: a V from the insulators up; where the arc roots at height h above the gap
fn rod_at(s: f64, h: f64) -> [f64; 2] {
    [s * (4.5 + (h / 60.0) * 19.5), -9.0 - h]
}
fn height(t: f64, snap: f64) -> f64 {
    1.5 + H * js::pow(clamp01(t / snap), 1.35)
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let steel = ramp(&["#151823", "#262c3b", "#3d4558", "#5f6a82", "#8f9bb2", "#d2daea"]);
    let ceramic = ramp(&["#4b4458", "#857d96", "#c9c1d6", "#efe9f6"]);
    let ash = hex("#6a6478");
    let c = fit(&o.ramp("palette"), 8);
    let s_ = o.ramp("sparks");
    let seed = o.num("seed");
    let snap = o.num("climb");
    let (bow_k, glow, node) = (o.num("bow"), o.num("glow"), o.num("node"));
    let f = (t * FPS + 1e-6).floor() % N;
    let r = rng!(seed, 1, f);
    let climbing = t < snap;
    let h = height(t, snap);
    let u = clamp01(t / snap);
    let a = t - snap;
    // the floor and the stand
    p.glow(0.0, -14.0, 50.0, c[3], if climbing { 0.2 + 0.15 * (1.0 - u) } else { 0.06 });
    p.rect(-18.0, -3.0, 36.0, 3.0, steel[1], 1.0);
    p.line(-18.0, -3.0, 17.0, -3.0, steel[3], 1.0);
    for s in [-1.0, 1.0] {
        let mut y = -9.0;
        while y < -3.0 {
            let rib = (js::i32(y) & 1) == 0;
            let mut x = 2.0;
            while x <= 6.0 {
                let col = if rib {
                    ceramic[if x < 4.0 { 3 } else if x < 6.0 { 2 } else { 1 }]
                } else {
                    ceramic[if x < 5.0 { 1 } else { 0 }]
                };
                p.px(s * x - if s < 0.0 { 1.0 } else { 0.0 }, y, col);
                x += 1.0;
            }
            y += 1.0;
        }
    }
    // the rods: steel, a lit edge, glowing where the arc has passed and cooling behind it
    for s in [-1.0, 1.0] {
        let mut hh = 0.0;
        while hh <= 60.0 {
            let [x, y] = rod_at(s, hh);
            let tp = snap * js::pow(clamp01((hh - 1.5) / H), 1.0 / 1.35);
            let age = if t >= tp { t - tp } else { t - tp + P };
            let hot = if hh > H + 2.0 { 0.0 } else { js::exp(-age / 0.26) };
            let col = heat(hot * 1.05 - 0.12);
            p.px(x, y, if col != 0 { col } else if s < 0.0 { steel[4] } else { steel[3] });
            let c2 = if col != 0 && hot > 0.35 {
                let hc = heat(hot * 0.6);
                if hc != 0 {
                    hc
                } else {
                    steel[2]
                }
            } else if s < 0.0 {
                steel[2]
            } else {
                steel[1]
            };
            p.px(x + s, y, c2);
            if hot > 0.3 && (js::i32(js::round(hh * 2.0)) & 3) == 0 {
                p.glow(x, y, 5.0, if col != 0 { col } else { c[4] }, 0.25 * hot);
            }
            hh += 0.5;
        }
        let [tx, ty] = rod_at(s, 60.0);
        p.circle(tx + s * 0.5, ty, 1.6, steel[4], 1.0);
        p.px(tx + s * 0.5 - 0.5, ty - 1.0, steel[5]);
    }
    // the arc
    if climbing {
        let [xl, yl] = rod_at(-1.0, h);
        let [xr, yr] = rod_at(1.0, h);
        let k0 = if t < 1.0 / FPS { 1.0 } else { 1.0 - 0.22 * u };
        let sput = if u > 0.88 && r.next() < 0.25 { 0.4 } else { 1.0 };
        let k = k0 * sput * (0.82 + 0.18 * r.next());
        let bow = -(1.5 + 13.0 * u * u) * (0.8 + 0.4 * r.next()) * bow_k;
        let b = bowed(&r, xl, yl, xr, yr, bow, 0.18 + 0.12 * u, 0.12 + 0.25 * u);
        stroke(p, &b, k, &c, if t < 1.0 / FPS { 0.95 } else { 0.8 }, &StrokeOpts { hero: t < 1.0 / FPS, light: 0.7, ..StrokeOpts::default() });
        p.glow_line(xl, yl + bow * 0.5, xr, yr + bow * 0.5, 12.0, c[4], 0.22 * k * glow);
        for [x, y] in [[xl, yl], [xr, yr]] {
            p.circle(x, y, node + 0.6 * k, c[5], 1.0);
            p.px(x, y, WHITE);
            p.glow(x, y, 12.0, c[5], 0.55 * k * glow);
        }
        if t < 0.1 {
            p.glow(0.0, -11.0, 26.0, c[6], 0.45 * (1.0 - t / 0.1));
        }
    } else if a < 2.0 / FPS {
        // the snap
        let [xl, yl] = rod_at(-1.0, H + 1.5);
        let [xr, yr] = rod_at(1.0, H + 1.5);
        for [x0, y0, s] in [[xl, yl, 1.0], [xr, yr, -1.0]] {
            let x1 = x0 + s * r.range(5.0, 9.0);
            let y1 = y0 - r.range(2.0, 6.0);
            let b = zigzag(&r, x0, y0, x1, y1, 0.4, 0.3, 1.0, 0.0);
            crackle(p, &b, 0.7, &c, 0.4, 1.0);
        }
        p.glow(0.0, yl - 8.0, 30.0, c[4], 0.5);
    } else if t > P - 0.16 {
        // anticipation
        if r.next() < 0.7 {
            let y0 = -10.5 - r.range(0.0, 2.0);
            let y1 = -10.5 - r.range(0.0, 2.0);
            let b = zigzag(&r, -4.5, y0, 4.5, y1, 0.5, 0.0, 1.0, 0.0);
            let k = 0.4 + 0.3 * r.next();
            crackle(p, &b, k, &c, 0.35, 1.0);
        }
    }
    // ozone and smoke
    let np = o.num("puffs") as usize;
    for j in 0..np {
        let fj = j as f64;
        let born = ((fj + 1.0) / (np as f64 + 0.2)) * snap;
        let age = (((t - born) % P) + P) % P;
        let life = 1.0;
        if age >= life {
            continue;
        }
        let y0 = -9.0 - height(born, snap) - 6.0;
        puff(p, (if j % 2 != 0 { 3.0 } else { -3.0 }) + js::sin(age * 3.0 + fj) * 2.0, y0 - age * 20.0, 1.8 + fj * 0.3, age / life, mix(ash, c[5], 0.3));
    }
    // sparks
    let burst = |p: &mut Painter, t0: f64, n: usize, salt: f64, from: &dyn Fn(&Rng, usize) -> [f64; 6]| {
        let age = (((t - t0) % P) + P) % P;
        for j in 0..n {
            let q = rng!(seed, salt, j);
            let life = q.range(0.25, 0.6);
            if age >= life {
                continue;
            }
            let [x0, y0, a0, spread, sp0, sp1] = from(&q, j);
            let ang = a0 + q.range(-spread, spread);
            let sp = q.range(sp0, sp1);
            let [x, y, vx, vy] = flight(x0, y0, js::cos(ang) * sp, js::sin(ang) * sp, age, &FLOOR0);
            spark(p, x, y, vx, vy, 1.0 - age / life, &s_);
        }
    };
    burst(p, 0.0, o.num("base_sparks") as usize, 11.0, &|_, j| {
        let [x, y] = rod_at(if j % 2 != 0 { 1.0 } else { -1.0 }, 1.5);
        [x, y, -PI / 2.0 + if j % 2 != 0 { 0.6 } else { -0.6 }, 1.0, 60.0, 170.0]
    });
    burst(p, snap, o.num("top_sparks") as usize, 12.0, &|q, _| [rod_at(1.0, H)[0] * q.range(-0.8, 0.8), -9.0 - H - 6.0, -PI / 2.0, 1.3, 50.0, 160.0]);
    for (k, tt) in [(0.0, 0.45), (1.0, 0.8), (2.0, 1.15)] {
        burst(p, tt, 2, 20.0 + k, &|_, j| {
            let [x, y] = rod_at(if j % 2 != 0 { 1.0 } else { -1.0 }, height(tt, snap));
            [x, y, PI / 2.0, 0.5, 5.0, 30.0]
        });
    }
    if climbing || a < 0.25 {
        p.glow(0.0, -9.0 - h - 3.0, 26.0, c[4], if climbing { 0.25 } else { 0.4 * (1.0 - a / 0.25) });
    }
}
