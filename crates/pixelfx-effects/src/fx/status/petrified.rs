// The creeping front, the branching cracks and the burst of the body into chunks, grit and dust are
// adapted from Sprite Fusion's open-source ice freeze and shatter (https://www.spritefusion.com/pixel-art-vfx/ice),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{actor_box, color_at, shape, Shape};
use pixelfx::core::bounds::{self, glow_reach, halo_reach, sweep, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Petrified",
        desc: "Turned to stone: grey creeps up from the feet behind a crackling edge that spits grit, the statue holds, cracks run through it, and it bursts into tumbling chunks and dust.",
        tags: &["status", "stone", "petrify", "petrified", "debuff", "death", "one-shot"],
        canvas: reach!(extent),
        duration: 3.8,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#16141c", "#2a2733", "#433f4d", "#5f5a6a", "#7d7889", "#a29dab", "#cdc8d2", "#f0edf3"],
            "grit": 60,
            "pebbles": 1.6,
            "cracks": 7,
            "crack_len": 14,
            "chips": 12,
            "chunks": 18,
            "flakes": 16,
            "stars": 6,
            "smoke": 12,
            "dust": 6,
            "creeping_stone_glow": 1,
            "cracks_glow": 1,
            "burst_glow": 1,
            "seed": 3
        }"##,
        controls: &[
            Control { key: "grit", label: "Creep grit", group: "Creeping stone", help: "Grit and dust spat per second by the creeping edge.", kind: ControlKind::Num { min: 0.0, max: 150.0, step: 5.0 } },
            Control { key: "pebbles", label: "Pebbles", group: "Creeping stone", help: "Pebbles dropping off the statue per second while it holds.", kind: ControlKind::Num { min: 0.0, max: 5.0, step: 0.2 } },
            Control::glow("creeping_stone_glow", "Creeping stone"),
            Control { key: "cracks", label: "Cracks", group: "Cracks", help: "Cracks running out from the chest.", kind: ControlKind::Count { min: 1, max: 12 } },
            Control { key: "crack_len", label: "Crack length", group: "Cracks", help: "How far the cracks run.", kind: ControlKind::Num { min: 6.0, max: 24.0, step: 1.0 } },
            Control { key: "chips", label: "Crack chips", group: "Cracks", help: "Chips popped off the cracks per second.", kind: ControlKind::Num { min: 0.0, max: 30.0, step: 1.0 } },
            Control::glow("cracks_glow", "Cracks"),
            Control { key: "chunks", label: "Chunks", group: "Burst", help: "Stone chunks tumbling out of the burst.", kind: ControlKind::Count { min: 1, max: 36 } },
            Control { key: "flakes", label: "Flakes", group: "Burst", help: "Pale flakes of stone skin.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "stars", label: "Glints", group: "Burst", help: "Glints twinkling in the dust.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "smoke", label: "Dust cloud", group: "Burst", help: "Puffs of dust rolling along the floor.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "dust", label: "Rising dust", group: "Burst", help: "Larger puffs rising from the statue.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control::glow("burst_glow", "Burst"),
            Control { key: "palette", label: "Stone colours", group: "Colour", help: "Stone ramp, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    actor_alpha: Some(actor_alpha),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let reach = pose! { lean: 3, crouch: 2, fx: 14, fy: -29, bx: -4, by: -22, ffx: 8, fbx: -7, toeB: true };
    Act {
        on_body: true,
        poses: Some(vec![
            key(-0.16, READY.clone()),
            key_how(0.08, pose! { turn: 0.9, lean: -1, crouch: 2, fx: -8, fy: -24, bx: 9, by: -24 }, "snap"),
            key(0.5, reach.clone()),
            key(0.95, reach.clone()),
            key(3.8, reach),
        ]),
        hits: vec![Hit { t: 2.2, stop: Some(0.08), shake: Some(0.24), amp: Some(2.0), ..Hit::DEFAULT }],
        ..Act::DEFAULT
    }
}

const CREEP: f64 = 0.95;
const CRACK: f64 = 1.75;
const SHATTER: f64 = 2.2;
// the crack's start on the chest, as parts of the body's width and height
const OX: f64 = 0.55;
const OY: f64 = 0.42;
// the shudder before it breaks (px)
const SHUDDER: f64 = 1.2;
// the emitting pixels that size the halo's reach (fitted to `check --extremes`): the creeping edge, a crack's step (per step) and
// a spit mote or glint
const EDGE_PX: f64 = 6.0;
const CRACK_PX: f64 = 0.05;
const SPARK_PX: f64 = 0.5;
// the creeping edge spits grit (vx, vy, life; size when big), dust (offset out, vx, vy, life, size) and motes (vx, vy, life, size)
const SPIT_VX: (f64, f64) = (15.0, 60.0);
const SPIT_VY: (f64, f64) = (30.0, 90.0);
const SPIT_LIFE: (f64, f64) = (0.6, 1.1);
const SPIT_BIG: f64 = 2.0;
const SPIT_DUST_OUT: f64 = 2.0;
const SPIT_DUST_VX: (f64, f64) = (10.0, 30.0);
const SPIT_DUST_VY: (f64, f64) = (4.0, 14.0);
const SPIT_DUST_LIFE: (f64, f64) = (0.4, 0.7);
const SPIT_DUST_SIZE: (f64, f64) = (1.5, 2.6);
const SPIT_MOTE_VX: (f64, f64) = (40.0, 90.0);
const SPIT_MOTE_VY: (f64, f64) = (20.0, 70.0);
const SPIT_MOTE_LIFE: (f64, f64) = (0.15, 0.3);
const SPIT_MOTE_SIZE: f64 = 0.5;
// once set, the light (it has no pixels of its own, so the creeping stone's glow scales it: radius, strength) and the
// dust at its feet (across, up, vx, vy, life, size)
const SETTLE_GLOW: (f64, f64) = (34.0, 0.35);
const SETTLE_X: f64 = 8.0;
const SETTLE_UP: f64 = 2.0;
const SETTLE_VX: (f64, f64) = (20.0, 50.0);
const SETTLE_VY: (f64, f64) = (2.0, 10.0);
const SETTLE_LIFE: (f64, f64) = (0.6, 1.0);
const SETTLE_SIZE: (f64, f64) = (2.0, 3.5);
// pebbles dropping (vx, life) and chips off the cracks (vx, vy, life)
const PEBBLE_VX: f64 = 8.0;
const PEBBLE_LIFE: (f64, f64) = (0.8, 1.2);
const CHIP_VX: f64 = 40.0;
const CHIP_VY: (f64, f64) = (30.0, 80.0);
const CHIP_LIFE: (f64, f64) = (0.5, 0.9);
// the burst's lights (no pixels of their own, so the burst's glow scales them: radius, strength) both at 0.45 of the
// height
const BURST_GLOW: [(f64, f64); 2] = [(46.0, 0.7), (30.0, 0.7)];
const BURST_AT: f64 = 0.45;
// chunks: speed, flatness of the fling out (down), extra lift, life, size, (gravity, drag, bounce)
const CHUNK_SP: (f64, f64) = (35.0, 110.0);
const CHUNK_FLAT: f64 = 0.6;
const CHUNK_LIFT: (f64, f64) = (60.0, 160.0);
const CHUNK_LIFE: (f64, f64) = (1.1, 1.5);
const CHUNK_SIZE: (f64, f64) = (1.3, 2.8);
const CHUNK_PHYS: (f64, f64, f64) = (1.0, 0.4, 0.3);
// grit sprayed off the body: speed, lift, life
const SPRAY_SP: (f64, f64) = (40.0, 130.0);
const SPRAY_LIFT: (f64, f64) = (40.0, 140.0);
const SPRAY_LIFE: (f64, f64) = (0.9, 1.4);
// skin flakes: spread about straight up, speed, start (across, up and down), life, size, (gravity, drag, bounce)
const FLAKE_SPREAD: f64 = 1.4;
const FLAKE_SP: (f64, f64) = (50.0, 120.0);
const FLAKE_AT: (f64, f64) = (5.0, 8.0);
const FLAKE_LIFE: (f64, f64) = (0.9, 1.4);
const FLAKE_SIZE: (f64, f64) = (1.5, 3.0);
const FLAKE_PHYS: (f64, f64, f64) = (0.8, 0.6, 0.3);
// glints: start (across, up, down), vx, vy, life, delay, size
const STAR_AT: (f64, f64, f64) = (12.0, 10.0, 14.0);
const STAR_VX: f64 = 10.0;
const STAR_VY: (f64, f64) = (5.0, 20.0);
const STAR_LIFE: (f64, f64) = (0.4, 0.9);
const STAR_DELAY: (f64, f64) = (0.05, 0.4);
const STAR_SIZE: (f64, f64) = (1.0, 2.2);
// the dust cloud along the floor: start (across, up), vx, vy, life, size, delay
const CLOUD_X: f64 = 8.0;
const CLOUD_Y: (f64, f64) = (1.0, 6.0);
const CLOUD_VX: (f64, f64) = (20.0, 60.0);
const CLOUD_VY: (f64, f64) = (4.0, 16.0);
const CLOUD_LIFE: (f64, f64) = (0.9, 1.4);
const CLOUD_SIZE: (f64, f64) = (2.4, 4.0);
const CLOUD_DELAY: (f64, f64) = (0.0, 0.08);
// the rising dust: start (across, height range as parts of the body), vx, vy, life, size, delay
const RISE_X: f64 = 6.0;
const RISE_AT: (f64, f64) = (0.3, 0.8);
const RISE_VX: f64 = 20.0;
const RISE_VY: (f64, f64) = (10.0, 30.0);
const RISE_LIFE: (f64, f64) = (1.0, 1.5);
const RISE_SIZE: (f64, f64) = (3.0, 4.5);
const RISE_DELAY: (f64, f64) = (0.0, 0.1);
// the dust a chunk kicks up on landing: vx, vy, life, size, height
const LAND_VX: f64 = 20.0;
const LAND_VY: (f64, f64) = (2.0, 10.0);
const LAND_LIFE: (f64, f64) = (0.3, 0.6);
const LAND_SIZE: (f64, f64) = (1.2, 2.2);
const LAND_Y: f64 = -0.5;

// the shuddering statue and its lights, the spit of the creeping edge, pebbles and chips, and the burst: chunks,
// grit, flakes, glints, the dust cloud and rising dust, and what the chunks and flakes kick up where they land
fn extent(o: &Opts) -> Extent {
    let a = o.actor().unwrap();
    let (x, y) = ([a.x, a.x + a.w], [a.y, a.y + a.h]);
    let (cx, cy) = (a.x + js::round(a.w * OX), a.y + js::round(a.h * OY));
    // bodies that start on the stone, leave sideways at up to `vx` and up and down by `vy`
    let stone = |life: f64, vx: f64, vy: [f64; 2]| Fly::at(0.0, 0.0, life).x(x[0], x[1]).y(y[0], y[1]).speed([-vx, vx], vy);
    let spit = stone(SPIT_LIFE.1, SPIT_VX.1, [-SPIT_VY.1, -SPIT_VY.0]);
    let spit_dust = stone(SPIT_DUST_LIFE.1, SPIT_DUST_VX.1, [-SPIT_DUST_VY.1, -SPIT_DUST_VY.0]).x(-SPIT_DUST_OUT, SPIT_DUST_OUT);
    let spit_mote = stone(SPIT_MOTE_LIFE.1, SPIT_MOTE_VX.1, [-SPIT_MOTE_VY.1, -SPIT_MOTE_VY.0]);
    let settle = Fly::at(0.0, 0.0, SETTLE_LIFE.1).x(-SETTLE_X, SETTLE_X).y(-SETTLE_UP, 0.0).speed([-SETTLE_VX.1, SETTLE_VX.1], [-SETTLE_VY.1, -SETTLE_VY.0]);
    let pebble = stone(PEBBLE_LIFE.1, PEBBLE_VX, [0.0, 0.0]);
    let chip = stone(CHIP_LIFE.1, CHIP_VX, [-CHIP_VY.1, -CHIP_VY.0]);
    let chunk = stone(CHUNK_LIFE.1, CHUNK_SP.1, [-CHUNK_SP.1 * CHUNK_FLAT - CHUNK_LIFT.1, CHUNK_SP.1 * CHUNK_FLAT - CHUNK_LIFT.0]);
    let spray = stone(SPRAY_LIFE.1, SPRAY_SP.1, [-SPRAY_SP.1 * CHUNK_FLAT - SPRAY_LIFT.1, SPRAY_SP.1 * CHUNK_FLAT - SPRAY_LIFT.0]);
    let up = -PI / 2.0;
    let flake = Fly::at(cx, cy, FLAKE_LIFE.1).x(-FLAKE_AT.0, FLAKE_AT.0).y(-FLAKE_AT.1, FLAKE_AT.1).polar([up - FLAKE_SPREAD, up + FLAKE_SPREAD], [FLAKE_SP.0, FLAKE_SP.1]);
    let star = Fly::at(cx, cy, STAR_LIFE.1 + STAR_DELAY.1).x(-STAR_AT.0, STAR_AT.0).y(-STAR_AT.1, STAR_AT.2).speed([-STAR_VX, STAR_VX], [-STAR_VY.1, -STAR_VY.0]);
    let cloud = Fly::at(0.0, 0.0, CLOUD_LIFE.1 + CLOUD_DELAY.1).x(-CLOUD_X, CLOUD_X).y(-CLOUD_Y.1, -CLOUD_Y.0).speed([-CLOUD_VX.1, CLOUD_VX.1], [-CLOUD_VY.1, -CLOUD_VY.0]);
    let rise = Fly::at(0.0, 0.0, RISE_LIFE.1 + RISE_DELAY.1).x(-RISE_X, RISE_X).y(a.y + a.h * RISE_AT.0, a.y + a.h * RISE_AT.1).speed([-RISE_VX, RISE_VX], [-RISE_VY.1, -RISE_VY.0]);
    let pieces = bounds::bits(B::CHUNK, &chunk, CHUNK_PHYS.0, CHUNK_PHYS.1, CHUNK_PHYS.2, CHUNK_SIZE.1, CHUNK_SIZE.1.ceil() + 1.5)
        .union(bounds::shard(&flake, FLAKE_PHYS.0, FLAKE_PHYS.1, FLAKE_PHYS.2, FLAKE_SIZE.1));
    let land = Fly::at(0.0, LAND_Y, LAND_LIFE.1).x(-pieces.l, pieces.r).speed([-LAND_VX, LAND_VX], [-LAND_VY.1, -LAND_VY.0]);
    let statue = sweep(actor_box(a), [-SHUDDER.ceil(), SHUDDER.ceil()], [0.0; 2]);
    let g = [o.num("creeping_stone_glow"), o.num("cracks_glow"), o.num("burst_glow")];
    statue
        .union(halo_reach(statue, EDGE_PX, g[0]))
        .union(halo_reach(statue, CRACK_PX * o.num("cracks") * o.num("crack_len"), g[1]))
        .union(halo_reach(bounds::mote(&spit_mote, SPIT_MOTE_SIZE), SPARK_PX, g[0]))
        .union(halo_reach(bounds::twinkle(&star, STAR_SIZE.1), SPARK_PX * o.num("stars"), g[2]))
        .union(glow_reach(0.0, a.y + a.h * 0.5, SETTLE_GLOW.0, SETTLE_GLOW.1 * g[0]))
        .union(glow_reach(0.0, a.y + a.h * BURST_AT, BURST_GLOW[0].0, BURST_GLOW[0].1 * g[2]))
        .union(glow_reach(0.0, a.y + a.h * BURST_AT, BURST_GLOW[1].0, BURST_GLOW[1].1 * g[2]))
        .union(bounds::grit(&spit, 0.0, SPIT_BIG))
        .union(bounds::dust(&spit_dust, SPIT_DUST_SIZE.1))
        .union(bounds::mote(&spit_mote, SPIT_MOTE_SIZE))
        .union(bounds::dust(&settle, SETTLE_SIZE.1))
        .union(bounds::grit(&pebble, 0.0, 1.0))
        .union(bounds::grit(&chip, 0.0, 1.0))
        .union(bounds::grit(&spray, 0.0, SPIT_BIG))
        .union(pieces)
        .union(bounds::twinkle(&star, STAR_SIZE.1))
        .union(bounds::smoke(&cloud, CLOUD_SIZE.1, false))
        .union(bounds::smoke(&rise, RISE_SIZE.1, false))
        .union(bounds::dust(&land, LAND_SIZE.1))
}

/// The stand-in character is gone once the stone covers it (the statue is drawn in its place).
pub fn actor_alpha(t: f64, _o: &Opts) -> f64 {
    if t < CREEP {
        1.0
    } else {
        0.0
    }
}

// how far up the stone has crept (0 at the feet, past 1 over the head), stuttering as it climbs
fn level(t: f64) -> f64 {
    if t >= CREEP {
        1.2
    } else {
        1.2 * smooth(0.0, CREEP, t) + 0.025 * js::sin((t / CREEP) * TAU * 3.0)
    }
}

struct Stone {
    x: f64,
    y: f64,
    up: f64,
    c: u32,
}

#[derive(Clone, Copy)]
struct Knobs {
    grit: f64,
    pebbles: f64,
    chips: f64,
    chunks: usize,
    flakes: usize,
    stars: usize,
    smoke: usize,
    dust: usize,
    // the glows of the creeping stone, the cracks and the burst
    glow: [f64; 3],
}

struct Petrified {
    c: Vec<u32>,
    a: Actor,
    s: Shape,
    h: f64,
    r: Rng,
    seed: f64,
    ps: Particles,
    bits: Bits,
    lights: Lights,
    stone: Vec<Stone>,
    cracks: Vec<Vec<[f64; 2]>>,
    ox: f64,
    oy: f64,
    t: f64,
    broke: bool,
    settled: bool,
    k: Knobs,
}

// cracks: random walks through the statue from a point on its chest
#[allow(clippy::too_many_arguments)]
fn walk(r: &Rng, s: &Shape, cracks: &mut Vec<Vec<[f64; 2]>>, mut x: f64, mut y: f64, mut ang: f64, len: f64) {
    let mut pts = vec![[x, y]];
    let mut st = 0.0;
    while st < len {
        ang += r.range(-0.55, 0.55);
        x += js::cos(ang) * r.range(1.4, 2.4);
        y += js::sin(ang) * r.range(1.4, 2.4);
        if !s.on(x.floor(), y.floor()) {
            break;
        }
        pts.push([x, y]);
        if pts.len() > 3 && cracks.len() < 16 && r.chance(0.14) {
            let sg = r.sign();
            walk(r, s, cracks, x, y, ang + sg * r.range(0.6, 1.2), len / 2.0);
        }
        st += 1.0;
    }
    cracks.push(pts);
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let a = o.actor().unwrap().clone();
    let s = shape(&a);
    let h = s.h;
    let seed = o.num("seed");
    let r = Rng::new(seed);
    let mut ps = Particles::new(ParticlesOpts {
        rng: Some(r.clone()),
        ground: Some(Box::new(|_| 0.0)),
        sparks: Some(vec![c[7], c[6], c[5], c[4]]),
        ..Default::default()
    });
    let bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    let lights = Lights::new();
    // each pixel's stone: its own shading walked down a grey ramp, grained, lit on the top left
    let stone = s
        .body
        .iter()
        .map(|&[x, y]| {
            let tone = clamp((luma(color_at(&a, x, y)) - 0.06) / 0.78, 0.0, 1.0);
            let mottle = tile_fbm(x * 0.32, y * 0.32, 0.0, 0.0, seed + 5.0, 2.0);
            let mut i = 1.0 + js::round(tone * 4.6 + mottle * 1.1);
            if !s.on(x - 1.0, y) || !s.on(x, y - 1.0) {
                i += 1.0;
            } else if !s.on(x + 1.0, y) || !s.on(x, y + 1.0) {
                i -= 1.0;
            }
            Stone { x, y, up: 1.0 - (y + 0.5) / h, c: c[clamp(i, 1.0, 6.0) as usize] }
        })
        .collect();
    let mut cracks = Vec::new();
    let ox = js::round(s.w * OX);
    let oy = js::round(h * OY);
    let nc = o.num("cracks") as usize;
    let crack_len = o.num("crack_len");
    for i in 0..nc {
        let ang = (i as f64 / nc as f64) * TAU + r.range(-0.3, 0.3);
        walk(&r, &s, &mut cracks, ox, oy, ang, crack_len);
    }
    let k = Knobs {
        grit: o.num("grit"),
        pebbles: o.num("pebbles"),
        chips: o.num("chips"),
        chunks: o.num("chunks") as usize,
        flakes: o.num("flakes") as usize,
        stars: o.num("stars") as usize,
        smoke: o.num("smoke") as usize,
        dust: o.num("dust") as usize,
        glow: [o.num("creeping_stone_glow"), o.num("cracks_glow"), o.num("burst_glow")],
    };
    ps.glow[P::MOTE as usize] = k.glow[0];
    ps.glow[P::STAR as usize] = k.glow[2];
    Box::new(Petrified { c, a, s, h, r, seed, ps, bits, lights, stone, cracks, ox, oy, t: 0.0, broke: false, settled: false, k })
}

impl Petrified {
    fn front(&self, mx: f64) -> f64 {
        level(self.t) + 0.06 * tile_fbm(mx * 0.4, 0.5, 0.0, 0.0, self.seed, 2.0)
    }
}

impl Sim for Petrified {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (c, a, h) = (&self.c, &self.a, self.h);
        let r = self.r.clone();
        let nb = self.s.body.len() as f64;
        // the creeping edge spits grit and dust and the odd spark
        if t < CREEP {
            let rate = self.k.grit * dt;
            let mut n = 0.0;
            while n < rate {
                n += 1.0;
                if !r.chance(0.5) {
                    continue;
                }
                let [mx, my] = self.s.body[r.int(0.0, nb - 1.0) as usize];
                if (1.0 - (my + 0.5) / h - self.front(mx)).abs() > 0.04 {
                    continue;
                }
                let x = a.x + mx + 0.5;
                let y = a.y + my;
                let side = if mx < self.s.w / 2.0 { -1.0 } else { 1.0 };
                let vx = side * r.range(SPIT_VX.0, SPIT_VX.1);
                let vy = -r.range(SPIT_VY.0, SPIT_VY.1);
                let life = r.range(SPIT_LIFE.0, SPIT_LIFE.1);
                let col = r.pick(&[c[4], c[5], c[6]]);
                let size = if r.chance(0.3) { SPIT_BIG } else { 1.0 };
                self.ps.spawn(P::GRIT, x, y, vx, vy, life, col, size, 0.0, 0);
                if r.chance(0.3) {
                    let vx = side * r.range(SPIT_DUST_VX.0, SPIT_DUST_VX.1);
                    let vy = -r.range(SPIT_DUST_VY.0, SPIT_DUST_VY.1);
                    let life = r.range(SPIT_DUST_LIFE.0, SPIT_DUST_LIFE.1);
                    let size = r.range(SPIT_DUST_SIZE.0, SPIT_DUST_SIZE.1);
                    self.ps.spawn(P::DUST, x + side * SPIT_DUST_OUT, y, vx, vy, life, c[4], size, 0.0, 0);
                }
                if r.chance(0.25) {
                    let vx = side * r.range(SPIT_MOTE_VX.0, SPIT_MOTE_VX.1);
                    let vy = -r.range(SPIT_MOTE_VY.0, SPIT_MOTE_VY.1);
                    let life = r.range(SPIT_MOTE_LIFE.0, SPIT_MOTE_LIFE.1);
                    self.ps.spawn(P::MOTE, x, y, vx, vy, life, c[7], SPIT_MOTE_SIZE, 0.0, 0);
                }
            }
        }
        if !self.settled && t >= CREEP {
            self.settled = true;
            self.lights.add(0.0, a.y + h * 0.5, SETTLE_GLOW.0, c[6], SETTLE_GLOW.1 * self.k.glow[0], 0.3);
            for _ in 0..8 {
                let x = r.range(-SETTLE_X, SETTLE_X);
                let y = -r.range(0.0, SETTLE_UP);
                let sg = r.sign();
                let vx = sg * r.range(SETTLE_VX.0, SETTLE_VX.1);
                let vy = -r.range(SETTLE_VY.0, SETTLE_VY.1);
                let life = r.range(SETTLE_LIFE.0, SETTLE_LIFE.1);
                let size = r.range(SETTLE_SIZE.0, SETTLE_SIZE.1);
                self.ps.spawn(P::DUST, x, y, vx, vy, life, c[3], size, 0.0, 0);
            }
        }
        // while it holds a pebble or two drops off
        if t > CREEP + 0.2 && t < SHATTER && r.chance(self.k.pebbles * dt) {
            let [mx, my] = self.s.body[r.int(0.0, nb - 1.0) as usize];
            if !self.s.on(mx, my + 1.0) {
                let vx = r.range(-PEBBLE_VX, PEBBLE_VX);
                let life = r.range(PEBBLE_LIFE.0, PEBBLE_LIFE.1);
                self.ps.spawn(P::GRIT, a.x + mx + 0.5, a.y + my + 1.0, vx, 0.0, life, c[3], 1.0, 0.0, 0);
            }
        }
        // the cracks pop chips off as they run
        if (CRACK..SHATTER).contains(&t) && r.chance(self.k.chips * dt) {
            let pts = &self.cracks[r.pick_index(self.cracks.len())];
            let [x, y] = pts[(r.next() * pts.len() as f64).floor() as usize];
            let vx = r.range(-CHIP_VX, CHIP_VX);
            let vy = -r.range(CHIP_VY.0, CHIP_VY.1);
            let life = r.range(CHIP_LIFE.0, CHIP_LIFE.1);
            let col = r.pick(&[c[5], c[6]]);
            self.ps.spawn(P::GRIT, a.x + x, a.y + y, vx, vy, life, col, 1.0, 0.0, 0);
        }
        if !self.broke && t >= SHATTER {
            self.broke = true;
            self.lights.add(0.0, a.y + h * BURST_AT, BURST_GLOW[0].0, c[6], BURST_GLOW[0].1 * self.k.glow[2], 0.5);
            self.lights.add(0.0, a.y + h * BURST_AT, BURST_GLOW[1].0, WHITE, BURST_GLOW[1].1 * self.k.glow[2], 0.12);
            // the statue bursts: chunks tumble out, grit sprays, dust rolls along the floor
            let cx = a.x + self.ox;
            let cy = a.y + self.oy;
            let ns = self.stone.len() as f64;
            for _ in 0..self.k.chunks {
                let q = &self.stone[r.int(0.0, ns - 1.0) as usize];
                let x = a.x + q.x + 0.5;
                let y = a.y + q.y + 0.5;
                let dx = x - cx;
                let dy = y - cy;
                let d = js::hypot(dx, dy);
                let d = if d == 0.0 { 1.0 } else { d };
                let sp = r.range(CHUNK_SP.0, CHUNK_SP.1);
                let vx = (dx / d) * sp;
                let vy = (dy / d) * sp * CHUNK_FLAT - r.range(CHUNK_LIFT.0, CHUNK_LIFT.1);
                let life = r.range(CHUNK_LIFE.0, CHUNK_LIFE.1);
                let an = r.range(0.0, TAU);
                let va = r.range(-14.0, 14.0);
                let sz = r.range(CHUNK_SIZE.0, CHUNK_SIZE.1);
                self.bits.add(Bit {
                    kind: B::CHUNK,
                    x,
                    y,
                    vx,
                    vy,
                    g: CHUNK_PHYS.0,
                    drag: CHUNK_PHYS.1,
                    bounce: CHUNK_PHYS.2,
                    life,
                    a: an,
                    va,
                    s: sz,
                    ramp: Some(vec![c[0], c[2], c[3], c[5], c[6]]),
                    ..Bit::default()
                });
            }
            for q in &self.stone {
                if rand!(q.x, q.y, 9) > 0.22 {
                    continue;
                }
                let x = a.x + q.x + 0.5;
                let y = a.y + q.y + 0.5;
                let dx = x - cx;
                let dy = y - cy;
                let d = js::hypot(dx, dy);
                let d = if d == 0.0 { 1.0 } else { d };
                let sp = r.range(SPRAY_SP.0, SPRAY_SP.1);
                let vy = (dy / d) * sp * CHUNK_FLAT - r.range(SPRAY_LIFT.0, SPRAY_LIFT.1);
                let life = r.range(SPRAY_LIFE.0, SPRAY_LIFE.1);
                let size = if r.chance(0.35) { SPIT_BIG } else { 1.0 };
                self.ps.spawn(P::GRIT, x, y, (dx / d) * sp, vy, life, q.c, size, 0.0, 0);
            }
            // pale flakes of the skin of it, tumbling, and glints in the dust
            for _ in 0..self.k.flakes {
                let an = -PI / 2.0 + r.range(-FLAKE_SPREAD, FLAKE_SPREAD);
                let sp = r.range(FLAKE_SP.0, FLAKE_SP.1);
                let x = cx + r.range(-FLAKE_AT.0, FLAKE_AT.0);
                let y = cy + r.range(-FLAKE_AT.1, FLAKE_AT.1);
                let life = r.range(FLAKE_LIFE.0, FLAKE_LIFE.1);
                let a0 = r.range(0.0, TAU);
                let va = r.range(-18.0, 18.0);
                let sz = r.range(FLAKE_SIZE.0, FLAKE_SIZE.1);
                let col = r.pick(&[c[5], c[6], c[7]]);
                self.bits.add(Bit {
                    kind: B::SHARD,
                    x,
                    y,
                    vx: js::cos(an) * sp,
                    vy: js::sin(an) * sp,
                    g: FLAKE_PHYS.0,
                    drag: FLAKE_PHYS.1,
                    bounce: FLAKE_PHYS.2,
                    life,
                    a: a0,
                    va,
                    s: sz,
                    c: col,
                    ..Bit::default()
                });
            }
            for _ in 0..self.k.stars {
                let x = cx + r.range(-STAR_AT.0, STAR_AT.0);
                let y = cy + r.range(-STAR_AT.1, STAR_AT.2);
                let vx = r.range(-STAR_VX, STAR_VX);
                let vy = -r.range(STAR_VY.0, STAR_VY.1);
                let life = r.range(STAR_LIFE.0, STAR_LIFE.1);
                let size = r.range(STAR_SIZE.0, STAR_SIZE.1);
                let delay = r.range(STAR_DELAY.0, STAR_DELAY.1);
                self.ps.spawn(P::STAR, x, y, vx, vy, life, c[6], size, delay, 0);
            }
            for _ in 0..self.k.smoke {
                let side = r.sign();
                let x = side * r.range(0.0, CLOUD_X);
                let y = -r.range(CLOUD_Y.0, CLOUD_Y.1);
                let vx = side * r.range(CLOUD_VX.0, CLOUD_VX.1);
                let vy = -r.range(CLOUD_VY.0, CLOUD_VY.1);
                let life = r.range(CLOUD_LIFE.0, CLOUD_LIFE.1);
                let size = r.range(CLOUD_SIZE.0, CLOUD_SIZE.1);
                let delay = r.range(CLOUD_DELAY.0, CLOUD_DELAY.1);
                self.ps.spawn(P::SMOKE, x, y, vx, vy, life, c[4], size, delay, 0);
            }
            for _ in 0..self.k.dust {
                let x = r.range(-RISE_X, RISE_X);
                let y = a.y + h * r.range(RISE_AT.0, RISE_AT.1);
                let vx = r.range(-RISE_VX, RISE_VX);
                let vy = -r.range(RISE_VY.0, RISE_VY.1);
                let life = r.range(RISE_LIFE.0, RISE_LIFE.1);
                let size = r.range(RISE_SIZE.0, RISE_SIZE.1);
                let delay = r.range(RISE_DELAY.0, RISE_DELAY.1);
                self.ps.spawn(P::SMOKE, x, y, vx, vy, life, c[3], size, delay, 0);
            }
        }
        // bits.update(dt), then chunks that hit hard kick up a little dust: in JS every resting bit is marked
        // dusted in the same update it comes to rest, so "rest && !dusted" is "came to rest in this update"
        let before: Vec<(bool, bool)> = self.bits.list.iter().map(|b| (b.life - dt > 0.0, b.rest)).collect();
        self.bits.update(dt);
        let was_rest = before.iter().filter(|b| b.0).map(|b| b.1);
        let landed: Vec<f64> = self.bits.list.iter().zip(was_rest).filter(|(b, was)| b.rest && !*was).map(|(b, _)| b.x).collect();
        for bx in landed {
            let vx = r.range(-LAND_VX, LAND_VX);
            let vy = -r.range(LAND_VY.0, LAND_VY.1);
            let life = r.range(LAND_LIFE.0, LAND_LIFE.1);
            let size = r.range(LAND_SIZE.0, LAND_SIZE.1);
            self.ps.spawn(P::DUST, bx, LAND_Y, vx, vy, life, c[3], size, 0.0, 0);
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        p.on(Layer::Base);
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Back)));
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let t = self.t;
        let (c, a) = (&self.c, &self.a);
        if t < SHATTER {
            // the shudder before it breaks
            let sh = if t >= CRACK { js::round(js::sin(t * 90.0) * js::min(1.0, (t - CRACK) / (SHATTER - CRACK)) * SHUDDER) } else { 0.0 };
            let white = t > SHATTER - 0.035;
            // (only the crackling edge throws light, the stone behind it does not)
            p.glowing(self.k.glow[0], |p| {
                for q in &self.stone {
                    let f = self.front(q.x);
                    let d = f - q.up;
                    if d < 0.0 {
                        continue;
                    }
                    let x = a.x + q.x + sh;
                    let y = a.y + q.y;
                    // the crackling edge: bright, flickering
                    if d < 0.035 && t < CREEP {
                        p.px(x, y, if rand!(q.x, q.y, (t * 24.0).floor()) < 0.5 { c[7] } else { c[6] });
                    } else if d < 0.07 && t < CREEP {
                        p.px(x, y, c[5]);
                    } else {
                        p.glowing(0.0, |p| p.px(x, y, if white { WHITE } else { q.c }));
                    }
                }
            });
            // the cracks running through it, fresh tips white
            if t >= CRACK {
                let k = clamp((t - CRACK) / 0.3, 0.0, 1.0);
                // (a crack's dark line throws no light, its bright lip and fresh tip do)
                p.glowing(self.k.glow[1], |p| {
                    for pts in &self.cracks {
                        let n = (pts.len() as f64 * k).floor();
                        let mut i = 0.0;
                        while i < n {
                            let [x, y] = pts[i as usize];
                            let px = (a.x + x).floor() + sh;
                            let py = (a.y + y).floor();
                            let fresh = i > n - 3.0;
                            if fresh {
                                p.px(px, py, WHITE);
                            } else {
                                p.glowing(0.0, |p| p.px(px, py, c[0]));
                                p.px(px, py - 1.0, c[6]);
                            }
                            i += 1.0;
                        }
                    }
                });
            }
        }
        self.bits.draw(p);
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Front)));
        self.lights.draw(p);
    }
}
