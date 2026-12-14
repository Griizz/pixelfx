// The impact (rocks thrown up that tumble and bounce and kick up dust where they land, gravel, dust rolling out
// along the floor and climbing, a ring on the floor, a white flash) is adapted from Sprite Fusion's open-source
// explosion (https://www.spritefusion.com/pixel-art-vfx/explosion), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{draw_rock, rock_r, stone_shape};
use pixelfx::core::bounds::{bits, box_reach, dust, ellipse_reach, grit, halo_reach, reach, smoke, spark, sweep, trace, twinkle, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

const DUR: f64 = 2.3;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Boulder",
        desc: "A spinning boulder arcs right shedding dust and pebbles, smashes into the floor in a white flash and bursts into tumbling chunks, gravel and rolling dust.",
        tags: &["nature", "earth", "rock", "projectile", "impact", "directional", "one-shot"],
        canvas: reach!(extent),
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#100e12", "#1e1a22", "#302a36", "#463e4c", "#5e5464", "#7c7080", "#a0949e", "#cec4c8"],
            "sparks": ["#fff3a6", "#ffe26b", "#ff8a2a", "#f2561d"],
            "size": 11,
            "throw_speed": 220,
            "throw_lift": 170,
            "chunks": 9,
            "pebbles": 14,
            "gravel": 60,
            "spark_count": 12,
            "dust": 14,
            "cloud": 6,
            "boulder_glow": 1,
            "debris_glow": 1,
            "seed": 11
        }"##,
        controls: &[
            Control { key: "size", label: "Boulder radius", group: "Boulder", help: "Radius of the boulder in pixels.", kind: ControlKind::Num { min: 6.0, max: 18.0, step: 1.0 } },
            Control { key: "throw_speed", label: "Throw speed", group: "Boulder", help: "Sideways speed; faster lands it further away.", kind: ControlKind::Num { min: 120.0, max: 300.0, step: 5.0 } },
            Control { key: "throw_lift", label: "Throw lift", group: "Boulder", help: "How steeply the boulder arcs up before it falls.", kind: ControlKind::Num { min: 100.0, max: 240.0, step: 5.0 } },
            Control::glow("boulder_glow", "Boulder"),
            Control { key: "chunks", label: "Big chunks", group: "Debris", help: "Big chunks the boulder bursts into.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "pebbles", label: "Small chunks", group: "Debris", help: "Smaller tumbling pieces.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "gravel", label: "Gravel", group: "Debris", help: "Grit thrown up by the hit.", kind: ControlKind::Count { min: 0, max: 120 } },
            Control { key: "spark_count", label: "Sparks", group: "Debris", help: "Sparks struck off the stone.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control::glow("debris_glow", "Debris"),
            Control { key: "dust", label: "Floor dust", group: "Dust", help: "Puffs of dust rolling out along the floor.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "cloud", label: "Dust cloud", group: "Dust", help: "Puffs of dust climbing off the hit.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "palette", label: "Stone colours", group: "Colour", help: "Ramp of the stone and dust, dark to bright.", kind: ControlKind::Palette },
            Control { key: "sparks", label: "Spark colours", group: "Colour", help: "Ramp of the sparks.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const X0: f64 = 6.0;
const Y0: f64 = -26.0;
const G: f64 = 860.0;

// the boulder in flight: speed lines (length, extra length of every other one, spread across the flight) 
const LINE_LEN: [f64; 2] = [10.0, 6.0];
const LINE_OFF: f64 = 0.55;
// what it sheds: the dust at the throw, the dust and pebbles in flight
const THROW_DUST_X: [f64; 2] = [0.0, 6.0];
const THROW_DUST_Y: [f64; 2] = [-4.0, 4.0];
const THROW_DUST_VX: [f64; 2] = [20.0, 70.0];
const THROW_DUST_VY: [f64; 2] = [-20.0, 20.0];
const THROW_DUST_LIFE: [f64; 2] = [0.4, 0.7];
const THROW_DUST_SIZE: [f64; 2] = [2.5, 4.5];
const FLY_DUST_X: [f64; 2] = [2.0, 6.0];
const FLY_DUST_Y: [f64; 2] = [-4.0, 4.0];
const FLY_DUST_VX: [f64; 2] = [10.0, 40.0];
const FLY_DUST_VY: [f64; 2] = [-10.0, 10.0];
const FLY_DUST_LIFE: [f64; 2] = [0.3, 0.6];
const FLY_DUST_SIZE: [f64; 2] = [2.0, 3.5];
const FLY_GRIT_X: [f64; 2] = [-4.0, 4.0];
const FLY_GRIT_Y: [f64; 2] = [-2.0, 4.0];
const FLY_GRIT_VX: f64 = 0.3;
const FLY_GRIT_VY: [f64; 2] = [-40.0, 20.0];
const FLY_GRIT_LIFE: [f64; 2] = [0.6, 0.9];
// the pixels that can sit within one block of the halo's cells: a spark's line
const SPARK_PX: f64 = 8.0;
// what it bursts into: chunks and pebbles (spread, speed, start, push right, life, size, gravity, drag and bounce),
// gravel, sparks, floor dust, a cloud, stars, and the dust a piece raises where it comes to rest
const CHUNK_A: [f64; 2] = [-1.2, 1.1];
const CHUNK_SP: [f64; 2] = [100.0, 240.0];
const CHUNK_X: [f64; 2] = [-5.0, 5.0];
const CHUNK_Y: [f64; 2] = [-5.0, 5.0];
const CHUNK_PUSH: f64 = 30.0;
const CHUNK_LIFE: [f64; 2] = [1.3, 1.7];
const CHUNK_S: [f64; 2] = [2.8, 5.2];
const CHUNK_PHYS: [f64; 3] = [1.0, 0.7, 0.35];
const PEBBLE_A: [f64; 2] = [-1.4, 1.4];
const PEBBLE_SP: [f64; 2] = [120.0, 280.0];
const PEBBLE_X: [f64; 2] = [-4.0, 4.0];
const PEBBLE_PUSH: f64 = 25.0;
const PEBBLE_LIFE: [f64; 2] = [1.1, 1.5];
const PEBBLE_S: [f64; 2] = [1.4, 2.6];
const PEBBLE_PHYS: [f64; 3] = [1.0, 0.8, 0.3];
const GRAVEL_A: f64 = 1.1;
const GRAVEL_SP: [f64; 2] = [80.0, 300.0];
const GRAVEL_DAMP: f64 = 0.3;
const GRAVEL_LIFE: [f64; 2] = [1.0, 1.8];
const GRAVEL_X: f64 = 6.0;
const GRAVEL_PUSH: f64 = 30.0;
const SPARK_A: f64 = 1.3;
const SPARK_SP: [f64; 2] = [150.0, 380.0];
const SPARK_LIFE: [f64; 2] = [0.15, 0.4];
const SPARK_PUSH: f64 = 40.0;
const FLOOR_DUST_X: [f64; 2] = [2.0, 10.0];
const FLOOR_DUST_Y: [f64; 2] = [1.0, 5.0];
const FLOOR_DUST_VX: [f64; 2] = [40.0, 140.0];
const FLOOR_DUST_PUSH: f64 = 10.0;
const FLOOR_DUST_VY: [f64; 2] = [4.0, 20.0];
const FLOOR_DUST_LIFE: [f64; 2] = [1.1, 1.8];
const FLOOR_DUST_SIZE: [f64; 2] = [4.5, 8.0];
const CLOUD_X: [f64; 2] = [-6.0, 6.0];
const CLOUD_Y: [f64; 2] = [4.0, 14.0];
const CLOUD_VX: [f64; 2] = [-15.0, 25.0];
const CLOUD_VY: [f64; 2] = [30.0, 80.0];
const CLOUD_LIFE: [f64; 2] = [1.2, 1.8];
const CLOUD_SIZE: [f64; 2] = [6.0, 9.0];
const STAR_X: [f64; 2] = [-8.0, 8.0];
const STAR_Y: [f64; 2] = [-10.0, 4.0];
const STAR_LIFE: [f64; 2] = [0.2, 0.4];
const STAR_SIZE: [f64; 2] = [1.0, 2.0];
const STAR_VY: f64 = -4.0;
const REST_X: [f64; 2] = [-1.5, 1.5];
const REST_VX: [f64; 2] = [8.0, 35.0];
const REST_VY: [f64; 2] = [2.0, 12.0];
const REST_LIFE: [f64; 2] = [0.3, 0.6];
const REST_SIZE: [f64; 2] = [1.3, 2.6];
// the hit's flash: a sparkle, rays out of the stone, a scar on the floor with ticks along it, a shock ring
const HERO_ARM: f64 = 12.0;
const FORCE: [f64; 3] = [4.0, 16.0, 8.0];
const SCAR_W: f64 = 10.0;
const SCAR_GAP: f64 = 2.0;
const SCAR_STEP: f64 = 3.0;
const SCAR_TICKS: usize = 4;
const RING_R: f64 = 46.0;
const RING_SY: f64 = 0.18;

// the boulder's own surface, turning with it: a few shallow pits, a mossy rim along one side
#[allow(clippy::too_many_arguments)]
fn surface(p: &mut Painter, x: f64, y: f64, r: f64, a: f64, s: &[u32], m: &[u32]) {
    let c = js::cos(a);
    let sn = js::sin(a);
    let at = |u: f64, v: f64| [x + (u * c - v * sn) * r, y + (u * sn + v * c) * r];
    for [u, v] in [[0.42, 0.12], [-0.3, 0.38]] {
        let [px, py] = at(u, v);
        p.px(px, py, s[3]);
    }
    for k in 0..9 {
        let g = 3.6 + (k as f64 / 8.0) * 1.3;
        let rr = if k % 3 == 1 { 0.78 } else { 0.92 };
        let [px, py] = at(js::cos(g) * rr, js::sin(g) * rr);
        p.px(px, py, m[if k % 3 == 1 { 0 } else if py < y { 2 } else { 1 }]);
    }
}

struct Boulder {
    s: Vec<u32>,
    r: Rng,
    rad: f64,
    dust: u32,
    dust2: u32,
    mossc: [u32; 3],
    ps: Particles,
    bits: Bits,
    // JS spreads `pts` and sets `dusted` on each bit; kept alongside, dropped with them
    extra: Vec<(Vec<[f64; 2]>, bool)>,
    glow: [f64; 2],
    shape: Vec<[f64; 2]>,
    t_hit: f64,
    x_hit: f64,
    t: f64,
    hit: bool,
    thrown: bool,
    vx: f64,
    vy: f64,
    n_chunks: usize,
    n_pebbles: usize,
    n_gravel: usize,
    n_sparks: usize,
    n_dust: usize,
    n_cloud: usize,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let s = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let rad = o.num("size");
    let dust = mix(s[6], hex("#9a8f86"), 0.4);
    let dust2 = mix(s[5], hex("#7a7068"), 0.35);
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(o.ramp("sparks")), ..Default::default() });
    let mossc = [hex("#1f3a1e"), hex("#3f7a2c"), hex("#7cb83a")];
    let bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    let shape = stone_shape(&r, Some(8.0));
    let (vx, vy) = (o.num("throw_speed"), -o.num("throw_lift"));
    let [t_hit, x_hit] = hit_at(rad, vx, vy);
    let n = |k: &str| o.num(k) as usize;
    Box::new(Boulder { s, r, rad, dust, dust2, mossc, ps, bits, extra: Vec::new(), glow: [o.num("boulder_glow"), o.num("debris_glow")], shape, t_hit, x_hit, t: 0.0, hit: false, thrown: false, vx, vy, n_chunks: n("chunks"), n_pebbles: n("pebbles"), n_gravel: n("gravel"), n_sparks: n("spark_count"), n_dust: n("dust"), n_cloud: n("cloud") })
}

fn at(vx: f64, vy: f64, tt: f64) -> [f64; 2] {
    [X0 + vx * tt, Y0 + vy * tt + 0.5 * G * tt * tt]
}

// when the boulder hits the floor, and where
fn hit_at(rad: f64, vx: f64, vy: f64) -> [f64; 2] {
    let t = (-vy + (vy * vy - 2.0 * G * (Y0 + rad * 0.8)).sqrt()) / G;
    [t, X0 + vx * t]
}

// the boulder along its arc, what it sheds, the flash and the scar where it lands, and everything the hit throws up
fn extent(o: &Opts) -> Extent {
    let rad = o.num("size");
    let (vx, vy) = (o.num("throw_speed"), -o.num("throw_lift"));
    let [t_hit, x_hit] = hit_at(rad, vx, vy);
    let hy = -rad * 0.6;
    let has = |k: &str| o.num(k) > 0.0;
    let (fx, fy) = trace(t_hit, |t| at(vx, vy, t));
    // about any point of the arc: the speed lines and the stone
    let lines = js::hypot(rad + 2.0 + LINE_LEN[0] + LINE_LEN[1], LINE_OFF * 1.5 * rad) + 1.0;
    let stone = sweep(reach(0.0, 0.0, rock_r(rad)), fx, fy);
    let mut e = sweep(reach(0.0, 0.0, lines.max(rock_r(rad))), fx, fy);
    // what it sheds on the way
    e = e.union(dust(&Fly::over([X0 - THROW_DUST_X[1], X0 - THROW_DUST_X[0]], [Y0 + THROW_DUST_Y[0], Y0 + THROW_DUST_Y[1]], [-THROW_DUST_VX[1], -THROW_DUST_VX[0]], THROW_DUST_VY, THROW_DUST_LIFE[1]), THROW_DUST_SIZE[1]));
    e = e.union(dust(&Fly::over([fx[0] - FLY_DUST_X[1], fx[1] - FLY_DUST_X[0]], [fy[0] + FLY_DUST_Y[0], fy[1] + FLY_DUST_Y[1]], [-FLY_DUST_VX[1], -FLY_DUST_VX[0]], FLY_DUST_VY, FLY_DUST_LIFE[1]), FLY_DUST_SIZE[1]));
    e = e.union(grit(&Fly::over([fx[0] + FLY_GRIT_X[0], fx[1] + FLY_GRIT_X[1]], [fy[0] + FLY_GRIT_Y[0], fy[1] + FLY_GRIT_Y[1]], [FLY_GRIT_VX * vx; 2], FLY_GRIT_VY, FLY_GRIT_LIFE[1]), 0.0, 2.0));
    // the flash: the stone gone white, a sparkle, rays out of it and the shock ring
    let rays = rad + FORCE[0] + FORCE[1];
    let flash = reach(x_hit, -rad * 0.8, rock_r(rad)).union(reach(x_hit, hy, HERO_ARM + 1.0)).union(box_reach(x_hit - rays, hy - rays, x_hit + rays, hy)).union(ellipse_reach(x_hit, 0.5, RING_R, RING_R * RING_SY));
    e = e.union(flash);
    // the scar, its ticks and the shock ring on the floor
    let scar = SCAR_W + SCAR_GAP + SCAR_STEP * (SCAR_TICKS - 1) as f64;
    e = e.union(box_reach(x_hit - scar, 0.0, x_hit + scar, 1.0)).union(ellipse_reach(x_hit, 0.5, RING_R, RING_R * RING_SY));
    // the pieces
    let (left, right) = ([x_hit + CHUNK_X[0], x_hit + CHUNK_X[1]], [x_hit + PEBBLE_X[0], x_hit + PEBBLE_X[1]]);
    let up = -PI / 2.0;
    let mut chunks = Extent::ZERO;
    if has("chunks") {
        let f = Fly::over(left, [hy + CHUNK_Y[0], hy + CHUNK_Y[1]], [0.0; 2], [0.0; 2], CHUNK_LIFE[1]).polar([up + CHUNK_A[0], up + CHUNK_A[1]], CHUNK_SP).push([CHUNK_PUSH; 2], [0.0; 2]);
        chunks = bits(B::CHUNK, &f, CHUNK_PHYS[0], CHUNK_PHYS[1], CHUNK_PHYS[2], CHUNK_S[1], 0.0);
        e = e.union(chunks.grow(rock_r(CHUNK_S[1])));
    }
    if has("pebbles") {
        let f = Fly::over(right, [hy; 2], [0.0; 2], [0.0; 2], PEBBLE_LIFE[1]).polar([up + PEBBLE_A[0], up + PEBBLE_A[1]], PEBBLE_SP).push([PEBBLE_PUSH; 2], [0.0; 2]);
        let b = bits(B::CHUNK, &f, PEBBLE_PHYS[0], PEBBLE_PHYS[1], PEBBLE_PHYS[2], PEBBLE_S[1], 0.0);
        e = e.union(b.grow(rock_r(PEBBLE_S[1])));
        chunks = chunks.union(b);
    }
    if has("chunks") || has("pebbles") {
        let f = Fly::over([-chunks.l + REST_X[0], chunks.r + REST_X[1]], [-0.5; 2], [-REST_VX[1], REST_VX[1]], [-REST_VY[1], -REST_VY[0]], REST_LIFE[1]);
        e = e.union(dust(&f, REST_SIZE[1]));
    }
    if has("gravel") {
        let f = Fly::over([x_hit - GRAVEL_X, x_hit + GRAVEL_X], [-1.0; 2], [0.0; 2], [0.0; 2], GRAVEL_LIFE[1]).polar([up - GRAVEL_A, up + GRAVEL_A], [GRAVEL_SP[0] * (1.0 - GRAVEL_DAMP), GRAVEL_SP[1]]).push([GRAVEL_PUSH; 2], [0.0; 2]);
        e = e.union(grit(&f, 0.0, 2.0));
    }
    if has("spark_count") {
        let sparks = spark(&Fly::at(x_hit, hy, SPARK_LIFE[1]).polar([up - SPARK_A, up + SPARK_A], SPARK_SP).push([SPARK_PUSH; 2], [0.0; 2]), 0.0);
        e = e.union(sparks).union(halo_reach(sparks, SPARK_PX * o.num("spark_count"), o.num("debris_glow")));
    }
    // the stone lights up as it flies and the flash as it breaks
    let area = PI * rad * rad;
    e = e.union(halo_reach(stone, area, o.num("boulder_glow"))).union(halo_reach(flash, area, o.num("boulder_glow")));
    if has("dust") {
        let f = Fly::over([x_hit - FLOOR_DUST_X[1], x_hit + FLOOR_DUST_X[1]], [-FLOOR_DUST_Y[1], -FLOOR_DUST_Y[0]], [-FLOOR_DUST_VX[1] + FLOOR_DUST_PUSH, FLOOR_DUST_VX[1] + FLOOR_DUST_PUSH], [-FLOOR_DUST_VY[1], -FLOOR_DUST_VY[0]], FLOOR_DUST_LIFE[1]);
        e = e.union(smoke(&f, FLOOR_DUST_SIZE[1], true));
    }
    if has("cloud") {
        let f = Fly::over([x_hit + CLOUD_X[0], x_hit + CLOUD_X[1]], [-CLOUD_Y[1], -CLOUD_Y[0]], CLOUD_VX, [-CLOUD_VY[1], -CLOUD_VY[0]], CLOUD_LIFE[1]);
        e = e.union(smoke(&f, CLOUD_SIZE[1], true));
    }
    e = e.union(twinkle(&Fly::over([x_hit + STAR_X[0], x_hit + STAR_X[1]], [hy + STAR_Y[0], hy + STAR_Y[1]], [0.0; 2], [STAR_VY; 2], STAR_LIFE[1]), STAR_SIZE[1]));
    e
}

impl Boulder {
    fn rock(&mut self, b: Bit) {
        let pts = stone_shape(&self.r, None);
        self.bits.add(b);
        self.extra.push((pts, false));
    }
}

impl Sim for Boulder {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let s = self.s.clone();
        let r = self.r.clone();
        let (dust, dust2, rad) = (self.dust, self.dust2, self.rad);
        let f = js::min(1.0, dt * 120.0);
        if !self.thrown {
            self.thrown = true;
            for _ in 0..6 {
                let x = X0 - r.range(THROW_DUST_X[0], THROW_DUST_X[1]);
                let y = Y0 + r.range(THROW_DUST_Y[0], THROW_DUST_Y[1]);
                let vx = -r.range(THROW_DUST_VX[0], THROW_DUST_VX[1]);
                let vy = r.range(THROW_DUST_VY[0], THROW_DUST_VY[1]);
                let life = r.range(THROW_DUST_LIFE[0], THROW_DUST_LIFE[1]);
                let size = r.range(THROW_DUST_SIZE[0], THROW_DUST_SIZE[1]);
                self.ps.spawn(P::DUST, x, y, vx, vy, life, dust, size, 0.0, 0);
            }
        }
        if t < self.t_hit {
            // it sheds dust and the odd pebble as it flies
            let [x, y] = at(self.vx, self.vy, t);
            if r.chance(0.5 * f) {
                let px = x - r.range(FLY_DUST_X[0], FLY_DUST_X[1]);
                let py = y + r.range(FLY_DUST_Y[0], FLY_DUST_Y[1]);
                let vx = -r.range(FLY_DUST_VX[0], FLY_DUST_VX[1]);
                let vy = r.range(FLY_DUST_VY[0], FLY_DUST_VY[1]);
                let life = r.range(FLY_DUST_LIFE[0], FLY_DUST_LIFE[1]);
                let size = r.range(FLY_DUST_SIZE[0], FLY_DUST_SIZE[1]);
                self.ps.spawn(P::DUST, px, py, vx, vy, life, dust, size, 0.0, 0);
            }
            if r.chance(0.12 * f) {
                let px = x + r.range(FLY_GRIT_X[0], FLY_GRIT_X[1]);
                let py = y + r.range(FLY_GRIT_Y[0], FLY_GRIT_Y[1]);
                let vy = r.range(FLY_GRIT_VY[0], FLY_GRIT_VY[1]);
                let life = r.range(FLY_GRIT_LIFE[0], FLY_GRIT_LIFE[1]);
                let col = r.pick(&[s[5], s[4]]);
                let size = if r.chance(0.3) { 2.0 } else { 1.0 };
                self.ps.spawn(P::GRIT, px, py, self.vx * FLY_GRIT_VX, vy, life, col, size, 0.0, 0);
            }
        }
        if !self.hit && t >= self.t_hit {
            self.hit = true;
            let x = self.x_hit;
            let y = -rad * 0.6;
            // big chunks of the boulder, thrown up and on, spinning
            for _ in 0..self.n_chunks {
                let a = -PI / 2.0 + r.range(CHUNK_A[0], CHUNK_A[1]);
                let sp = r.range(CHUNK_SP[0], CHUNK_SP[1]);
                let b = Bit {
                    kind: B::CHUNK,
                    x: x + r.range(CHUNK_X[0], CHUNK_X[1]),
                    y: y + r.range(CHUNK_Y[0], CHUNK_Y[1]),
                    vx: js::cos(a) * sp + 30.0,
                    vy: js::sin(a) * sp,
                    g: 1.0,
                    drag: 0.7,
                    bounce: 0.35,
                    life: r.range(CHUNK_LIFE[0], CHUNK_LIFE[1]),
                    a: r.range(0.0, TAU),
                    va: r.range(-14.0, 14.0),
                    s: r.range(CHUNK_S[0], CHUNK_S[1]),
                    ..Bit::default()
                };
                self.rock(b);
            }
            for _ in 0..self.n_pebbles {
                let a = -PI / 2.0 + r.range(PEBBLE_A[0], PEBBLE_A[1]);
                let sp = r.range(PEBBLE_SP[0], PEBBLE_SP[1]);
                let b = Bit {
                    kind: B::CHUNK,
                    x: x + r.range(PEBBLE_X[0], PEBBLE_X[1]),
                    y,
                    vx: js::cos(a) * sp + 25.0,
                    vy: js::sin(a) * sp,
                    g: 1.0,
                    drag: 0.8,
                    bounce: 0.3,
                    life: r.range(PEBBLE_LIFE[0], PEBBLE_LIFE[1]),
                    a: r.range(0.0, TAU),
                    va: r.range(-18.0, 18.0),
                    s: r.range(PEBBLE_S[0], PEBBLE_S[1]),
                    ..Bit::default()
                };
                self.rock(b);
            }
            for _ in 0..self.n_gravel {
                let u = r.range(-1.0, 1.0);
                let a = -PI / 2.0 + u * 1.1;
                let sp = r.range(GRAVEL_SP[0], GRAVEL_SP[1]) * (1.0 - GRAVEL_DAMP * u.abs());
                let life = r.range(GRAVEL_LIFE[0], GRAVEL_LIFE[1]);
                let col = r.pick(&[s[6], s[5], s[4], s[4], s[3]]);
                let size = if r.chance(0.4) { 2.0 } else { 1.0 };
                self.ps.spawn(P::GRIT, x + u * GRAVEL_X, -1.0, js::cos(a) * sp + GRAVEL_PUSH, js::sin(a) * sp, life, col, size, 0.0, 0);
            }
            for _ in 0..self.n_sparks {
                let a = -PI / 2.0 + r.range(-SPARK_A, SPARK_A);
                let sp = r.range(SPARK_SP[0], SPARK_SP[1]);
                let life = r.range(SPARK_LIFE[0], SPARK_LIFE[1]);
                self.ps.spawn(P::SPARK, x, y, js::cos(a) * sp + SPARK_PUSH, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
            // dust rolling out both ways along the floor, and a cloud climbing off the hit
            for _ in 0..self.n_dust {
                let sd = r.sign();
                let px = x + sd * r.range(FLOOR_DUST_X[0], FLOOR_DUST_X[1]);
                let py = -r.range(FLOOR_DUST_Y[0], FLOOR_DUST_Y[1]);
                let vx = sd * r.range(FLOOR_DUST_VX[0], FLOOR_DUST_VX[1]) + FLOOR_DUST_PUSH;
                let vy = -r.range(FLOOR_DUST_VY[0], FLOOR_DUST_VY[1]);
                let life = r.range(FLOOR_DUST_LIFE[0], FLOOR_DUST_LIFE[1]);
                let col = if r.chance(0.5) { dust } else { dust2 };
                let size = r.range(FLOOR_DUST_SIZE[0], FLOOR_DUST_SIZE[1]);
                let delay = r.range(0.0, 0.05);
                self.ps.spawn(P::SMOKE, px, py, vx, vy, life, col, size, delay, PF::BIG);
            }
            for _ in 0..self.n_cloud {
                let px = x + r.range(CLOUD_X[0], CLOUD_X[1]);
                let py = -r.range(CLOUD_Y[0], CLOUD_Y[1]);
                let vx = r.range(CLOUD_VX[0], CLOUD_VX[1]);
                let vy = -r.range(CLOUD_VY[0], CLOUD_VY[1]);
                let life = r.range(CLOUD_LIFE[0], CLOUD_LIFE[1]);
                let size = r.range(CLOUD_SIZE[0], CLOUD_SIZE[1]);
                let delay = r.range(0.0, 0.1);
                self.ps.spawn(P::SMOKE, px, py, vx, vy, life, dust, size, delay, PF::BIG);
            }
            for _ in 0..3 {
                let px = x + r.range(STAR_X[0], STAR_X[1]);
                let py = y + r.range(STAR_Y[0], STAR_Y[1]);
                let life = r.range(STAR_LIFE[0], STAR_LIFE[1]);
                let size = r.range(STAR_SIZE[0], STAR_SIZE[1]);
                self.ps.spawn(P::STAR, px, py, 0.0, STAR_VY, life, s[7], size, 0.0, 0);
            }
        }
        let mut i = self.bits.list.len();
        while i > 0 {
            i -= 1;
            if self.bits.list[i].life - dt <= 0.0 {
                self.extra.remove(i);
            }
        }
        self.bits.update(dt);
        for (i, b) in self.bits.list.iter().enumerate() {
            if b.rest && !self.extra[i].1 {
                self.extra[i].1 = true;
                for _ in 0..2 {
                    let x = b.x + r.range(REST_X[0], REST_X[1]);
                    let vx = r.sign() * r.range(REST_VX[0], REST_VX[1]);
                    let vy = -r.range(REST_VY[0], REST_VY[1]);
                    let life = js::min(r.range(REST_LIFE[0], REST_LIFE[1]), DUR - 0.05 - t);
                    let size = r.range(REST_SIZE[0], REST_SIZE[1]);
                    self.ps.spawn(P::DUST, x, -0.5, vx, vy, life, dust2, size, 0.0, 0);
                }
            }
        }
        self.ps.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (s, t, x_hit) = (&self.s, self.t, self.x_hit);
        let e = t - self.t_hit;
        // the scar it leaves: a dark dent with cracks running from it, fading at the end
        if e > 0.0 {
            let fade = 1.0 - smooth(DUR - 0.6, DUR - 0.15, t);
            let w = SCAR_W * js::min(1.0, e / 0.05);
            let mut x = (-w).floor();
            while x <= w {
                let d = x.abs() / w;
                p.dot(x_hit + x, 0.0, if d < 0.6 { s[0] } else { s[1] }, fade);
                if d < 0.5 {
                    p.dot(x_hit + x, 1.0, s[1], fade * 0.8);
                }
                x += 1.0;
            }
            for sd in [-1.0, 1.0] {
                for k in 0..SCAR_TICKS {
                    p.dot(x_hit + sd * (w + SCAR_GAP + k as f64 * SCAR_STEP), if k & 1 != 0 { 1.0 } else { 0.0 }, s[1], fade * (1.0 - k as f64 / 4.0));
                }
            }
            let k = e / 0.45;
            if k < 1.0 {
                p.glowing(self.glow[0], |p| band(p, x_hit, 0.5, RING_R * ease::out_cubic(k), RING_SY, js::max(1.0, 3.0 * (1.0 - k)), 1.15 - k, &[s[4], s[6], hex("#ffd27a"), WHITE], |g| js::sin(g) < 0.0, false));
            }
        }
        p.glowing(self.glow[1], |p| self.ps.draw(p, Some(Pass::Back)));
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (s, t, x_hit, t_hit, rad) = (&self.s, self.t, self.x_hit, self.t_hit, self.rad);
        if t < t_hit {
            let [x, y] = at(self.vx, self.vy, t);
            let sp = js::hypot(self.vx, self.vy + G * t);
            let ux = self.vx / sp;
            let uy = (self.vy + G * t) / sp;
            // speed lines trailing it
            for i in 0..4 {
                let off = (i as f64 - 1.5) * rad * LINE_OFF;
                let nx = -uy * off;
                let ny = ux * off;
                let l = LINE_LEN[0] + (i % 2) as f64 * LINE_LEN[1];
                p.line(x - ux * (rad + 2.0) + nx, y - uy * (rad + 2.0) + ny, x - ux * (rad + 2.0 + l) + nx, y - uy * (rad + 2.0 + l) + ny, if i % 2 != 0 { s[5] } else { s[6] }, 0.8);
            }
            p.glowing(self.glow[0], |p| {
                draw_rock(p, x, y, rad, t * 13.0, &self.shape, s, 1.0, false);
                surface(p, x, y, rad * 0.8, t * 13.0, s, &self.mossc);
            });
        }
        let e = t - t_hit;
        if (0.0..0.07).contains(&e) {
            // the hero frame: the boulder flashes white as it breaks, lines of force burst out
            p.glowing(self.glow[0], |p| {
                draw_rock(p, x_hit, -rad * 0.8, rad, t_hit * 13.0, &self.shape, s, 1.0, true);
                sparkle(p, x_hit, -rad * 0.6, HERO_ARM * (1.0 - e / 0.07), WHITE, hex("#ffd27a"), 0.0);
            });
        }
        if (0.0..0.14).contains(&e) {
            let k = e / 0.14;
            p.glowing(self.glow[0], |p| {
                for i in 0..9 {
                    let a = -PI + (i as f64 / 8.0) * PI;
                    let r0 = rad + FORCE[0] + FORCE[1] * k;
                    let r1 = r0 + FORCE[2] * (1.0 - k);
                    p.line(x_hit + js::cos(a) * r0, -rad * 0.6 + js::sin(a) * r0, x_hit + js::cos(a) * r1, -rad * 0.6 + js::sin(a) * r1, if k < 0.5 { WHITE } else { s[6] }, 1.0);
                }
            });
        }
        if e > 0.0 {
            let k = e / 0.45;
            if k < 1.0 {
                p.glowing(self.glow[0], |p| band(p, x_hit, 0.5, RING_R * ease::out_cubic(k), RING_SY, js::max(1.0, 3.0 * (1.0 - k)), 1.15 - k, &[s[4], s[6], hex("#ffd27a"), WHITE], |g| js::sin(g) >= 0.0, false));
            }
        }
        for (i, b) in self.bits.list.iter().enumerate() {
            draw_rock(p, b.x, b.y, b.s, b.a, &self.extra[i].0, s, js::min(1.0, b.life / 0.4), false);
        }
        p.glowing(self.glow[1], |p| self.ps.draw(p, Some(Pass::Front)));
    }
}
