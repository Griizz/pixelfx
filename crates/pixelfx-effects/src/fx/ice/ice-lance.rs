// The projectile recipe (a hot head, a trail that thins behind it, motes shed along the way, light riding the
// head) is adapted from Sprite Fusion's open-source energy bolt (https://www.spritefusion.com/pixel-art-vfx/energy),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{blade, BladeOpts};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 0.8;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Ice lance",
        desc: "A faceted ice spear flying right: a light pulse runs through its core, rings of cold air shear off the tip, frost peels off into a wake and crystals shed behind it.",
        tags: &["ice", "lance", "spear", "projectile", "directional", "magic", "loop"],
        size: [176.0, 64.0],
        origin: [146.0, 32.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "dark",
        options: r##"{ "palette": ["#151a3d", "#212f6b", "#2c58aa", "#3a8bd8", "#62c8f4", "#a6ecff", "#dcfbff", "#ffffff"], "length": 40, "wake_width": 4.5, "puffs": 14, "flecks": 9, "streaks": 12, "rings": 3, "pulses": 2, "seed": 13 }"##,
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        controls: &[
            Control { key: "length", label: "Lance length", group: "Lance", help: "Length of the ice spear.", kind: ControlKind::Num { min: 20.0, max: 46.0, step: 1.0 } },
            Control { key: "pulses", label: "Light pulses", group: "Lance", help: "Pulses of light running through the core each loop.", kind: ControlKind::Count { min: 1, max: 4 } },
            Control { key: "wake_width", label: "Wake width", group: "Wake", help: "How wide the frosty wake behind the lance is.", kind: ControlKind::Num { min: 2.0, max: 8.0, step: 0.25 } },
            Control { key: "puffs", label: "Frost puffs", group: "Wake", help: "Frost peeling off into the wake.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "streaks", label: "Air streaks", group: "Wake", help: "Streaks of cold air rushing past.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "rings", label: "Cold rings", group: "Wake", help: "Rings of cold air shearing off the tip.", kind: ControlKind::Count { min: 0, max: 5 } },
            Control { key: "flecks", label: "Crystal flecks", group: "Wake", help: "Crystals shed behind the lance.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

fn spear(p: &mut Painter, c: &[u32], l: f64, pulse: f64, glint: f64) {
    const T: f64 = 16.0;
    const H: f64 = 3.5;
    let half = |x: f64| if x > -T { H * (-x / T) + 0.3 } else if x < -l + 3.0 { H * (0.7 + 0.3 * ((x + l) / 3.0)) } else { H };
    p.shade(-l - 1.0, -H - 2.0, 1.0, H + 2.0, |x, y, o| {
        if x > 0.0 || x < -l {
            return 0;
        }
        let h = half(x);
        if y.abs() > h + 0.5 {
            if y.abs() < h + 1.5 {
                o.c = c[1];
            }
            return 0;
        }
        let v = y / js::max(0.5, h);
        if x > -1.5 {
            return WHITE;
        }
        if v > -0.3 && v < 0.35 && (x - pulse).abs() < 2.5 {
            return WHITE;
        }
        if v < -0.3 && (x - glint).abs() < 1.0 {
            return WHITE;
        }
        o.c = if v < -0.72 {
            WHITE
        } else if v < -0.36 {
            c[6]
        } else if v < -0.18 {
            c[7]
        } else if v < 0.38 {
            c[4]
        } else if v < 0.78 {
            c[2]
        } else {
            c[1]
        };
        0
    });
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let s = o.num("seed");
    let l = o.num("length");
    let wake = o.num("wake_width");
    let ph = t / D;
    p.on(Layer::Front);
    p.each(-l - 100.0, -12.0, -l + 4.0, 12.0, |p, x, y, sx, sy| {
        let u = (-l + 4.0 - x) / 104.0;
        let w = wake * js::pow(1.0 - u, 0.7) + 0.5 + 1.5 * js::sin(u * 9.0 - ph * TAU * 2.0) * u;
        let v = y.abs() / w;
        if v >= 1.0 {
            return;
        }
        let a = (1.0 - v * v) * js::pow(1.0 - u, 1.4);
        if a < 0.04 {
            return;
        }
        p.blend_px(sx, sy, if v < 0.25 && u < 0.4 { c[6] } else if v < 0.6 { c[5] } else { c[4] }, a * 0.7);
        if a > 0.3 {
            p.add(sx, sy, c[5], 0.12 * a);
        }
    });
    p.glow_line(-l - 60.0, 0.0, 0.0, 0.0, 14.0, c[4], 0.22);
    cycle(t, D, o.num("puffs") as usize, s, |g: &Rng| g.range(0.35, 0.55), |age, life, r, _| {
        let x0 = r.range(-l + 2.0, -8.0);
        let y0 = r.range(-2.5, 2.5);
        let vx = -r.range(150.0, 230.0);
        let vy = r.sign() * r.range(8.0, 30.0);
        let [x, y] = fly(x0, y0, vx, vy, age, 0.0, 2.2);
        let k = age / life;
        let rad = 1.2 + 5.5 * k;
        let a = 0.5 * js::pow(1.0 - k, 1.3);
        p.disc(x, y, rad, if k < 0.3 { c[6] } else { c[5] }, |d: f64, _: f64| a * (1.0 - d * d));
        p.glow(x, y, rad * 1.6, c[4], 0.1 * (1.0 - k));
    });
    p.on(Layer::Base);
    cycle(t, D, o.num("flecks") as usize, s + 1.0, |g: &Rng| g.range(0.4, 0.6), |age, life, r, _| {
        let x0 = r.range(-l, -6.0);
        let y0 = r.range(-3.0, 3.0);
        let vx = -r.range(170.0, 260.0);
        let vy = r.range(-35.0, 35.0);
        let [x, y] = fly(x0, y0, vx, vy, age, 60.0, 1.2);
        let k = age / life;
        let a = r.range(0.0, TAU) + age * r.range(10.0, 18.0) * r.sign();
        let ll = r.range(1.2, 2.2);
        let ca = js::cos(a);
        let sa = js::sin(a);
        if k > 0.85 && (age * 30.0) % 2.0 < 1.0 {
            return;
        }
        p.line(x - ca * ll, y - sa * ll, x + ca * ll, y + sa * ll, c[5], 1.0);
        p.px(x + ca * ll, y + sa * ll, WHITE);
        if js::cos(a * 2.0) > 0.9 {
            for [dx, dy] in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]] {
                p.px(x + dx, y + dy, c[6]);
            }
            p.glow(x, y, 6.0, c[5], 0.45);
        }
    });
    cycle(t, D, o.num("streaks") as usize, s + 2.0, |g: &Rng| g.range(0.16, 0.26), |age, life, r, _| {
        let y = r.sign() * r.range(4.0, 13.0);
        let x = r.range(-20.0, 0.0) - age * r.range(280.0, 380.0);
        let ll = r.range(6.0, 16.0);
        let k = age / life;
        p.line(x, y, x + ll, y, |u: f64| if u > 0.7 { c[6] } else { c[4] }, |u: f64| u * (1.0 - k) * 1.4);
    });
    let nr = o.num("rings") as usize;
    for i in 0..nr {
        let q = (ph * 3.0 + i as f64 / nr as f64) % 1.0;
        let x = -4.0 - q * (l + 20.0);
        let ry = 4.5 + q * 8.0;
        let rx = 1.2 + q * 2.6;
        if q > 0.8 {
            continue;
        }
        for k in 0..40 {
            let an = (k as f64 / 40.0) * TAU;
            let px = x + js::cos(an) * rx;
            let py = js::sin(an) * ry;
            if py.abs() < 4.6 && px > -l - 2.0 {
                continue;
            }
            p.px(px, py, if js::cos(an) > 0.0 { if q < 0.35 { WHITE } else { c[6] } } else if q < 0.4 { c[5] } else { c[4] });
        }
        p.glow_ring(x, 0.0, ry * 0.75, 3.0, c[5], 0.14 * (1.0 - q));
    }
    for [dy, ll, w] in [[-1.0, 10.0, 4.0], [1.0, 9.0, 4.0], [-0.2, 6.0, 3.0]] {
        blade(p, -l + 3.0, dy * 1.5, -l + 3.0 - ll, dy * (2.0 + ll * 0.5), w, &c, &BladeOpts::default());
    }
    let pulse = -l + ((ph * o.num("pulses")) % 1.0) * (l + 6.0);
    let glint = -((ph * 2.0 + 0.5) % 1.0) * l * 1.2;
    spear(p, &c, l, pulse, glint);
    p.glow_line(-l, 0.0, 0.0, 0.0, 10.0, c[4], 0.1);
    p.glow(pulse, 0.0, 8.0, c[6], 0.3);
    p.glow(0.0, 0.0, 8.0, WHITE, 0.4);
    p.glow(-l * 0.4, 0.0, 30.0, c[3], 0.16);
}
