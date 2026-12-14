// The blast recipe (fire puffs that cool into smoke, sparks, embers, burning brands, grit, rocks, scorch, rings) is
// adapted from Sprite Fusion's open-source explosion (https://www.spritefusion.com/pixel-art-vfx/explosion),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{
    blazes, brands, column_reach, cull, dome, dome_reach, draft, draw_ps, fan, fire_group, fire_ramp, glow_dome, heat_ramp, plume_core, plume_reach, plume_top, pool, rock, rock_over, scorch, scorch_reach, slices, smoke_over, stone, trail,
    Column, ColumnOpts, DraftOpts, Pen, Plume, PlumeOpts, Rock, Rocks, Roll, Stone, TrailPt, NO_BOX, SPARK_R,
};
use pixelfx::core::bounds::{self, box_reach, ellipse_reach, glow_reach, halo_reach, reach, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 7.2;
const SIZE: [f64; 2] = [360.0, 300.0];
const ORIGIN: [f64; 2] = [180.0, 262.0];

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Big explosion",
        desc: "A huge ground blast in three beats: a white dome, a rolling fireball that climbs into a mushrooming smoke column, heavy rocks, and fires left burning.",
        tags: &["explosion", "fire", "smoke", "debris", "mushroom", "big", "ground", "one-shot"],
        canvas: reach!(extent),
        duration: D,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#4a1712", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"], "stone": "#4a3f69", "blast": 1, "smoke": 1, "sparks": 1, "embers": 1, "rocks": 26, "brands": 14, "blast_glow": 1, "sparks_glow": 1, "debris_glow": 1, "seed": 11 }"##,
        controls: &[
            Control { key: "blast", label: "Blast size", group: "Blast", help: "Radius and force of the main detonation.", kind: ControlKind::Num { min: 0.5, max: 1.25, step: 0.05 } },
            Control::glow("blast_glow", "Blast"),
            Control { key: "smoke", label: "Smoke density", group: "Smoke", help: "How much smoke the mushroom cloud and column hold.", kind: ControlKind::Num { min: 0.3, max: 1.6, step: 0.1 } },
            Control { key: "sparks", label: "Spark density", group: "Sparks", help: "How many sparks each detonation throws.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "embers", label: "Ember density", group: "Sparks", help: "How many glowing embers drift out of the fire.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control::glow("sparks_glow", "Sparks"),
            Control { key: "rocks", label: "Rock count", group: "Debris", help: "Heavy rocks thrown up by the blast.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control { key: "brands", label: "Burning brands", group: "Debris", help: "Flaming scraps that land and keep burning.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control::glow("debris_glow", "Debris"),
            Control { key: "palette", label: "Fire palette", group: "Colour", help: "Fire colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "stone", label: "Rock colour", group: "Colour", help: "Colour of the rocks and dust.", kind: ControlKind::Color },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const RAD: f64 = 30.0;
const POWER: f64 = 1.45;
const EARTH: f64 = 1.6;
const X0: f64 = -ORIGIN[0] + 3.0;
const X1: f64 = SIZE[0] - ORIGIN[0] - 3.0;
const Y0: f64 = -ORIGIN[1] + 3.0;
const Y1: f64 = SIZE[1] - ORIGIN[1] - 3.0;

// what reaches, as drawn and rolled: per detonation the first puffs, a fan of puffs, two kinds of black smoke,
// sparks, embers; for the main one brands, the ground's dust, earth smoke and grit, rocks; then the plume, the column,
// what they shed, rings, flashes, the light they throw, scorch and the floor's glow
const PUFF_AT: [f64; 2] = [-2.5, 2.5];
const PUFF_VX: [f64; 2] = [-20.0, 20.0];
const PUFF_VY: [f64; 2] = [-40.0, -10.0];
const PUFF_LIFE: [f64; 2] = [0.18, 0.3];
const PUFF_SIZE: [f64; 2] = [0.4, 0.55];
const FAN_DOWN: f64 = 0.25;
const FAN_N: f64 = 26.0;
const FAN_D: [f64; 2] = [0.0, 0.55];
const FAN_SP: [f64; 2] = [40.0, 200.0];
const FAN_LIFE: [f64; 2] = [0.55, 1.15];
const FAN_SIZE: [f64; 2] = [0.22, 0.46];
const FAN_FLAT: f64 = 0.8;
const FAN_LIFT: f64 = -40.0;
const OIL_D: [f64; 2] = [0.1, 0.5];
const OIL_LIFE: [f64; 2] = [0.9, 1.5];
const OIL_SIZE: [f64; 2] = [0.15, 0.26];
const OIL_V: [f64; 3] = [30.0, 20.0, -30.0];
const MID_N: f64 = 8.0;
const MID_D: [f64; 2] = [0.0, 0.7];
const MID_SP: [f64; 2] = [15.0, 90.0];
const MID_LIFE: [f64; 2] = [1.8, 2.8];
const MID_SIZE: [f64; 2] = [0.26, 0.4];
const MID_FLAT: f64 = 0.6;
const MID_LIFT: f64 = -35.0;
const SPARK_N: f64 = 80.0;
const SPARK_SP: [f64; 2] = [170.0, 470.0];
const SPARK_SP_SMALL: f64 = 380.0;
const SPARK_LIFE: [f64; 2] = [0.2, 0.65];
const SPARK_LIFT: f64 = -70.0;
const EMBER_N: f64 = 30.0;
const EMBER_AT: f64 = 0.4;
const EMBER_SP: [f64; 2] = [30.0, 150.0];
const EMBER_LIFE: [f64; 2] = [1.4, 3.0];
const EMBER_LIFT: f64 = -75.0;
const BRAND_FAN: f64 = 1.3;
const BRAND_SP: [f64; 2] = [160.0, 340.0];
const BRAND_LIFE: [f64; 2] = [0.8, 1.5];
const BRAND_POWER: [f64; 2] = [0.7, 1.25];
const BRAND_LAND_LIFE: [f64; 2] = [3.0, 4.4];
const DUST_X: [f64; 2] = [0.0, 0.6];
const DUST_Y: [f64; 2] = [1.0, 6.0];
const DUST_VX: [f64; 2] = [3.0, 9.0];
const DUST_VY: [f64; 2] = [2.0, 15.0];
const DUST_LIFE: [f64; 2] = [1.3, 2.2];
const DUST_SIZE: [f64; 2] = [8.0, 12.0];
const SOIL_X: [f64; 2] = [-0.3, 0.3];
const SOIL_Y: [f64; 2] = [2.0, 0.6];
const SOIL_VX: [f64; 2] = [-15.0, 15.0];
const SOIL_VY: [f64; 2] = [60.0, 190.0];
const SOIL_LIFE: [f64; 2] = [1.6, 2.6];
const SOIL_SIZE: [f64; 2] = [8.0, 12.0];
const GRIT_FAN: f64 = 0.55;
const GRIT_SP: [f64; 2] = [5.0, 15.0];
const GRIT_SLOW: f64 = 0.45;
const GRIT_AT: f64 = 0.25;
const GRIT_LIFE: [f64; 2] = [1.4, 2.4];
const ROCK_BIG: i64 = 10;
const ROCK_X: [f64; 2] = [-0.4, 0.4];
const ROCK_VX: [[f64; 2]; 2] = [[30.0, 120.0], [30.0, 150.0]];
const ROCK_VY: [[f64; 2]; 2] = [[280.0, 480.0], [320.0, 560.0]];
const ROCK_S: [[f64; 2]; 2] = [[2.6, 3.8], [1.2, 2.4]];
const ROCK_LIFE: [f64; 2] = [3.6, 5.0];
const ROCK_DRAG: f64 = 0.3;
const ROCK_BOUNCE: f64 = 0.3;
const ROCK_Y: f64 = -4.0;
const ROCK_BLAZE: f64 = 0.45;
const ROCK_TRAIL: [f64; 2] = [0.6, 0.3];
const ROCK_FIRE_V: [f64; 2] = [0.1, -8.0];
const ROCK_FIRE_LIFE: [f64; 2] = [0.16, 0.3];
const ROCK_FIRE_SIZE: [f64; 2] = [1.2, 2.2];
const ROCK_SMOKE_VX: [f64; 2] = [-3.0, 3.0];
const ROCK_SMOKE_VY: [f64; 2] = [5.0, 12.0];
const ROCK_SMOKE_LIFE: [f64; 2] = [0.8, 1.4];
const ROCK_SMOKE_SIZE: [f64; 2] = [1.6, 2.6];
const ROCK_DUST_AT: f64 = 1.5;
const ROCK_DUST_VX: [f64; 2] = [10.0, 50.0];
const ROCK_DUST_VY: [f64; 2] = [2.0, 20.0];
const ROCK_DUST_LIFE: [f64; 2] = [0.3, 0.7];
const ROCK_DUST_SIZE: [f64; 2] = [1.3, 1.0];
const STEM_X: [f64; 2] = [-10.0, 10.0];
const STEM_Y: [f64; 2] = [1.0, 6.0];
const STEM_VX: [f64; 2] = [-8.0, 8.0];
const STEM_VY: [f64; 2] = [40.0, 80.0];
const STEM_LIFE: [f64; 2] = [1.5, 2.3];
const STEM_SIZE: [f64; 2] = [5.0, 8.0];
const BOIL_X: [f64; 2] = [-6.0, 6.0];
const BOIL_Y: [f64; 2] = [4.0, 14.0];
const BOIL_VX: [f64; 2] = [-10.0, 10.0];
const BOIL_VY: [f64; 2] = [90.0, 150.0];
const BOIL_LIFE: [f64; 2] = [0.5, 0.8];
const BOIL_SIZE: [f64; 2] = [4.0, 7.5];
const WIND_X: [f64; 2] = [40.0, 120.0];
const WIND_Y: [f64; 2] = [1.0, 4.0];
const WIND_VX: [f64; 2] = [10.0, 30.0];
const WIND_VY: [f64; 2] = [0.0, 5.0];
const WIND_LIFE: [f64; 2] = [1.3, 1.9];
const WIND_SIZE: [f64; 2] = [3.5, 5.5];
const SHED_VX: [f64; 2] = [40.0, 90.0];
const SHED_VY: [f64; 2] = [10.0, 60.0];
const SHED_LIFE: [f64; 2] = [1.2, 2.4];
const SHED_TUBE: f64 = 0.5;
const ASH_VX: [f64; 2] = [-6.0, 6.0];
const ASH_VY: [f64; 2] = [0.0, 10.0];
const ASH_LIFE: [f64; 2] = [2.0, 3.0];
const ASH_TUBE: f64 = 0.6;
const PLUME_T0: f64 = 0.08;
const TOP_K: f64 = 0.45;
const FLASH: [f64; 3] = [1.05, 0.06, 1.2];
const RING_A: [f64; 3] = [0.45, 2.7, 3.0];
const RING_B: [f64; 3] = [0.3, 1.6, 1.8];
// the pixels that can sit within one block of the halo's cells: the blast's, a spark's line, a brand's ring, a rock
const BLAST_PX: f64 = 1000.0;
const SPARK_PX: f64 = 10.0;
const BRAND_PX: f64 = 12.0;
const ROCK_PX: f64 = 20.0;
const DOME_R: [f64; 2] = [44.0, 38.0];
const FLARE: [f64; 2] = [-14.0, 70.0];
const SHOCK: [f64; 3] = [34.0, 80.0, 3.0];
const SHOCK_GLOW: f64 = 6.0;
const BAND: [f64; 4] = [132.0, 0.16, 6.0, 0.6];
const SCORCH: [f64; 3] = [52.0, 3.4, 3.0];
const FLOOR_LIGHT: [f64; 2] = [150.0, 22.0];

fn plume_opts(smoke: f64) -> PlumeOpts {
    PlumeOpts {
        x: 0.0,
        y: -34.0,
        rise: 118.0,
        tau: 1.25,
        drift: 4.0,
        tube: [9.0, 21.0],
        ring: [2.0, 19.0],
        grow: 1.0,
        n: 42.0 * smoke,
        size: [6.0, 11.0],
        swell: 0.9,
        spin: 2.6,
        spin_tau: 1.7,
        heat: 1.2,
        cool: 0.42,
        under: 0.5,
        tilt: 0.22,
        squash: 0.72,
        fade: [4.4, 6.4],
        spread: 22.0,
        ..PlumeOpts::DEFAULT
    }
}
fn column_opts(smoke: f64) -> ColumnOpts {
    ColumnOpts { w: 5.0, foot: 18.0, speed: 85.0, size: [7.0, 11.0], n: 28.0 * smoke, sway: 2.5, ..ColumnOpts::DEFAULT }
}
/// A detonation's radius and power: the main one follows the `blast` option.
fn blast_shape(b: &BlastDef, k: f64) -> (f64, f64) {
    if b.main {
        (b.rad * k, b.power * k)
    } else {
        (b.rad, b.power)
    }
}
const ROCK_EDGE: f64 = 4.0;

// three detonations, a beat apart, climbing as they go
struct BlastDef {
    t: f64,
    x: f64,
    y: f64,
    rad: f64,
    power: f64,
    main: bool,
}
static BLASTS: [BlastDef; 3] = [
    BlastDef { t: 0.0, x: 0.0, y: -9.0, rad: RAD, power: POWER, main: true },
    BlastDef { t: 0.13, x: -17.0, y: -30.0, rad: 17.0, power: 0.9, main: false },
    BlastDef { t: 0.25, x: 15.0, y: -46.0, rad: 15.0, power: 0.8, main: false },
];

fn extent(o: &Opts) -> Extent {
    let pen = Pen::cull(X0, Y0, X1, Y1);
    let kb = o.num("blast");
    let (sparks, embers, brands_on) = (o.num("sparks") > 0.0, o.num("embers") > 0.0, o.num("brands") > 0.0);
    let rocks = o.num("rocks") as i64;
    let soft = |f: &Fly, size: f64| pen.clip_soft(bounds::smoke(f, size, true), size, smoke_over(size, true));
    let mut e = Extent::ZERO;
    // what throws light: the blast's pixels, the sparks and embers, the debris
    let (mut lb, mut ls, mut ld) = (Extent::ZERO, Extent::ZERO, Extent::ZERO);
    for b in &BLASTS {
        let (rad, power) = blast_shape(b, kb);
        let at = [b.x, b.y];
        let puffs = Fly::over([b.x + PUFF_AT[0], b.x + PUFF_AT[1]], [b.y + PUFF_AT[0], b.y + PUFF_AT[1]], PUFF_VX, PUFF_VY, PUFF_LIFE[1]);
        let part = fire_group(&pen, &puffs, rad * PUFF_SIZE[1], 0.0, None);
        lb = lb.union(part);
        e = e.union(part);
        let a = if b.main { [-PI - FAN_DOWN, FAN_DOWN] } else { [0.0, TAU] };
        let d = [rad * FAN_D[0], rad * FAN_D[1]];
        let sp = [FAN_SP[0] * power, FAN_SP[1] * power];
        let part = fire_group(&pen, &fan(at, a, d, sp, FAN_FLAT, FAN_LIFT, FAN_LIFE[1]), rad * FAN_SIZE[1], 0.0, Some(true));
        lb = lb.union(part);
        e = e.union(part);
        let (c, s) = bounds::trig_range([-PI, 0.0]);
        let (dx, dy) = (bounds::times(c, [rad * OIL_D[0], rad * OIL_D[1]]), bounds::times(s, [rad * OIL_D[0], rad * OIL_D[1]]));
        let vy = bounds::times(s, [OIL_V[1]; 2]);
        let oil = Fly::over([b.x + dx[0], b.x + dx[1]], [b.y + dy[0], b.y + dy[1]], bounds::times(c, [OIL_V[0]; 2]), [vy[0] + OIL_V[2], vy[1] + OIL_V[2]], OIL_LIFE[1]);
        e = e.union(soft(&oil, rad * OIL_SIZE[1]));
        let sp = [MID_SP[0], MID_SP[1]];
        let mid = fan(at, [-PI, 0.0], [rad * MID_D[0], rad * MID_D[1]], sp, MID_FLAT, MID_LIFT, MID_LIFE[1]);
        e = e.union(soft(&mid, rad * MID_SIZE[1]));
        if sparks {
            let hi = if b.main { SPARK_SP[1] } else { SPARK_SP_SMALL };
            let f = Fly::at(b.x, b.y, SPARK_LIFE[1]).polar([0.0, TAU], [SPARK_SP[0], hi]).push([0.0; 2], [SPARK_LIFT; 2]);
            let part = pen.clip(bounds::spark(&f, 0.0), SPARK_R);
            ls = ls.union(part);
            e = e.union(part);
        }
        if embers {
            let r = rad * EMBER_AT;
            let f = Fly::over([b.x - r, b.x + r], [b.y - r, b.y + r], [-EMBER_SP[1], EMBER_SP[1]], [-EMBER_SP[1] + EMBER_LIFT, EMBER_SP[1] + EMBER_LIFT], EMBER_LIFE[1]);
            let part = pen.clip(bounds::ember(&f, 1.0), 3.0 + 1.0 + 0.5);
            ls = ls.union(part);
            e = e.union(part);
        }
        if !b.main {
            let mut part = reach(b.x, b.y, rad * FLASH[0] + FLASH[2] + 0.5);
            for g in [RING_A, RING_B] {
                part = part.union(reach(b.x, b.y, rad * g[1] + 0.5 + js::max(1.0, g[2] + 0.4)));
            }
            lb = lb.union(part);
            e = e.union(part);
        }
    }
    // the main detonation: brands that land and burn on, the ground's dust and earth, grit and heavy rocks
    let main = BLASTS[0].y;
    if brands_on {
        let f = Fly::at(BLASTS[0].x, main, BRAND_LIFE[1]).polar([-PI / 2.0 - BRAND_FAN, -PI / 2.0 + BRAND_FAN], BRAND_SP);
        let part = brands(&pen, &f, BRAND_POWER[1]);
        ld = ld.union(part);
        e = e.union(part);
    }
    let dust = Fly::over([-RAD * DUST_X[1], RAD * DUST_X[1]], [-DUST_Y[1], -DUST_Y[0]], [-DUST_VX[1] * RAD, DUST_VX[1] * RAD], [-DUST_VY[1], -DUST_VY[0]], DUST_LIFE[1]);
    e = e.union(soft(&dust, DUST_SIZE[1]));
    let soil = Fly::over([RAD * SOIL_X[0], RAD * SOIL_X[1]], [-RAD * SOIL_Y[1], -SOIL_Y[0]], SOIL_VX, [-SOIL_VY[1] * EARTH * 0.6, -SOIL_VY[0] * EARTH * 0.6], SOIL_LIFE[1]);
    e = e.union(soft(&soil, SOIL_SIZE[1]));
    e = e.union(slices([-1.0, 1.0], 8, |u| {
        let slow = if u[0] * u[1] < 0.0 { 0.0 } else { js::min(u[0].abs(), u[1].abs()) };
        let f = Fly::at(0.0, -1.0, GRIT_LIFE[1]).x(GRIT_AT * RAD * u[0], GRIT_AT * RAD * u[1]).polar([-PI / 2.0 + GRIT_FAN * u[0], -PI / 2.0 + GRIT_FAN * u[1]], [GRIT_SP[0] * RAD, GRIT_SP[1] * RAD * (1.0 - GRIT_SLOW * slow)]);
        pen.clip(bounds::grit(&f, 0.0, 2.0), 2.0)
    }));
    let lands = pen.sides(4.0);
    for k in 0..2 {
        if rocks <= if k == 0 { 0 } else { ROCK_BIG } {
            continue;
        }
        let (s, v) = (ROCK_S[k][1], ROCK_VY[k][1]);
        let f = Fly::at(0.0, ROCK_Y, ROCK_LIFE[1]).x(RAD * ROCK_X[0], RAD * ROCK_X[1]).speed([-ROCK_VX[k][1], ROCK_VX[k][1]], [-v, -ROCK_VY[k][0]]);
        let over = js::max(rock_over(s), 3.3 * (ROCK_TRAIL[0] + ROCK_TRAIL[1] * s) + 6.0 + 1.5);
        let part = lands.clip(bounds::bits(B::CHUNK, &f, 1.0, ROCK_DRAG, ROCK_BOUNCE, s, over), over);
        ld = ld.union(part);
        e = e.union(part);
        // what a rock sheds where it is: flame and smoke, the dust of a hard landing, the fire it starts
        let at = lands.keep(bounds::bits(B::CHUNK, &f, 1.0, ROCK_DRAG, ROCK_BOUNCE, s, 0.0), 0.0);
        let xs = [-at.l, at.r];
        let fire = Fly::over(xs, [-at.t, at.b], [-ROCK_FIRE_V[0] * ROCK_VX[k][1], ROCK_FIRE_V[0] * ROCK_VX[k][1]], [-ROCK_FIRE_V[0] * v + ROCK_FIRE_V[1], ROCK_FIRE_V[0] * v + ROCK_FIRE_V[1]], ROCK_FIRE_LIFE[1]);
        let part = pen.keep(super::lib_::fire(&fire, 0.0), super::lib_::fire_over(ROCK_FIRE_SIZE[1]));
        lb = lb.union(part);
        e = e.union(part);
        let puff = Fly::over(xs, [-at.t - 1.0, at.b - 1.0], ROCK_SMOKE_VX, [-ROCK_SMOKE_VY[1], -ROCK_SMOKE_VY[0]], ROCK_SMOKE_LIFE[1]);
        e = e.union(pen.clip_soft(bounds::smoke(&puff, ROCK_SMOKE_SIZE[1], false), ROCK_SMOKE_SIZE[1], smoke_over(ROCK_SMOKE_SIZE[1], false)));
        let size = ROCK_DUST_SIZE[1] + s;
        let kick = Fly::over([xs[0] - ROCK_DUST_AT, xs[1] + ROCK_DUST_AT], [-0.5; 2], [-ROCK_DUST_VX[1], ROCK_DUST_VX[1]], [-ROCK_DUST_VY[1], -ROCK_DUST_VY[0]], ROCK_DUST_LIFE[1]);
        e = e.union(pen.clip_soft(bounds::dust(&kick, size), size, 1.5 * size + 0.5));
        let part = blazes(&pen, xs, ROCK_BLAZE);
        ld = ld.union(part);
        e = e.union(part);
    }
    // the plume and the column under it: lobes, the glow in its hollow, what the fireball sheds
    let (plume, column, t_end) = (plume_opts(1.0), column_opts(1.0), D - PLUME_T0);
    let part = plume_reach(&plume, t_end).union(column_reach(&column, plume_top(&plume, t_end, TOP_K)));
    lb = lb.union(part);
    e = e.union(part);
    let core = plume_core(&plume, t_end);
    let shed = Fly::over([-core.l, core.r], [-core.t, core.b], [-SHED_VX[1], SHED_VX[1]], [-SHED_VY[1], -SHED_VY[0]], SHED_LIFE[1]);
    let part = pen.clip(bounds::ember(&shed, 1.0), 4.5);
    ls = ls.union(part);
    e = e.union(part);
    let ash = Fly::over([-core.l, core.r], [-core.t, core.b + plume.tube[1] * ASH_TUBE], ASH_VX, ASH_VY, ASH_LIFE[1]);
    e = e.union(pen.clip(bounds::flake(&ash), 7.6));
    // the column's smoke and flame and the dust drawn in along the floor
    let stem = Fly::over(STEM_X, [-STEM_Y[1], -STEM_Y[0]], STEM_VX, [-STEM_VY[1], -STEM_VY[0]], STEM_LIFE[1]);
    e = e.union(soft(&stem, STEM_SIZE[1]));
    let boil = Fly::over(BOIL_X, [-BOIL_Y[1], -BOIL_Y[0]], BOIL_VX, [-BOIL_VY[1], -BOIL_VY[0]], BOIL_LIFE[1]);
    let part = fire_group(&pen, &boil, BOIL_SIZE[1], 0.0, Some(true));
    lb = lb.union(part);
    e = e.union(part);
    let wind = Fly::over([-WIND_X[1], WIND_X[1]], [-WIND_Y[1], -WIND_Y[0]], [-WIND_VX[1], WIND_VX[1]], [-WIND_VY[1], -WIND_VY[0]], WIND_LIFE[1]);
    e = e.union(soft(&wind, WIND_SIZE[1]));
    // the dome, its flare, the shock ring and the light on it, the band, scorch and the floor's pool
    e = e.union(dome_reach(DOME_R[0])).union(reach(0.0, FLARE[0], FLARE[1]));
    let shock = SHOCK[0] + SHOCK[1];
    e = e.union(box_reach(-shock - 1.0, -shock - 1.0, shock + 1.0, 1.0));
    lb = lb.union(dome_reach(DOME_R[0])).union(box_reach(-shock - 1.0, -shock - 1.0, shock + 1.0, 1.0)).union(ellipse_reach(0.0, 0.5, BAND[0], BAND[0] * BAND[1])).union(scorch_reach(SCORCH[0], SCORCH[2]));
    e = e.union(glow_reach(0.0, 0.0, shock + SHOCK_GLOW, 0.35).intersect(box_reach(f64::NEG_INFINITY, -shock - SHOCK_GLOW - 1.0, f64::INFINITY, 1.0)));
    e = e.union(ellipse_reach(0.0, 0.5, BAND[0], BAND[0] * BAND[1])).union(scorch_reach(SCORCH[0], SCORCH[2]));
    e = e.union(box_reach(-FLOOR_LIGHT[0], 1.0 - FLOOR_LIGHT[1], FLOOR_LIGHT[0], 1.0 + FLOOR_LIGHT[1]));
    let n_sparks = SPARK_N * POWER * kb * o.num("sparks") * 3.0 + EMBER_N * POWER * kb * o.num("embers");
    e = e.union(halo_reach(lb, BLAST_PX, o.num("blast_glow")));
    e = e.union(halo_reach(ls, SPARK_PX * n_sparks, o.num("sparks_glow")));
    e.union(halo_reach(ld, BRAND_PX * o.num("brands") + ROCK_PX * rocks as f64, o.num("debris_glow")))
}
struct Flash {
    x: f64,
    y: f64,
    r: f64,
    life: f64,
    max: f64,
}
struct Ring {
    x: f64,
    y: f64,
    r0: f64,
    r1: f64,
    life: f64,
    max: f64,
    thick: f64,
    c: u32,
}

struct Big {
    f: Vec<u32>,
    fr: Vec<u32>,
    hr: Vec<u32>,
    sm: Vec<u32>,
    st: Stone,
    glow: [f64; 3],
    k_blast: f64,
    k_sparks: f64,
    k_embers: f64,
    n_rocks: i64,
    n_brands: i64,
    r: Rng,
    ps: Particles,
    blazes: Blazes,
    rocks: Rocks,
    flashes: Vec<Flash>,
    rings: Vec<Ring>,
    plume: Plume,
    column: Column,
    t: f64,
    next: usize,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let f = fit(&o.ramp("palette"), 8);
    let fr = fire_ramp(&f);
    let hr = heat_ramp(&fr);
    let st = stone(o.color("stone"));
    let r = Rng::new(o.num("seed"));
    let glow = [o.num("blast_glow"), o.num("sparks_glow"), o.num("debris_glow")];
    let smoke = o.num("smoke");
    // the plume's smoke, lit on top to sooty underneath
    let sm = ramp(&["#83777f", "#6e6470", "#575060", "#3f3947", "#29242f"]);
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![f[6], f[5], f[3], f[2]]), ..Default::default() });
    ps.glow[P::FIRE as usize] = glow[0];
    ps.glow[P::SPARK as usize] = glow[1];
    ps.glow[P::EMBER as usize] = glow[1];
    ps.glow[P::BRAND as usize] = glow[2];
    let blazes = Blazes::new(&ps);
    let plume = Plume::new(r.clone(), plume_opts(smoke));
    let column = Column::new(r.clone(), column_opts(smoke));
    Box::new(Big {
        f,
        fr,
        hr,
        sm,
        st,
        glow,
        k_blast: o.num("blast"),
        k_sparks: o.num("sparks"),
        k_embers: o.num("embers"),
        n_rocks: o.num("rocks") as i64,
        n_brands: o.num("brands") as i64,
        r,
        ps,
        blazes,
        rocks: Rocks::new(Box::new(|_| 0.0)),
        flashes: Vec::new(),
        rings: Vec::new(),
        plume,
        column,
        t: 0.0,
        next: 0,
    })
}

impl Big {
    fn top(&self) -> f64 {
        let s = self.plume.shape();
        s.y + s.tube * 0.45
    }
    fn blast(&mut self, b: &BlastDef) {
        let (r, f, st) = (&self.r, &self.f, self.st);
        let ps = &mut self.ps;
        let (x, y, main) = (b.x, b.y, b.main);
        let (rad, power) = blast_shape(b, self.k_blast);
        let (k_sparks, k_embers, n_rocks, n_brands) = (self.k_sparks, self.k_embers, self.n_rocks, self.n_brands);
        // the later beats flash and ring in the air; the first is a dome on the floor (drawn from t)
        if !main {
            self.flashes.push(Flash { x, y, r: rad * FLASH[0], life: FLASH[1], max: FLASH[1] });
            self.rings.push(Ring { x, y, r0: rad * RING_A[0], r1: rad * RING_A[1], life: 0.36, max: 0.36, thick: RING_A[2], c: f[5] });
            self.rings.push(Ring { x, y, r0: rad * RING_B[0], r1: rad * RING_B[1], life: 0.24, max: 0.24, thick: RING_B[2], c: f[3] });
        }
        let down = if main { FAN_DOWN } else { PI }; // a ground blast throws nothing into the floor
        for _ in 0..5 {
            let xx = x + r.roll(PUFF_AT);
            let yy = y + r.roll(PUFF_AT);
            let vx = r.roll(PUFF_VX);
            let vy = r.roll(PUFF_VY);
            let life = r.roll(PUFF_LIFE);
            let sz = r.range(rad * PUFF_SIZE[0], rad * PUFF_SIZE[1]);
            ps.spawn(P::FIRE, xx, yy, vx, vy, life, 0, sz, 0.0, 0);
        }
        for _ in 0..js::round(FAN_N * power) as i64 {
            let a = if main { r.range(-PI - down, down) } else { r.range(0.0, TAU) };
            let d = r.range(rad * FAN_D[0], rad * FAN_D[1]);
            let sp = r.roll(FAN_SP) * power;
            let life = r.roll(FAN_LIFE);
            let sz = r.range(rad * FAN_SIZE[0], rad * FAN_SIZE[1]);
            let fl = if r.chance(0.45) { PF::SMOKES | PF::BIG } else { 0 };
            ps.spawn(P::FIRE, x + js::cos(a) * d, y + js::sin(a) * d, js::cos(a) * sp, js::sin(a) * sp * FAN_FLAT + FAN_LIFT, life, 0, sz, 0.0, fl);
        }
        for _ in 0..5 {
            let a = r.range(-PI, 0.0);
            let d = r.range(rad * OIL_D[0], rad * OIL_D[1]);
            let life = r.roll(OIL_LIFE);
            let sz = r.range(rad * OIL_SIZE[0], rad * OIL_SIZE[1]);
            let dl = r.range(0.06, 0.2);
            ps.spawn(P::SMOKE, x + js::cos(a) * d, y + js::sin(a) * d, js::cos(a) * OIL_V[0], js::sin(a) * OIL_V[1] + OIL_V[2], life, hex("#221d26"), sz, dl, PF::BIG);
        }
        for _ in 0..js::round(MID_N * power) as i64 {
            let a = r.range(-PI, 0.0);
            let d = r.range(rad * MID_D[0], rad * MID_D[1]);
            let sp = r.roll(MID_SP);
            let life = r.roll(MID_LIFE);
            let sz = r.range(rad * MID_SIZE[0], rad * MID_SIZE[1]);
            let dl = r.range(0.12, 0.45);
            ps.spawn(P::SMOKE, x + js::cos(a) * d, y + js::sin(a) * d, js::cos(a) * sp, js::sin(a) * sp * MID_FLAT + MID_LIFT, life, 0, sz, dl, PF::BIG);
        }
        for _ in 0..js::round(SPARK_N * power * k_sparks) as i64 {
            let a = r.range(0.0, TAU);
            let sp = r.range(SPARK_SP[0], if main { SPARK_SP[1] } else { SPARK_SP_SMALL });
            let life = r.roll(SPARK_LIFE);
            ps.spawn(P::SPARK, x, y, js::cos(a) * sp, js::sin(a) * sp + SPARK_LIFT, life, WHITE, 1.0, 0.0, 0);
        }
        for _ in 0..js::round(EMBER_N * power * k_embers) as i64 {
            let a = r.range(0.0, TAU);
            let sp = r.roll(EMBER_SP);
            let life = r.roll(EMBER_LIFE);
            ps.spawn(P::EMBER, x + js::cos(a) * rad * EMBER_AT, y + js::sin(a) * rad * EMBER_AT, js::cos(a) * sp, js::sin(a) * sp + EMBER_LIFT, life, f[3], 1.0, 0.0, 0);
        }
        if !main {
            return;
        }
        // burning brands that land and keep the ground on fire
        for _ in 0..n_brands {
            let a = -PI / 2.0 + r.range(-BRAND_FAN, BRAND_FAN);
            let sp = r.roll(BRAND_SP);
            let life = r.roll(BRAND_LIFE);
            ps.spawn(P::BRAND, x, y, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
        }
        // the ground's part: dust rolling out along the floor, a dust column, grit and heavy rocks thrown up
        for _ in 0..18 {
            let s = r.sign();
            let xx = s * r.range(RAD * DUST_X[0], RAD * DUST_X[1]);
            let yy = -r.roll(DUST_Y);
            let vx = s * r.roll(DUST_VX) * RAD;
            let vy = -r.roll(DUST_VY);
            let life = r.roll(DUST_LIFE);
            let sz = r.roll(DUST_SIZE);
            let dl = r.range(0.0, 0.06);
            ps.spawn(P::SMOKE, xx, yy, vx, vy, life, st.dust, sz, dl, PF::BIG);
        }
        for _ in 0..js::round(EARTH * 12.0) as i64 {
            let xx = r.roll(SOIL_X) * RAD;
            let yy = -r.range(SOIL_Y[0], RAD * SOIL_Y[1]);
            let vx = r.roll(SOIL_VX);
            let vy = -r.roll(SOIL_VY) * EARTH * 0.6;
            let life = r.roll(SOIL_LIFE);
            let sz = r.roll(SOIL_SIZE);
            let dl = r.range(0.0, 0.15);
            ps.spawn(P::SMOKE, xx, yy, vx, vy, life, st.dust, sz, dl, PF::BIG);
        }
        for _ in 0..js::round(EARTH * RAD * 4.0) as i64 {
            let u = r.range(-1.0, 1.0);
            let a = -PI / 2.0 + u * GRIT_FAN;
            let sp = r.roll(GRIT_SP) * RAD * (1.0 - GRIT_SLOW * u.abs());
            let life = r.roll(GRIT_LIFE);
            let col = r.pick(&[st.light, st.body, st.body, st.shade]);
            let sz = if r.chance(0.45) { 2.0 } else { 1.0 };
            ps.spawn(P::GRIT, u * GRIT_AT * RAD, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, col, sz, 0.0, 0);
        }
        for i in 0..n_rocks {
            let big = i < ROCK_BIG;
            let k = !big as usize;
            let hot = r.chance(0.45);
            let sx = r.sign();
            let xx = r.roll(ROCK_X) * RAD;
            let vx = sx * r.roll(ROCK_VX[k]);
            let vy = -r.roll(ROCK_VY[k]);
            let life = r.roll(ROCK_LIFE);
            let an = r.range(0.0, TAU);
            let va = r.range(-14.0, 14.0);
            let s = r.roll(ROCK_S[k]);
            let heat = if hot { r.range(0.6, 1.0) } else { 0.0 };
            self.rocks.add(Rock::new(Bit { kind: B::CHUNK, x: xx, y: ROCK_Y, vx, vy, g: 1.0, drag: ROCK_DRAG, bounce: ROCK_BOUNCE, life, a: an, va, s, ..Bit::default() }, heat));
        }
    }
}

impl Sim for Big {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        while self.next < BLASTS.len() && t >= BLASTS[self.next].t {
            let b = &BLASTS[self.next];
            self.next += 1;
            self.blast(b);
        }
        if t > PLUME_T0 {
            self.plume.update(dt, None);
        }
        let s = self.plume.shape();
        let k = 1.0 - smooth(2.2, 3.1, t);
        let (r, f, st, sm) = (&self.r, &self.f, self.st, &self.sm);
        let ps = &mut self.ps;
        // the column: smoke and fire boil up off the floor into the fireball, dust is drawn in along the ground
        if t > 0.2 && t < 3.1 {
            if r.chance(8.0 * k * dt) {
                let x = r.roll(STEM_X);
                let y = -r.roll(STEM_Y);
                let vx = r.roll(STEM_VX);
                let vy = -r.roll(STEM_VY);
                let life = r.roll(STEM_LIFE);
                let sz = r.roll(STEM_SIZE);
                ps.spawn(P::SMOKE, x, y, vx, vy, life, st.dust, sz, 0.0, PF::BIG);
            }
            if t < 1.5 && r.chance(16.0 * dt) {
                let x = r.roll(BOIL_X);
                let y = -r.roll(BOIL_Y);
                let vx = r.roll(BOIL_VX);
                let vy = -r.roll(BOIL_VY);
                let life = r.roll(BOIL_LIFE);
                let sz = r.roll(BOIL_SIZE);
                let fl = if r.chance(0.5) { PF::SMOKES | PF::BIG } else { 0 };
                ps.spawn(P::FIRE, x, y, vx, vy, life, 0, sz, 0.0, fl);
            }
            if t > 0.45 && r.chance(12.0 * k * dt) {
                let sg = r.sign();
                let x = sg * r.roll(WIND_X);
                let y = -r.roll(WIND_Y);
                let vx = -sg * r.roll(WIND_VX);
                let vy = -r.roll(WIND_VY);
                let life = r.roll(WIND_LIFE);
                let sz = r.roll(WIND_SIZE);
                ps.spawn(P::SMOKE, x, y, vx, vy, life, st.dust, sz, 0.0, PF::BIG);
            }
        }
        // the fireball sheds embers, then ash drifts down out of the cloud
        if t > 0.3 && t < 3.0 && r.chance(10.0 * self.plume.hot() * dt) {
            let a = r.range(0.0, TAU);
            let vx = js::cos(a) * r.roll(SHED_VX);
            let vy = -r.roll(SHED_VY);
            let life = r.roll(SHED_LIFE);
            ps.spawn(P::EMBER, s.x + js::cos(a) * (s.ring + s.tube), s.y + js::sin(a) * s.tube * SHED_TUBE, vx, vy, life, f[3], 1.0, 0.0, 0);
        }
        if t > 1.4 && t < 4.6 && r.chance(7.0 * dt) {
            let x = s.x + r.range(-1.0, 1.0) * (s.ring + s.tube);
            let vx = r.roll(ASH_VX);
            let vy = r.roll(ASH_VY);
            let life = r.roll(ASH_LIFE);
            let col = r.pick(&[sm[1], sm[2], f[2]]);
            let sz = r.range(0.6, 1.2);
            ps.spawn(P::FLAKE, x, s.y + s.tube * ASH_TUBE, vx, vy, life, col, sz, 0.0, 0);
        }
        let top = self.top();
        self.column.update(dt, top, if t > 0.22 && t < 2.5 { 1.0 } else { 0.0 });
        draft(&mut self.ps, dt, DraftOpts { x: 0.0, top: s.y + s.tube * 0.4, w: 9.0 + 7.0 * js::min(1.0, t), up: 170.0, pull: 130.0, low: 12.0, reach: 130.0, k: 1.0 - smooth(2.5, 3.8, t), ..DraftOpts::DEFAULT });
        let mut i = self.flashes.len();
        while i > 0 {
            i -= 1;
            self.flashes[i].life -= dt;
            if self.flashes[i].life <= 0.0 {
                self.flashes.remove(i);
            }
        }
        let mut i = self.rings.len();
        while i > 0 {
            i -= 1;
            self.rings[i].life -= dt;
            if self.rings[i].life <= 0.0 {
                self.rings.remove(i);
            }
        }
        // rocks: molten ones cool and trail smoke and flame; every hard landing kicks up dust
        for b in self.rocks.list.iter_mut() {
            b.pvy = b.b.vy;
        }
        self.rocks.update(dt);
        let r = &self.r;
        let ps = &mut self.ps;
        let mut i = self.rocks.list.len();
        while i > 0 {
            i -= 1;
            let rk = &mut self.rocks.list[i];
            if rk.b.x < X0 + ROCK_EDGE || rk.b.x > X1 - ROCK_EDGE {
                self.rocks.list.remove(i);
                continue;
            }
            if rk.heat > 0.0 {
                rk.heat = js::max(0.0, rk.heat - dt * 0.3);
                if !rk.b.rest && rk.heat > 0.25 {
                    rk.pts.get_or_insert_with(Vec::new).push(TrailPt { x: rk.b.x, y: rk.b.y, t });
                    if r.chance(14.0 * dt) {
                        let life = r.roll(ROCK_FIRE_LIFE);
                        let sz = r.roll(ROCK_FIRE_SIZE);
                        ps.spawn(P::FIRE, rk.b.x, rk.b.y, rk.b.vx * ROCK_FIRE_V[0], rk.b.vy * ROCK_FIRE_V[0] + ROCK_FIRE_V[1], life, 0, sz, 0.0, 0);
                    }
                } else if rk.b.rest && r.chance(3.0 * rk.heat * dt) {
                    let vx = r.roll(ROCK_SMOKE_VX);
                    let vy = -r.roll(ROCK_SMOKE_VY);
                    let life = r.roll(ROCK_SMOKE_LIFE);
                    let sz = r.roll(ROCK_SMOKE_SIZE);
                    ps.spawn(P::SMOKE, rk.b.x, rk.b.y - 1.0, vx, vy, life, 0, sz, 0.0, 0);
                }
            }
            let landed = (rk.pvy > 0.0 && rk.b.vy <= 0.0) || (rk.b.rest && !rk.dusted);
            if landed && rk.pvy > 60.0 {
                let mut j = 0.0;
                while j < 2.0 + js::round(rk.b.s) {
                    let x = rk.b.x + r.range(-ROCK_DUST_AT, ROCK_DUST_AT);
                    let vx = r.sign() * r.roll(ROCK_DUST_VX);
                    let vy = -r.roll(ROCK_DUST_VY);
                    let life = r.roll(ROCK_DUST_LIFE);
                    let sz = r.range(ROCK_DUST_SIZE[0], ROCK_DUST_SIZE[1] + rk.b.s);
                    ps.spawn(P::DUST, x, -0.5, vx, vy, life, st.dust, sz, 0.0, 0);
                    j += 1.0;
                }
                if rk.heat > 0.5 && !rk.dusted {
                    let life = r.range(1.2, 2.2);
                    self.blazes.add(rk.b.x, -0.25, life, ROCK_BLAZE);
                }
            }
            if rk.b.rest {
                rk.dusted = true;
            }
            if let Some(pts) = rk.pts.as_mut() {
                while !pts.is_empty() && t - pts[0].t > 0.45 {
                    pts.remove(0);
                }
            }
        }
        self.blazes.update(dt, &mut self.ps);
        let blazes = &mut self.blazes;
        self.ps.update_with(dt, |x, y| {
            let life = r.roll(BRAND_LAND_LIFE);
            let power = r.roll(BRAND_POWER);
            blazes.add(x, y - 0.25, life, power);
        });
        cull(&mut self.ps, X0, Y0, X1, Y1);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let t = self.t;
        let (f, st) = (&self.f, self.st);
        let glow = self.glow;
        p.glowing(glow[0], |p| scorch(p, &self.hr, t, SCORCH[0], SCORCH[1], 1.0 - smooth(D - 1.6, D - 0.3, t), SCORCH[2]));
        let k = t / BAND[3];
        if k < 1.0 {
            p.on(Layer::Back);
            p.glowing(glow[0], |p| band(p, 0.0, 0.5, BAND[0] * ease::out_cubic(k), BAND[1], js::max(1.0, BAND[2] * (1.0 - k)), 1.15 - k, &[st.body, st.light, f[3], f[6]], |g| js::sin(g) < 0.0, false));
        }
        draw_ps(p, &mut self.ps, Pass::Back, &self.fr);
        p.on(Layer::Base);
        let top = self.top();
        p.glowing(glow[0], |p| {
            self.column.draw(p, top, &self.fr, &self.sm, 1.0 - t / 1.4, self.plume.hot());
            self.plume.draw(p, &self.fr, &self.sm, glow[0], None);
        });
        p.glowing(glow[2], |p| self.blazes.draw_back(p));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let t = self.t;
        let (f, st) = (&self.f, self.st);
        let glow = self.glow;
        let k = t / BAND[3];
        if k < 1.0 {
            p.glowing(glow[0], |p| band(p, 0.0, 0.5, BAND[0] * ease::out_cubic(k), BAND[1], js::max(1.0, BAND[2] * (1.0 - k)), 1.15 - k, &[st.body, st.light, f[3], f[6]], |g| js::sin(g) >= 0.0, false));
        }
        // the first beat: a white hero frame, a dome of white-hot air that cools into the fire, a flare, a shell of light
        if t < 0.04 {
            p.glowing(glow[0], |p| dome(p, f, 0.0, DOME_R[0], 1.0));
        } else if t < 0.11 {
            p.glowing(glow[0], |p| dome(p, f, 0.0, DOME_R[1] - (t - 0.04) * 120.0, 1.0 - (t - 0.04) / 0.07));
        }
        p.glowing(glow[2], |p| {
            for b in &self.rocks.list {
                if let Some(pts) = &b.pts {
                    trail(p, pts, t, &self.fr, &self.sm, 0.45, ROCK_TRAIL[0] + b.b.s * ROCK_TRAIL[1], b.heat);
                }
                rock(p, &b.b, b.heat, &st, &self.fr);
            }
        });
        draw_ps(p, &mut self.ps, Pass::Front, &self.fr);
        if t < 0.24 {
            flare(p, 0.0, FLARE[0], FLARE[1] * js::pow(1.0 - t / 0.24, 1.4), 1.0 - t / 0.24, f);
        }
        if t < 0.5 {
            let u = t / 0.5;
            let r = SHOCK[0] + SHOCK[1] * ease::out_cubic(u);
            p.glowing(glow[0], |p| p.ring(0.0, 0.0, r, js::max(1.0, SHOCK[2] * (1.0 - u) + 0.5), if u < 0.3 { f[6] } else if u < 0.6 { f[5] } else { f[3] }, |_v: f64, a: f64| if js::sin(a) > 0.0 { 0.0 } else { js::min(1.0, (1.0 - u) * 1.6) }));
            glow_dome(p, 0.0, 0.0, r, SHOCK_GLOW, f[4], 0.35 * (1.0 - u) * glow[0], NO_BOX);
        }
        p.glowing(glow[0], |p| {
            for fl in &self.flashes {
                let k2 = fl.life / fl.max;
                let r = fl.r * (0.8 + 0.2 * k2);
                p.circle(fl.x, fl.y, r + 1.2, f[2], 1.0);
                p.circle(fl.x, fl.y, r, if k2 > 0.45 { f[6] } else { f[5] }, 1.0);
                p.circle(fl.x, fl.y, r * 0.6, if k2 > 0.45 { WHITE } else { f[6] }, 1.0);
            }
            for rg in &self.rings {
                let k2 = rg.life / rg.max;
                let e = 1.0 - js::pow(k2, 3.0);
                p.ring(rg.x, rg.y, rg.r0 + (rg.r1 - rg.r0) * e, js::max(1.0, rg.thick * k2 + 0.4), rg.c, js::min(1.0, k2 * 1.6));
            }
        });
        // the fireball lights the floor under it while it burns
        let hot = self.plume.hot();
        let flash = js::max(0.0, 1.0 - t / 0.9);
        pool(p, 0.0, 1.0, FLOOR_LIGHT[0], FLOOR_LIGHT[1], f[3], (0.24 * hot + 0.5 * flash * flash) * glow[0]);
    }
}
