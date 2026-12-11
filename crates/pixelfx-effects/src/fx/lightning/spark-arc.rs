//! The arc's re-struck bowed shape, its halo-body-core inking, its flicker and the nodes where it roots follow
//! Sprite Fusion's open-source lightning (https://www.spritefusion.com/pixel-art-vfx/lightning),
//! MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bowed, bowed_reach, crackle, crackle_margin, flight, flight_reach, glow_reach, heat, puff, puff_margin, spark, stroke, stroke_margin, zigzag, zigzag_reach, StrokeOpts, FLOOR0, SPARK_TRAIL};
use pixelfx::core::bounds::{reach, Fly};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Spark arc",
        desc: "A climbing arc between two rods: it strikes white at their narrow foot, climbs on rising heat as it stretches and bows, sputters and snaps at the top, then strikes again.",
        tags: &["lightning", "electric", "arc", "jacobs-ladder", "machine", "prop", "loop"],
        geometry,
        duration: 2.0,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        // palette: VOLT, sparks: PLASMA
        options: r##"{ "palette": ["#120a33", "#2a1b78", "#4630c0", "#5a62f0", "#58a6ff", "#9ed8ff", "#e4f6ff", "#ffffff"], "sparks": ["#ffffff", "#c8f8ff", "#7ff3ff", "#1ab8e6"], "climb": 1.42, "bow": 1, "glow": 1, "node": 1.8, "base_sparks": 12, "top_sparks": 14, "puffs": 3, "seed": 2 }"##,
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
// the rods: where they stand, how far they spread and how tall they are, the glow on a hot spot (radius, strength)
const FOOT_Y: f64 = -9.0;
const ROOT_X: f64 = 4.5;
const ROD_SPREAD: f64 = 19.5;
const ROD_H: f64 = 60.0;
const ROD_GLOW: [f64; 2] = [5.0, 0.25];
// the floor glow (y, radius, strength at the start and how much it falls over the climb, strength after)
const FLOOR_GLOW: [f64; 5] = [-14.0, 50.0, 0.2, 0.15, 0.06];
// the arc: its bow (start, growth with u², jitter low, jitter span), how it strays and forks (start, growth with u),
// the glow along it, on the roots and the root's growth
const BOW: [f64; 4] = [1.5, 13.0, 0.8, 0.4];
const ARC_JAG: [f64; 2] = [0.18, 0.12];
const ARC_FORKS: [f64; 2] = [0.12, 0.25];
const LINE_GLOW: [f64; 2] = [12.0, 0.22];
const NODE_GLOW: [f64; 2] = [12.0, 0.55];
const NODE_GROW: f64 = 0.6;
const START_GLOW: [f64; 3] = [-11.0, 26.0, 0.45];
// the snap: how far its crackles reach off the top of a rod (across, up), how they stray and fork, its glow (above the
// rod, radius, strength); the head glow (above the arc, radius, strength while climbing and on the snap)
const SNAP_DX: [f64; 2] = [5.0, 9.0];
const SNAP_DY: [f64; 2] = [2.0, 6.0];
const SNAP_JAG: f64 = 0.4;
const SNAP_FORKS: f64 = 0.3;
const SNAP_GLOW: [f64; 3] = [8.0, 30.0, 0.5];
const HEAD_GLOW: [f64; 4] = [3.0, 26.0, 0.25, 0.4];
// the strike before it climbs across the foot: where, how high it sits and wanders, how it strays
const ANT_X: f64 = 4.5;
const ANT_Y: f64 = -10.5;
const ANT_DY: f64 = 2.0;
const ANT_JAG: f64 = 0.5;
const ANT_GLOW: f64 = 0.35;
// the ozone puffs: side offset, sway, rise, size (start, per puff), how far above the rod they start
const PUFF_X: f64 = 3.0;
const PUFF_SWAY: f64 = 2.0;
const PUFF_RISE: f64 = 20.0;
const PUFF_SIZE: [f64; 2] = [1.8, 0.3];
const PUFF_LIFT: f64 = 6.0;
// sparks: life; at the foot (turn off up, spread, speed); at the top (side, above the rods, spread, speed); the drips
// (spread, speed)
const SP_LIFE: [f64; 2] = [0.25, 0.6];
const BASE_TURN: f64 = 0.6;
const BASE_SPREAD: f64 = 1.0;
const BASE_V: [f64; 2] = [60.0, 170.0];
const TOP_SIDE: f64 = 0.8;
const TOP_LIFT: f64 = 6.0;
const TOP_SPREAD: f64 = 1.3;
const TOP_V: [f64; 2] = [50.0, 160.0];
const DRIP_SPREAD: f64 = 0.5;
const DRIP_V: [f64; 2] = [5.0, 30.0];
// the rods: a V from the insulators up; where the arc roots at height h above the gap
fn rod_at(s: f64, h: f64) -> [f64; 2] {
    [s * (ROOT_X + (h / ROD_H) * ROD_SPREAD), FOOT_Y - h]
}
fn height(t: f64, snap: f64) -> f64 {
    1.5 + H * js::pow(clamp01(t / snap), 1.35)
}

// the stand and rods, the arc as it climbs (its bow grows) with its glows and roots, the snap and strike crackles, the
// puffs and sparks
fn geometry(o: &Opts) -> Geometry {
    let (bow_k, glow, node) = (o.num("bow"), o.num("glow"), o.num("node"));
    let [tx, ty] = rod_at(1.0, ROD_H);
    let mut e = Extent::new(tx + 3.0, 3.0 - ty, tx + 3.0, 1.0).union(glow_reach(tx, ty, ROD_GLOW[0], ROD_GLOW[1]));
    e = e.union(glow_reach(0.0, FLOOR_GLOW[0], FLOOR_GLOW[1], FLOOR_GLOW[2] + FLOOR_GLOW[3])).union(glow_reach(0.0, START_GLOW[0], START_GLOW[1], START_GLOW[2]));
    // the arc at heights along its climb (`height`), with the bow either way
    for i in 0..=8 {
        let u = i as f64 / 8.0;
        let h = 1.5 + H * js::pow(u, 1.35);
        let [xl, yl] = rod_at(-1.0, h);
        let [xr, yr] = rod_at(1.0, h);
        let bow = (BOW[0] + BOW[1] * u * u) * (BOW[2] + BOW[3]) * bow_k;
        for b in [-bow, bow] {
            e = e.union(bowed_reach(xl, yl, xr, yr, b, ARC_JAG[0] + ARC_JAG[1] * u, true).grow(stroke_margin(0.95, 0.7, 0.0)));
            for x in [xl, xr] {
                e = e.union(glow_reach(x, yl + b * 0.5, LINE_GLOW[0], LINE_GLOW[1] * glow));
            }
        }
        for x in [xl, xr] {
            e = e.union(reach(x, yl, node + NODE_GROW + 1.0)).union(glow_reach(x, yl, NODE_GLOW[0], NODE_GLOW[1] * glow));
        }
    }
    // the snap at the top of each rod, and the glow over it
    let [sx, sy] = rod_at(1.0, H + 1.5);
    for s in [-1.0, 1.0] {
        for dx in SNAP_DX {
            for dy in SNAP_DY {
                e = e.union(zigzag_reach(s * sx, sy, s * sx - s * dx, sy - dy, SNAP_JAG, true, 0.0).grow(crackle_margin(0.4)));
            }
        }
    }
    e = e.union(glow_reach(0.0, sy - SNAP_GLOW[0], SNAP_GLOW[1], SNAP_GLOW[2])).union(glow_reach(0.0, FOOT_Y - (H + 1.5) - HEAD_GLOW[0], HEAD_GLOW[1], HEAD_GLOW[3]));
    e = e.union(zigzag_reach(-ANT_X, ANT_Y, ANT_X, ANT_Y - ANT_DY, ANT_JAG, false, 0.0).union(zigzag_reach(-ANT_X, ANT_Y - ANT_DY, ANT_X, ANT_Y, ANT_JAG, false, 0.0)).grow(crackle_margin(ANT_GLOW)));
    let np = o.num("puffs");
    if np >= 1.0 {
        let m = puff_margin(PUFF_SIZE[0] + (np - 1.0) * PUFF_SIZE[1]);
        let top = -(FOOT_Y - (H + 1.5) - PUFF_LIFT - PUFF_RISE);
        e = e.union(Extent::new(PUFF_X + PUFF_SWAY + m, top + m, PUFF_X + PUFF_SWAY + m, (m + FOOT_Y - 1.5 - PUFF_LIFT).max(0.0)));
    }
    if o.num("base_sparks") >= 1.0 {
        let foot = ROOT_X + 1.5 * ROD_SPREAD / ROD_H;
        let f = Fly::at(-foot, FOOT_Y - 1.5, SP_LIFE[1]).x(0.0, 2.0 * foot).polar([-PI / 2.0 - BASE_TURN - BASE_SPREAD, -PI / 2.0 + BASE_TURN + BASE_SPREAD], BASE_V);
        e = e.union(flight_reach(&f, &FLOOR0).grow(SPARK_TRAIL));
    }
    if o.num("top_sparks") >= 1.0 {
        let side = TOP_SIDE * tx;
        let f = Fly::at(-side, FOOT_Y - H - TOP_LIFT, SP_LIFE[1]).x(0.0, 2.0 * side).polar([-PI / 2.0 - TOP_SPREAD, -PI / 2.0 + TOP_SPREAD], TOP_V);
        e = e.union(flight_reach(&f, &FLOOR0).grow(SPARK_TRAIL));
    }
    // drips fall from anywhere on the rods
    let drip = Fly::at(-tx, ty, SP_LIFE[1]).x(0.0, 2.0 * tx).y(0.0, FOOT_Y - ty).polar([PI / 2.0 - DRIP_SPREAD, PI / 2.0 + DRIP_SPREAD], DRIP_V);
    e.union(flight_reach(&drip, &FLOOR0).grow(SPARK_TRAIL)).slack().geometry()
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
    p.glow(0.0, FLOOR_GLOW[0], FLOOR_GLOW[1], c[3], if climbing { FLOOR_GLOW[2] + FLOOR_GLOW[3] * (1.0 - u) } else { FLOOR_GLOW[4] });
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
                p.glow(x, y, ROD_GLOW[0], if col != 0 { col } else { c[4] }, ROD_GLOW[1] * hot);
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
        let bow = -(BOW[0] + BOW[1] * u * u) * (BOW[2] + BOW[3] * r.next()) * bow_k;
        let b = bowed(&r, xl, yl, xr, yr, bow, ARC_JAG[0] + ARC_JAG[1] * u, ARC_FORKS[0] + ARC_FORKS[1] * u);
        stroke(p, &b, k, &c, if t < 1.0 / FPS { 0.95 } else { 0.8 }, &StrokeOpts { hero: t < 1.0 / FPS, light: 0.7, ..StrokeOpts::default() });
        p.glow_line(xl, yl + bow * 0.5, xr, yr + bow * 0.5, LINE_GLOW[0], c[4], LINE_GLOW[1] * k * glow);
        for [x, y] in [[xl, yl], [xr, yr]] {
            p.circle(x, y, node + NODE_GROW * k, c[5], 1.0);
            p.px(x, y, WHITE);
            p.glow(x, y, NODE_GLOW[0], c[5], NODE_GLOW[1] * k * glow);
        }
        if t < 0.1 {
            p.glow(0.0, START_GLOW[0], START_GLOW[1], c[6], START_GLOW[2] * (1.0 - t / 0.1));
        }
    } else if a < 2.0 / FPS {
        // the snap
        let [xl, yl] = rod_at(-1.0, H + 1.5);
        let [xr, yr] = rod_at(1.0, H + 1.5);
        for [x0, y0, s] in [[xl, yl, 1.0], [xr, yr, -1.0]] {
            let x1 = x0 + s * r.range(SNAP_DX[0], SNAP_DX[1]);
            let y1 = y0 - r.range(SNAP_DY[0], SNAP_DY[1]);
            let b = zigzag(&r, x0, y0, x1, y1, SNAP_JAG, SNAP_FORKS, 1.0, 0.0);
            crackle(p, &b, 0.7, &c, 0.4, 1.0);
        }
        p.glow(0.0, yl - SNAP_GLOW[0], SNAP_GLOW[1], c[4], SNAP_GLOW[2]);
    } else if t > P - 0.16 {
        // anticipation
        if r.next() < 0.7 {
            let y0 = ANT_Y - r.range(0.0, ANT_DY);
            let y1 = ANT_Y - r.range(0.0, ANT_DY);
            let b = zigzag(&r, -ANT_X, y0, ANT_X, y1, ANT_JAG, 0.0, 1.0, 0.0);
            let k = 0.4 + 0.3 * r.next();
            crackle(p, &b, k, &c, ANT_GLOW, 1.0);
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
        let y0 = FOOT_Y - height(born, snap) - PUFF_LIFT;
        puff(p, (if j % 2 != 0 { PUFF_X } else { -PUFF_X }) + js::sin(age * 3.0 + fj) * PUFF_SWAY, y0 - age * PUFF_RISE, PUFF_SIZE[0] + fj * PUFF_SIZE[1], age / life, mix(ash, c[5], 0.3));
    }
    // sparks
    let burst = |p: &mut Painter, t0: f64, n: usize, salt: f64, from: &dyn Fn(&Rng, usize) -> [f64; 6]| {
        let age = (((t - t0) % P) + P) % P;
        for j in 0..n {
            let q = rng!(seed, salt, j);
            let life = q.range(SP_LIFE[0], SP_LIFE[1]);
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
        [x, y, -PI / 2.0 + if j % 2 != 0 { BASE_TURN } else { -BASE_TURN }, BASE_SPREAD, BASE_V[0], BASE_V[1]]
    });
    burst(p, snap, o.num("top_sparks") as usize, 12.0, &|q, _| [rod_at(1.0, H)[0] * q.range(-TOP_SIDE, TOP_SIDE), FOOT_Y - H - TOP_LIFT, -PI / 2.0, TOP_SPREAD, TOP_V[0], TOP_V[1]]);
    for (k, tt) in [(0.0, 0.45), (1.0, 0.8), (2.0, 1.15)] {
        burst(p, tt, 2, 20.0 + k, &|_, j| {
            let [x, y] = rod_at(if j % 2 != 0 { 1.0 } else { -1.0 }, height(tt, snap));
            [x, y, PI / 2.0, DRIP_SPREAD, DRIP_V[0], DRIP_V[1]]
        });
    }
    if climbing || a < 0.25 {
        p.glow(0.0, FOOT_Y - h - HEAD_GLOW[0], HEAD_GLOW[1], c[4], if climbing { HEAD_GLOW[2] } else { HEAD_GLOW[3] * (1.0 - a / 0.25) });
    }
}
