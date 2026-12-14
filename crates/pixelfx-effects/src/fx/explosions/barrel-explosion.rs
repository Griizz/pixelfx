// The blast (fire puffs that cool into smoke, sparks, embers, burning brands that land and keep burning, grit, scorch,
// rings) is adapted from Sprite Fusion's open-source explosion (https://www.spritefusion.com/pixel-art-vfx/explosion),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{brands, cull, draw_ps, fade_edges, fan, fire_group, fire_ramp, heat_ramp, outline, pool, scorch, scorch_reach, slices, smoke_over, Pen, Rock, Rocks, Roll, SPARK_R};
use pixelfx::core::bounds::{self, box_reach, cell_box, ellipse_reach, halo_reach, reach, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 5.2;
const SIZE: [f64; 2] = [300.0, 240.0];
const ORIGIN: [f64; 2] = [150.0, 204.0];

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Barrel explosion",
        desc: "An explosive barrel shudders, its lid bulging and spitting flame, then blows: a fireball column, staves and the lid flying, burning fuel splashed over the floor.",
        tags: &["explosion", "barrel", "fire", "smoke", "debris", "ground", "one-shot"],
        canvas: reach!(extent),
        duration: D,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#4a1712", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "barrel": ["#1c0a0e", "#4a1218", "#7c1a1e", "#b02a26", "#d8483a", "#f08a70"],
            "fire": 30,
            "smoke": 12,
            "sparks": 90,
            "embers": 40,
            "brands": 14,
            "staves": 9,
            "pools": 7,
            "blast_glow": 1,
            "sparks_glow": 1,
            "debris_glow": 1,
            "seed": 8
        }"##,
        controls: &[
            Control { key: "fire", label: "Fire puffs", group: "Blast", help: "Fire puffs in the fireball.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control::glow("blast_glow", "Blast"),
            Control { key: "smoke", label: "Smoke puffs", group: "Smoke", help: "Puffs of oily black smoke.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "sparks", label: "Spark count", group: "Sparks", help: "Sparks thrown out by the blast.", kind: ControlKind::Count { min: 0, max: 200 } },
            Control { key: "embers", label: "Ember count", group: "Sparks", help: "Glowing embers that drift away.", kind: ControlKind::Count { min: 0, max: 100 } },
            Control::glow("sparks_glow", "Sparks"),
            Control { key: "brands", label: "Burning fuel", group: "Debris", help: "Burning fuel flung out that lands and keeps burning.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "staves", label: "Barrel staves", group: "Debris", help: "Plates torn off the drum and thrown out.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "pools", label: "Fuel pools", group: "Debris", help: "Puddles of fuel left burning on the floor.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control::glow("debris_glow", "Debris"),
            Control { key: "palette", label: "Fire palette", group: "Colour", help: "Fire colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "barrel", label: "Barrel palette", group: "Colour", help: "Colours of the barrel, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const BLOW: f64 = 0.8;
const BW: f64 = 8.0;
const BH: f64 = 22.0;
const X0: f64 = -ORIGIN[0] + 3.0;
const X1: f64 = SIZE[0] - ORIGIN[0] - 3.0;
const Y0: f64 = -ORIGIN[1] + 3.0;
const Y1: f64 = SIZE[1] - ORIGIN[1] - 3.0;

// what reaches, as drawn and rolled: the drum's shake and bulge and its glowing lid, the lid's flight, what it
// clanks off the floor, the fireball's first puffs, a fan of puffs, a column driven up, black smoke, sparks, embers,
// burning fuel, staves, fuel pools, the floor's dust and grit, the strain before it blows, and the light the fire, sparks and debris throw
const BLAST_Y: f64 = -BH * 0.5;
const SHAKE: [f64; 2] = [1.4, 0.8];
const BULGE: f64 = 2.0;
const LID_RY: [f64; 2] = [2.2, 0.4];
const LID_VX: [f64; 2] = [-40.0, 40.0];
const LID_VY: [f64; 2] = [430.0, 480.0];
const LID_DRAG: f64 = 0.4;
const LID_G: f64 = 950.0;
const LID_R: f64 = 7.5;
const CLANK_VX: [f64; 2] = [-90.0, 90.0];
const CLANK_VY: [f64; 2] = [40.0, 140.0];
const CLANK_LIFE: [f64; 2] = [0.1, 0.25];
const CLANK_DUST_AT: f64 = 4.0;
const CLANK_DUST_VX: [f64; 2] = [15.0, 60.0];
const CLANK_DUST_VY: [f64; 2] = [4.0, 18.0];
const CLANK_DUST_LIFE: [f64; 2] = [0.35, 0.7];
const CLANK_DUST_SIZE: [f64; 2] = [1.8, 3.0];
const PUFF0_AT: [f64; 2] = [-3.0, 3.0];
const PUFF0_VX: [f64; 2] = [-20.0, 20.0];
const PUFF0_VY: [f64; 2] = [-40.0, -10.0];
const PUFF0_LIFE: [f64; 2] = [0.18, 0.28];
const PUFF0_SIZE: [f64; 2] = [9.0, 12.0];
const FAN_A: [f64; 2] = [-PI - 0.15, 0.15];
const FAN_D: [f64; 2] = [0.0, 8.0];
const FAN_SP: [f64; 2] = [50.0, 190.0];
const FAN_LIFE: [f64; 2] = [0.55, 1.05];
const FAN_SIZE: [f64; 2] = [5.0, 10.0];
const FAN_FLAT: f64 = 0.8;
const FAN_LIFT: f64 = -40.0;
const COL_X: [f64; 2] = [-6.0, 6.0];
const COL_Y: [f64; 2] = [0.0, 10.0];
const COL_VX: [f64; 2] = [-14.0, 14.0];
const COL_VY: [f64; 2] = [170.0, 300.0];
const COL_LIFE: [f64; 2] = [0.7, 1.15];
const COL_SIZE: [f64; 2] = [6.0, 10.0];
const OIL_A: [f64; 2] = [-PI, 0.0];
const OIL_D: [f64; 2] = [4.0, 16.0];
const OIL_SIDE: f64 = 30.0;
const OIL_VY: [f64; 2] = [30.0, 90.0];
const OIL_LIFE: [f64; 2] = [1.6, 2.6];
const OIL_SIZE: [f64; 2] = [8.0, 13.0];
const SPARK_SP: [f64; 2] = [160.0, 400.0];
const SPARK_LIFE: [f64; 2] = [0.2, 0.6];
const SPARK_LIFT: f64 = -70.0;
const EMBER_AT: f64 = 8.0;
const EMBER_SP: [f64; 2] = [30.0, 140.0];
const EMBER_LIFE: [f64; 2] = [1.2, 2.6];
const EMBER_LIFT: f64 = -70.0;
const FUEL_FAN: f64 = 1.2;
const FUEL_SP: [f64; 2] = [120.0, 300.0];
const FUEL_X: [f64; 2] = [-4.0, 4.0];
const FUEL_LIFE: [f64; 2] = [0.8, 1.4];
const FUEL_BLAZE: f64 = 1.0;
const STAVE_FAN: [f64; 2] = [0.25, 1.15];
const STAVE_SP: [f64; 2] = [170.0, 330.0];
const STAVE_X: [f64; 2] = [2.0, 6.0];
const STAVE_Y: [f64; 2] = [4.0, BH - 4.0];
const STAVE_LIFE: [f64; 2] = [3.0, 3.8];
const STAVE_S: [f64; 2] = [9.0, 13.0];
const STAVE_HEAT: [f64; 2] = [0.4, 0.9];
const STAVE_DRAG: f64 = 0.5;
const STAVE_BOUNCE: f64 = 0.35;
const STAVE_BOW: f64 = 1.2;
const POOL_X: [f64; 2] = [-34.0, 34.0];
const POOL_W: [f64; 2] = [5.0, 10.0];
const POOL_POWER: [f64; 2] = [0.8, 1.3];
const POOL_LIGHT: [f64; 4] = [90.0, 14.0, 0.5, 0.22];
const FLOOR_X: [f64; 2] = [0.0, 10.0];
const FLOOR_Y: [f64; 2] = [1.0, 4.0];
const FLOOR_VX: [f64; 2] = [80.0, 220.0];
const FLOOR_VY: [f64; 2] = [2.0, 12.0];
const FLOOR_LIFE: [f64; 2] = [1.1, 1.8];
const FLOOR_SIZE: [f64; 2] = [6.0, 9.0];
const GRIT_FAN: f64 = 0.7;
const GRIT_SP: [f64; 2] = [120.0, 330.0];
const GRIT_SLOW: f64 = 0.4;
const GRIT_AT: f64 = 6.0;
const GRIT_LIFE: [f64; 2] = [1.1, 1.9];
const STRAIN_X: [f64; 2] = [4.0, 7.0];
const STRAIN_VX: [f64; 2] = [20.0, 60.0];
const STRAIN_VY: [f64; 2] = [20.0, 60.0];
const STRAIN_LIFE: [f64; 2] = [0.15, 0.3];
const STRAIN_SIZE: [f64; 2] = [1.5, 3.0];
const STRAIN_SPARK_AT: f64 = 6.0;
const STRAIN_SPARK_VX: [f64; 2] = [40.0, 140.0];
const STRAIN_SPARK_VY: [f64; 2] = [20.0, 120.0];
const STRAIN_SPARK_LIFE: [f64; 2] = [0.1, 0.25];
const STRAIN_SMOKE_X: [f64; 2] = [-5.0, 5.0];
const STRAIN_SMOKE_VX: [f64; 2] = [-8.0, 8.0];
const STRAIN_SMOKE_VY: [f64; 2] = [15.0, 35.0];
const STRAIN_SMOKE_LIFE: [f64; 2] = [0.8, 1.3];
const STRAIN_SMOKE_SIZE: [f64; 2] = [2.5, 4.0];
// the pixels that can sit within one block of the halo's cells: the blast's, a spark's line, a brand's ring or a stave
const BLAST_PX: f64 = 1000.0;
const SPARK_PX: f64 = 10.0;
const DEBRIS_PX: f64 = 20.0;
const BAND: [f64; 4] = [100.0, 0.16, 4.5, 0.45];
const FLASH: [f64; 2] = [18.0, 1.4];
const FLARE: f64 = 54.0;
const SCORCH_RX: f64 = 30.0;
const SCORCH_ROWS: f64 = 3.0;

fn extent(o: &Opts) -> Extent {
    let pen = Pen::fade(X0, Y0, X1, Y1);
    let on = |k: &str| o.num(k) > 0.0;
    let y = BLAST_Y;
    // the drum shaking and bulging, its lid glowing
    let lid_top = ellipse_reach(0.0, -BH - SHAKE[1] - BULGE / 2.0, BW - 0.5 + SHAKE[0], LID_RY[0] + BULGE * LID_RY[1]);
    let mut e = box_reach(-BW - 1.0 - SHAKE[0], -BH - 3.0 - SHAKE[1], BW + 1.0 + SHAKE[0], 0.5).union(lid_top);
    // what throws light: the fire and the lid, the sparks and embers, the debris
    let (mut lb, mut ls, mut ld) = (lid_top, Extent::ZERO, Extent::ZERO);
    // the lid, flung high and turning (its disc reaches 7.5 and the outline), the sparks and dust where it clanks
    let lid = bounds::drift(&Fly::at(0.0, -BH, D - BLOW).speed(LID_VX, [-LID_VY[1], -LID_VY[0]]), [0.0; 2], [LID_G; 2], LID_DRAG, 0.0);
    let lid = Extent::new(lid.l, lid.t, lid.r, js::min(lid.b, -1.0));
    let xs = [-lid.l, lid.r];
    e = e.union(lid.grow(LID_R + 0.8 + 0.5));
    let part = pen.clip(bounds::spark(&Fly::over(xs, [-1.0; 2], CLANK_VX, [-CLANK_VY[1], -CLANK_VY[0]], CLANK_LIFE[1]), 0.0), SPARK_R);
    ls = ls.union(part);
    e = e.union(part);
    let dust = Fly::over([xs[0] - CLANK_DUST_AT, xs[1] + CLANK_DUST_AT], [-0.5; 2], [-CLANK_DUST_VX[1], CLANK_DUST_VX[1]], [-CLANK_DUST_VY[1], -CLANK_DUST_VY[0]], CLANK_DUST_LIFE[1]);
    e = e.union(pen.clip_soft(bounds::dust(&dust, CLANK_DUST_SIZE[1]), CLANK_DUST_SIZE[1], 1.5 * CLANK_DUST_SIZE[1] + 0.5));
    // the strain before it blows: flame, a spark and smoke from under the lid
    let strain = Fly::over([-STRAIN_X[1], STRAIN_X[1]], [-BH + 1.0; 2], [-STRAIN_VX[1], STRAIN_VX[1]], [-STRAIN_VY[1], -STRAIN_VY[0]], STRAIN_LIFE[1]);
    let part = fire_group(&pen, &strain, STRAIN_SIZE[1], 0.0, None);
    lb = lb.union(part);
    e = e.union(part);
    let spit = Fly::over([-STRAIN_SPARK_AT, STRAIN_SPARK_AT], [-BH + 1.0; 2], [-STRAIN_SPARK_VX[1], STRAIN_SPARK_VX[1]], [-STRAIN_SPARK_VY[1], -STRAIN_SPARK_VY[0]], STRAIN_SPARK_LIFE[1]);
    let part = pen.clip(bounds::spark(&spit, 0.0), SPARK_R);
    ls = ls.union(part);
    e = e.union(part);
    let fume = Fly::over(STRAIN_SMOKE_X, [-BH; 2], STRAIN_SMOKE_VX, [-STRAIN_SMOKE_VY[1], -STRAIN_SMOKE_VY[0]], STRAIN_SMOKE_LIFE[1]);
    e = e.union(pen.clip_soft(bounds::smoke(&fume, STRAIN_SMOKE_SIZE[1], false), STRAIN_SMOKE_SIZE[1], smoke_over(STRAIN_SMOKE_SIZE[1], false)));
    // the blast: its first puffs and the fan of puffs that burn out into smoke, the column driven up out of the drum
    let at = [0.0, y];
    let first = Fly::over([PUFF0_AT[0], PUFF0_AT[1]], [y + PUFF0_AT[0], y + PUFF0_AT[1]], PUFF0_VX, PUFF0_VY, PUFF0_LIFE[1]);
    let part = fire_group(&pen, &first, PUFF0_SIZE[1], 0.0, None);
    lb = lb.union(part);
    e = e.union(part);
    if on("fire") {
        let part = fire_group(&pen, &fan(at, FAN_A, FAN_D, FAN_SP, FAN_FLAT, FAN_LIFT, FAN_LIFE[1]), FAN_SIZE[1], 0.0, Some(true));
        lb = lb.union(part);
        e = e.union(part);
    }
    let col = Fly::over(COL_X, [y - COL_Y[1], y - COL_Y[0]], COL_VX, [-COL_VY[1], -COL_VY[0]], COL_LIFE[1]);
    let part = fire_group(&pen, &col, COL_SIZE[1], 0.0, Some(true));
    lb = lb.union(part);
    e = e.union(part);
    if on("smoke") {
        let (c, s) = bounds::trig_range(OIL_A);
        let oil = Fly::over(bounds::times(c, OIL_D), [y + bounds::times(s, OIL_D)[0], y + bounds::times(s, OIL_D)[1]], bounds::times(c, [OIL_SIDE; 2]), [-OIL_VY[1], -OIL_VY[0]], OIL_LIFE[1]);
        e = e.union(pen.clip_soft(bounds::smoke(&oil, OIL_SIZE[1], true), OIL_SIZE[1], smoke_over(OIL_SIZE[1], true)));
    }
    if on("sparks") {
        let f = Fly::at(0.0, y, SPARK_LIFE[1]).polar([0.0, TAU], SPARK_SP).push([0.0; 2], [SPARK_LIFT; 2]);
        let part = pen.clip(bounds::spark(&f, 0.0), SPARK_R);
        ls = ls.union(part);
        e = e.union(part);
    }
    if on("embers") {
        let f = Fly::over([-EMBER_AT, EMBER_AT], [y - EMBER_AT, y + EMBER_AT], [-EMBER_SP[1], EMBER_SP[1]], [-EMBER_SP[1] + EMBER_LIFT, EMBER_SP[1] + EMBER_LIFT], EMBER_LIFE[1]);
        let part = pen.clip(bounds::ember(&f, 1.0), 3.0 + 1.0 + 0.5);
        ls = ls.union(part);
        e = e.union(part);
    }
    if on("brands") {
        let f = Fly::over(FUEL_X, [y; 2], [0.0; 2], [0.0; 2], FUEL_LIFE[1]).polar([-PI / 2.0 - FUEL_FAN, -PI / 2.0 + FUEL_FAN], FUEL_SP);
        let part = brands(&pen, &f, FUEL_BLAZE);
        ld = ld.union(part);
        e = e.union(part);
    }
    if on("staves") {
        let f = Fly::over([-STAVE_X[1], STAVE_X[1]], [-STAVE_Y[1], -STAVE_Y[0]], [0.0; 2], [0.0; 2], STAVE_LIFE[1]).polar([-PI / 2.0 - STAVE_FAN[1], -PI / 2.0 + STAVE_FAN[1]], STAVE_SP);
        let over = STAVE_S[1] / 2.0 + STAVE_BOW + 1.0 + 0.5;
        let part = pen.sides(8.0).clip(bounds::bits(B::CHUNK, &f, 1.0, STAVE_DRAG, STAVE_BOUNCE, STAVE_S[1], over), over);
        ld = ld.union(part);
        e = e.union(part);
    }
    // the fuel left burning on the floor: the slick, its light and the fires
    if on("pools") {
        let part = cell_box(POOL_X[0] - POOL_W[1] - 1.0, 1.0, POOL_X[1] + POOL_W[1] + 1.0, 2.0).union(super::lib_::blazes(&pen, POOL_X, POOL_POWER[1]));
        ld = ld.union(part);
        e = e.union(part);
    }
    e = e.union(box_reach(-POOL_LIGHT[0], 1.0 - POOL_LIGHT[1], POOL_LIGHT[0], 1.0 + POOL_LIGHT[1]));
    // the floor's dust rolling out and its grit, thrown in a fan that slows to the sides
    let c = FLOOR_X[1];
    let dust = Fly::over([-c, c], [-FLOOR_Y[1], -FLOOR_Y[0]], [-FLOOR_VX[1], FLOOR_VX[1]], [-FLOOR_VY[1], -FLOOR_VY[0]], FLOOR_LIFE[1]);
    e = e.union(pen.clip_soft(bounds::smoke(&dust, FLOOR_SIZE[1], true), FLOOR_SIZE[1], smoke_over(FLOOR_SIZE[1], true)));
    e = e.union(slices([-1.0, 1.0], 8, |u| {
        let slow = if u[0] * u[1] < 0.0 { 0.0 } else { js::min(u[0].abs(), u[1].abs()) };
        let f = Fly::at(0.0, -1.0, GRIT_LIFE[1]).x(GRIT_AT * u[0], GRIT_AT * u[1]).polar([-PI / 2.0 + GRIT_FAN * u[0], -PI / 2.0 + GRIT_FAN * u[1]], [GRIT_SP[0], GRIT_SP[1] * (1.0 - GRIT_SLOW * slow)]);
        pen.clip(bounds::grit(&f, 0.0, 2.0), 2.0)
    }));
    // the scorch under it, the band racing out, the white flash and flare
    let part = scorch_reach(SCORCH_RX, SCORCH_ROWS).union(ellipse_reach(0.0, 0.5, BAND[0], BAND[0] * BAND[1])).union(reach(0.0, y, FLASH[0] + FLASH[1]));
    lb = lb.union(part);
    e = e.union(part).union(reach(0.0, y, FLARE));
    let n_sparks = o.num("sparks") + o.num("embers");
    e = e.union(halo_reach(lb, BLAST_PX, o.num("blast_glow")));
    e = e.union(halo_reach(ls, SPARK_PX * n_sparks, o.num("sparks_glow")));
    e.union(halo_reach(ld, DEBRIS_PX * (o.num("brands") + o.num("staves") + o.num("pools")), o.num("debris_glow")))
}

struct Lid {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    a: f64,
    va: f64,
    on: bool,
    rest: bool,
}
struct Pool {
    x: f64,
    w: f64,
}

struct Barrel {
    f: Vec<u32>,
    fr: Vec<u32>,
    hr: Vec<u32>,
    c: Vec<u32>,
    r: Rng,
    ps: Particles,
    blazes: Blazes,
    glow: [f64; 3],
    staves: Rocks,
    oil: u32,
    soot: u32,
    lid: Lid,
    pools: Vec<Pool>,
    t: f64,
    blown: bool,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let f = fit(&o.ramp("palette"), 8);
    let fr = fire_ramp(&f);
    let hr = heat_ramp(&fr);
    let c = fit(&o.ramp("barrel"), 6);
    let r = Rng::new(o.num("seed"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![f[6], f[5], f[3], f[2]]), ..Default::default() });
    let glow = [o.num("blast_glow"), o.num("sparks_glow"), o.num("debris_glow")];
    ps.glow[P::FIRE as usize] = glow[0];
    ps.glow[P::SPARK as usize] = glow[1];
    ps.glow[P::EMBER as usize] = glow[1];
    ps.glow[P::BRAND as usize] = glow[2];
    let blazes = Blazes::new(&ps);
    Box::new(Barrel {
        f,
        fr,
        hr,
        c,
        r,
        ps,
        blazes,
        glow,
        staves: Rocks::new(Box::new(|_| 0.0)),
        oil: hex("#221a22"),
        soot: hex("#1f1a24"),
        lid: Lid { x: 0.0, y: -BH, vx: 0.0, vy: 0.0, a: 0.0, va: 0.0, on: false, rest: false },
        pools: Vec::new(),
        t: 0.0,
        blown: false,
    })
}

impl Barrel {
    fn blow(&mut self, o: &Opts) {
        let n = |k: &str| o.num(k) as i64;
        self.blown = true;
        let (r, f) = (&self.r, &self.f);
        let ps = &mut self.ps;
        let y = BLAST_Y;
        // the fireball: bursting out, then a column of fire driven up out of the drum
        for _ in 0..5 {
            let x = r.roll(PUFF0_AT);
            let yy = y + r.roll(PUFF0_AT);
            let vx = r.roll(PUFF0_VX);
            let vy = r.roll(PUFF0_VY);
            let life = r.roll(PUFF0_LIFE);
            let sz = r.roll(PUFF0_SIZE);
            ps.spawn(P::FIRE, x, yy, vx, vy, life, 0, sz, 0.0, 0);
        }
        for _ in 0..n("fire") {
            let a = r.roll(FAN_A);
            let d = r.roll(FAN_D);
            let sp = r.roll(FAN_SP);
            let life = r.roll(FAN_LIFE);
            let sz = r.roll(FAN_SIZE);
            let fl = if r.chance(0.5) { PF::SMOKES | PF::BIG } else { 0 };
            ps.spawn(P::FIRE, js::cos(a) * d, y + js::sin(a) * d, js::cos(a) * sp, js::sin(a) * sp * FAN_FLAT + FAN_LIFT, life, 0, sz, 0.0, fl);
        }
        for _ in 0..12 {
            let x = r.roll(COL_X);
            let yy = y - r.roll(COL_Y);
            let vx = r.roll(COL_VX);
            let vy = -r.roll(COL_VY);
            let life = r.roll(COL_LIFE);
            let sz = r.roll(COL_SIZE);
            let dl = r.range(0.0, 0.12);
            let fl = if r.chance(0.7) { PF::SMOKES | PF::BIG } else { 0 };
            ps.spawn(P::FIRE, x, yy, vx, vy, life, 0, sz, dl, fl);
        }
        // oily black smoke
        for _ in 0..n("smoke") {
            let a = r.roll(OIL_A);
            let d = r.roll(OIL_D);
            let vy = -r.roll(OIL_VY);
            let life = r.roll(OIL_LIFE);
            let sz = r.roll(OIL_SIZE);
            let dl = r.range(0.1, 0.4);
            ps.spawn(P::SMOKE, js::cos(a) * d, y + js::sin(a) * d, js::cos(a) * OIL_SIDE, vy, life, self.soot, sz, dl, PF::BIG);
        }
        for _ in 0..n("sparks") {
            let a = r.range(0.0, TAU);
            let sp = r.roll(SPARK_SP);
            let life = r.roll(SPARK_LIFE);
            ps.spawn(P::SPARK, 0.0, y, js::cos(a) * sp, js::sin(a) * sp + SPARK_LIFT, life, WHITE, 1.0, 0.0, 0);
        }
        for _ in 0..n("embers") {
            let a = r.range(0.0, TAU);
            let sp = r.roll(EMBER_SP);
            let life = r.roll(EMBER_LIFE);
            ps.spawn(P::EMBER, js::cos(a) * EMBER_AT, y + js::sin(a) * EMBER_AT, js::cos(a) * sp, js::sin(a) * sp + EMBER_LIFT, life, f[3], 1.0, 0.0, 0);
        }
        // burning fuel flung out in arcs: it lands and keeps burning
        for _ in 0..n("brands") {
            let a = -PI / 2.0 + r.range(-FUEL_FAN, FUEL_FAN);
            let sp = r.roll(FUEL_SP);
            let x = r.roll(FUEL_X);
            let life = r.roll(FUEL_LIFE);
            ps.spawn(P::BRAND, x, y, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
        }
        // the staves: the drum's plates torn off and thrown out, tumbling
        for i in 0..n("staves") {
            let side = if i % 2 != 0 { 1.0 } else { -1.0 };
            let a = -PI / 2.0 + side * r.roll(STAVE_FAN);
            let sp = r.roll(STAVE_SP);
            let x = side * r.roll(STAVE_X);
            let yy = -r.roll(STAVE_Y);
            let life = r.roll(STAVE_LIFE);
            let an = r.range(0.0, TAU);
            let va = r.range(-16.0, 16.0);
            let s = r.roll(STAVE_S);
            let heat = r.roll(STAVE_HEAT);
            self.staves.add(Rock::new(Bit { kind: B::CHUNK, x, y: yy, vx: js::cos(a) * sp, vy: js::sin(a) * sp, g: 1.0, drag: STAVE_DRAG, bounce: STAVE_BOUNCE, life, a: an, va, s, ..Bit::default() }, heat));
        }
        // the lid, flung high and spinning
        let lid = &mut self.lid;
        lid.on = true;
        lid.x = 0.0;
        lid.y = -BH;
        lid.vx = r.roll(LID_VX);
        lid.vy = -r.roll(LID_VY);
        lid.a = 0.0;
        lid.va = r.sign() * r.range(10.0, 14.0);
        // the fuel on the floor, and the floor's own dust and grit
        for _ in 0..n("pools") {
            let x = r.roll(POOL_X);
            let w = r.roll(POOL_W);
            self.pools.push(Pool { x, w });
            let life = r.range(2.2, 3.0);
            let power = r.roll(POOL_POWER);
            self.blazes.add(x, -0.25, life, power);
        }
        for _ in 0..12 {
            let s = r.sign();
            let x = s * r.roll(FLOOR_X);
            let yy = -r.roll(FLOOR_Y);
            let vx = s * r.roll(FLOOR_VX);
            let vy = -r.roll(FLOOR_VY);
            let life = r.roll(FLOOR_LIFE);
            let sz = r.roll(FLOOR_SIZE);
            let dl = r.range(0.0, 0.05);
            ps.spawn(P::SMOKE, x, yy, vx, vy, life, hex("#7d7280"), sz, dl, PF::BIG);
        }
        for _ in 0..60 {
            let u = r.range(-1.0, 1.0);
            let a = -PI / 2.0 + u * GRIT_FAN;
            let sp = r.roll(GRIT_SP) * (1.0 - GRIT_SLOW * u.abs());
            let life = r.roll(GRIT_LIFE);
            let col = r.pick(&[hex("#5a4f6b"), hex("#3e3650"), hex("#776c88")]);
            let sz = if r.chance(0.4) { 2.0 } else { 1.0 };
            ps.spawn(P::GRIT, u * GRIT_AT, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, col, sz, 0.0, 0);
        }
    }
}

impl Sim for Barrel {
    fn update(&mut self, dt: f64, o: &Opts) {
        self.t += dt;
        let t = self.t;
        if !self.blown {
            let r = &self.r;
            // the drum strains: flame and smoke spitting from the seam under the lid, quicker as it goes
            let k = t / BLOW;
            if r.chance((6.0 + 30.0 * k * k) * dt) {
                let s = r.sign();
                let x = s * r.roll(STRAIN_X);
                let vx = s * r.roll(STRAIN_VX);
                let vy = -r.roll(STRAIN_VY);
                let life = r.roll(STRAIN_LIFE);
                let sz = r.roll(STRAIN_SIZE);
                self.ps.spawn(P::FIRE, x, -BH + 1.0, vx, vy, life, 0, sz, 0.0, 0);
                let vx = s * r.roll(STRAIN_SPARK_VX);
                let vy = -r.roll(STRAIN_SPARK_VY);
                let life = r.roll(STRAIN_SPARK_LIFE);
                self.ps.spawn(P::SPARK, s * STRAIN_SPARK_AT, -BH + 1.0, vx, vy, life, WHITE, 1.0, 0.0, 0);
            }
            if r.chance(10.0 * dt) {
                let x = r.roll(STRAIN_SMOKE_X);
                let vx = r.roll(STRAIN_SMOKE_VX);
                let vy = -r.roll(STRAIN_SMOKE_VY);
                let life = r.roll(STRAIN_SMOKE_LIFE);
                let sz = r.roll(STRAIN_SMOKE_SIZE);
                self.ps.spawn(P::SMOKE, x, -BH, vx, vy, life, 0, sz, 0.0, 0);
            }
            if t >= BLOW {
                self.blow(o);
            }
        }
        let r = &self.r;
        let lid = &mut self.lid;
        if lid.on && !lid.rest {
            lid.vy += LID_G * dt;
            lid.vx -= lid.vx * LID_DRAG * dt;
            lid.x += lid.vx * dt;
            lid.y += lid.vy * dt;
            lid.a += lid.va * dt;
            if lid.y >= -1.0 && lid.vy > 0.0 {
                // a clank: sparks and dust where it lands, then it bounces flat and settles
                for _ in 0..6 {
                    let vx = r.roll(CLANK_VX);
                    let vy = -r.roll(CLANK_VY);
                    let life = r.roll(CLANK_LIFE);
                    self.ps.spawn(P::SPARK, lid.x, -1.0, vx, vy, life, WHITE, 1.0, 0.0, 0);
                }
                for _ in 0..5 {
                    let x = lid.x + r.range(-CLANK_DUST_AT, CLANK_DUST_AT);
                    let vx = r.sign() * r.roll(CLANK_DUST_VX);
                    let vy = -r.roll(CLANK_DUST_VY);
                    let life = r.roll(CLANK_DUST_LIFE);
                    let sz = r.roll(CLANK_DUST_SIZE);
                    self.ps.spawn(P::DUST, x, -0.5, vx, vy, life, hex("#7d7280"), sz, 0.0, 0);
                }
                lid.y = -1.0;
                if lid.vy > 160.0 {
                    lid.vy *= -0.3;
                    lid.vx *= 0.5;
                    lid.va *= 0.5;
                } else {
                    lid.rest = true;
                    lid.a = PI / 2.0;
                }
            }
        }
        self.staves.update(dt);
        let mut i = self.staves.list.len();
        while i > 0 {
            i -= 1;
            let b = &mut self.staves.list[i];
            if b.b.x < X0 + 8.0 || b.b.x > X1 - 8.0 {
                self.staves.list.remove(i);
            } else if b.heat > 0.0 {
                b.heat = js::max(0.0, b.heat - dt * 0.35);
            }
        }
        self.blazes.update(dt, &mut self.ps);
        let blazes = &mut self.blazes;
        self.ps.update_with(dt, |x, y| {
            let life = r.range(1.2, 2.2);
            let power = r.range(0.6, 1.0);
            blazes.add(x, y - 0.25, life, power);
        });
        cull(&mut self.ps, X0, Y0, X1, Y1);
        fade_edges(&mut self.ps, X0, X1, 24.0, Y1);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (f, t, oil, glow) = (&self.f, self.t, self.oil, self.glow);
        if self.blown {
            let u = t - BLOW;
            let out = 1.0 - smooth(D - BLOW - 1.0, D - BLOW - 0.2, u);
            p.glowing(glow[0], |p| scorch(p, &self.hr, u, SCORCH_RX, 2.2, out, SCORCH_ROWS));
            // the spilled fuel: a dark slick on the floor, lit by its own fire, shrinking as it burns off
            p.on(Layer::Back);
            let left = 1.0 - smooth(1.6, 3.4, u);
            if left > 0.0 {
                p.glowing(glow[2], |p| {
                    for q in &self.pools {
                        let mut x = (-q.w * left).floor();
                        while x <= (q.w * left).ceil() {
                            let e = x.abs() / (q.w * left + 0.01);
                            p.dot(q.x + x, 1.0, if rand!((q.x + x).floor(), (t * 12.0).floor()) < 0.25 { f[4] } else { oil }, out * (if e < 0.8 { 1.0 } else { 0.6 }));
                            if e < 0.6 {
                                p.dot(q.x + x, 2.0, oil, out * 0.8);
                            }
                            x += 1.0;
                        }
                    }
                });
            }
            let k = u / BAND[3];
            if k < 1.0 {
                p.on(Layer::Back);
                p.glowing(glow[0], |p| band(p, 0.0, 0.5, BAND[0] * ease::out_cubic(k), BAND[1], js::max(1.0, BAND[2] * (1.0 - k)), 1.15 - k, &[hex("#4a3f69"), hex("#6e6390"), f[3], f[6]], |g| js::sin(g) < 0.0, false));
            }
        }
        draw_ps(p, &mut self.ps, Pass::Back, &self.fr);
        p.on(Layer::Base);
        p.glowing(glow[2], |p| self.blazes.draw_back(p));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (f, c, t, glow) = (&self.f, &self.c, self.t, self.glow);
        if !self.blown {
            // the barrel, shaking harder, its lid bulging
            let k = t / BLOW;
            let jx = js::sin(t * 70.0) * k * k * SHAKE[0];
            let jy = js::sin(t * 53.0).abs() * k * k * SHAKE[1];
            // the lid glows as the fuel inside strains to blow
            draw_barrel(p, c, jx, -jy, k, glow[0] * k * k * (0.6 + 0.4 * js::sin(t * 40.0)));
        } else {
            let u = t - BLOW;
            let k = u / BAND[3];
            if k < 1.0 {
                p.glowing(glow[0], |p| band(p, 0.0, 0.5, BAND[0] * ease::out_cubic(k), BAND[1], js::max(1.0, BAND[2] * (1.0 - k)), 1.15 - k, &[hex("#4a3f69"), hex("#6e6390"), f[3], f[6]], |g| js::sin(g) >= 0.0, false));
            }
        }
        draw_ps(p, &mut self.ps, Pass::Front, &self.fr);
        p.glowing(glow[2], |p| {
            for b in &self.staves.list {
                stave(p, &b.b, b.heat, c, &self.fr);
            }
        });
        if self.lid.on {
            draw_lid(p, c, &self.lid, js::min(1.0, (D - t) / 0.4));
        }
        if self.blown {
            let u = t - BLOW;
            if u < 0.08 {
                let k2 = 1.0 - u / 0.08;
                let r = FLASH[0] * (0.85 + 0.15 * k2);
                let y = BLAST_Y;
                p.glowing(glow[0], |p| {
                    p.circle(0.0, y, r + FLASH[1], f[2], 1.0);
                    p.circle(0.0, y, r, if k2 > 0.45 { f[6] } else { f[5] }, 1.0);
                    p.circle(0.0, y, r * 0.6, if k2 > 0.45 { WHITE } else { f[6] }, 1.0);
                });
            }
            if u < 0.22 {
                flare(p, 0.0, BLAST_Y, FLARE * js::pow(1.0 - u / 0.22, 1.4), 1.0 - u / 0.22, f);
            }
            // the burning fuel lights the floor
            pool(p, 0.0, 1.0, POOL_LIGHT[0], POOL_LIGHT[1], f[3], POOL_LIGHT[2] * js::max(0.0, 1.0 - u / 0.7) * glow[0] + POOL_LIGHT[3] * (1.0 - smooth(1.6, 3.4, u)) * glow[2]);
        }
    }
}

// a steel drum standing on the floor at x: red, two ribs, a lit left side, a dark right side, an outline, a pale
// band; the lid bulges with k and throws light at strength `lit`
fn draw_barrel(p: &mut Painter, c: &[u32], x: f64, y: f64, k: f64, lit: f64) {
    let bulge = js::round(k * k * BULGE);
    let ol = outline();
    let (b0, b1, b2) = (hex("#e8d8b0"), hex("#b8a888"), hex("#6e6050"));
    p.shade(x - BW - 1.0, y - BH - 3.0, x + BW + 1.0, y + 0.5, |px, py, _| {
        let dx = (px - x) / BW;
        let v = (y - py) / BH; // dx -1..1 across, v 0 at the floor .. 1 at the top
        if dx.abs() > 1.1 || v < 0.0 || v > 1.05 {
            return 0;
        }
        let edge = dx.abs() > 0.92 || v > 0.97 || v < 0.04;
        if edge {
            return ol;
        }
        let rib = (v - 0.33).abs() < 0.035 || (v - 0.67).abs() < 0.035;
        let rib_lit = (v - 0.31).abs() < 0.03 || (v - 0.65).abs() < 0.03;
        let band = v > 0.44 && v < 0.56;
        let lit = -dx; // light from the left
        let mut i: f64 = if lit > 0.55 {
            5.0
        } else if lit > 0.15 {
            4.0
        } else if lit > -0.35 {
            3.0
        } else if lit > -0.75 {
            2.0
        } else {
            1.0
        };
        if band {
            return if lit > 0.3 { b0 } else if lit > -0.4 { b1 } else { b2 };
        }
        if rib {
            i = js::max(1.0, i - 2.0);
        } else if rib_lit {
            i = js::min(5.0, i + 1.0);
        }
        c[i as usize]
    });
    // the lid: a dark ellipse with a lit rim, pushed up as the drum swells
    p.glowing(lit, |p| p.ellipse(x, y - BH - bulge * 0.5, BW - 0.5, 2.2 + bulge * 0.4, |d: f64, a: f64| if d > 0.7 { if js::sin(a) < 0.0 { c[4] } else { c[2] } } else { c[1] }, 1.0));
}

// a stave: a curved plate torn from the drum, its painted face and its dark inside showing as it turns; hot edges glow
fn stave(p: &mut Painter, b: &Bit, heat: f64, c: &[u32], fr: &[u32]) {
    let ol = outline();
    let fade = js::min(1.0, b.life / 0.5);
    let ca = js::cos(b.a);
    let sa = js::sin(b.a);
    let l = b.s;
    let face = js::cos(b.a * 1.7) > 0.0;
    let mut d = -l / 2.0;
    while d <= l / 2.0 {
        let bow = (1.0 - js::pow((2.0 * d) / l, 2.0)) * 1.2;
        let x = b.x + ca * d - sa * bow;
        let y = b.y + sa * d + ca * bow;
        let hot = heat > 0.3 && d.abs() > l / 2.0 - 1.0;
        p.dot(x + sa, y - ca, ol, fade);
        // only the hot edges throw light
        p.glowing(if hot { 1.0 } else { 0.0 }, |p| p.dot(x, y, if hot { fr[if heat > 0.6 { 3 } else { 5 }] } else if face { c[4] } else { c[1] }, fade));
        p.dot(x - sa, y + ca, if face { c[2] } else { ol }, fade);
        d += 0.5;
    }
}

// the lid: a disc turning as it flies (an ellipse whose width follows its spin), lying flat once it lands
fn draw_lid(p: &mut Painter, c: &[u32], lid: &Lid, a: f64) {
    let w = js::max(0.8, js::cos(lid.a).abs() * 7.5);
    let h = js::max(1.2, js::sin(lid.a).abs() * 7.5);
    let rx = if lid.rest { 7.5 } else { w };
    let ry = if lid.rest { 1.6 } else { h };
    let y = lid.y - if lid.rest { 0.5 } else { 0.0 };
    p.ellipse(lid.x, y, rx + 0.8, ry + 0.8, outline(), a);
    p.ellipse(lid.x, y, rx, ry, |d: f64, an: f64| if d > 0.65 { if js::sin(an) < 0.0 { c[4] } else { c[2] } } else { c[3] }, a);
}
