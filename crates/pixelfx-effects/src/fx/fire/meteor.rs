// The impact's particle recipe (fire puffs that cool into smoke, sparks, embers, burning brands that land and
// keep burning, rocks, grit, dust, scorch) is adapted from Sprite Fusion's open-source explosion
// (https://www.spritefusion.com/pixel-art-vfx/explosion), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{between, blade_box, brand_box, ember_box, ember_r, fan, fire_chain, flame_blade, floor_light, floor_light_reach, hot_first, neg, plus, sim_draw, Span, LAYERS};
use pixelfx::core::bounds::{self, ellipse_reach, halo_reach, reach, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

const DUR: f64 = 5.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Meteor",
        desc: "A burning rock streaks in from the upper left in a comet of fire and smashes into the floor: a white flash, a fireball, rocks and brands thrown, a glowing crater that cools.",
        tags: &["fire", "meteor", "impact", "explosion", "spell", "debris", "one-shot"],
        canvas: reach!(extent),
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "stone": "#4a3f69",
            "meteor_glow": 1,
            "impact_glow": 1,
            "sparks_glow": 1,
            "debris_glow": 1,
            "rock": ["#120e16", "#2a2230", "#463a4a", "#6a5a66"],
            "size": 1,
            "fire": 34,
            "smoke": 20,
            "sparks": 90,
            "embers": 36,
            "brands": 10,
            "rocks": 28,
            "grit": 80,
            "seed": 9
        }"##,
        controls: &[
            Control { key: "size", label: "Meteor size", group: "Meteor", help: "Size of the burning rock.", kind: ControlKind::Num { min: 0.6, max: 1.6, step: 0.05 } },
            Control::glow("meteor_glow", "Meteor"),
            Control { key: "fire", label: "Fireball puffs", group: "Impact", help: "Flame puffs thrown up and forward at impact.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "smoke", label: "Smoke cloud", group: "Impact", help: "Smoke billowing up from the crater.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control::glow("impact_glow", "Impact"),
            Control { key: "sparks", label: "Sparks", group: "Sparks", help: "White-hot sparks thrown up.", kind: ControlKind::Count { min: 0, max: 200 } },
            Control { key: "embers", label: "Embers", group: "Sparks", help: "Embers drifting out of the fireball.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control::glow("sparks_glow", "Sparks"),
            Control { key: "brands", label: "Burning brands", group: "Debris", help: "Brands that land and keep burning.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "rocks", label: "Rock chunks", group: "Debris", help: "Chunks of rock thrown out.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "grit", label: "Grit", group: "Debris", help: "Specks of grit thrown up.", kind: ControlKind::Count { min: 0, max: 180 } },
            Control::glow("debris_glow", "Debris"),
            Control { key: "palette", label: "Fire palette", group: "Colour", help: "Fire colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "rock", label: "Meteor rock", group: "Colour", help: "Colours of the meteor's rock.", kind: ControlKind::Palette },
            Control { key: "stone", label: "Floor stone", group: "Colour", help: "Colour of the floor debris and dust.", kind: ControlKind::Color },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const HIT: f64 = 0.62;
const FROM: [f64; 2] = [-112.0, -142.0];

// the comet: where fire is shed behind the rock, how much of the rock's speed it keeps, its sideways and upward spread, its
// life and size; the same for sparks and embers
const COMET_BACK: Span = [2.0, 8.0];
const COMET_JIT: f64 = 3.0;
const COMET_FIRE_DRAG: f64 = 0.15;
const COMET_FIRE_VX: Span = [-20.0, 20.0];
const COMET_FIRE_VY: Span = [-30.0, 10.0];
const COMET_FIRE_LIFE: Span = [0.3, 0.6];
const COMET_FIRE_SIZE: Span = [3.0, 6.0];
const COMET_SPARK_DRAG: f64 = 0.35;
const COMET_SPARK_VX: Span = [-80.0, 80.0];
const COMET_SPARK_VY: Span = [-80.0, 40.0];
const COMET_SPARK_LIFE: Span = [0.2, 0.5];
const COMET_EMBER_DRAG: f64 = 0.1;
const COMET_EMBER_VX: Span = [-30.0, 30.0];
const COMET_EMBER_VY: Span = [-40.0, 0.0];
const COMET_EMBER_LIFE: Span = [0.8, 1.6];
// the comet's floor light, which has no drawn source (radius at the start and growing by, height, strength), flame
// blades (length, width, sideways offset), how far they bend, the rock's radius
const COMET_FLOOR: (f64, f64, f64, f64) = (30.0, 40.0, 7.0, 0.5);
const BLADES: [[f64; 3]; 4] = [[36.0, 7.0, 0.0], [26.0, 7.5, -2.5], [26.0, 7.5, 2.5], [16.0, 8.0, 0.0]];
const BLADE_BEND: f64 = 3.0;
const ROCK_FLY: f64 = 6.5;
// the pixels of the meteor, of the impact, of the sparks and embers, and of the brands that can sit in one block of the
// halo's cells
const METEOR_PX: f64 = 500.0;
const IMPACT_PX: f64 = 1500.0;
const SPARK_PX: f64 = 300.0;
const DEBRIS_PX: f64 = 200.0;
// the impact: fire thrown up and forward (aim spread and lean, speed, across, height,
// life, size, how much of the upward speed it keeps and how much it is lifted by)
const FIRE_AIM: (f64, f64) = (1.3, 0.25);
const FIRE_V: Span = [50.0, 210.0];
const FIRE_X: f64 = 6.0;
const FIRE_Y: Span = [2.0, 10.0];
const FIRE_LIFE: Span = [0.5, 1.1];
const FIRE_SIZE: Span = [5.0, 9.0];
const FIRE_FLAT: (f64, f64) = (0.75, 30.0);
// the column of fire: across, height, sideways speed, rise, life, size, delay
const COLUMN_X: f64 = 6.0;
const COLUMN_Y: f64 = -6.0;
const COLUMN_VX: f64 = 14.0;
const COLUMN_VY: Span = [130.0, 220.0];
const COLUMN_LIFE: Span = [0.8, 1.2];
const COLUMN_SIZE: Span = [6.0, 8.5];
const COLUMN_DELAY: Span = [0.0, 0.12];
// the smoke cloud: distance from the middle, height, sideways speed, rise, life, size, delay
const CLOUD_D: Span = [4.0, 18.0];
const CLOUD_Y: Span = [6.0, 24.0];
const CLOUD_VX: Span = [10.0, 40.0];
const CLOUD_VY: Span = [30.0, 110.0];
const CLOUD_LIFE: Span = [1.8, 2.8];
const CLOUD_SIZE: Span = [8.0, 12.0];
const CLOUD_DELAY: Span = [0.15, 0.5];
// the dust rolling out along the floor: the same, with a push forward
const PUFF_X: Span = [4.0, 18.0];
const PUFF_Y: Span = [1.0, 5.0];
const PUFF_VX: Span = [60.0, 130.0];
const PUFF_PUSH: f64 = 10.0;
const PUFF_VY: Span = [2.0, 12.0];
const PUFF_LIFE: Span = [1.2, 2.0];
const PUFF_SIZE: Span = [5.0, 8.0];
const PUFF_DELAY: Span = [0.0, 0.06];
// sparks: aim spread and lean, speed, height, life; embers: where they start (across, up, height), speed, lift, life;
// brands: aim, speed, height, life
const SPARK_AIM: (f64, f64) = (1.3, 0.15);
const SPARK_V: Span = [100.0, 300.0];
const SPARK_Y: f64 = -4.0;
const SPARK_LIFE: Span = [0.2, 0.7];
const EMBER_AT: (f64, f64, f64) = (8.0, 6.0, -8.0);
const EMBER_V: Span = [40.0, 150.0];
const EMBER_LIFT: f64 = 70.0;
const EMBER_LIFE: Span = [1.2, 2.6];
const BRAND_AIM: Span = [-1.0, 1.05];
const BRAND_V: Span = [130.0, 240.0];
const BRAND_Y: f64 = -6.0;
const BRAND_LIFE: Span = [0.7, 1.3];
// rocks: across, sideways speed, rise, life, size, how far one is drawn from its middle; grit: aim spread and lean,
// speed, how much slower the wider it flies, across, life; dust where a rock lands
const ROCK_X: f64 = 8.0;
const ROCK_VX: Span = [-80.0, 110.0];
const ROCK_VY: Span = [140.0, 340.0];
const ROCK_LIFE: Span = [1.8, 2.8];
const ROCK_SIZE: Span = [1.0, 3.0];
const ROCK_DRAWN: f64 = 4.0;
const GRIT_AIM: (f64, f64) = (0.7, 0.15);
const GRIT_V: Span = [90.0, 270.0];
const GRIT_SLOW: f64 = 0.4;
const GRIT_X: f64 = 6.0;
const GRIT_LIFE: Span = [1.2, 2.2];
const LAND_X: f64 = 1.5;
const LAND_VX: Span = [8.0, 35.0];
const LAND_VY: Span = [2.0, 18.0];
const LAND_LIFE: Span = [0.3, 0.6];
const LAND_SIZE: Span = [1.3, 2.6];
// the crater (half-width, half-height), its lip (half-width, height), the floor ring (radius, squash, width), the flash
// (radii), the flare's length, the rock in the crater
const CRATER_RX: f64 = 36.0;
const CRATER_RY: f64 = 6.0;
const LIP_X: f64 = 40.0;
const LIP_H: f64 = 2.4;
const BAND: (f64, f64, f64) = (110.0, 0.16, 5.0);
const FLASH: (f64, f64) = (11.0, 7.0);
const FLARE: f64 = 44.0;
const CORE_R: f64 = 5.5;

// the comet's streak from the upper left, the flash and fireball at the hit, what is thrown out, the crater
fn extent(o: &Opts) -> Extent {
    let size = o.num("size");
    let on = |key: &str| o.num(key) > 0.0;
    let len = js::hypot(FROM[0], FROM[1]);
    let (ux, uy) = (-FROM[0] / len, -FROM[1] / len);
    // the flight: from `FROM` to the origin, at between 0.65 and 1.35 times the mean speed
    let (fast, slow) = (1.35 / HIT, 0.65 / HIT);
    let (vx, vy) = ([-FROM[0] * slow, -FROM[0] * fast], [-FROM[1] * slow, -FROM[1] * fast]);
    let (fx, fy) = ([FROM[0], 0.0], [FROM[1], 0.0]);
    let mut e = Extent::ZERO;
    let (mg, ig, sg, dg) = (o.num("meteor_glow"), o.num("impact_glow"), o.num("sparks_glow"), o.num("debris_glow"));
    // what throws light: the meteor (comet and core), the impact, the sparks and embers, the brands and their fires
    let (mut meteor, mut impact, mut sparks, mut debris) = (Extent::ZERO, Extent::ZERO, Extent::ZERO, Extent::ZERO);
    // the comet
    let a = js::atan2(-uy, -ux);
    let off = BLADES.iter().fold(0.0_f64, |m, b| m.max(b[2].abs()));
    let long = BLADES.iter().fold(0.0_f64, |m, b| m.max(b[0])) * 1.1;
    let wide = BLADES.iter().fold(0.0_f64, |m, b| m.max(b[1]));
    let root = Extent::new(-FROM[0] + off, -FROM[1] + off, off, off);
    meteor = meteor.union(root.plus(blade_box(0.0, 0.0, [a, a], long, wide, BLADE_BEND, 0.5, 1.6)));
    let rock = ROCK_FLY * size * 1.28 + 3.0;
    meteor = meteor.union(Extent::new(-FROM[0], -FROM[1], 0.0, 0.0).plus(Extent::new(rock, rock, rock, rock)));
    e = e.union(floor_light_reach(0.0, 0.5, COMET_FLOOR.0 + COMET_FLOOR.1, COMET_FLOOR.2, COMET_FLOOR.3 * mg));
    // what the comet sheds
    let back = COMET_BACK[1];
    let fire = [[FROM[0] - ux * back - COMET_JIT, COMET_JIT], [FROM[1] - uy * back - COMET_JIT, COMET_JIT]];
    let svx = [vx[0] * COMET_FIRE_DRAG + COMET_FIRE_VX[0], vx[1] * COMET_FIRE_DRAG + COMET_FIRE_VX[1]];
    let svy = [vy[0] * COMET_FIRE_DRAG + COMET_FIRE_VY[0], vy[1] * COMET_FIRE_DRAG + COMET_FIRE_VY[1]];
    meteor = meteor.union(fire_chain(fire[0], fire[1], svx, svy, COMET_FIRE_LIFE[1], COMET_FIRE_SIZE[1], Some(true)));
    let f = Fly::at(0.0, 0.0, COMET_SPARK_LIFE[1]).x(fx[0], fx[1]).y(fy[0], fy[1]).speed(
        [vx[0] * COMET_SPARK_DRAG + COMET_SPARK_VX[0], vx[1] * COMET_SPARK_DRAG + COMET_SPARK_VX[1]],
        [vy[0] * COMET_SPARK_DRAG + COMET_SPARK_VY[0], vy[1] * COMET_SPARK_DRAG + COMET_SPARK_VY[1]],
    );
    sparks = sparks.union(bounds::spark(&f, 0.0));
    let ex = [vx[0] * COMET_EMBER_DRAG + COMET_EMBER_VX[0], vx[1] * COMET_EMBER_DRAG + COMET_EMBER_VX[1]];
    let ey = [vy[0] * COMET_EMBER_DRAG + COMET_EMBER_VY[0], vy[1] * COMET_EMBER_DRAG + COMET_EMBER_VY[1]];
    sparks = sparks.union(ember_box(fx, fy, ex, ey, COMET_EMBER_LIFE[1]).grow(ember_r()));
    // the hit
    impact = impact.union(reach(0.0, -6.0, FLASH.0 + 1.5)).union(reach(0.0, -6.0, FLARE + 1.0));
    if on("fire") {
        for (vx, vy) in fan([-FIRE_AIM.0 + FIRE_AIM.1, FIRE_AIM.0 + FIRE_AIM.1], FIRE_V, 6) {
            let vy = [vy[0] * FIRE_FLAT.0 - FIRE_FLAT.1, vy[1] * FIRE_FLAT.0 - FIRE_FLAT.1];
            impact = impact.union(fire_chain([-FIRE_X, FIRE_X], [-FIRE_Y[1], -FIRE_Y[0]], vx, vy, FIRE_LIFE[1], FIRE_SIZE[1], Some(true)));
        }
    }
    impact = impact.union(fire_chain([-COLUMN_X, COLUMN_X], [COLUMN_Y; 2], [-COLUMN_VX, COLUMN_VX], neg(COLUMN_VY), COLUMN_LIFE[1], COLUMN_SIZE[1], Some(true)));
    if on("smoke") {
        let f = Fly::at(0.0, -(CLOUD_Y[0] + CLOUD_Y[1]) / 2.0, CLOUD_LIFE[1]).x(-CLOUD_D[1], CLOUD_D[1]).y(-(CLOUD_Y[1] - CLOUD_Y[0]) / 2.0, (CLOUD_Y[1] - CLOUD_Y[0]) / 2.0).speed([-CLOUD_VX[1], CLOUD_VX[1]], neg(CLOUD_VY));
        e = e.union(bounds::smoke(&f, CLOUD_SIZE[1], true));
    }
    let f = Fly::at(0.0, -(PUFF_Y[0] + PUFF_Y[1]) / 2.0, PUFF_LIFE[1]).x(-PUFF_X[1], PUFF_X[1]).y(-(PUFF_Y[1] - PUFF_Y[0]) / 2.0, (PUFF_Y[1] - PUFF_Y[0]) / 2.0).speed([-PUFF_VX[1] + PUFF_PUSH, PUFF_VX[1] + PUFF_PUSH], neg(PUFF_VY));
    e = e.union(bounds::smoke(&f, PUFF_SIZE[1], true));
    if on("sparks") {
        let f = Fly::at(0.0, SPARK_Y, SPARK_LIFE[1]).polar([-PI / 2.0 - SPARK_AIM.0 + SPARK_AIM.1, -PI / 2.0 + SPARK_AIM.0 + SPARK_AIM.1], SPARK_V);
        sparks = sparks.union(bounds::spark(&f, 0.0));
    }
    if on("embers") {
        let b = ember_box([-EMBER_AT.0, EMBER_AT.0], [EMBER_AT.2 - EMBER_AT.1, EMBER_AT.2 + EMBER_AT.1], [-EMBER_V[1], EMBER_V[1]], [-EMBER_V[1] - EMBER_LIFT, EMBER_V[1] - EMBER_LIFT], EMBER_LIFE[1]);
        sparks = sparks.union(b.grow(ember_r()));
    }
    if on("brands") {
        // where they land they burn: puffs, smoke and embers off a little fire
        let mut flown = Extent::ZERO;
        for (vx, vy) in fan([BRAND_AIM[0], BRAND_AIM[1]], BRAND_V, 6) {
            // a brand lands when it falls back to the floor (gravity 0.8), if its life lasts that long
            let g = 0.8 * GRAVITY;
            let land = (-vy[0] + (vy[0] * vy[0] - 2.0 * g * BRAND_Y).sqrt()) / g;
            flown = flown.union(brand_box([0.0; 2], [BRAND_Y; 2], vx, vy, BRAND_LIFE[1].min(land), 0.0));
        }
        debris = debris.union(flown.grow(8.0));
        let at = [-flown.l, flown.r];
        debris = debris.union(fire_chain(plus(at, [-1.5, 1.5]), [-1.5, 0.0], [-6.0, 6.0], [-30.0, -12.0], 0.6, 2.4, Some(false)));
        debris = debris.union(ember_box(at, [-1.5; 2], [-15.0, 15.0], [-45.0, -15.0], 1.4).grow(ember_r()));
        debris = debris.union(Extent::new(-at[0] + 11.0, 11.0, at[1] + 11.0, 11.0));
    }
    if on("rocks") {
        let f = Fly::at(0.0, -3.0, ROCK_LIFE[1]).x(-ROCK_X, ROCK_X).speed(ROCK_VX, neg(ROCK_VY));
        let landed = bounds::bits(B::CHUNK, &f, 1.0, 0.4, 0.3, ROCK_SIZE[1], ROCK_DRAWN);
        e = e.union(landed);
        let d = Fly::at(0.0, -0.5, LAND_LIFE[1]).x(-landed.l - LAND_X, landed.r + LAND_X).speed([-LAND_VX[1], LAND_VX[1]], neg(LAND_VY));
        e = e.union(bounds::dust(&d, LAND_SIZE[1]));
    }
    if on("grit") {
        let f = Fly::at(0.0, -1.0, GRIT_LIFE[1]).x(-GRIT_X, GRIT_X).polar([-PI / 2.0 - GRIT_AIM.0 + GRIT_AIM.1, -PI / 2.0 + GRIT_AIM.0 + GRIT_AIM.1], [GRIT_V[0] * (1.0 - GRIT_SLOW), GRIT_V[1]]);
        e = e.union(bounds::grit(&f, 0.0, 2.0));
    }
    // the crater, its lip and the ring that runs out over the floor
    impact = impact.union(Extent::new(CRATER_RX + 1.0, 2.0, CRATER_RX + 1.0, 5.0));
    e = e.union(Extent::new(LIP_X + 1.0, 1.0 + LIP_H.ceil() + 1.0, LIP_X + 1.0, 1.0));
    e = e.union(ellipse_reach(0.0, 0.5, BAND.0 + 1.0, BAND.0 * BAND.1 + BAND.2 + 1.0));
    // the rock cooling in it
    let core = CORE_R * size * 1.28 + 3.0;
    meteor = meteor.union(Extent::new(core, core, core, core));
    e = e.union(meteor).union(impact).union(sparks).union(debris);
    e.union(halo_reach(meteor, METEOR_PX, mg)).union(halo_reach(impact, IMPACT_PX, ig)).union(halo_reach(sparks, SPARK_PX, sg)).union(halo_reach(debris, DEBRIS_PX, dg))
}

struct Stone {
    light: u32,
    body: u32,
    shade: u32,
    dust: u32,
}
fn stone(c: u32) -> Stone {
    Stone { light: mix(scale(c, 1.35), WHITE, 0.08), body: c, shade: scale(c, 0.64), dust: mix(scale(c, 1.2), rgb(150.0, 140.0, 150.0), 0.3) }
}
fn rock(p: &mut Painter, b: &Bit, st: &Stone, outline: u32) {
    let r = 0.6 + b.s * 0.75;
    let fade = js::min(1.0, b.life / 0.5);
    let lx = js::cos(b.a) * r * 0.4;
    let ly = js::sin(b.a) * r * 0.4;
    p.shade(b.x - r - 1.0, b.y - r - 1.0, b.x + r + 1.0, b.y + r + 1.0, |x, y, out| {
        let dx = x - b.x;
        let dy = y - b.y;
        let d = js::hypot(dx * 1.15, dy);
        if d > r + 0.9 {
            return 0;
        }
        let lit = dx * lx + dy * ly;
        out.c = if d > r {
            outline
        } else if lit < -0.4 {
            st.light
        } else if lit > 0.6 {
            st.shade
        } else {
            st.body
        };
        out.a = fade;
        0
    });
}

// the flight: speeding up a touch as it falls
fn pos(tt: f64) -> [f64; 2] {
    let k = ease::in_quad(clamp01(tt / HIT)) * 0.35 + clamp01(tt / HIT) * 0.65;
    [FROM[0] * (1.0 - k), FROM[1] * (1.0 - k)]
}

struct Meteor {
    h: Vec<u32>,
    rk: Vec<u32>,
    st: Stone,
    r: Rng,
    s: f64,
    ps: Particles,
    blazes: Blazes,
    bits: Bits,
    dusted: Vec<bool>,
    glow: u32,
    // how strongly the meteor and the impact light what is round them
    meteor_glow: f64,
    impact_glow: f64,
    soot: u32,
    soot2: u32,
    outline: u32,
    ux: f64,
    uy: f64,
    t: f64,
    hit: bool,
    last: [f64; 2],
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let f = fit(&o.ramp("palette"), 9);
    let h = hot_first(&f);
    let rk = fit(&o.ramp("rock"), 4);
    let st = stone(o.color("stone"));
    let r = Rng::new(o.num("seed"));
    let s = o.num("seed") * 11.0;
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![h[1], h[2], h[4], h[5]]), ..Default::default() });
    let (meteor_glow, impact_glow) = (o.num("meteor_glow"), o.num("impact_glow"));
    ps.glow[P::SPARK as usize] = o.num("sparks_glow");
    ps.glow[P::EMBER as usize] = o.num("sparks_glow");
    ps.glow[P::BRAND as usize] = o.num("debris_glow");
    let blazes = Blazes::new(&ps);
    let glow = mix(mix(h[3], h[4], 0.5), WHITE, 0.25);
    let len = js::hypot(FROM[0], FROM[1]);
    let (ux, uy) = (-FROM[0] / len, -FROM[1] / len);
    Box::new(Meteor {
        h,
        rk,
        st,
        r,
        s,
        ps,
        blazes,
        bits: Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) }),
        dusted: Vec::new(),
        glow,
        meteor_glow,
        impact_glow,
        soot: hex("#0d0a12"),
        soot2: hex("#17121d"),
        outline: hex("#1a1422"),
        ux,
        uy,
        t: 0.0,
        hit: false,
        last: pos(0.0),
    })
}

impl Meteor {
    // the meteor: a lumpy rock, white-hot on its leading face, cracks glowing over the dark back, an outline
    #[allow(clippy::too_many_arguments)]
    // `lit` draws only its hot pixels, which light what is round them
    fn meteor(&self, p: &mut Painter, x: f64, y: f64, r0: f64, cool: f64, alpha: f64, lit: bool) {
        let (h, rk, s, ux, uy, outline) = (&self.h, &self.rk, self.s, self.ux, self.uy, self.outline);
        p.shade(x - r0 - 2.0, y - r0 - 2.0, x + r0 + 2.0, y + r0 + 2.0, |px, py, out| {
            out.a = alpha;
            let dx = px - x;
            let dy = py - y;
            let d = js::hypot(dx, dy);
            let a = js::atan2(dy, dx);
            let rr = r0 * (1.0 + 0.18 * noise(a * 2.2 + 3.0, s) + 0.1 * noise(a * 5.0, s + 1.0));
            if d > rr + 1.0 {
                return 0;
            }
            if d > rr {
                return if lit { 0 } else { outline };
            }
            let face = (dx * ux + dy * uy) / js::max(1.0, d);
            let heat = (1.0 - cool) * (face * 0.6 + 0.5 - (d / rr) * 0.25);
            if heat > 0.62 {
                return if heat > 0.85 {
                    h[0]
                } else if heat > 0.74 {
                    h[1]
                } else {
                    h[2]
                };
            }
            if heat > 0.42 {
                return h[4];
            }
            let hh = rand!((px - x).floor(), (py - y).floor(), s + 3.0);
            if hh < 0.22 * (1.0 - cool * 0.7) {
                return if (1.0 - cool) > 0.5 { h[4] } else { h[6] };
            }
            if lit {
                return 0;
            }
            if dx * -0.6 + dy * -0.8 > 0.0 {
                rk[2]
            } else if d / rr > 0.6 {
                rk[0]
            } else {
                rk[1]
            }
        });
    }
    // the crater: hot rock pooled in the dent cooling to soot, a lip of broken floor
    fn crater(&self, p: &mut Painter) {
        let (t, h, st, s) = (self.t, &self.h, &self.st, self.s);
        if t < HIT {
            return;
        }
        let a = t - HIT;
        let end = 1.0 - smooth(DUR - 1.0, DUR - 0.15, t);
        let rx = CRATER_RX * js::min(1.0, a / 0.08);
        let ry = CRATER_RY;
        let mut y = -1.0;
        while y <= 3.0 {
            let mut x = (-rx).floor();
            while x <= rx.ceil() {
                let dx = (x + 0.5) / rx;
                let dy = (y + 0.5) / ry;
                let d = (dx * dx + dy * dy).sqrt();
                if d <= 1.0 {
                    let k = rand!(x * 31.0 + y, s + 5.0);
                    let tt = js::pow(clamp01(1.0 - a / 2.6), 1.3) * (1.25 - d) - k * 0.35;
                    if tt > 0.06 {
                        let c = h[js::min(8.0, ((1.0 - js::min(1.0, tt)) * 8.0).floor()) as usize];
                        p.dot(x, y, c, end);
                    } else {
                        // the soot is dark: it throws no light
                        p.glowing(0.0, |p| p.dot(x, y, if d < 0.55 { self.soot } else { self.soot2 }, (if d < 0.95 - k * 0.3 { 1.0 } else { 1.0 - d }) * end));
                    }
                }
                x += 1.0;
            }
            y += 1.0;
        }
        // the lip: broken floor heaped round the edge, lit by the glow inside; it is stone and throws no light
        p.glowing(0.0, |p| for xi in -(LIP_X as i64)..=(LIP_X as i64) {
            let x = xi as f64;
            let e = x.abs() / LIP_X;
            let hh = if e < 0.7 { 0.0 } else { js::round(LIP_H * js::sin(((e - 0.7) / 0.3) * PI) * (0.6 + 0.4 * rand!(x, s + 7.0))) };
            let mut j = 0.0;
            while j < hh {
                p.dot(x, -1.0 - j, if j == hh - 1.0 { mix(st.light, h[4], 0.5 * clamp01(1.0 - a / 2.0)) } else { st.shade }, end);
                j += 1.0;
            }
            if hh != 0.0 && !hh.is_nan() {
                p.dot(x, 0.0, self.outline, end);
            }
        });
    }
}

impl Sim for Meteor {
    fn update(&mut self, dt: f64, o: &Opts) {
        let n = |k: &str| o.num(k) as i64;
        self.t += dt;
        let t = self.t;
        let (r, h, st, ux, uy) = (&self.r, &self.h, &self.st, self.ux, self.uy);
        if t < HIT {
            // the flight: a comet of fire shed behind, smoke, sparks, embers
            let [x, y] = pos(t);
            let vx = (x - self.last[0]) / dt;
            let vy = (y - self.last[1]) / dt;
            self.last = [x, y];
            for _ in 0..3 {
                if !r.chance(0.8 * dt * 60.0) {
                    continue;
                }
                let px = x - ux * between(r, COMET_BACK) + r.range(-COMET_JIT, COMET_JIT);
                let py = y - uy * between(r, COMET_BACK) + r.range(-COMET_JIT, COMET_JIT);
                let pvx = vx * COMET_FIRE_DRAG + between(r, COMET_FIRE_VX);
                let pvy = vy * COMET_FIRE_DRAG + between(r, COMET_FIRE_VY);
                let life = between(r, COMET_FIRE_LIFE);
                let size = between(r, COMET_FIRE_SIZE);
                let flag = if r.chance(0.65) { PF::SMOKES | PF::BIG } else { 0 };
                self.ps.spawn(P::FIRE, px, py, pvx, pvy, life, 0, size, 0.0, flag);
            }
            if r.chance(0.6 * dt * 60.0) {
                let pvx = vx * COMET_SPARK_DRAG + between(r, COMET_SPARK_VX);
                let pvy = vy * COMET_SPARK_DRAG + between(r, COMET_SPARK_VY);
                let life = between(r, COMET_SPARK_LIFE);
                self.ps.spawn(P::SPARK, x, y, pvx, pvy, life, WHITE, 1.0, 0.0, 0);
            }
            if r.chance(0.3 * dt * 60.0) {
                let pvx = vx * COMET_EMBER_DRAG + between(r, COMET_EMBER_VX);
                let pvy = vy * COMET_EMBER_DRAG + between(r, COMET_EMBER_VY);
                let life = between(r, COMET_EMBER_LIFE);
                let size = if r.chance(0.2) { 2.0 } else { 1.0 };
                self.ps.spawn(P::EMBER, x, y, pvx, pvy, life, h[3], size, 0.0, 0);
            }
        } else if !self.hit {
            self.hit = true;
            // the impact: flash, fireball thrown up and forward with the rock's momentum, a column, smoke, sparks
            for _ in 0..n("fire") {
                let a = -PI / 2.0 + r.range(-FIRE_AIM.0, FIRE_AIM.0) + FIRE_AIM.1;
                let sp = between(r, FIRE_V);
                let x = r.range(-FIRE_X, FIRE_X);
                let y = -between(r, FIRE_Y);
                let life = between(r, FIRE_LIFE);
                let size = between(r, FIRE_SIZE);
                let flag = if r.chance(0.5) { PF::SMOKES | PF::BIG } else { 0 };
                self.ps.spawn(P::FIRE, x, y, js::cos(a) * sp, js::sin(a) * sp * FIRE_FLAT.0 - FIRE_FLAT.1, life, 0, size, 0.0, flag);
            }
            for _ in 0..9 {
                let x = r.range(-COLUMN_X, COLUMN_X);
                let vx = r.range(-COLUMN_VX, COLUMN_VX);
                let vy = -between(r, COLUMN_VY);
                let life = between(r, COLUMN_LIFE);
                let size = between(r, COLUMN_SIZE);
                let delay = between(r, COLUMN_DELAY);
                self.ps.spawn(P::FIRE, x, COLUMN_Y, vx, vy, life, 0, size, delay, PF::SMOKES | PF::BIG);
            }
            for _ in 0..n("smoke") {
                let a = r.range(-PI, 0.0);
                let d = between(r, CLOUD_D);
                let y = -between(r, CLOUD_Y);
                let vx = js::cos(a) * between(r, CLOUD_VX);
                let vy = -between(r, CLOUD_VY);
                let life = between(r, CLOUD_LIFE);
                let size = between(r, CLOUD_SIZE);
                let delay = between(r, CLOUD_DELAY);
                self.ps.spawn(P::SMOKE, js::cos(a) * d, y, vx, vy, life, 0, size, delay, PF::BIG);
            }
            for _ in 0..16 {
                let s = r.sign();
                let x = s * between(r, PUFF_X);
                let y = -between(r, PUFF_Y);
                let vx = s * between(r, PUFF_VX) + PUFF_PUSH;
                let vy = -between(r, PUFF_VY);
                let life = between(r, PUFF_LIFE);
                let size = between(r, PUFF_SIZE);
                let delay = between(r, PUFF_DELAY);
                self.ps.spawn(P::SMOKE, x, y, vx, vy, life, st.dust, size, delay, PF::BIG);
            }
            for _ in 0..n("sparks") {
                let a = -PI / 2.0 + r.range(-SPARK_AIM.0, SPARK_AIM.0) + SPARK_AIM.1;
                let sp = between(r, SPARK_V);
                let life = between(r, SPARK_LIFE);
                self.ps.spawn(P::SPARK, 0.0, SPARK_Y, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..n("embers") {
                let a = r.range(0.0, TAU);
                let sp = between(r, EMBER_V);
                let life = between(r, EMBER_LIFE);
                self.ps.spawn(P::EMBER, js::cos(a) * EMBER_AT.0, EMBER_AT.2 + js::sin(a) * EMBER_AT.1, js::cos(a) * sp, js::sin(a) * sp - EMBER_LIFT, life, h[3], 1.0, 0.0, 0);
            }
            for _ in 0..n("brands") {
                let a = -PI / 2.0 + r.range(BRAND_AIM[0], BRAND_AIM[1]);
                let sp = between(r, BRAND_V);
                let life = between(r, BRAND_LIFE);
                self.ps.spawn(P::BRAND, 0.0, BRAND_Y, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..n("rocks") {
                let x = r.range(-ROCK_X, ROCK_X);
                let vx = between(r, ROCK_VX);
                let vy = -between(r, ROCK_VY);
                let life = between(r, ROCK_LIFE);
                let a = r.range(0.0, TAU);
                let va = r.range(-16.0, 16.0);
                let sz = r.int(ROCK_SIZE[0], ROCK_SIZE[1]);
                let ramp = vec![self.outline, st.shade, st.body, st.light, mix(st.light, WHITE, 0.3)];
                self.bits.add(Bit { kind: B::CHUNK, x, y: -3.0, vx, vy, g: 1.0, drag: 0.4, bounce: 0.3, life, a, va, s: sz, ramp: Some(ramp), ..Bit::default() });
                self.dusted.push(false);
            }
            for _ in 0..n("grit") {
                let u = r.range(-1.0, 1.0);
                let a = -PI / 2.0 + u * GRIT_AIM.0 + GRIT_AIM.1;
                let sp = between(r, GRIT_V) * (1.0 - GRIT_SLOW * u.abs());
                let life = between(r, GRIT_LIFE);
                let col = r.pick(&[st.light, st.body, st.body, st.shade]);
                let size = if r.chance(0.45) { 2.0 } else { 1.0 };
                self.ps.spawn(P::GRIT, u * GRIT_X, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, col, size, 0.0, 0);
            }
        }
        // Bits has no room for the JS `dusted` mark: keep it alongside, dropping what update() removes
        let keep: Vec<bool> = self.bits.list.iter().map(|b| b.life - dt > 0.0).collect();
        let mut kk = keep.iter();
        self.dusted.retain(|_| *kk.next().unwrap());
        self.bits.update(dt);
        for (i, b) in self.bits.list.iter().enumerate() {
            if b.rest && !self.dusted[i] {
                self.dusted[i] = true;
                for _ in 0..3 {
                    let x = b.x + r.range(-LAND_X, LAND_X);
                    let vx = r.sign() * between(r, LAND_VX);
                    let vy = -between(r, LAND_VY);
                    let life = between(r, LAND_LIFE);
                    let size = between(r, LAND_SIZE);
                    self.ps.spawn(P::DUST, x, -0.5, vx, vy, life, st.dust, size, 0.0, 0);
                }
            }
        }
        self.blazes.update(dt, &mut self.ps);
        let blazes = &mut self.blazes;
        self.ps.update_with(dt, |x, y| {
            let life = r.range(0.9, 1.6);
            let power = r.range(0.5, 0.85);
            blazes.add(x, y - 0.25, life, power);
        });
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let ig = self.impact_glow;
        p.glowing(ig, |p| self.crater(p));
        self.ps.glow[P::FIRE as usize] = if self.t < HIT { self.meteor_glow } else { ig };
        sim_draw(p, &mut self.ps, &self.h, Some(Pass::Back));
        p.on(Layer::Base);
        p.glowing(o.num("debris_glow"), |p| self.blazes.draw_back(p));
        p.on(Layer::Back);
        let (t, h, st) = (self.t, &self.h, &self.st);
        let k = (t - HIT) / 0.5;
        if k > 0.0 && k < 1.0 {
            band(p, 0.0, 0.5, BAND.0 * ease::out_cubic(k), BAND.1, js::max(1.0, BAND.2 * (1.0 - k)), 1.15 - k, &[st.body, st.light, h[4], h[1]], |g| js::sin(g) < 0.0, false);
        }
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let (t, h, st, glow, ux, uy, s) = (self.t, &self.h, &self.st, self.glow, self.ux, self.uy, self.s);
        let (mg, ig) = (self.meteor_glow, self.impact_glow);
        let k = (t - HIT) / 0.5;
        if k > 0.0 && k < 1.0 {
            band(p, 0.0, 0.5, BAND.0 * ease::out_cubic(k), BAND.1, js::max(1.0, BAND.2 * (1.0 - k)), 1.15 - k, &[st.body, st.light, h[4], h[1]], |g| js::sin(g) >= 0.0, k < 0.12);
        }
        for b in &self.bits.list {
            rock(p, b, st, self.outline);
        }
        if t < HIT {
            // the comet: tongues of flame streaming back off the rock, the rock, its light; the floor lights up below
            let [x, y] = pos(t);
            let nz = |rate: f64, seed: f64, off: f64| noise(t * rate + off, seed);
            floor_light(p, 0.0, 0.5, COMET_FLOOR.0 + COMET_FLOOR.1 * (t / HIT), COMET_FLOOR.2, glow, COMET_FLOOR.3 * js::pow(t / HIT, 2.0) * mg);
            p.glowing(mg, |p| {
                for (i, &[l, w, off]) in BLADES.iter().enumerate() {
                    let n = (s + i as f64) * 13.0;
                    flame_blade(p, x - uy * off, y + ux * off, -ux, -uy, l * (0.85 + 0.25 * nz(5.0, n, 0.0)), w, nz(3.0, n + 3.0, 0.0) * BLADE_BEND, &nz, n, h, LAYERS, 0.5, 1.6);
                }
                self.meteor(p, x, y, ROCK_FLY * o.num("size"), 0.0, 1.0, true);
            });
            p.glowing(0.0, |p| self.meteor(p, x, y, ROCK_FLY * o.num("size"), 0.0, 1.0, false));
        } else {
            // the core of the meteor sits half-buried in the crater, cooling
            let a = t - HIT;
            let cool = clamp01(a / 2.8);
            let end = 1.0 - smooth(DUR - 1.1, DUR - 0.2, t);
            if end > 0.0 {
                p.glowing(mg, |p| self.meteor(p, 0.0, 0.0, CORE_R * o.num("size"), cool, end, true));
                p.glowing(0.0, |p| self.meteor(p, 0.0, 0.0, CORE_R * o.num("size"), cool, end, false));
            }
        }
        self.ps.glow[P::FIRE as usize] = if t < HIT { mg } else { ig };
        sim_draw(p, &mut self.ps, &self.h, Some(Pass::Front));
        let h = &self.h;
        // the hero frame: a white-hot flash and a flare of rays
        let f = (t - HIT) / 0.08;
        if f > 0.0 && f < 1.0 {
            p.glowing(ig, |p| {
                p.circle(0.0, -6.0, FLASH.0 * (1.0 - f * 0.3) + 1.5, h[3], 1.0);
                p.circle(0.0, -6.0, FLASH.0 * (1.0 - f * 0.3), if f < 0.5 { h[1] } else { h[2] }, 1.0);
                p.circle(0.0, -6.0, FLASH.1 * (1.0 - f * 0.3), if f < 0.5 { WHITE } else { h[1] }, 1.0);
            });
        }
        let fr = (t - HIT) / 0.24;
        if fr > 0.0 && fr < 1.0 {
            p.glowing(ig, |p| flare(p, 0.0, -6.0, FLARE * js::pow(1.0 - fr, 1.4), 1.0 - fr, &[h[6], h[4], h[2], h[1]]));
        }
    }
}
