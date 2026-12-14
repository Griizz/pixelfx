// The rocks, grit, rolling floor dust and dust column are adapted from Sprite Fusion's open-source explosion
// (https://www.spritefusion.com/pixel-art-vfx/explosion), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bits_update, chunk, crack_reach, draw_cracks, front_crescent, make_cracks, rock, rock_shape, star, star_r, stone, Crack, CrackOpts, RockExtra, Spike, Stone, SOOT};
use pixelfx::core::bounds::{dust, ellipse_reach, flake, grit, halo_reach, reach, smoke, spark, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Ground slam",
        desc: "Something lands hard: the floor flashes and cracks, two crescent shock waves race out along it, a dust wave and a tall dust cloud rise, rocks erupt, bounce and settle.",
        tags: &["impact", "ground", "slam", "shockwave", "quake", "rocks", "dust", "one-shot"],
        canvas: reach!(extent),
        duration: D,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#2a1712", "#5e2c1c", "#a4502a", "#e8893a", "#ffc764", "#fff0b4", "#ffffff"], "stone": "#4a3f69", "reach": 104, "cracks": 10, "sparks": 56, "rocks": 20, "grit": 110, "cloud": 28, "bank": 10, "flakes": 26, "shock_glow": 1, "floor_glow": 1, "sparks_glow": 1, "seed": 5 }"##,
        controls: &[
            Control { key: "reach", label: "Shock reach", group: "Shock waves", help: "How far the crescent shock waves race along the floor.", kind: ControlKind::Num { min: 40.0, max: 130.0, step: 2.0 } },
            Control::glow("shock_glow", "Shock waves"),
            Control { key: "cracks", label: "Floor cracks", group: "Floor", help: "Cracks splitting the floor.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control::glow("floor_glow", "Floor"),
            Control { key: "sparks", label: "Sparks", group: "Sparks", help: "Sparks flying off the stone.", kind: ControlKind::Count { min: 0, max: 120 } },
            Control::glow("sparks_glow", "Sparks"),
            Control { key: "rocks", label: "Rocks", group: "Debris", help: "Rocks that erupt, bounce and settle.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "grit", label: "Grit", group: "Debris", help: "A fan of floor bits.", kind: ControlKind::Count { min: 0, max: 250 } },
            Control { key: "cloud", label: "Dust column", group: "Dust", help: "Puffs of the tall dust cloud.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "bank", label: "Dust bank", group: "Dust", help: "A heavy bank of dust at the foot.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "flakes", label: "Fine dust", group: "Dust", help: "Fine dust settling out of the cloud.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "palette", label: "Flash palette", group: "Colour", help: "Colours of the flash and sparks, dark to bright.", kind: ControlKind::Palette },
            Control { key: "stone", label: "Stone colour", group: "Colour", help: "Colour of the rocks and dust.", kind: ControlKind::Color },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const D: f64 = 3.2;
const WAVE: f64 = 0.6; // seconds for the shock fronts to run out
// the crater's cells across and depth, and the cracks
const CRATER_X: (i32, i32) = (-12, 11);
const CRATER_DEEP: f64 = 2.6;
const CRACKS: CrackOpts = CrackOpts { len: [22.0, 58.0], dive: 0.55, max_y: 22.0, forks: 0.7, x0: [2.0, 9.0] };
// a front's height (`CREST_H.0 + CREST_H.1` at most) and thickness; the ring band's squash
const CREST_H: (f64, f64) = (6.0, 28.0);
const CREST_W: (f64, f64) = (1.5, 5.0);
const BAND_SY: f64 = 0.16;
const BAND_TH: f64 = 4.0;
// the flash: the long flat rays, the star's two beats of (scale, thickness) round a heart, the floor's ellipse, the
// light along the floor (half length, radius) and the light that outlasts the flash (y, radius)
const BURST_FLAT: [f64; 2] = [34.0, 40.0];
const BURST_W: f64 = 1.9;
const BURST_BEATS: [(f64, f64); 2] = [(1.0, 1.0), (1.25, 0.5)];
const BURST_HEART: f64 = 2.4;
const FLASH: (f64, f64) = (30.0, 4.5);
const FLOOR_GLOW: (f64, f64) = (80.0, 10.0);
const LIGHT: (f64, f64) = (-12.0, 96.0);
// the pixels a front, the flash, the cracks (per ten) and a spark can put inside one block of the halo's cells
const FRONT_PX: f64 = 150.0;
const FLASH_PX: f64 = 500.0;
const CRACK_PX: f64 = 250.0;
const SPARK_PX: f64 = 3.0;
// sparks: `LOW_SPARKS` skitter along the floor at `LOW_FAN` off it, the rest fly up at `-PI / 2 ± HIGH_FAN`
const LOW_SPARKS: usize = 14;
const LOW_FAN: [f64; 2] = [0.04, 0.6];
const HIGH_FAN: f64 = 1.15;
const LOW_V: [f64; 2] = [150.0, 380.0];
const HIGH_V: [f64; 2] = [200.0, 500.0];
const SPARK_X: f64 = 4.0;
const LOW_LIFE: [f64; 2] = [0.2, 0.5];
const HIGH_LIFE: [f64; 2] = [0.25, 0.65];
// rocks: the first `HEAVY` are size `HEAVY_S` at `HEAVY_V`, the rest up to `LIGHT_S` at `ROCK_V` (`ROCK_SLOW` of it above 2)
const HEAVY: usize = 3;
const HEAVY_S: f64 = 4.0;
const LIGHT_S: f64 = 3.0;
const HEAVY_V: [f64; 2] = [110.0, 190.0];
const ROCK_V: [f64; 2] = [170.0, 380.0];
const ROCK_SLOW: f64 = 0.8;
const ROCK_FAN: f64 = 0.5;
const ROCK_X: f64 = 7.0;
const ROCK_LIFE: [f64; 2] = [1.9, 2.7];
const ROCK_G: f64 = 1.0;
const ROCK_DRAG: f64 = 0.4;
const ROCK_BOUNCE: f64 = 0.38;
// the dust a landing rock kicks: `LAND_X` off the rock, size scaled by `0.7 + LAND_S s`
const LAND_X: f64 = 1.5;
const LAND_VX: [f64; 2] = [8.0, 35.0];
const LAND_VY: [f64; 2] = [2.0, 16.0];
const LAND_LIFE: [f64; 2] = [0.3, 0.65];
const LAND_SIZE: [f64; 2] = [1.3, 2.4];
const LAND_S: f64 = 0.25;
// grit fans out at `-PI / 2 ± GRIT_FAN`, from `±GRIT_X`
const GRIT_FAN: f64 = 0.65;
const GRIT_V: [f64; 2] = [110.0, 380.0];
const GRIT_X: f64 = 6.0;
const GRIT_LIFE: [f64; 2] = [1.0, 2.2];
// the dust column: the first `CORE` puffs rise from `CORE_X` at `CORE_VX`, the rest from `CLOUD_X` out at `CLOUD_VX`
// and at `CLOUD_SLOW` of the rise `CLOUD_VY`; the bank at the foot; the fine dust
const CORE: usize = 14;
const CORE_X: f64 = 5.0;
const CORE_VX: f64 = 12.0;
const CLOUD_X: [f64; 2] = [4.0, 12.0];
const CLOUD_Y: [f64; 2] = [2.0, 10.0];
const CLOUD_VX: [f64; 2] = [14.0, 38.0];
const CLOUD_VY: [f64; 2] = [50.0, 130.0];
const CLOUD_SLOW: [f64; 2] = [0.3, 0.6];
const CLOUD_LIFE: [f64; 2] = [1.9, 2.7];
const CORE_SIZE: [f64; 2] = [4.5, 9.0];
const CLOUD_SIZE: [f64; 2] = [4.0, 7.5];
const BANK_X: [f64; 2] = [2.0, 14.0];
const BANK_Y: [f64; 2] = [2.0, 6.0];
const BANK_VX: [f64; 2] = [20.0, 70.0];
const BANK_VY: [f64; 2] = [4.0, 20.0];
const BANK_LIFE: [f64; 2] = [1.4, 2.3];
const BANK_SIZE: [f64; 2] = [6.0, 9.0];
const FLAKE_X: f64 = 22.0;
const FLAKE_Y: [f64; 2] = [14.0, 80.0];
const FLAKE_VX: f64 = 12.0;
const FLAKE_VY: [f64; 2] = [-10.0, 4.0];
const FLAKE_LIFE: [f64; 2] = [1.2, 2.0];
// what the racing fronts throw, from `fr - FRONT_BACK` (smoke) or `fr - FRONT_DUST_X` (dust) behind the crest: smoke,
// dust at `FRONT_DUST_Y` of the crest's height, grit and sparks at the crest
const FRONT_BACK: [f64; 2] = [1.0, 7.0];
const FRONT_SMOKE_Y: [f64; 2] = [0.5, 3.0];
const FRONT_SMOKE_VX: [f64; 2] = [15.0, 70.0];
const FRONT_SMOKE_VY: [f64; 2] = [2.0, 12.0];
const FRONT_SMOKE_LIFE: [f64; 2] = [1.0, 2.1];
const FRONT_SMOKE_SIZE: [f64; 2] = [2.5, 6.5];
const FRONT_DUST_X: [f64; 2] = [0.0, 3.0];
const FRONT_DUST_Y: [f64; 2] = [0.3, 0.9];
const FRONT_DUST_VX: [f64; 2] = [-15.0, 25.0];
const FRONT_DUST_VY: [f64; 2] = [8.0, 35.0];
const FRONT_DUST_LIFE: [f64; 2] = [0.3, 0.6];
const FRONT_DUST_SIZE: [f64; 2] = [1.2, 2.4];
const FRONT_GRIT_VX: [f64; 2] = [10.0, 60.0];
const FRONT_GRIT_VY: [f64; 2] = [40.0, 140.0];
const FRONT_GRIT_LIFE: [f64; 2] = [0.5, 1.0];
const FRONT_SPARK_VX: [f64; 2] = [60.0, 200.0];
const FRONT_SPARK_VY: [f64; 2] = [30.0, 160.0];
const FRONT_SPARK_LIFE: [f64; 2] = [0.12, 0.3];

// where a front is when the wave is `u` of the way out (`u` is `(t - 0.015) / WAVE`), for a `reach` option
fn front_at(reach: f64, u: f64) -> f64 {
    7.0 + (reach - 7.0) * ease::out_cubic(clamp01(u))
}
// the fronts throw things only while they run (`u < 1`), sparks only while `u < FRONT_SPARK_U`; the extent takes the
// wave in `FRONT_STEPS` slices, each at its fastest throw and furthest front
const FRONT_SPARK_U: f64 = 0.45;
const FRONT_STEPS: usize = 16;

// the crater and cracks, the fronts (out to the `reach` option), the flash and lights, and everything thrown: sparks,
// rocks, grit, the dust column and bank, fine dust, and what the fronts and landing rocks kick up
fn extent(o: &Opts) -> Extent {
    let reach_o = o.num("reach");
    let (shg, flg, spg) = (o.num("shock_glow"), o.num("floor_glow"), o.num("sparks_glow"));
    let h = CREST_H.0 + CREST_H.1;
    let mut e = Extent::new(-CRATER_X.0 as f64 + 0.5, 2.5, CRATER_X.1 as f64 + 1.5, js::round(CRATER_DEEP) + 0.5);
    let cracks = crack_reach(CRACKS.len[1], CRACKS.x0[1], CRACKS.max_y);
    e = e.union(cracks).union(halo_reach(cracks, CRACK_PX * js::max(1.0, o.num("cracks") / 10.0), flg));
    e = e.union(ellipse_reach(0.0, 0.5, reach_o + 1.0, (reach_o + 1.0) * BAND_SY + BAND_TH));
    let front = Extent::new(reach_o + 1.5, h + 1.0, reach_o + 1.5, 0.5);
    e = e.union(front).union(halo_reach(front, FRONT_PX, shg));
    let mut flash = ellipse_reach(0.0, 0.0, FLASH.0, FLASH.1);
    for beat in BURST_BEATS {
        flash = flash.union(Extent::point(0.0, -1.0).grow(star_r(BURST_FLAT[1], BURST_W, beat.0, beat.1, BURST_HEART)));
    }
    e = e.union(flash).union(halo_reach(flash, FLASH_PX, shg));
    e = e.union(Extent::new(FLOOR_GLOW.0 + FLOOR_GLOW.1 + 0.5, FLOOR_GLOW.1 + 0.5, FLOOR_GLOW.0 + FLOOR_GLOW.1 + 0.5, FLOOR_GLOW.1 + 0.5)).union(reach(0.0, LIGHT.0, LIGHT.1));
    let low = |a: [f64; 2]| spark(&Fly::at(0.0, -1.0, LOW_LIFE[1]).x(-SPARK_X, SPARK_X).polar(a, LOW_V), 0.0);
    let high = Fly::at(0.0, -1.0, HIGH_LIFE[1]).x(-SPARK_X, SPARK_X).polar([-PI / 2.0 - HIGH_FAN, -PI / 2.0 + HIGH_FAN], HIGH_V);
    let mut sparks = low([-LOW_FAN[1], -LOW_FAN[0]]).union(low([PI + LOW_FAN[0], PI + LOW_FAN[1]])).union(spark(&high, 0.0));
    let heavy = Fly::at(0.0, -2.0, ROCK_LIFE[1]).x(-ROCK_X, ROCK_X).polar([-PI / 2.0 - ROCK_FAN, -PI / 2.0 + ROCK_FAN], HEAVY_V);
    let light = Fly::at(0.0, -2.0, ROCK_LIFE[1]).x(-ROCK_X, ROCK_X).polar([-PI / 2.0 - ROCK_FAN, -PI / 2.0 + ROCK_FAN], ROCK_V);
    let big = Fly::at(0.0, -2.0, ROCK_LIFE[1]).x(-ROCK_X, ROCK_X).polar([-PI / 2.0 - ROCK_FAN, -PI / 2.0 + ROCK_FAN], [ROCK_V[0] * ROCK_SLOW, ROCK_V[1] * ROCK_SLOW]);
    let rocks = chunk(&heavy, ROCK_G, ROCK_DRAG, ROCK_BOUNCE, HEAVY_S).union(chunk(&light, ROCK_G, ROCK_DRAG, ROCK_BOUNCE, 2.0)).union(chunk(&big, ROCK_G, ROCK_DRAG, ROCK_BOUNCE, LIGHT_S));
    let kicks = Fly::at(0.0, -0.5, LAND_LIFE[1]).x(-rocks.l - LAND_X, rocks.r + LAND_X).speed([-LAND_VX[1], LAND_VX[1]], [-LAND_VY[1], -LAND_VY[0]]);
    let grits = Fly::at(0.0, -1.0, GRIT_LIFE[1]).x(-GRIT_X, GRIT_X).polar([-PI / 2.0 - GRIT_FAN, -PI / 2.0 + GRIT_FAN], GRIT_V);
    let cloud = Fly::at(0.0, 0.0, CLOUD_LIFE[1]).x(-CLOUD_X[1], CLOUD_X[1]).y(-CLOUD_Y[1], -CLOUD_Y[0]).speed([-CLOUD_VX[1], CLOUD_VX[1]], [-CLOUD_VY[1], -CLOUD_VY[0] * CLOUD_SLOW[0]]);
    let bank = Fly::at(0.0, 0.0, BANK_LIFE[1]).x(-BANK_X[1], BANK_X[1]).y(-BANK_Y[1], -BANK_Y[0]).speed([-BANK_VX[1], BANK_VX[1]], [-BANK_VY[1], -BANK_VY[0]]);
    let flakes = Fly::at(0.0, 0.0, FLAKE_LIFE[1]).x(-FLAKE_X, FLAKE_X).y(-FLAKE_Y[1], -FLAKE_Y[0]).speed([-FLAKE_VX, FLAKE_VX], FLAKE_VY);
    // what the fronts throw leaves from the crest, and the right one throws outward: slice by slice, then mirrored
    let mut right = Extent::point(0.0, 0.0);
    let mut spray = Extent::point(0.0, 0.0);
    for i in 0..FRONT_STEPS {
        let (u0, u1) = (i as f64 / FRONT_STEPS as f64, (i + 1) as f64 / FRONT_STEPS as f64);
        let (f0, f1) = (front_at(reach_o, u0), front_at(reach_o, u1));
        let (slow, fast) = (1.0 - u1, 1.0 - u0);
        let span = f1 - f0;
        let [h_hi, h_lo] = [crest(u0)[0], crest(u1)[0]];
        let smoke_f = Fly::at(f0, 0.0, FRONT_SMOKE_LIFE[1]).x(-FRONT_BACK[1], span - FRONT_BACK[0]).y(-FRONT_SMOKE_Y[1], -FRONT_SMOKE_Y[0]).speed([FRONT_SMOKE_VX[0] * slow, FRONT_SMOKE_VX[1] * fast], [-FRONT_SMOKE_VY[1], -FRONT_SMOKE_VY[0]]);
        let dust_f = Fly::at(f0, 0.0, FRONT_DUST_LIFE[1]).x(-FRONT_DUST_X[1], span - FRONT_DUST_X[0]).y(-FRONT_DUST_Y[1] * h_hi, -FRONT_DUST_Y[0] * h_lo).speed(FRONT_DUST_VX, [-FRONT_DUST_VY[1], -FRONT_DUST_VY[0]]);
        let grit_f = Fly::at(f0, -1.0, FRONT_GRIT_LIFE[1]).x(0.0, span).speed(FRONT_GRIT_VX, [-FRONT_GRIT_VY[1] * fast, -FRONT_GRIT_VY[0] * slow]);
        right = right
            .union(smoke(&smoke_f, FRONT_SMOKE_SIZE[1] * (1.0 - 0.4 * u0), true))
            .union(dust(&dust_f, FRONT_DUST_SIZE[1]))
            .union(grit(&grit_f, 0.0, 1.0));
        if u0 < FRONT_SPARK_U {
            let spark_f = Fly::at(f0, -1.0, FRONT_SPARK_LIFE[1]).x(0.0, span).speed(FRONT_SPARK_VX, [-FRONT_SPARK_VY[1], -FRONT_SPARK_VY[0]]);
            let s = spark(&spark_f, 0.0);
            right = right.union(s);
            spray = spray.union(s);
        }
    }
    let fronts = right.union(Extent::new(right.r, right.t, right.l, right.b));
    sparks = sparks.union(spray).union(Extent::new(spray.r, spray.t, spray.l, spray.b));
    e = e.union(halo_reach(sparks, SPARK_PX, spg));
    e.union(rocks)
        .union(dust(&kicks, LAND_SIZE[1] * (0.7 + HEAVY_S * LAND_S)))
        .union(grit(&grits, 0.0, 2.0))
        .union(smoke(&cloud, CORE_SIZE[1], true))
        .union(smoke(&bank, BANK_SIZE[1], true))
        .union(flake(&flakes))
        .union(fronts)
}

// the dent: the floor's edge caves into a shallow dish, its bottom glowing while hot, lips thrown up either side
fn crater(p: &mut Painter, st: &Stone, hot: f64, c: &[u32], k: f64) {
    for xi in CRATER_X.0..=CRATER_X.1 {
        let x = xi as f64;
        let q = (x + 0.5).abs() / 12.0;
        let dep = js::round(CRATER_DEEP * (1.0 - q * q));
        if q < 0.84 {
            let mut y = 0.0;
            while y < dep {
                p.dot(x, y, SOOT, k);
                y += 1.0;
            }
            p.dot(x, dep, if hot > 0.5 { c[5] } else if hot > 0.2 { c[4] } else { st.lip }, k);
        } else {
            p.dot(x, -1.0, if q > 0.93 { st.light } else { st.lip }, k);
            if q < 0.9 {
                p.dot(x, -2.0, st.light, k * 0.8);
            }
        }
    }
}

fn heat(t: f64) -> f64 {
    js::pow(clamp01(1.0 - t / 0.8), 1.4)
}
// a front's height and thickness
fn crest(u: f64) -> [f64; 2] {
    [CREST_H.0 + CREST_H.1 * js::pow(1.0 - u, 0.75), CREST_W.0 + CREST_W.1 * js::pow(1.0 - u, 0.9)]
}

struct Ember {
    x: f64,
    y: f64,
    life: f64,
    ph: f64,
}

struct GroundSlam {
    c: Vec<u32>,
    st: Stone,
    reach: f64,
    r: Rng,
    ps: Particles,
    bits: Bits,
    extra: Vec<RockExtra>,
    lights: Lights,
    shg: f64,
    flg: f64,
    hot: [u32; 4],
    dust_lit: u32,
    cracks: Vec<Crack>,
    burst: Vec<Spike>,
    embers: Vec<Ember>,
    acc: [f64; 2],
    t: f64,
}

impl GroundSlam {
    fn front(&self, t: f64) -> f64 {
        front_at(self.reach, (t - 0.015) / WAVE)
    }
    fn ring(&self, p: &mut Painter, back: bool) {
        let (c, st, t) = (&self.c, &self.st, self.t);
        let u = clamp01((t - 0.015) / (WAVE + 0.1));
        if t < 0.015 || u >= 0.9 {
            return;
        }
        let ramp = if u < 0.35 { [c[3], c[4], c[5], c[6]] } else { [st.body, st.light, c[4], c[5]] };
        band(
            p,
            0.0,
            0.5,
            self.front(t) + 1.0,
            0.16,
            js::max(1.0, 4.0 * js::pow(1.0 - u, 0.8)),
            if u < 0.55 { 1.1 } else { (0.9 - u) / 0.35 },
            &ramp,
            |g| (js::sin(g) < 0.0) == back,
            t < 0.09,
        );
    }
    fn fronts(&self, p: &mut Painter) {
        let (c, st, t) = (&self.c, &self.st, self.t);
        let u = clamp01((t - 0.03) / (WAVE + 0.16));
        if t < 0.03 || u >= 1.0 {
            return;
        }
        let fr = self.front(t);
        let [h, w] = crest(u);
        let k = if u < 0.7 { 1.0 } else { (1.0 - u) / 0.3 };
        let cols = if u < 0.14 {
            [WHITE, c[6], c[5]]
        } else if u < 0.34 {
            [c[6], c[5], c[4]]
        } else if u < 0.55 {
            [c[5], c[4], st.lip]
        } else {
            [st.lip, st.light, st.dust]
        };
        for s in [-1.0, 1.0] {
            p.glowing(self.shg * (1.0 - u), |p| front_crescent(p, s * fr, s, h, w, cols, k));
        }
    }
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let st = stone(o.color("stone"));
    let reach = o.num("reach");
    let r = Rng::new(o.num("seed"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[6], c[5], c[4], c[3]]), ..Default::default() });
    let mut bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    let (shg, flg) = (o.num("shock_glow"), o.num("floor_glow"));
    ps.glow[P::SPARK as usize] = o.num("sparks_glow");
    let mut lights = Lights::new();
    let hot = [WHITE, c[5], c[4], c[3]];
    let dust_lit = mix(st.dust, WHITE, 0.2);
    let cracks = make_cracks(&r, o.num("cracks") as usize, CRACKS);
    // the flash: a flat half-star hugging the floor, long rays along it, short ones up
    let mut burst = Vec::new();
    burst.push(Spike { a: -0.07, len: r.range(BURST_FLAT[0], BURST_FLAT[1]), w: BURST_W });
    burst.push(Spike { a: PI + 0.07, len: r.range(BURST_FLAT[0], BURST_FLAT[1]), w: BURST_W });
    let a = -0.42 + r.range(-0.08, 0.08);
    burst.push(Spike { a, len: r.range(15.0, 20.0), w: 1.5 });
    let a = -PI + 0.42 + r.range(-0.08, 0.08);
    burst.push(Spike { a, len: r.range(15.0, 20.0), w: 1.5 });
    let a = -PI / 2.0 + r.range(-0.15, 0.15);
    burst.push(Spike { a, len: r.range(18.0, 24.0), w: 1.7 });
    let a = -1.05 + r.range(-0.1, 0.1);
    burst.push(Spike { a, len: r.range(10.0, 14.0), w: 1.2 });
    let a = -PI + 1.05 + r.range(-0.1, 0.1);
    burst.push(Spike { a, len: r.range(10.0, 14.0), w: 1.2 });
    // embers caught in the cracks, flickering as they cool
    let mut embers = Vec::new();
    for cr in &cracks {
        for &[x, y, d] in &cr.pts {
            if d > 3.0 && d < 32.0 && r.chance(0.25) {
                let life = r.range(0.8, 2.2);
                let ph = r.range(0.0, TAU);
                embers.push(Ember { x, y, life, ph });
            }
        }
    }

    // contact: light floods out, sparks fly off the stone and skitter along the floor
    lights.add(0.0, LIGHT.0, LIGHT.1, c[4], 0.6 * shg, 0.6);
    for i in 0..o.num("sparks") as usize {
        let low = i < LOW_SPARKS;
        let s = r.sign();
        let a = if low {
            if s > 0.0 {
                -r.range(LOW_FAN[0], LOW_FAN[1])
            } else {
                PI + r.range(LOW_FAN[0], LOW_FAN[1])
            }
        } else {
            -PI / 2.0 + r.range(-HIGH_FAN, HIGH_FAN)
        };
        let sp = if low { r.range(LOW_V[0], LOW_V[1]) } else { r.range(HIGH_V[0], HIGH_V[1]) };
        let x = r.range(-SPARK_X, SPARK_X);
        let life = if low { r.range(LOW_LIFE[0], LOW_LIFE[1]) } else { r.range(HIGH_LIFE[0], HIGH_LIFE[1]) };
        let delay = if low { 0.0 } else { r.range(0.0, 0.05) };
        ps.spawn(P::SPARK, x, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, delay, 0);
    }
    // rocks erupt from the dent: three heavy ones that barely clear it, the rest thrown high
    let mut extra = Vec::new();
    for i in 0..o.num("rocks") as usize {
        let s = if i < HEAVY { HEAVY_S } else { r.int(1.0, LIGHT_S) };
        let a = -PI / 2.0 + r.range(-ROCK_FAN, ROCK_FAN);
        let sp = if s > LIGHT_S { r.range(HEAVY_V[0], HEAVY_V[1]) } else { r.range(ROCK_V[0], ROCK_V[1]) * (if s > 2.0 { ROCK_SLOW } else { 1.0 }) };
        let x = r.range(-ROCK_X, ROCK_X);
        let life = r.range(ROCK_LIFE[0], ROCK_LIFE[1]);
        let ba = r.range(0.0, TAU);
        let va = r.range(-14.0, 14.0);
        let pts = rock_shape(&r, 6);
        bits.add(Bit { kind: B::CHUNK, x, y: -2.0, vx: js::cos(a) * sp, vy: js::sin(a) * sp, g: ROCK_G, drag: ROCK_DRAG, bounce: ROCK_BOUNCE, life, a: ba, va, s, ..Bit::default() });
        extra.push(RockExtra { pts, pvy: 0.0 });
    }
    // grit: a fan of floor bits that bounce once and settle
    for _ in 0..o.num("grit") as usize {
        let u = r.range(-1.0, 1.0);
        let a = -PI / 2.0 + u * GRIT_FAN;
        let sp = r.range(GRIT_V[0], GRIT_V[1]) * (1.0 - 0.35 * u.abs());
        let life = r.range(GRIT_LIFE[0], GRIT_LIFE[1]);
        let col = r.pick(&[st.light, st.body, st.body, st.shade, st.shade, st.lip]);
        let size = if r.chance(0.35) { 2.0 } else { 1.0 };
        ps.spawn(P::GRIT, u * GRIT_X, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, col, size, 0.0, 0);
    }
    // the dust cloud: a column that shoots up and spreads at the top, lit on top, and a heavy bank at its foot
    for i in 0..o.num("cloud") as usize {
        let core = i < CORE;
        let s = r.sign();
        let x = if core { r.range(-CORE_X, CORE_X) } else { s * r.range(CLOUD_X[0], CLOUD_X[1]) };
        let y = -r.range(CLOUD_Y[0], CLOUD_Y[1]);
        let vx = if core { r.range(-CORE_VX, CORE_VX) } else { s * r.range(CLOUD_VX[0], CLOUD_VX[1]) };
        let vy = -r.range(CLOUD_VY[0], CLOUD_VY[1]) * (if core { 1.0 } else { r.range(CLOUD_SLOW[0], CLOUD_SLOW[1]) });
        let life = r.range(CLOUD_LIFE[0], CLOUD_LIFE[1]);
        let col = if r.chance(0.35) { dust_lit } else { st.dust };
        let size = if core { r.range(CORE_SIZE[0], CORE_SIZE[1]) } else { r.range(CLOUD_SIZE[0], CLOUD_SIZE[1]) };
        let delay = r.range(0.02, 0.22);
        ps.spawn(P::SMOKE, x, y, vx, vy, life, col, size, delay, PF::BIG);
    }
    for _ in 0..o.num("bank") as usize {
        let s = r.sign();
        let x = s * r.range(BANK_X[0], BANK_X[1]);
        let y = -r.range(BANK_Y[0], BANK_Y[1]);
        let vx = s * r.range(BANK_VX[0], BANK_VX[1]);
        let vy = -r.range(BANK_VY[0], BANK_VY[1]);
        let life = r.range(BANK_LIFE[0], BANK_LIFE[1]);
        let size = r.range(BANK_SIZE[0], BANK_SIZE[1]);
        let delay = r.range(0.0, 0.08);
        ps.spawn(P::SMOKE, x, y, vx, vy, life, st.dust, size, delay, PF::BIG);
    }
    // fine dust settling out of the cloud while it hangs
    for _ in 0..o.num("flakes") as usize {
        let x = r.range(-FLAKE_X, FLAKE_X);
        let y = -r.range(FLAKE_Y[0], FLAKE_Y[1]);
        let vx = r.range(-FLAKE_VX, FLAKE_VX);
        let vy = r.range(FLAKE_VY[0], FLAKE_VY[1]);
        let life = r.range(FLAKE_LIFE[0], FLAKE_LIFE[1]);
        let col = if r.chance(0.5) { st.lip } else { dust_lit };
        let size = r.range(0.5, 1.2);
        let delay = r.range(0.25, 1.0);
        ps.spawn(P::FLAKE, x, y, vx, vy, life, col, size, delay, 0);
    }
    let acc = [r.next(), r.next()];
    Box::new(GroundSlam { c, st, reach, r, ps, bits, extra, lights, shg, flg, hot, dust_lit, cracks, burst, embers, acc, t: 0.0 })
}

impl Sim for GroundSlam {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let st = self.st;
        let dust_lit = self.dust_lit;
        // dust kicked up behind the racing fronts, and spray off their crests
        let u = clamp01((t - 0.015) / WAVE);
        if u > 0.0 && u < 1.0 {
            let fr = self.front(t);
            let [h, _] = crest(u);
            let r = &self.r;
            for k in 0..2 {
                let s = if k == 1 { 1.0 } else { -1.0 };
                self.acc[k] += dt * 120.0 * (1.0 - u * 0.7);
                while self.acc[k] > 1.0 {
                    let x = s * (fr - r.range(FRONT_BACK[0], FRONT_BACK[1]));
                    let y = -r.range(FRONT_SMOKE_Y[0], FRONT_SMOKE_Y[1]);
                    let vx = s * r.range(FRONT_SMOKE_VX[0], FRONT_SMOKE_VX[1]) * (1.0 - u);
                    let vy = -r.range(FRONT_SMOKE_VY[0], FRONT_SMOKE_VY[1]);
                    let life = r.range(FRONT_SMOKE_LIFE[0], FRONT_SMOKE_LIFE[1]);
                    let col = if r.chance(0.3) { dust_lit } else { st.dust };
                    let size = r.range(FRONT_SMOKE_SIZE[0], FRONT_SMOKE_SIZE[1]) * (1.0 - 0.4 * u);
                    self.ps.spawn(P::SMOKE, x, y, vx, vy, life, col, size, 0.0, PF::BIG);
                    if r.chance(0.5) {
                        let x = s * (fr - r.range(FRONT_DUST_X[0], FRONT_DUST_X[1]));
                        let y = -r.range(FRONT_DUST_Y[0], FRONT_DUST_Y[1]) * h;
                        let vx = s * r.range(FRONT_DUST_VX[0], FRONT_DUST_VX[1]);
                        let vy = -r.range(FRONT_DUST_VY[0], FRONT_DUST_VY[1]);
                        let life = r.range(FRONT_DUST_LIFE[0], FRONT_DUST_LIFE[1]);
                        let col = if r.chance(0.5) { dust_lit } else { st.dust };
                        let size = r.range(FRONT_DUST_SIZE[0], FRONT_DUST_SIZE[1]);
                        self.ps.spawn(P::DUST, x, y, vx, vy, life, col, size, 0.0, 0);
                    }
                    if r.chance(0.4) {
                        let vx = s * r.range(FRONT_GRIT_VX[0], FRONT_GRIT_VX[1]);
                        let vy = -r.range(FRONT_GRIT_VY[0], FRONT_GRIT_VY[1]) * (1.0 - u);
                        let life = r.range(FRONT_GRIT_LIFE[0], FRONT_GRIT_LIFE[1]);
                        let col = r.pick(&[st.light, st.body, st.lip]);
                        self.ps.spawn(P::GRIT, s * fr, -1.0, vx, vy, life, col, 1.0, 0.0, 0);
                    }
                    if u < 0.45 && r.chance(0.2) {
                        let vx = s * r.range(FRONT_SPARK_VX[0], FRONT_SPARK_VX[1]);
                        let vy = -r.range(FRONT_SPARK_VY[0], FRONT_SPARK_VY[1]);
                        let life = r.range(FRONT_SPARK_LIFE[0], FRONT_SPARK_LIFE[1]);
                        self.ps.spawn(P::SPARK, s * fr, -1.0, vx, vy, life, WHITE, 1.0, 0.0, 0);
                    }
                    self.acc[k] -= 1.0;
                }
            }
        }
        bits_update(&mut self.bits, &mut self.extra, dt);
        // rocks that land hard kick up dust
        let r = &self.r;
        for (b, e) in self.bits.list.iter().zip(self.extra.iter_mut()) {
            if e.pvy > 70.0 && b.vy <= 0.0 {
                let n = if e.pvy > 200.0 { 3 } else { 2 };
                for _ in 0..n {
                    let x = b.x + r.range(-LAND_X, LAND_X);
                    let vx = r.sign() * r.range(LAND_VX[0], LAND_VX[1]);
                    let vy = -r.range(LAND_VY[0], LAND_VY[1]);
                    let life = r.range(LAND_LIFE[0], LAND_LIFE[1]);
                    let size = r.range(LAND_SIZE[0], LAND_SIZE[1]) * (0.7 + b.s * LAND_S);
                    self.ps.spawn(P::DUST, x, -0.5, vx, vy, life, st.dust, size, 0.0, 0);
                }
                e.pvy = 0.0;
            }
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, st, t) = (&self.c, &self.st, self.t);
        let fade = 1.0 - smooth(D - 0.9, D - 0.15, t);
        let hh = heat(t);
        p.glowing(self.flg * hh, |p| {
            if t > 0.02 {
                crater(p, st, hh, c, fade);
            }
            draw_cracks(p, &self.cracks, |cr| cr.len * ease::out_cubic(clamp01((t - cr.t0) / 0.1)), |d| hh * clamp01(1.2 - d / 40.0), self.hot, SOOT, st.light, fade);
        });
        p.on(Layer::Base);
        for e in &self.embers {
            let k = 1.0 - (t - 0.1) / e.life;
            if t < 0.1 || k <= 0.0 {
                continue;
            }
            let f = 0.6 + 0.4 * js::sin(t * 23.0 + e.ph);
            p.glowing(self.flg * k * f, |p| p.px(e.x, e.y, if k * f > 0.55 { c[5] } else if k * f > 0.25 { c[4] } else { c[3] }));
        }
        p.on(Layer::Back);
        self.ring(p, true);
        p.on(Layer::Base);
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Back)));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        self.ring(p, false);
        self.fronts(p);
        let (c, st, t) = (&self.c, &self.st, self.t);
        for (b, e) in self.bits.list.iter().zip(self.extra.iter()) {
            rock(p, b, &e.pts, st);
        }
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Front)));
        p.glowing(self.shg, |p| {
            if t < 0.035 {
                p.ellipse(0.0, 0.0, FLASH.0, FLASH.1, |d: f64, _: f64| if d > 0.8 { c[4] } else if d > 0.5 { c[6] } else { WHITE }, 1.0);
                star(p, 0.0, -1.0, &self.burst, BURST_BEATS[0].0, BURST_BEATS[0].1, [c[4], c[6], WHITE, WHITE], 1.0, BURST_HEART);
            } else if t < 0.07 {
                star(p, 0.0, -1.0, &self.burst, BURST_BEATS[1].0, BURST_BEATS[1].1, [c[3], c[5], c[6], WHITE], 1.0, BURST_HEART);
            }
        });
        // the floor flashes along its length
        if t < 0.14 {
            p.glow_line(-FLOOR_GLOW.0, 0.0, FLOOR_GLOW.0, 0.0, FLOOR_GLOW.1, c[5], 0.55 * (1.0 - t / 0.14) * self.shg);
        }
        self.lights.draw(p);
    }
}
