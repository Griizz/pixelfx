// The exhaust (flame puffs cooling down the fire ramp into smoke, a warm light over the smoke) follows Sprite
// Fusion's open-source fire (https://www.spritefusion.com/pixel-art-vfx/fire), MIT License,
// Copyright (c) 2026 Hugo Duprez.
use super::lib_::{Ghosts, GhostsOpts};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 2.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Jetpack",
        desc: "Twin thrusters fire straight down: white-hot cores with shock diamonds inside ragged flames, puffs that cool into smoke billowing below, lit by the fire.",
        tags: &["scifi", "jetpack", "thrust", "rocket", "fire", "smoke", "flight", "loop"],
        size: [96.0, 116.0],
        origin: [48.0, 30.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "dark",
        options: r##"{
            "palette": ["#2a0e12", "#5c1818", "#a02818", "#e0501a", "#ff8a2a", "#ffc23d", "#fff3a6", "#ffffff"],
            "metal": ["#0e0d14", "#1e1c27", "#312e3e", "#4b4759", "#6f6a82", "#9d98b0"],
            "length": 26,
            "gap": 8,
            "diamonds": 3,
            "flames": 26,
            "smoke": 10,
            "sparks": 10,
            "embers": 5,
            "glow": 1,
            "seed": 30
        }"##,
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        steps: &[("glow", Step::Num(0.05))],
        controls: &[
            Control { key: "length", label: "Flame length", group: "Thrusters", help: "How far the flames reach below the nozzles.", kind: ControlKind::Num { min: 14.0, max: 40.0, step: 1.0 } },
            Control { key: "gap", label: "Thruster spacing", group: "Thrusters", help: "Distance from the middle to each nozzle.", kind: ControlKind::Num { min: 6.0, max: 14.0, step: 1.0 } },
            Control { key: "diamonds", label: "Shock diamonds", group: "Thrusters", help: "Bright knots strung down each flame's core.", kind: ControlKind::Count { min: 0, max: 5 } },
            Control { key: "flames", label: "Flame puffs", group: "Exhaust", help: "Flame puffs shed off each flame tip.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "smoke", label: "Smoke puffs", group: "Exhaust", help: "Smoke billowing below each thruster.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "sparks", label: "Sparks", group: "Exhaust", help: "Sparks spat out of each exhaust.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "embers", label: "Embers", group: "Exhaust", help: "Embers drifting off each exhaust.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "glow", label: "Glow", group: "Light", help: "Strength of the fire's light.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control { key: "palette", label: "Fire colours", group: "Colour", help: "Ramp of the flame, dark to white-hot.", kind: ControlKind::Palette },
            Control { key: "metal", label: "Pack steel", group: "Colour", help: "Ramp of the pack's steel.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const FR: f64 = 30.0;

// the exhaust's particles, born once a loop (JS caches them per seed, palette and length)
fn ghosts(o: &Opts, f: &[u32]) -> Ghosts {
    let rn = Rng::new(o.num("seed"));
    let l = o.num("length");
    let gap = o.num("gap");
    let (flames, smoke, sparks, embers) = (o.num("flames") as usize, o.num("smoke") as usize, o.num("sparks") as usize, o.num("embers") as usize);
    let mut g = Ghosts::new(D, GhostsOpts { sparks: Some(vec![WHITE, f[6], f[5], f[4]]), box_: Some([-46.0, -28.0, 46.0, 84.0]), ..Default::default() });
    for s in [-1.0, 1.0] {
        // flame shed off the tip, cooling down the ramp into smoke that's driven down, slows and billows
        for _ in 0..flames {
            let born = rn.range(0.0, D);
            let x = s * gap + rn.range(-1.5, 1.5);
            let y = l * rn.range(0.55, 0.85);
            let vx = rn.range(-10.0, 10.0);
            let vy = rn.range(70.0, 130.0);
            let life = rn.range(0.22, 0.4);
            let size = rn.range(2.2, 3.4);
            let flag = PF::SMOKES | if rn.chance(0.5) { PF::BIG } else { 0 };
            g.add(born, P::FIRE, x, y, vx, vy, life, 0, size, flag);
        }
        for _ in 0..smoke {
            let born = rn.range(0.0, D);
            let x = s * gap + rn.range(-3.0, 3.0);
            let y = l + rn.range(2.0, 8.0);
            let vx = s * rn.range(0.0, 14.0);
            let vy = rn.range(40.0, 80.0);
            let life = rn.range(1.1, 1.6);
            let size = rn.range(3.0, 5.0);
            g.add(born, P::SMOKE, x, y, vx, vy, life, 0, size, PF::BIG);
        }
        // sparks spat out of the exhaust, embers drifting off it
        for _ in 0..sparks {
            let born = rn.range(0.0, D);
            let x = s * gap + rn.range(-1.0, 1.0);
            let y = l * rn.range(0.3, 0.7);
            let vx = s * rn.range(-40.0, 60.0);
            let vy = rn.range(80.0, 200.0);
            let life = rn.range(0.2, 0.45);
            g.add(born, P::SPARK, x, y, vx, vy, life, WHITE, 1.0, 0);
        }
        for _ in 0..embers {
            let born = rn.range(0.0, D);
            let x = s * gap + rn.range(-2.0, 2.0);
            let y = l * rn.range(0.6, 1.0);
            let vx = s * rn.range(10.0, 40.0);
            let vy = rn.range(20.0, 60.0);
            let life = rn.range(0.6, 1.1);
            let size = rn.range(0.8, 1.6);
            g.add(born, P::EMBER, x, y, vx, vy, life, f[4], size, 0);
        }
    }
    g
}

// the pack: twin tanks with rounded caps, a spine between them, belled nozzles glowing hot inside
fn pack(p: &mut Painter, h: &[u32], f: &[u32], dy: f64, gap: f64) {
    for s in [-1.0, 1.0] {
        let cx = s * gap;
        p.shade(cx - 5.0, -24.0 + dy, cx + 5.0, -3.0 + dy, |x, y, out| {
            let u = (x - cx) / 4.5;
            let top = -19.0 + dy;
            let v = if y < top { (y - top) / 4.5 } else { 0.0 };
            if u * u + v * v > 1.0 {
                return 0;
            }
            let l = -u * 0.8 - v * 0.6;
            out.c = if u * u + v * v > 0.78 {
                h[0]
            } else if (y - (-12.0 + dy)).abs() < 0.6 {
                h[1]
            } else if l > 0.55 {
                h[5]
            } else if l > 0.15 {
                h[4]
            } else if l > -0.35 {
                h[3]
            } else {
                h[2]
            };
            0
        });
        // the nozzle bell, wider at its mouth, its inside lit by the flame
        let mut y = -3.0;
        while y <= 0.0 {
            let w = 2.0 + (y + 3.0) * 0.7;
            let mut x = (cx - w).floor();
            while x <= (cx + w).ceil() {
                let inner = (x + 0.5 - cx).abs() < w - 1.2 && y >= -1.0;
                p.px(
                    x,
                    y + dy,
                    if inner {
                        if y == 0.0 { f[6] } else { f[4] }
                    } else if (x + 0.5 - cx).abs() > w - 0.6 {
                        h[0]
                    } else if x < cx {
                        h[3]
                    } else {
                        h[1]
                    },
                );
                x += 1.0;
            }
            y += 1.0;
        }
    }
    let mut y = -20.0;
    while y <= -6.0 {
        p.px(-1.0, y + dy, h[1]);
        p.px(0.0, y + dy, h[2]);
        p.px(1.0, y + dy, h[0]);
        y += 1.0;
    }
    // a status light on the spine
    p.px(0.0, -16.0 + dy, f[5]);
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let f = fit(&o.ramp("palette"), 8);
    let h = fit(&o.ramp("metal"), 6);
    let ph = t / D;
    let fr = (t * FR).floor() % js::round(D * FR);
    let s0 = o.num("seed");
    let length = o.num("length");
    let (gap, gw) = (o.num("gap"), o.num("glow"));
    let dy = js::round(js::sin(TAU * 12.0 * ph) * 0.6);
    let mut gh = ghosts(o, &f);
    let g = gh.at(t);
    // smoke and spent flame behind, then the plumes
    g.draw(p, Some(Pass::Back));
    for s in [-1.0, 1.0] {
        let cx = s * gap + if rand!(s0, fr, s) < 0.15 { s * 0.5 } else { 0.0 };
        let l = length * (0.92 + 0.08 * js::sin(TAU * 7.0 * ph + s) + 0.06 * (rand!(s0, fr, s, 1) - 0.5));
        // the flame: a cone of heat torn ragged by noise streaming down it, white at its heart, red at its edges
        p.shade(cx - 7.0, dy, cx + 7.0, dy + l + 4.0, |x, y, out| {
            let v = (y - dy) / l;
            let w = lerp(3.4, 0.6, v) + 1.4 * js::sin(v * PI) * (if v < 1.0 { 1.0 } else { 0.0 });
            let n = tile_fbm((x - cx) / 3.0 + s * 5.0, (y - dy) / 4.0 - ph * 20.0, 0.0, 10.0, s0 + if s > 0.0 { 9.0 } else { 0.0 }, 2.0);
            let q = (x - cx).abs() / w + n * 0.45;
            if v > 1.15 || q > 1.2 {
                return 0;
            }
            let heat = (1.0 - v) * 1.15 - q * 0.9 + n * 0.25;
            // a dark red rim round the flame, so it reads as a shape and not a smear
            if q > 0.95 {
                out.c = if heat > 0.2 { f[3] } else { f[2] };
                if heat < -0.3 {
                    out.a = 0.5;
                }
                return 0;
            }
            out.c = if heat > 0.82 {
                WHITE
            } else if heat > 0.62 {
                f[6]
            } else if heat > 0.42 {
                f[5]
            } else if heat > 0.22 {
                f[4]
            } else if heat > 0.02 {
                f[3]
            } else {
                f[2]
            };
            0
        });
        // shock diamonds: bright knots strung down the core, breathing
        for i in 0..o.num("diamonds") as usize {
            let fi = i as f64;
            let y = js::round(dy + 5.0 + fi * 6.5 + js::sin(TAU * 4.0 * ph + fi) * 0.5);
            let r = js::round(2.2 - fi * 0.45 + 0.4 * js::sin(TAU * 8.0 * ph + fi * 2.0));
            if y > dy + l * 0.75 || r < 1.0 {
                break;
            }
            let mut yy = -r;
            while yy <= r {
                let mut xx = -r;
                while xx <= r {
                    let d = xx.abs() + yy.abs();
                    if d <= r {
                        p.px(cx + xx, y + yy, if d < r { WHITE } else if i == 0 { f[6] } else { f[5] });
                    }
                    xx += 1.0;
                }
                yy += 1.0;
            }
            p.glow(cx, y, 6.0, f[6], 0.35 * gw);
        }
        // light: hot at the nozzle, warm down the plume
        p.glow(cx, dy + 2.0, 9.0, WHITE, 0.45 * gw);
        p.glow(cx, dy + l * 0.45, l * 0.8, f[4], 0.35 * gw);
    }
    pack(p, &h, &f, dy, gap);
    g.draw(p, Some(Pass::Front));
    // the fire lights the smoke below it, and its own surroundings
    p.glow(0.0, length + 14.0, 34.0, f[4], 0.16 * gw);
    p.glow(0.0, length * 0.4, 30.0, f[5], 0.18 * gw);
}
