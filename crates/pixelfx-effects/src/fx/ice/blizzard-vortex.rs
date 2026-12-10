// Particles and bands that pass behind and in front of a centre (dim far half drawn back, bright near half
// drawn front) follow the recipe in Sprite Fusion's open-source black hole
// (https://www.spritefusion.com/pixel-art-vfx/black-hole), MIT License, Copyright (c) 2026 Hugo Duprez.

use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 2.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Blizzard vortex",
        desc: "A swirling snow tornado: wind bands spin up a leaning funnel, flakes and ice crystals orbit in front and behind, snow boils at its foot and cold light fills its throat.",
        tags: &["ice", "snow", "blizzard", "tornado", "vortex", "wind", "loop"],
        size: [128.0, 116.0],
        origin: [64.0, 102.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#151a3d", "#212f6b", "#2c58aa", "#3a8bd8", "#62c8f4", "#a6ecff", "#dcfbff", "#ffffff"], "height": 80, "width": 28, "tilt": 0.24, "streaks": 58, "flakes": 76, "foot": 12, "puffs": 10, "seed": 17 }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        controls: &[
            Control { key: "height", label: "Funnel height", group: "Funnel", help: "How tall the snow tornado stands.", kind: ControlKind::Num { min: 40.0, max: 84.0, step: 1.0 } },
            Control { key: "width", label: "Funnel width", group: "Funnel", help: "How wide the funnel opens at the top.", kind: ControlKind::Num { min: 14.0, max: 30.0, step: 1.0 } },
            Control { key: "tilt", label: "Viewing angle", group: "Funnel", help: "How much of the orbits is seen from above.", kind: ControlKind::Num { min: 0.1, max: 0.4, step: 0.01 } },
            Control { key: "streaks", label: "Wind streaks", group: "Wind", help: "Streaks of wind spinning round the funnel.", kind: ControlKind::Count { min: 0, max: 120 } },
            Control { key: "flakes", label: "Flakes and crystals", group: "Wind", help: "Flakes and ice crystals orbiting the funnel.", kind: ControlKind::Count { min: 0, max: 150 } },
            Control { key: "foot", label: "Foot snow", group: "Snow", help: "Puffs of snow boiling at the foot.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "puffs", label: "Top puffs", group: "Snow", help: "Puffs of snow thrown off the top.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

fn radius(h: f64, hh: f64, wd: f64) -> f64 {
    4.0 + wd * js::pow(clamp01(h / hh), 1.35)
}
fn axis(h: f64, hh: f64, ph: f64) -> f64 {
    (5.0 * js::sin(TAU * ph + h * 0.05) + 1.5 * js::sin(TAU * ph * 2.0 - h * 0.11)) * (h / hh) - 2.0 * (h / hh)
}

fn streaks(p: &mut Painter, c: &[u32], t: f64, o: &Opts, front: bool) {
    let hh = o.num("height");
    let (wd, tilt) = (o.num("width"), o.num("tilt"));
    let ph = t / D;
    cycle(t, D, o.num("streaks") as usize, o.num("seed") + 9.0, |g: &Rng| g.range(0.5, 0.9), |age, life, r, _| {
        let h0 = r.range(2.0, hh);
        let w = r.range(8.0, 12.0) * (1.45 - h0 / hh);
        let th = r.range(0.0, TAU) + age * w;
        let k = age / life;
        let fade = js::min(1.0, age / 0.08) * (if k > 0.7 { (1.0 - k) / 0.3 } else { 1.0 });
        let l = r.range(0.7, 1.5);
        let m = (l / 0.07).ceil();
        let mut j = 0.0;
        while j <= m {
            let a = th - j * 0.07;
            let s = js::sin(a);
            if (s >= 0.0) != front {
                j += 1.0;
                continue;
            }
            let h = js::min(hh + 4.0, h0 + age * 16.0 - j * 0.25);
            let rr = radius(js::min(h, hh), hh, wd) * (1.0 + js::min(0.3, js::max(0.0, h - hh * 0.84) * 0.03));
            let u = j / m;
            let x = axis(js::min(h, hh), hh, ph) + js::cos(a) * rr;
            let y = -h + s * rr * tilt;
            let col = if front {
                if u < 0.15 { WHITE } else if u < 0.5 { c[6] } else { c[5] }
            } else if u < 0.3 {
                c[5]
            } else if u < 0.6 {
                c[4]
            } else {
                c[3]
            };
            p.dot(x, y, col, fade * (if u < 0.6 { 1.0 } else { 1.5 - u * 1.2 }) * (if front { 1.0 } else { 0.85 }));
            j += 1.0;
        }
    });
}

fn body(p: &mut Painter, c: &[u32], ph: f64, hh: f64, wd: f64) {
    p.each(-44.0, -hh - 6.0, 44.0, 2.0, |p, x, y, sx, sy| {
        let h = -y;
        if h < 0.0 || h > hh + 4.0 {
            return;
        }
        let rr = radius(h, hh, wd);
        let dx = x - axis(h, hh, ph);
        let u = dx / rr;
        if u * u >= 1.0 {
            return;
        }
        let k = h / hh;
        let rim = js::pow(u.abs(), 3.0);
        let swirl = js::sin(js::asin(u) * 3.0 - TAU * ph * 2.0 + h * 0.2) * 0.5 + 0.5;
        let a = (0.07 + 0.24 * rim + 0.12 * swirl) * clamp01((1.0 - u.abs()) / 0.18) * (if k > 0.7 { js::max(0.0, (1.0 - k) / 0.3) } else { 1.0 }) * (if h < 4.0 { h / 4.0 } else { 1.0 });
        if a < 0.03 {
            return;
        }
        p.blend_px(sx, sy, if rim > 0.5 { c[6] } else if swirl > 0.6 { c[5] } else { c[4] }, a);
        if rim > 0.3 || swirl > 0.75 {
            p.add(sx, sy, c[5], 0.16 * js::max(rim, swirl - 0.5) * (1.0 - k * 0.5));
        }
    });
}

fn orbiters(p: &mut Painter, c: &[u32], t: f64, o: &Opts, front: bool) {
    let hh = o.num("height");
    let (wd, tilt) = (o.num("width"), o.num("tilt"));
    let ph = t / D;
    cycle(t, D, o.num("flakes") as usize, o.num("seed"), |g: &Rng| g.range(0.9, 1.6), |age, life, r, i| {
        let h0 = r.range(0.0, hh * 0.6);
        let h = h0 + age * r.range(14.0, 30.0);
        let k = age / life;
        if h > hh + 8.0 {
            return;
        }
        let w = r.range(7.0, 11.0) * (1.5 - h / hh);
        let th = r.range(0.0, TAU) + age * w;
        let out = 1.0 + r.range(0.05, 0.3) + js::min(0.35, js::max(0.0, h - hh * 0.82) * 0.04);
        let rr = radius(js::min(h, hh), hh, wd) * out;
        let s = js::sin(th);
        if (s >= 0.0) != front {
            return;
        }
        let x = axis(js::min(h, hh), hh, ph) + js::cos(th) * rr;
        let y = -h + s * rr * tilt;
        let big = i % 5 == 0;
        let fade = js::min(1.0, age / 0.1) * (if k > 0.8 { (1.0 - k) / 0.2 } else { 1.0 });
        if fade <= 0.0 {
            return;
        }
        let th2 = th - 0.25;
        let x2 = axis(js::min(h, hh), hh, ph) + js::cos(th2) * rr;
        let y2 = -h + 2.0 + js::sin(th2) * rr * tilt;
        if front {
            p.line(x2, y2, x, y, |u: f64| if u > 0.6 { c[6] } else { c[4] }, |u: f64| u * fade);
            // Kept as written: `r.chance` advances the shared RNG only when `!big`.
            #[allow(clippy::if_same_then_else)]
            let col = if big { WHITE } else if r.chance(0.5) { WHITE } else { c[6] };
            p.dot(x, y, col, fade);
            if big {
                for [dx, dy] in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]] {
                    p.dot(x + dx, y + dy, c[6], fade);
                }
                p.glow(x, y, 5.0, c[5], 0.35 * fade);
            }
        } else {
            p.line(x2, y2, x, y, c[3], |u: f64| u * fade * 0.8);
            p.dot(x, y, if big { c[5] } else { c[4] }, fade);
        }
    });
}

fn foot(p: &mut Painter, c: &[u32], t: f64, o: &Opts, front: bool) {
    let ph = t / D;
    cycle(t, D, o.num("foot") as usize, o.num("seed") + 5.0, |g: &Rng| g.range(0.8, 1.2), |age, life, r, _| {
        let th = r.range(0.0, TAU) + age * r.range(4.0, 6.0);
        let rr = 9.0 + age * r.range(8.0, 16.0);
        let s = js::sin(th);
        let k = age / life;
        if (s >= 0.0) != front {
            return;
        }
        let x = axis(0.0, 1.0, ph) + js::cos(th) * rr;
        let y = -2.0 - age * r.range(4.0, 10.0) + s * rr * 0.2;
        let rad = 2.0 + 4.0 * k;
        let a = 0.5 * js::pow(1.0 - k, 1.2) * js::min(1.0, age / 0.1);
        p.disc(x, y, rad, if front { c[6] } else { c[5] }, |d: f64, _: f64| a * (1.0 - d * d));
        p.disc(x - rad * 0.25, y - rad * 0.3, rad * 0.5, WHITE, |d: f64, _: f64| a * 0.5 * (1.0 - d * d) * (1.0 - k));
    });
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    p.on(Layer::Back);
    for x in -30..=30 {
        let x = x as f64;
        let d = x.abs() / 30.0;
        let hgt = js::round((1.0 - d * d) * (1.5 + rand!(x, 3) * 1.5));
        let mut j = 0.0;
        while j < hgt {
            p.px(x, -j, if j == hgt - 1.0 { WHITE } else { c[5] });
            j += 1.0;
        }
        p.dot(x, 0.0, c[6], 1.0 - d * 0.5);
        p.dot(x, 1.0, c[4], 0.8 - d * 0.6);
    }
    p.glow(0.0, -2.0, 40.0, c[4], 0.22);
    p.on(Layer::Base);
    foot(p, &c, t, o, false);
    streaks(p, &c, t, o, false);
    orbiters(p, &c, t, o, false);
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let hh = o.num("height");
    let (wd, tilt) = (o.num("width"), o.num("tilt"));
    let ph = t / D;
    p.on(Layer::Base);
    body(p, &c, ph, hh, wd);
    p.glow(axis(hh * 0.45, hh, ph), -hh * 0.45, 40.0, c[4], 0.3);
    p.glow(axis(hh * 0.15, hh, ph), -hh * 0.15, 18.0, c[5], 0.4 + 0.1 * js::sin(TAU * ph * 4.0));
    p.glow(axis(hh * 0.05, hh, ph), -3.0, 10.0, WHITE, 0.3);
    streaks(p, &c, t, o, true);
    orbiters(p, &c, t, o, true);
    p.on(Layer::Front);
    foot(p, &c, t, o, true);
    cycle(t, D, o.num("puffs") as usize, o.num("seed") + 3.0, |g: &Rng| g.range(0.9, 1.3), |age, life, r, _| {
        let th = r.range(0.0, TAU);
        let rr = radius(hh, hh, wd) * (0.6 + age * 0.9);
        let k = age / life;
        let rad = 3.0 + 6.0 * k;
        let rc = js::min(rr, 36.0);
        let x = axis(hh, hh, ph) + js::cos(th) * rc;
        let y = -hh - 2.0 - age * 4.0 + js::sin(th) * rc * tilt;
        let a = 0.24 * (1.0 - k) * js::min(1.0, age / 0.15);
        p.disc(x, y, rad * 0.8, c[6], |d: f64, _: f64| a * (1.0 - d * d));
        p.glow(x, y, rad * 1.5, c[4], 0.08 * (1.0 - k));
    });
}
