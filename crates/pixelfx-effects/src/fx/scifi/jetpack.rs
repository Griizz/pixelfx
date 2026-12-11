// The exhaust (flame puffs cooling down the fire ramp into smoke, a warm light over the smoke) follows Sprite
// Fusion's open-source fire (https://www.spritefusion.com/pixel-art-vfx/fire), MIT License,
// Copyright (c) 2026 Hugo Duprez.
use super::lib_::{Ghosts, GhostsOpts, SPENT_LIFE, SPENT_LIFT, SPENT_SIZE, SPENT_SLOW};
use pixelfx::core::bounds::{box_reach, drift, ember, glow_radius, glow_reach, rect, smoke, spark, Fly};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 2.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Jetpack",
        desc: "Twin thrusters fire straight down: white-hot cores with shock diamonds inside ragged flames, puffs that cool into smoke billowing below, lit by the fire.",
        tags: &["scifi", "jetpack", "thrust", "rocket", "fire", "smoke", "flight", "loop"],
        canvas: reach!(extent),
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

// the box the exhaust's particles are kept in (a spark trails `TRAIL` behind its head), a flame puff's reach (size
// range, light radius per size and past it) and how it is shed (x spread, height as a share of the flame, vx, vy,
// life), the smoke puffs (x spread, drop past the flame, vx, vy, life, size), the sparks, the embers
const GHOST_BOX: [f64; 4] = [-46.0, -28.0, 46.0, 84.0];
const TRAIL: f64 = 9.5;
struct Shed {
    x: [f64; 2],
    y: [f64; 2],
    vx: [f64; 2],
    vy: [f64; 2],
    life: [f64; 2],
    size: [f64; 2],
}
const FLAME: Shed = Shed { x: [-1.5, 1.5], y: [0.55, 0.85], vx: [-10.0, 10.0], vy: [70.0, 130.0], life: [0.22, 0.4], size: [2.2, 3.4] };
const PUFF: (f64, [f64; 2], f64, [f64; 2], [f64; 2], [f64; 2]) = (3.0, [2.0, 8.0], 14.0, [40.0, 80.0], [1.1, 1.6], [3.0, 5.0]);
const SPARK: (f64, [f64; 2], [f64; 2], [f64; 2], [f64; 2]) = (1.0, [0.3, 0.7], [-40.0, 60.0], [80.0, 200.0], [0.2, 0.45]);
const EMBER: Shed = Shed { x: [-2.0, 2.0], y: [0.6, 1.0], vx: [10.0, 40.0], vy: [20.0, 60.0], life: [0.6, 1.1], size: [0.8, 1.6] };
// what a flame puff does (`Particles` FIRE): a rise of 95, a sway of 30, drag 5 and 3.2, a light of 2.4 size + 2
// at 0.18
const FIRE_RISE: f64 = 95.0;
const FIRE_SWAY: f64 = 30.0;
const FIRE_DRAG: [f64; 2] = [5.0, 3.2];
const FIRE_GLOW: [f64; 3] = [2.4, 2.0, 0.18];
// how long a flame is (share of the length: least, sway, jitter), how the exhaust shakes, a tank, the nozzle bell
// (mouth, per row), a diamond (radius, breath), the cone's box, what lights the plume (radius, strength) and the
// lights below it (drop past the flame, radius, strength; share of the flame, radius, strength)
const FLAME_LEN: [f64; 3] = [0.92, 0.08, 0.06];
const SHAKE: f64 = 0.6;
const NUDGE: f64 = 0.5;
const TANK: [f64; 3] = [5.0, -24.0, -3.0];
const BELL: [f64; 2] = [2.0, 0.7];
const DIAMOND: [f64; 3] = [2.2, 0.4, 0.75];
const PLUME_BOX: [f64; 2] = [7.0, 4.0];
const NOZZLE_GLOW: [f64; 2] = [9.0, 0.45];
const DIAMOND_GLOW: [f64; 2] = [6.0, 0.35];
const MID_GLOW: [f64; 3] = [0.45, 0.8, 0.35];
const SMOKE_GLOW: [f64; 4] = [14.0, 34.0, 0.16, 0.0];
const HEAT_GLOW: [f64; 3] = [0.4, 30.0, 0.18];

// the flames (as long as `FLAME_LEN` lets them be, shifted by the shake), the pack, the diamonds and the lights, and the
// exhaust the ghost box keeps in: flame puffs, which turn to smoke as they die, smoke, sparks and embers
fn extent(o: &Opts) -> Extent {
    let (len, gap, gw) = (o.num("length"), o.num("gap"), o.num("glow"));
    let dy = js::round(SHAKE);
    let side = gap + NUDGE;
    let lmax = len * (FLAME_LEN[0] + FLAME_LEN[1] + FLAME_LEN[2] / 2.0);
    let r = js::round(DIAMOND[0] + DIAMOND[1]);
    let mut e = box_reach(-side - PLUME_BOX[0], -dy, side + PLUME_BOX[0], dy + lmax + PLUME_BOX[1])
        .union(box_reach(-gap - TANK[0], TANK[1] - dy, gap + TANK[0], TANK[2] + dy))
        .union(rect([-gap - BELL[0] - BELL[1] * 3.0 - 1.0, gap + BELL[0] + BELL[1] * 3.0 + 1.0], [-3.0 - dy, 1.0 + dy]))
        .union(rect([-1.0, 1.0], [-20.0 - dy, -6.0 + dy]).grow(1.0))
        .union(glow_reach(0.0, len + SMOKE_GLOW[0], SMOKE_GLOW[1], SMOKE_GLOW[2] * gw))
        .union(glow_reach(0.0, len * HEAT_GLOW[0], HEAT_GLOW[1], HEAT_GLOW[2] * gw));
    if o.num("diamonds") > 0.0 {
        e = e.union(rect([-side - r, side + r], [-dy - r, dy + DIAMOND[2] * lmax + r]).grow(1.0 + glow_radius(DIAMOND_GLOW[0], DIAMOND_GLOW[1] * gw) + 0.5));
    }
    e = e.union(rect([-side, side], [2.0 - dy, 2.0 + dy]).grow(glow_radius(NOZZLE_GLOW[0], NOZZLE_GLOW[1] * gw) + 0.5));
    e = e.union(rect([-side, side], [-dy, dy + MID_GLOW[0] * lmax]).grow(glow_radius(MID_GLOW[1] * lmax, MID_GLOW[2] * gw) + 0.5));
    let ghost = Extent::new(-GHOST_BOX[0], -GHOST_BOX[1], GHOST_BOX[2], GHOST_BOX[3]).grow(TRAIL);
    let mut ex = Extent::ZERO;
    if o.num("flames") > 0.0 {
        let f = Fly::over([-gap + FLAME.x[0], gap + FLAME.x[1]], [len * FLAME.y[0], len * FLAME.y[1]], FLAME.vx, FLAME.vy, FLAME.life[1]);
        let fire = drift(&f, [-FIRE_SWAY, FIRE_SWAY], [-FIRE_RISE; 2], FIRE_DRAG[0], FIRE_DRAG[1]);
        // where a puff is when it dies, and the smoke it turns into, which starts at a share of that speed
        let sway = FIRE_SWAY / FIRE_DRAG[0];
        let slow = |v: f64, life: f64| (v + FIRE_RISE / FIRE_DRAG[1]) * js::exp(-FIRE_DRAG[1] * life) - FIRE_RISE / FIRE_DRAG[1];
        let (vx, vy) = (SPENT_SLOW * (FLAME.vx[1] + sway), [SPENT_SLOW * slow(FLAME.vy[0], FLAME.life[1]) - SPENT_LIFT, SPENT_SLOW * slow(FLAME.vy[1], FLAME.life[0]) - SPENT_LIFT]);
        let from = Fly::over([-fire.l, fire.r], [-fire.t, fire.b], [-vx, vx], vy, SPENT_LIFE[0][0] + SPENT_LIFE[0][1]);
        let glow = FLAME.size[1] * FIRE_GLOW[0] + FIRE_GLOW[1];
        ex = ex.union(fire.grow(glow_radius(glow, FIRE_GLOW[2]) + 0.5)).union(smoke(&from, FLAME.size[1] * SPENT_SIZE[0], true));
    }
    if o.num("smoke") > 0.0 {
        ex = ex.union(smoke(&Fly::over([-gap - PUFF.0, gap + PUFF.0], [len + PUFF.1[0], len + PUFF.1[1]], [-PUFF.2, PUFF.2], PUFF.3, PUFF.4[1]), PUFF.5[1], true));
    }
    if o.num("sparks") > 0.0 {
        ex = ex.union(spark(&Fly::over([-gap - SPARK.0, gap + SPARK.0], [len * SPARK.1[0], len * SPARK.1[1]], [-SPARK.2[1], SPARK.2[1]], SPARK.3, SPARK.4[1]), 1e9));
    }
    if o.num("embers") > 0.0 {
        ex = ex.union(ember(&Fly::over([-gap + EMBER.x[0], gap + EMBER.x[1]], [len * EMBER.y[0], len * EMBER.y[1]], [-EMBER.vx[1], EMBER.vx[1]], EMBER.vy, EMBER.life[1]), EMBER.size[1]));
    }
    e.union(ex.intersect(ghost))
}

const FR: f64 = 30.0;

// the exhaust's particles, born once a loop (JS caches them per seed, palette and length)
fn ghosts(o: &Opts, f: &[u32]) -> Ghosts {
    let rn = Rng::new(o.num("seed"));
    let l = o.num("length");
    let gap = o.num("gap");
    let (flames, smoke, sparks, embers) = (o.num("flames") as usize, o.num("smoke") as usize, o.num("sparks") as usize, o.num("embers") as usize);
    let mut g = Ghosts::new(D, GhostsOpts { sparks: Some(vec![WHITE, f[6], f[5], f[4]]), box_: Some(GHOST_BOX), ..Default::default() });
    for s in [-1.0, 1.0] {
        // flame shed off the tip, cooling down the ramp into smoke that's driven down, slows and billows
        for _ in 0..flames {
            let born = rn.range(0.0, D);
            let x = s * gap + rn.range(FLAME.x[0], FLAME.x[1]);
            let y = l * rn.range(FLAME.y[0], FLAME.y[1]);
            let vx = rn.range(FLAME.vx[0], FLAME.vx[1]);
            let vy = rn.range(FLAME.vy[0], FLAME.vy[1]);
            let life = rn.range(FLAME.life[0], FLAME.life[1]);
            let size = rn.range(FLAME.size[0], FLAME.size[1]);
            let flag = PF::SMOKES | if rn.chance(0.5) { PF::BIG } else { 0 };
            g.add(born, P::FIRE, x, y, vx, vy, life, 0, size, flag);
        }
        for _ in 0..smoke {
            let born = rn.range(0.0, D);
            let x = s * gap + rn.range(-PUFF.0, PUFF.0);
            let y = l + rn.range(PUFF.1[0], PUFF.1[1]);
            let vx = s * rn.range(0.0, PUFF.2);
            let vy = rn.range(PUFF.3[0], PUFF.3[1]);
            let life = rn.range(PUFF.4[0], PUFF.4[1]);
            let size = rn.range(PUFF.5[0], PUFF.5[1]);
            g.add(born, P::SMOKE, x, y, vx, vy, life, 0, size, PF::BIG);
        }
        // sparks spat out of the exhaust, embers drifting off it
        for _ in 0..sparks {
            let born = rn.range(0.0, D);
            let x = s * gap + rn.range(-SPARK.0, SPARK.0);
            let y = l * rn.range(SPARK.1[0], SPARK.1[1]);
            let vx = s * rn.range(SPARK.2[0], SPARK.2[1]);
            let vy = rn.range(SPARK.3[0], SPARK.3[1]);
            let life = rn.range(SPARK.4[0], SPARK.4[1]);
            g.add(born, P::SPARK, x, y, vx, vy, life, WHITE, 1.0, 0);
        }
        for _ in 0..embers {
            let born = rn.range(0.0, D);
            let x = s * gap + rn.range(EMBER.x[0], EMBER.x[1]);
            let y = l * rn.range(EMBER.y[0], EMBER.y[1]);
            let vx = s * rn.range(EMBER.vx[0], EMBER.vx[1]);
            let vy = rn.range(EMBER.vy[0], EMBER.vy[1]);
            let life = rn.range(EMBER.life[0], EMBER.life[1]);
            let size = rn.range(EMBER.size[0], EMBER.size[1]);
            g.add(born, P::EMBER, x, y, vx, vy, life, f[4], size, 0);
        }
    }
    g
}

// the pack: twin tanks with rounded caps, a spine between them, belled nozzles glowing hot inside
fn pack(p: &mut Painter, h: &[u32], f: &[u32], dy: f64, gap: f64) {
    for s in [-1.0, 1.0] {
        let cx = s * gap;
        p.shade(cx - TANK[0], TANK[1] + dy, cx + TANK[0], TANK[2] + dy, |x, y, out| {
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
            let w = BELL[0] + (y + 3.0) * BELL[1];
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
    let dy = js::round(js::sin(TAU * 12.0 * ph) * SHAKE);
    let mut gh = ghosts(o, &f);
    let g = gh.at(t);
    // smoke and spent flame behind, then the plumes
    g.draw(p, Some(Pass::Back));
    for s in [-1.0, 1.0] {
        let cx = s * gap + if rand!(s0, fr, s) < 0.15 { s * NUDGE } else { 0.0 };
        let l = length * (FLAME_LEN[0] + FLAME_LEN[1] * js::sin(TAU * 7.0 * ph + s) + FLAME_LEN[2] * (rand!(s0, fr, s, 1) - 0.5));
        // the flame: a cone of heat torn ragged by noise streaming down it, white at its heart, red at its edges
        p.shade(cx - PLUME_BOX[0], dy, cx + PLUME_BOX[0], dy + l + PLUME_BOX[1], |x, y, out| {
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
            let r = js::round(DIAMOND[0] - fi * 0.45 + DIAMOND[1] * js::sin(TAU * 8.0 * ph + fi * 2.0));
            if y > dy + l * DIAMOND[2] || r < 1.0 {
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
            p.glow(cx, y, DIAMOND_GLOW[0], f[6], DIAMOND_GLOW[1] * gw);
        }
        // light: hot at the nozzle, warm down the plume
        p.glow(cx, dy + 2.0, NOZZLE_GLOW[0], WHITE, NOZZLE_GLOW[1] * gw);
        p.glow(cx, dy + l * MID_GLOW[0], l * MID_GLOW[1], f[4], MID_GLOW[2] * gw);
    }
    pack(p, &h, &f, dy, gap);
    g.draw(p, Some(Pass::Front));
    // the fire lights the smoke below it, and its own surroundings
    p.glow(0.0, length + SMOKE_GLOW[0], SMOKE_GLOW[1], f[4], SMOKE_GLOW[2] * gw);
    p.glow(0.0, length * HEAT_GLOW[0], HEAT_GLOW[1], f[5], HEAT_GLOW[2] * gw);
}
