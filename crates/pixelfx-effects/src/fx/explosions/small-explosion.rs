// The particle recipe (fire puffs that cool into smoke, sparks, embers, burning brands, grit, rocks, scorch) is
// adapted from Sprite Fusion's open-source explosion (https://www.spritefusion.com/pixel-art-vfx/explosion),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{brands_fan, fan, fire_group, scorch_reach, slices, smoke_over, stone, Pen, Rock, Rocks, Roll, Stone};
use pixelfx::core::bounds::{self, ellipse_reach, halo_reach, reach, Fly};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 5.4;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Explosion",
        desc: "A ground blast: a white flash and shock rings, fire that cools into a rolling smoke column, sparks, burning brands that land and keep burning, tumbling rocks and a glowing scorch.",
        tags: &["explosion", "fire", "smoke", "debris", "impact", "one-shot"],
        duration: D,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#4a1712", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"], "stone": "#4a3f69", "size": 1, "fire": 1, "smoke": 1, "sparks": 1, "embers": 1, "brands": 1, "rocks": 1, "blast_glow": 1, "sparks_glow": 1, "debris_glow": 1, "seed": 7 }"##,
        canvas: reach!(extent),
        steps: &[("size", Step::Num(0.1))],
        controls: &[
            Control { key: "size", label: "Blast size", group: "Blast", help: "Radius of the explosion; the canvas grows with it.", kind: ControlKind::Num { min: 0.5, max: 2.5, step: 0.1 } },
            Control { key: "fire", label: "Fire density", group: "Blast", help: "How many fire puffs the fireball throws.", kind: ControlKind::Num { min: 0.2, max: 2.0, step: 0.1 } },
            Control::glow("blast_glow", "Blast"),
            Control { key: "smoke", label: "Smoke density", group: "Smoke", help: "How much smoke the blast leaves.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "sparks", label: "Spark density", group: "Sparks", help: "How many sparks fly out.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "embers", label: "Ember density", group: "Sparks", help: "How many glowing embers drift.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control::glow("sparks_glow", "Sparks"),
            Control { key: "brands", label: "Burning brands", group: "Debris", help: "Flaming scraps that land and keep burning.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "rocks", label: "Rock density", group: "Debris", help: "Rocks thrown up by the blast.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control::glow("debris_glow", "Debris"),
            Control { key: "palette", label: "Fire palette", group: "Colour", help: "Fire colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "stone", label: "Rock colour", group: "Colour", help: "Colour of the rocks and dust.", kind: ControlKind::Color },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

// what reaches, as drawn and rolled: everything scales with the blast's radius (`RAD * size`) and its power; the flash,
// rings, band and scorch, the fireball's fire and smoke, sparks, embers, brands, the ground's dust, rocks,
// grit and the dust column
const RAD: f64 = 18.0;
const POWER: [f64; 2] = [0.9, 0.8];
const EARTH: f64 = 1.6;
const BLAST_Y: f64 = -0.3;
const FLASH: [f64; 3] = [1.05, 0.06, 1.2];
const RING1: [f64; 4] = [0.45, 2.7, 0.34, 3.0];
const RING2: [f64; 4] = [0.3, 1.6, 0.22, 1.8];
// the pixels that can sit within one block of the halo's cells: the blast's, a spark's line, a brand's ring
const BLAST_PX: f64 = 1000.0;
const SPARK_PX: f64 = 10.0;
const BRAND_PX: f64 = 12.0;
const BAND: [f64; 2] = [80.0, 0.16];
const SCORCH: f64 = 22.0;
const ROCK_R: [f64; 2] = [0.6, 0.75];
const PUFF_AT: f64 = 2.5;
const PUFF_VX: [f64; 2] = [-20.0, 20.0];
const PUFF_VY: [f64; 2] = [-40.0, -10.0];
const PUFF_LIFE: [f64; 2] = [0.18, 0.3];
const PUFF_SIZE: [f64; 2] = [0.4, 0.55];
const FIRE_D: [f64; 2] = [0.0, 0.55];
const FIRE_SP: [f64; 2] = [40.0, 210.0];
const FIRE_LIFE: [f64; 2] = [0.55, 1.15];
const FIRE_SIZE: [f64; 2] = [0.22, 0.46];
const FIRE_FLAT: f64 = 0.8;
const FIRE_LIFT: f64 = -40.0;
const SOOT_D: [f64; 2] = [0.1, 0.5];
const SOOT_V: [f64; 2] = [30.0, 20.0];
const SOOT_LIFT: f64 = -30.0;
const SOOT_LIFE: [f64; 2] = [0.9, 1.5];
const SOOT_SIZE: [f64; 2] = [0.15, 0.26];
const JET_X: [f64; 2] = [-0.25, 0.25];
const JET_VX: [f64; 2] = [-12.0, 12.0];
const JET_VY: [f64; 2] = [-180.0, -100.0];
const JET_LIFE: [f64; 2] = [0.8, 1.3];
const JET_SIZE: [f64; 2] = [0.24, 0.36];
const SMOKE_D: [f64; 2] = [0.0, 0.7];
const SMOKE_SP: [f64; 2] = [15.0, 100.0];
const SMOKE_FLAT: f64 = 0.6;
const SMOKE_LIFT: f64 = -35.0;
const SMOKE_LIFE: [f64; 2] = [1.8, 2.8];
const SMOKE_SIZE: [f64; 2] = [0.26, 0.44];
const SPARK_SP: [f64; 2] = [140.0, 380.0];
const SPARK_LIFT: f64 = -70.0;
const SPARK_LIFE: [f64; 2] = [0.18, 0.6];
const EMBER_D: f64 = 0.4;
const EMBER_SP: [f64; 2] = [30.0, 150.0];
const EMBER_LIFT: f64 = -75.0;
const EMBER_LIFE: [f64; 2] = [1.2, 2.6];
const BRAND_MIN: f64 = 0.55;
const BRAND_FAN: f64 = 1.35;
const BRAND_SP: [f64; 2] = [170.0, 330.0];
const BRAND_LIFE: [f64; 2] = [0.7, 1.3];
const BLAZE_POWER: [f64; 2] = [0.55, 0.85];
const SKIRT_X: f64 = 0.6;
const SKIRT_Y: [f64; 2] = [1.0, 5.0];
const SKIRT_Y_RAD: f64 = 0.04;
const SKIRT_VX: [f64; 2] = [3.0, 9.5];
const SKIRT_VY: [f64; 2] = [2.0, 15.0];
const SKIRT_LIFE: [f64; 2] = [1.1, 2.0];
const SKIRT_SIZE: [f64; 2] = [4.0, 7.0];
const SKIRT_DIV: f64 = 6.0;
const ROCK_X: [f64; 2] = [-0.4, 0.4];
const ROCK_VX: [f64; 2] = [-9.0, 9.0];
const ROCK_VX_K: f64 = 0.25;
const ROCK_VY: [f64; 2] = [7.0, 16.0];
const ROCK_VY_K: f64 = 0.9;
const ROCK_LIFE: [f64; 2] = [1.8, 2.6];
const ROCK_Y: f64 = -3.0;
const ROCK_S: [f64; 2] = [1.0, 3.0];
const ROCK_PHYS: [f64; 3] = [1.0, 0.4, 0.3];
const KICK_AT: f64 = 1.5;
const KICK_VX: [f64; 2] = [10.0, 55.0];
const KICK_VX_K: f64 = 0.6;
const KICK_VY: [f64; 2] = [2.0, 22.0];
const KICK_LIFE: [f64; 2] = [0.3, 0.65];
const KICK_SIZE: [f64; 2] = [1.3, 2.8];
const GRIT_AT: f64 = 0.25;
const GRIT_FAN: f64 = 0.5;
const GRIT_SP: [f64; 2] = [5.0, 15.0];
const GRIT_SLOW: f64 = 0.45;
const GRIT_LIFE: [f64; 2] = [1.2, 2.2];
const COLUMN_X: [f64; 2] = [-0.3, 0.3];
const COLUMN_Y: [f64; 2] = [2.0, 0.6];
const COLUMN_VX: [f64; 2] = [-15.0, 15.0];
const COLUMN_VY: [f64; 2] = [60.0, 190.0];
const COLUMN_K: f64 = 0.6;
const COLUMN_LIFE: [f64; 2] = [1.6, 2.6];
const COLUMN_SIZE: [f64; 2] = [5.0, 9.0];
const COLUMN_DIV: f64 = 7.0;

// `v` scaled by `k`
fn sc(v: [f64; 2], k: f64) -> [f64; 2] {
    [v[0] * k, v[1] * k]
}

// what reaches at `size`: the canvas grows with the blast
fn extent(o: &Opts) -> Extent {
    let size = o.num("size");
    let (rad, power, y) = (RAD * size, POWER[0] * js::pow(size, POWER[1]), BLAST_Y * RAD * size);
    let pen = Pen::cull(f64::MIN, f64::MIN, f64::MAX, f64::MAX);
    let on = |k: &str| o.num(k) > 0.0;
    let soft = |f: &Fly, s: f64| pen.clip_soft(bounds::smoke(f, s, true), s, smoke_over(s, true));
    let mut e = scorch_reach(SCORCH * size, 3.0).union(ellipse_reach(0.0, 0.5, BAND[0] * size, BAND[0] * size * BAND[1]));
    e = e.union(reach(0.0, y, rad * FLASH[0] + FLASH[2])).union(reach(0.0, y, rad * RING1[1] + RING1[3] + 1.0)).union(reach(0.0, y, rad * RING2[1] + RING2[3] + 1.0));
    // what throws light (the blast's pixels, the sparks and embers, the brands and the fires they start) and what it reaches
    let mut blast = e;
    let (mut sparks, mut debris) = (Extent::ZERO, Extent::ZERO);
    // the fireball: a first puff, the fire thrown out, a ring of soot, the jets that rise and the smoke
    let puff = Fly::over([-PUFF_AT, PUFF_AT], [y - PUFF_AT, y + PUFF_AT], PUFF_VX, PUFF_VY, PUFF_LIFE[1]);
    let part = fire_group(&pen, &puff, rad * PUFF_SIZE[1], 0.0, None);
    blast = blast.union(part);
    e = e.union(part);
    let fire = fan([0.0, y], [0.0, TAU], sc(FIRE_D, rad), sc(FIRE_SP, power), FIRE_FLAT, FIRE_LIFT, FIRE_LIFE[1]);
    let part = fire_group(&pen, &fire, rad * FIRE_SIZE[1], 0.0, Some(true));
    blast = blast.union(part);
    e = e.union(part);
    let (c, s) = bounds::trig_range([0.0, TAU]);
    let (sx, sy) = (bounds::times(c, sc(SOOT_D, rad)), bounds::times(s, sc(SOOT_D, rad)));
    let soot = Fly::over([sx[0], sx[1]], [y + sy[0], y + sy[1]], [c[0] * SOOT_V[0], c[1] * SOOT_V[0]], [s[0] * SOOT_V[1] + SOOT_LIFT, s[1] * SOOT_V[1] + SOOT_LIFT], SOOT_LIFE[1]);
    e = e.union(soft(&soot, rad * SOOT_SIZE[1]));
    let jet = Fly::over(sc(JET_X, rad), [y; 2], JET_VX, JET_VY, JET_LIFE[1]);
    let part = fire_group(&pen, &jet, rad * JET_SIZE[1], 0.0, Some(true));
    blast = blast.union(part);
    e = e.union(part);
    if on("smoke") {
        let f = fan([0.0, y], [0.0, TAU], sc(SMOKE_D, rad), SMOKE_SP, SMOKE_FLAT, SMOKE_LIFT, SMOKE_LIFE[1]);
        e = e.union(soft(&f, rad * SMOKE_SIZE[1]));
    }
    if on("sparks") {
        let f = fan([0.0, y], [0.0, TAU], [0.0; 2], sc(SPARK_SP, power), 1.0, SPARK_LIFT, SPARK_LIFE[1]);
        let part = pen.clip(bounds::spark(&f, 0.0), super::lib_::SPARK_R);
        sparks = sparks.union(part);
        e = e.union(part);
    }
    if on("embers") {
        let f = fan([0.0, y], [0.0, TAU], [EMBER_D * rad; 2], EMBER_SP, 1.0, EMBER_LIFT, EMBER_LIFE[1]);
        let part = pen.clip(bounds::ember(&f, 1.0), 4.5);
        sparks = sparks.union(part);
        e = e.union(part);
    }
    if on("brands") && power > BRAND_MIN {
        let part = brands_fan(&pen, y, [-PI / 2.0 - BRAND_FAN, -PI / 2.0 + BRAND_FAN], BRAND_SP, BRAND_LIFE[1], 1.0 / 30.0, BLAZE_POWER[1]);
        debris = debris.union(part);
        e = e.union(part);
    }
    // the ground's part: dust rolling out, rocks (and the dust they kick up), grit and the dust column
    let skirt = Fly::over([-SKIRT_X * rad, SKIRT_X * rad], [-SKIRT_Y[1] - SKIRT_Y_RAD * rad, -SKIRT_Y[0]], sc([-SKIRT_VX[1], SKIRT_VX[1]], rad), [-SKIRT_VY[1], -SKIRT_VY[0]], SKIRT_LIFE[1]);
    e = e.union(soft(&skirt, SKIRT_SIZE[1] + rad / SKIRT_DIV));
    if on("rocks") {
        let s = ROCK_S[1];
        let f = Fly::at(0.0, ROCK_Y, ROCK_LIFE[1]).x(ROCK_X[0] * rad, ROCK_X[1] * rad).speed(sc(ROCK_VX, rad * ROCK_VX_K), [-ROCK_VY[1] * rad * ROCK_VY_K, -ROCK_VY[0] * rad * ROCK_VY_K]);
        let over = ROCK_R[0] + s * ROCK_R[1] + 1.0 + 0.5;
        e = e.union(pen.clip(bounds::bits(B::CHUNK, &f, ROCK_PHYS[0], ROCK_PHYS[1], ROCK_PHYS[2], s, over), over));
        let at = pen.keep(bounds::bits(B::CHUNK, &f, ROCK_PHYS[0], ROCK_PHYS[1], ROCK_PHYS[2], s, 0.0), 0.0);
        let kick = Fly::over([-at.l - KICK_AT, at.r + KICK_AT], [-0.5; 2], [-KICK_VX[1] * KICK_VX_K, KICK_VX[1] * KICK_VX_K], [-KICK_VY[1], -KICK_VY[0]], KICK_LIFE[1]);
        e = e.union(pen.clip_soft(bounds::dust(&kick, KICK_SIZE[1]), KICK_SIZE[1], 1.5 * KICK_SIZE[1] + 0.5));
    }
    e = e.union(slices([0.0, 1.0], 6, |u| {
        let f = Fly::at(0.0, -1.0, GRIT_LIFE[1]).x(-GRIT_AT * rad * u[1], GRIT_AT * rad * u[1]).polar([-PI / 2.0 - GRIT_FAN * u[1], -PI / 2.0 + GRIT_FAN * u[1]], sc([GRIT_SP[0] * (1.0 - GRIT_SLOW * u[1]), GRIT_SP[1] * (1.0 - GRIT_SLOW * u[0])], rad));
        pen.keep(bounds::grit(&f, 0.0, 2.0).grow(-2.0), 5.5)
    }));
    let column = Fly::over(sc(COLUMN_X, rad), [-COLUMN_Y[1] * rad, -COLUMN_Y[0]], COLUMN_VX, [-COLUMN_VY[1] * EARTH * COLUMN_K, -COLUMN_VY[0] * EARTH * COLUMN_K], COLUMN_LIFE[1]);
    e = e.union(soft(&column, COLUMN_SIZE[1] * size.sqrt() + rad / COLUMN_DIV));
    let n_sparks = 80.0 * power * o.num("sparks") + 40.0 * power * o.num("embers");
    e = e.union(halo_reach(blast, BLAST_PX, o.num("blast_glow")));
    e = e.union(halo_reach(sparks, SPARK_PX * n_sparks, o.num("sparks_glow")));
    e.union(halo_reach(debris, BRAND_PX * 14.0 * power * o.num("brands"), o.num("debris_glow")))
}

// the floor under the blast: white-hot, cooling through the fire ramp to soot
#[allow(clippy::too_many_arguments)]
fn scorch(p: &mut Painter, f: &[u32], t: f64, rx0: f64, cool: f64, fade: f64) {
    if fade <= 0.0 {
        return;
    }
    let (soot, soot2) = (hex("#0d0a12"), hex("#17121d"));
    let rx = rx0 * js::min(1.0, t / 0.08);
    let ry = 4.0;
    let heat: Vec<u32> = f.iter().rev().copied().collect();
    let hn = heat.len() as f64;
    for y in 0..=2 {
        let y = y as f64;
        let mut x = (-rx).floor();
        while x <= rx.ceil() {
            let dx = (x + 0.5) / rx;
            let dy = (y + 0.5) / ry;
            let d = (dx * dx + dy * dy).sqrt();
            if d <= 1.0 {
                let k = rand!(x * 31.0 + y, 3);
                let tt = js::pow(clamp01(1.0 - t / cool), 1.4) * (1.25 - d) - k * 0.35;
                if tt > 0.06 {
                    let c = heat[js::min(hn - 1.0, ((1.0 - js::min(1.0, tt)) * (hn - 1.0)).floor()) as usize];
                    p.dot(x, y, c, fade);
                } else {
                    p.dot(x, y, if d < 0.5 { soot } else { soot2 }, (if d < 0.95 - k * 0.3 { 1.0 } else { 1.0 - d }) * fade);
                }
            }
            x += 1.0;
        }
    }
}

// a rock: a lit side, a shaded side, an outline, spinning
fn rock(p: &mut Painter, b: &Bit, st: &Stone) {
    let ol = hex("#1a1422");
    let r = ROCK_R[0] + b.s * ROCK_R[1];
    let fade = js::min(1.0, b.life / 0.5);
    let lx = js::cos(b.a) * r * 0.4;
    let ly = js::sin(b.a) * r * 0.4;
    let (bx, by) = (b.x, b.y);
    p.shade(bx - r - 1.0, by - r - 1.0, bx + r + 1.0, by + r + 1.0, |x, y, out| {
        let dx = x - bx;
        let dy = y - by;
        let d = js::hypot(dx * 1.15, dy);
        if d > r + 0.9 {
            return 0;
        }
        let lit = dx * lx + dy * ly;
        out.c = if d > r {
            ol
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

struct Flash {
    r: f64,
    life: f64,
    max: f64,
}
struct Ring {
    r0: f64,
    r1: f64,
    life: f64,
    max: f64,
    thick: f64,
    c: u32,
}

struct SmallExplosion {
    f: Vec<u32>,
    s: f64,
    rad: f64,
    st: Stone,
    r: Rng,
    ps: Particles,
    blazes: Blazes,
    rocks: Rocks,
    glow: [f64; 3],
    flashes: Vec<Flash>,
    rings: Vec<Ring>,
    y: f64,
    t: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let f = fit(&o.ramp("palette"), 8);
    let s = o.num("seed");
    let size = o.num("size");
    let (k_fire, k_smoke, k_sparks, k_embers, k_brands, k_rocks) = (o.num("fire"), o.num("smoke"), o.num("sparks"), o.num("embers"), o.num("brands"), o.num("rocks"));
    let rad = RAD * size;
    let power = POWER[0] * js::pow(size, POWER[1]);
    let earth = EARTH;
    let st = stone(o.color("stone"));
    let r = Rng::new(s);
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![f[6], f[5], f[3], f[2]]), ..Default::default() });
    let glow = [o.num("blast_glow"), o.num("sparks_glow"), o.num("debris_glow")];
    ps.glow[P::FIRE as usize] = glow[0];
    for k in [P::SPARK, P::EMBER] {
        ps.glow[k as usize] = glow[1];
    }
    ps.glow[P::BRAND as usize] = glow[2];
    let blazes = Blazes::new(&ps);
    let mut rocks = Rocks::new(Box::new(|_| 0.0));
    let mut flashes = Vec::new();
    let mut rings = Vec::new();
    let y = BLAST_Y * rad;

    // the fireball
    flashes.push(Flash { r: rad * FLASH[0], life: FLASH[1], max: FLASH[1] });
    rings.push(Ring { r0: rad * RING1[0], r1: rad * RING1[1], life: RING1[2], max: RING1[2], thick: RING1[3], c: f[5] });
    rings.push(Ring { r0: rad * RING2[0], r1: rad * RING2[1], life: RING2[2], max: RING2[2], thick: RING2[3], c: f[3] });
    for _ in 0..5 {
        let x = r.range(-PUFF_AT, PUFF_AT);
        let yy = y + r.range(-PUFF_AT, PUFF_AT);
        let vx = r.roll(PUFF_VX);
        let vy = r.roll(PUFF_VY);
        let life = r.roll(PUFF_LIFE);
        let sz = r.roll(sc(PUFF_SIZE, rad));
        ps.spawn(P::FIRE, x, yy, vx, vy, life, 0, sz, 0.0, 0);
    }
    for _ in 0..js::round(28.0 * power * k_fire) as i64 {
        let a = r.range(0.0, TAU);
        let d = r.roll(sc(FIRE_D, rad));
        let sp = r.roll(FIRE_SP) * power;
        let life = r.roll(FIRE_LIFE);
        let sz = r.roll(sc(FIRE_SIZE, rad));
        let fl = if r.chance(0.45) { PF::SMOKES | PF::BIG } else { 0 };
        ps.spawn(P::FIRE, js::cos(a) * d, y + js::sin(a) * d, js::cos(a) * sp, js::sin(a) * sp * FIRE_FLAT + FIRE_LIFT, life, 0, sz, 0.0, fl);
    }
    for _ in 0..5 {
        let a = r.range(0.0, TAU);
        let d = r.roll(sc(SOOT_D, rad));
        let life = r.roll(SOOT_LIFE);
        let sz = r.roll(sc(SOOT_SIZE, rad));
        let dl = r.range(0.06, 0.2);
        ps.spawn(P::SMOKE, js::cos(a) * d, y + js::sin(a) * d, js::cos(a) * SOOT_V[0], js::sin(a) * SOOT_V[1] + SOOT_LIFT, life, rgb(34.0, 29.0, 38.0), sz, dl, PF::BIG);
    }
    for _ in 0..5 {
        let x = r.roll(sc(JET_X, rad));
        let vx = r.roll(JET_VX);
        let vy = r.roll(JET_VY);
        let life = r.roll(JET_LIFE);
        let sz = r.roll(sc(JET_SIZE, rad));
        let dl = r.range(0.0, 0.1);
        let fl = if r.chance(0.6) { PF::SMOKES | PF::BIG } else { 0 };
        ps.spawn(P::FIRE, x, y, vx, vy, life, 0, sz, dl, fl);
    }
    for _ in 0..js::round(10.0 * power * k_smoke) as i64 {
        let a = r.range(0.0, TAU);
        let d = r.roll(sc(SMOKE_D, rad));
        let sp = r.roll(SMOKE_SP);
        let life = r.roll(SMOKE_LIFE);
        let sz = r.roll(sc(SMOKE_SIZE, rad));
        let dl = r.range(0.12, 0.45);
        ps.spawn(P::SMOKE, js::cos(a) * d, y + js::sin(a) * d, js::cos(a) * sp, js::sin(a) * sp * SMOKE_FLAT + SMOKE_LIFT, life, 0, sz, dl, PF::BIG);
    }
    for _ in 0..js::round(80.0 * power * k_sparks) as i64 {
        let a = r.range(0.0, TAU);
        let sp = r.roll(SPARK_SP) * power;
        let life = r.roll(SPARK_LIFE);
        ps.spawn(P::SPARK, 0.0, y, js::cos(a) * sp, js::sin(a) * sp + SPARK_LIFT, life, WHITE, 1.0, 0.0, 0);
    }
    for _ in 0..js::round(40.0 * power * k_embers) as i64 {
        let a = r.range(0.0, TAU);
        let sp = r.roll(EMBER_SP);
        let life = r.roll(EMBER_LIFE);
        ps.spawn(P::EMBER, js::cos(a) * rad * EMBER_D, y + js::sin(a) * rad * EMBER_D, js::cos(a) * sp, js::sin(a) * sp + EMBER_LIFT, life, f[3], 1.0, 0.0, 0);
    }
    // the bound is re-rolled on every pass, as in JS
    let mut i = 0.0;
    while i < js::round(r.range(9.0, 14.0) * js::max(0.0, power - BRAND_MIN) * k_brands) {
        let a = -PI / 2.0 + r.range(-BRAND_FAN, BRAND_FAN);
        let sp = r.roll(BRAND_SP);
        let life = r.roll(BRAND_LIFE);
        ps.spawn(P::BRAND, 0.0, y, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
        i += 1.0;
    }
    // the ground's part: dust rolling out along the floor, rocks and grit thrown up, a dust column
    for _ in 0..js::round(rad * 0.5) as i64 {
        let sg = r.sign();
        let x = sg * r.range(0.0, rad * SKIRT_X);
        let yy = -r.range(SKIRT_Y[0], SKIRT_Y[1] + rad * SKIRT_Y_RAD);
        let vx = sg * r.roll(SKIRT_VX) * rad;
        let vy = -r.roll(SKIRT_VY);
        let life = r.roll(SKIRT_LIFE);
        let sz = r.roll(SKIRT_SIZE) + rad / SKIRT_DIV;
        let dl = r.range(0.0, 0.06);
        ps.spawn(P::SMOKE, x, yy, vx, vy, life, st.dust, sz, dl, PF::BIG);
    }
    let mut i = 0.0;
    while i < 26.0 * js::min(1.5, size) * k_rocks {
        let x = r.roll(ROCK_X) * rad;
        let vx = r.roll(ROCK_VX) * rad * ROCK_VX_K;
        let vy = -r.roll(ROCK_VY) * rad * ROCK_VY_K;
        let life = r.roll(ROCK_LIFE);
        let a = r.range(0.0, TAU);
        let va = r.range(-16.0, 16.0);
        let s = r.int(ROCK_S[0], ROCK_S[1]);
        rocks.add(Rock::new(Bit { kind: B::CHUNK, x, y: ROCK_Y, vx, vy, g: ROCK_PHYS[0], drag: ROCK_PHYS[1], bounce: ROCK_PHYS[2], life, a, va, s, ..Bit::default() }, 0.0));
        i += 1.0;
    }
    for _ in 0..js::round(earth * rad * 4.0) as i64 {
        let u = r.range(-1.0, 1.0);
        let a = -PI / 2.0 + u * GRIT_FAN;
        let sp = r.roll(GRIT_SP) * rad * (1.0 - GRIT_SLOW * u.abs());
        let life = r.roll(GRIT_LIFE);
        let col = r.pick(&[st.light, st.body, st.body, st.shade]);
        let sz = if r.chance(0.45) { 2.0 } else { 1.0 };
        ps.spawn(P::GRIT, u * GRIT_AT * rad, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, col, sz, 0.0, 0);
    }
    for _ in 0..js::round(earth * 12.0) as i64 {
        let x = r.roll(COLUMN_X) * rad;
        let yy = -r.range(COLUMN_Y[0], rad * COLUMN_Y[1]);
        let vx = r.roll(COLUMN_VX);
        let vy = -r.roll(COLUMN_VY) * earth * COLUMN_K;
        let life = r.roll(COLUMN_LIFE);
        let sz = r.roll(COLUMN_SIZE) * size.sqrt() + rad / COLUMN_DIV;
        let dl = r.range(0.0, 0.15);
        ps.spawn(P::SMOKE, x, yy, vx, vy, life, st.dust, sz, dl, PF::BIG);
    }
    Box::new(SmallExplosion { f, s: size, rad, st, r, ps, blazes, rocks, glow, flashes, rings, y, t: 0.0 })
}

impl Sim for SmallExplosion {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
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
        self.rocks.update(dt);
        // rocks that hit hard kick up dust
        let r = &self.r;
        for b in self.rocks.list.iter_mut() {
            if b.b.rest && !b.dusted {
                b.dusted = true;
                for _ in 0..3 {
                    let x = b.b.x + r.range(-KICK_AT, KICK_AT);
                    let vx = r.sign() * r.roll(KICK_VX) * KICK_VX_K;
                    let vy = -r.roll(KICK_VY);
                    let life = r.roll(KICK_LIFE);
                    let sz = r.roll(KICK_SIZE);
                    self.ps.spawn(P::DUST, x, -0.5, vx, vy, life, self.st.dust, sz, 0.0, 0);
                }
            }
        }
        self.blazes.update(dt, &mut self.ps);
        let blazes = &mut self.blazes;
        self.ps.update_with(dt, |x, y| {
            let life = r.range(0.9, 1.5);
            let power = r.range(0.55, 0.85);
            blazes.add(x, y - 0.25, life, power);
        });
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (f, t, st, rad, s) = (&self.f, self.t, &self.st, self.rad, self.s);
        let glow = self.glow;
        p.glowing(glow[0], |p| scorch(p, f, t, SCORCH * s, 1.2 + rad / 14.0, 1.0 - smooth(D - 1.2, D - 0.2, t)));
        p.on(Layer::Base);
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Back)));
        p.glowing(glow[2], |p| self.blazes.draw_back(p));
        p.on(Layer::Back);
        let k = t / 0.5;
        if k < 1.0 {
            p.glowing(glow[0], |p| band(p, 0.0, 0.5, BAND[0] * s * ease::out_cubic(k), BAND[1], js::max(1.0, (2.0 + rad / 9.0) * (1.0 - k)), 1.15 - k, &[st.body, st.light, f[3], f[6]], |g| js::sin(g) < 0.0, false));
        }
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (f, t, st, rad, s, y) = (&self.f, self.t, &self.st, self.rad, self.s, self.y);
        let k = t / 0.5;
        if k < 1.0 {
            p.glowing(self.glow[0], |p| band(p, 0.0, 0.5, BAND[0] * s * ease::out_cubic(k), BAND[1], js::max(1.0, (2.0 + rad / 9.0) * (1.0 - k)), 1.15 - k, &[st.body, st.light, f[3], f[6]], |g| js::sin(g) >= 0.0, false));
        }
        for b in &self.rocks.list {
            rock(p, &b.b, st);
        }
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Front)));
        p.glowing(self.glow[0], |p| {
            for fl in &self.flashes {
                let k2 = fl.life / fl.max;
                let r = fl.r * (0.8 + 0.2 * k2);
                p.circle(0.0, y, r + 1.2, f[2], 1.0);
                p.circle(0.0, y, r, if k2 > 0.45 { f[6] } else { f[5] }, 1.0);
                p.circle(0.0, y, r * 0.6, if k2 > 0.45 { WHITE } else { f[6] }, 1.0);
            }
            for rg in &self.rings {
                let k2 = rg.life / rg.max;
                let e = 1.0 - js::pow(k2, 3.0);
                p.ring(0.0, y, rg.r0 + (rg.r1 - rg.r0) * e, js::max(1.0, rg.thick * k2 + 0.4), rg.c, js::min(1.0, k2 * 1.6));
            }
        });
    }
}
