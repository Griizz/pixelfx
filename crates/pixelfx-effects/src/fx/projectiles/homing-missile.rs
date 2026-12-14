// The blast's particle recipe (fire that cools, sparks, embers, grit, rocks, scorch, floor ring, lights) is adapted
// from Sprite Fusion's open-source explosion (https://www.spritefusion.com/pixel-art-vfx/explosion),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{cloud, corners, puffs_reach, turn_sprite, CloudOpts, Puffs, Smoke, SmokeAdd};
use pixelfx::core::bounds::{self, ellipse_reach, glow_reach, halo_reach, reach, rect, sweep, trace, trig_range, Fly};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Homing missile",
        desc: "A missile kicks off, arcs up, rolls over and dives onto its target (the origin), its smoke trail left hanging in the air, and hits in a fiery blast of flame, sparks and rocks.",
        tags: &["projectile", "missile", "rocket", "homing", "smoke", "explosion", "one-shot"],
        canvas: reach!(extent),
        duration: DURATION,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "metal": ["#25243a", "#3e4058", "#61667f", "#8e97b0", "#c4cce0"],
            "smoke": ["#26222e", "#3b3644", "#544e5e", "#6f6979", "#8c8596", "#aca5b5", "#cbc4d2"],
            "stone": "#4a3f69",
            "fly": 1.15,
            "trail_gap": 1.5,
            "fire": 26,
            "sparks": 70,
            "embers": 22,
            "rocks": 16,
            "grit": 60,
            "smoke_puffs": 18,
            "flight_glow": 1,
            "blast_glow": 1,
            "seed": 8
        }"##,
        steps: &[("fly", Step::Num(0.05)), ("trail_gap", Step::Num(0.1))],
        controls: &[
            Control { key: "fly", label: "Flight time", group: "Flight", help: "Seconds from launch to impact.", kind: ControlKind::Num { min: 0.6, max: 2.0, step: 0.05 } },
            Control { key: "trail_gap", label: "Trail puff spacing", group: "Flight", help: "Pixels of flight between puffs of trail smoke; smaller is denser.", kind: ControlKind::Num { min: 0.8, max: 4.0, step: 0.1 } },
            Control { key: "metal", label: "Missile colours", group: "Flight", help: "Ramp of the missile body.", kind: ControlKind::Palette },
            Control::glow("flight_glow", "Flight"),
            Control { key: "fire", label: "Fireballs", group: "Blast", help: "Balls of flame thrown out by the hit.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "sparks", label: "Sparks", group: "Blast", help: "Sparks thrown up by the hit.", kind: ControlKind::Count { min: 0, max: 150 } },
            Control { key: "embers", label: "Embers", group: "Blast", help: "Slow embers drifting off.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control::glow("blast_glow", "Blast"),
            Control { key: "rocks", label: "Rocks", group: "Debris", help: "Chunks of stone that bounce and settle.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "grit", label: "Grit", group: "Debris", help: "Specks of dirt thrown up.", kind: ControlKind::Count { min: 0, max: 120 } },
            Control { key: "stone", label: "Stone colour", group: "Debris", help: "Colour of the rocks, grit and ring of dust.", kind: ControlKind::Color },
            Control { key: "smoke_puffs", label: "Smoke puffs", group: "Smoke", help: "Puffs in the column rolling off the fire.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "smoke", label: "Smoke colours", group: "Smoke", help: "Ramp of the smoke.", kind: ControlKind::Palette },
            Control { key: "palette", label: "Fire colours", group: "Colour", help: "Ramp of the flames and sparks, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const DURATION: f64 = 3.8;
// the path: up out of the launcher, over the top, and down onto the target, faster all the way
const PATH: [[f64; 2]; 4] = [[-130.0, -22.0], [-114.0, -110.0], [-30.0, -120.0], [0.0, 0.0]];
fn at(u: f64) -> [f64; 2] {
    let v = 1.0 - u;
    let a = v * v * v;
    let b = 3.0 * v * v * u;
    let c = 3.0 * v * u * u;
    let d = u * u * u;
    [
        a * PATH[0][0] + b * PATH[1][0] + c * PATH[2][0] + d * PATH[3][0],
        a * PATH[0][1] + b * PATH[1][1] + c * PATH[2][1] + d * PATH[3][1],
    ]
}
fn heading(u: f64) -> f64 {
    let v = 1.0 - u;
    let d = |i: usize| 3.0 * v * v * (PATH[1][i] - PATH[0][i]) + 6.0 * v * u * (PATH[2][i] - PATH[1][i]) + 3.0 * u * u * (PATH[3][i] - PATH[2][i]);
    js::atan2(d(1), d(0))
}
fn progress(t: f64, fly: f64) -> f64 {
    js::pow(clamp01(t / fly), 1.45)
}
// the missile, nose right: fins, a body lit on top, a red warhead with a white tip
const MISSILE: &[&str] = &["ff..........", ".fhhhhhhhre.", "nmmmmmmmmrrw", ".fsssssssrd.", "ff.........."];
// what reaches: the missile (its jet and glows), the trail it hangs behind it and the sparks it sheds, the puffs of
// the launch, then the hit: its lights, flames, sparks, embers, rocks (and the dust they raise), grit, smoke, the
// scorch, the shock ring and the flash. Ranges are `[lo, hi]`; `*_V` speeds, `*_LIFE` seconds.
const MISSILE_AT: [f64; 2] = [6.0, 2.5];
const JET: [f64; 4] = [6.5, 5.0, 3.0, 0.8];
// the most pixels that sit within one block of the halo's cells: the motor's jet, the blast's fire
const JET_PX: f64 = 12.0;
const SPARK_PX: f64 = 8.0;
const BLAST_PX: f64 = 600.0;
const TRAIL_BACK: f64 = 7.0;
const TRAIL_JIT: f64 = 0.6;
const TRAIL_V: [f64; 2] = [10.0, 30.0];
const TRAIL_JV: f64 = 6.0;
const TRAIL_R: [f64; 3] = [1.4, 3.5, 6.0];
const TRAIL_LIFE: [f64; 2] = [1.5, 2.3];
const TRAIL_A: f64 = 0.5;
const TRAIL_RISE: f64 = 4.0;
const TRAIL_DRAG: f64 = 3.0;
const TRAIL_GROW: f64 = 1.2;
const TRAIL_SPARK_SPREAD: f64 = 0.5;
const TRAIL_SPARK_V: [f64; 2] = [40.0, 140.0];
const TRAIL_SPARK_LIFE: [f64; 2] = [0.15, 0.35];
const LAUNCH_LIGHT: [f64; 2] = [30.0, 0.7];
const LAUNCH_OFF: f64 = 2.0;
const LAUNCH_VX: [f64; 2] = [-30.0, 20.0];
const LAUNCH_VY: [f64; 2] = [-10.0, 15.0];
const LAUNCH_R: [f64; 3] = [2.0, 5.0, 7.5];
const LAUNCH_LIFE: [f64; 2] = [1.2, 1.8];
const LAUNCH_A: f64 = 0.6;
const LAUNCH_RISE: f64 = 8.0;
const LAUNCH_PUFFS: usize = 6;
const BLAST_Y: f64 = -6.0;
const FIRE_D: f64 = 6.0;
const FIRE_V: [f64; 2] = [30.0, 170.0];
const FIRE_LIFE: [f64; 2] = [0.45, 0.95];
const FIRE_SIZE: [f64; 2] = [3.2, 6.5];
const FIRE_FLAT: f64 = 0.75;
const FIRE_LIFT: f64 = 40.0;
const FLAMES: usize = 5;
const FLAME_X: f64 = 3.0;
const FLAME_VX: f64 = 10.0;
const FLAME_VY: [f64; 2] = [90.0, 150.0];
const FLAME_LIFE: [f64; 2] = [0.7, 1.1];
const FLAME_SIZE: [f64; 2] = [4.0, 5.5];
const SPARK_ARC: f64 = 0.12;
const SPARK_V: [f64; 2] = [110.0, 280.0];
const SPARK_LIFE: [f64; 2] = [0.2, 0.65];
const SPARK_LIFT: f64 = 40.0;
const EMBER_R: f64 = 4.0;
const EMBER_V: [f64; 2] = [30.0, 110.0];
const EMBER_LIFE: [f64; 2] = [0.9, 1.6];
const EMBER_LIFT: f64 = 50.0;
const ROCK_X: f64 = 5.0;
const ROCK_Y: f64 = -2.0;
const ROCK_VX: f64 = 110.0;
const ROCK_VY: [f64; 2] = [140.0, 290.0];
const ROCK_LIFE: [f64; 2] = [1.5, 2.2];
const ROCK_S: [f64; 2] = [1.0, 2.0];
const ROCK_G: f64 = 1.0;
const ROCK_DRAG: f64 = 0.4;
const ROCK_BOUNCE: f64 = 0.3;
// a rock of size s is drawn 0.6 + 0.75 s wide, in a box a cell wider
const ROCK_DRAW: [f64; 2] = [0.6, 0.75];
const DUST_Y: f64 = -0.5;
const DUST_X: f64 = 1.0;
const DUST_VX: [f64; 2] = [8.0, 30.0];
const DUST_VY: [f64; 2] = [2.0, 14.0];
const DUST_LIFE: [f64; 2] = [0.3, 0.6];
const DUST_SIZE: [f64; 2] = [1.2, 2.2];
const GRIT_X: f64 = 4.0;
const GRIT_Y: f64 = -1.0;
const GRIT_SPREAD: f64 = 0.55;
const GRIT_V: [f64; 2] = [80.0, 220.0];
const GRIT_EDGE: f64 = 0.4;
const GRIT_LIFE: [f64; 2] = [1.0, 1.8];
const GRIT_SIZE: f64 = 2.0;
// the column's puffs leave on an arc of `COLUMN_ARC` half turns, `COLUMN_LIFT` of them lifted the more the later
const COLUMN_ARC: [f64; 2] = [1.15, 1.85];
const COLUMN_V: [f64; 2] = [20.0, 90.0];
const COLUMN_R: f64 = 4.0;
const COLUMN_SIDE: f64 = 0.7;
const COLUMN_LIFT: f64 = 45.0;
const COLUMN_SIZE: [f64; 3] = [3.0, 8.0, 14.0];
const COLUMN_LIFE: [f64; 2] = [1.7, 2.2];
const COLUMN_A: f64 = 0.62;
const COLUMN_RISE: [f64; 2] = [30.0, 2.0];
const COLUMN_DRAG: f64 = 1.8;
const FLOOR_PUFFS: usize = 12;
const FLOOR_X: f64 = 6.0;
const FLOOR_Y: f64 = -3.0;
const FLOOR_V: [f64; 2] = [60.0, 150.0];
const FLOOR_VY: [f64; 2] = [3.0, 12.0];
const FLOOR_SIZE: [f64; 3] = [2.5, 6.0, 9.0];
const FLOOR_LIFE: [f64; 2] = [1.1, 1.7];
const FLOOR_A: f64 = 0.5;
const FLOOR_RISE: f64 = 6.0;
const FLOOR_DRAG: f64 = 3.0;
const SCORCH_RX: f64 = 16.0;
const SCORCH_ROWS: f64 = 2.0;
const SHOCK_R: f64 = 60.0;
const SHOCK_FLAT: f64 = 0.16;
const SHOCK_W: f64 = 4.0;
const SHOCK_Y: f64 = 0.5;
const SHOCK_TIME: f64 = 0.45;
const FLASH_R: f64 = 14.0;
const FLASH_RIM: f64 = 1.2;
const FLASH_TIME: f64 = 0.07;
const RING_R: [f64; 2] = [8.0, 30.0];
const RING_W: [f64; 2] = [2.5, 0.4];
const RING_TIME: f64 = 0.3;

fn extent(o: &Opts) -> Extent {
    let n = |k: &str| o.num(k);
    let (px, py) = trace(1.0, at);
    let sprite = js::hypot(js::max(MISSILE_AT[0], MISSILE[0].len() as f64 - MISSILE_AT[0]), js::max(MISSILE_AT[1], MISSILE.len() as f64 - MISSILE_AT[1])) + 1.0;
    let (fg, bg) = (n("flight_glow"), n("blast_glow"));
    let jet = reach(0.0, 0.0, JET[0] + JET[1] + JET[2] + JET[3] + 0.5);
    let head = reach(0.0, 0.0, sprite).union(jet).union(halo_reach(jet, JET_PX, fg));
    let mut e = sweep(head, px, py);
    let puffs = |x: [f64; 2], y: [f64; 2], launch: Vec<[f64; 2]>, rise: [f64; 2], drag: f64, life: f64, a: f64, r: [f64; 3]| {
        puffs_reach(&Puffs { x, y, launch, rise, drag: [drag; 2], curl: [0.0; 2], life, a, r })
    };
    // the trail and the sparks leave from a little behind the nose
    let (sx, sy) = trace(1.0, |u| {
        let [x, y] = at(u);
        let h = heading(u);
        [x - TRAIL_BACK * js::cos(h), y - TRAIL_BACK * js::sin(h)]
    });
    let drift = TRAIL_V[1] + TRAIL_JV;
    e = e.union(puffs([sx[0] - TRAIL_JIT, sx[1] + TRAIL_JIT], [sy[0] - TRAIL_JIT, sy[1] + TRAIL_JIT], corners([-drift, drift], [-drift, drift]), [TRAIL_RISE; 2], TRAIL_DRAG, TRAIL_LIFE[1], TRAIL_A, [TRAIL_R[0], TRAIL_R[2], TRAIL_GROW]));
    let v = TRAIL_SPARK_V[1];
    let trail = bounds::spark(&Fly::over(sx, sy, [-v, v], [-v, v], TRAIL_SPARK_LIFE[1]), 0.0);
    e = e.union(trail).union(halo_reach(trail, SPARK_PX, fg));
    e = e.union(glow_reach(PATH[0][0], PATH[0][1], LAUNCH_LIGHT[0], LAUNCH_LIGHT[1] * fg));
    let at0 = [PATH[0][0] + LAUNCH_OFF; 2];
    let at1 = [PATH[0][1] + LAUNCH_OFF; 2];
    e = e.union(puffs(at0, at1, corners(LAUNCH_VX, LAUNCH_VY), [LAUNCH_RISE; 2], SmokeAdd::DEFAULT.drag, LAUNCH_LIFE[1], LAUNCH_A, [LAUNCH_R[0], LAUNCH_R[2], SmokeAdd::DEFAULT.grow]));
    // the hit
    let y = BLAST_Y;
    let mut blast = reach(0.0, y, FLASH_R + FLASH_RIM);
    // the ring of flame is clipped at the floor
    let ring = reach(0.0, y, RING_R[0] + RING_R[1] + RING_W[0] + RING_W[1]);
    blast = blast.union(ring.intersect(Extent::new(f64::MAX, f64::MAX, f64::MAX, -y + 1.0)));
    if n("fire") > 0.0 {
        let f = Fly::at(0.0, y, FIRE_LIFE[1]).x(-FIRE_D, FIRE_D).y(-FIRE_D, FIRE_D).speed([-FIRE_V[1], FIRE_V[1]], [-FIRE_FLAT * FIRE_V[1] - FIRE_LIFT, FIRE_FLAT * FIRE_V[1] - FIRE_LIFT]);
        blast = blast.union(fire(&f, FIRE_SIZE[1]));
    }
    let f = Fly::at(0.0, y, FLAME_LIFE[1]).x(-FLAME_X, FLAME_X).speed([-FLAME_VX, FLAME_VX], [-FLAME_VY[1], -FLAME_VY[0]]);
    blast = blast.union(fire(&f, FLAME_SIZE[1]));
    if n("sparks") > 0.0 {
        let f = Fly::at(0.0, y, SPARK_LIFE[1]).polar([PI + SPARK_ARC, TAU - SPARK_ARC], SPARK_V).push([0.0; 2], [-SPARK_LIFT; 2]);
        blast = blast.union(bounds::spark(&f, 0.0));
    }
    if n("embers") > 0.0 {
        let f = Fly::at(0.0, y, EMBER_LIFE[1]).x(-EMBER_R, EMBER_R).y(-EMBER_R, EMBER_R).polar([PI, TAU], EMBER_V).push([0.0; 2], [-EMBER_LIFT; 2]);
        blast = blast.union(bounds::ember(&f, 1.0));
    }
    if n("rocks") > 0.0 {
        let f = Fly::at(0.0, ROCK_Y, ROCK_LIFE[1]).x(-ROCK_X, ROCK_X).speed([-ROCK_VX, ROCK_VX], [-ROCK_VY[1], -ROCK_VY[0]]);
        let rocks = bounds::bits(B::CHUNK, &f, ROCK_G, ROCK_DRAG, ROCK_BOUNCE, ROCK_S[1], ROCK_DRAW[0] + ROCK_DRAW[1] * ROCK_S[1] + 1.0);
        e = e.union(rocks);
        // the dust a rock raises where it lands
        let d = Fly::over([-rocks.l - DUST_X, rocks.r + DUST_X], [DUST_Y; 2], [-DUST_VX[1], DUST_VX[1]], [-DUST_VY[1], -DUST_VY[0]], DUST_LIFE[1]);
        e = e.union(bounds::dust(&d, DUST_SIZE[1]));
    }
    if n("grit") > 0.0 {
        let f = Fly::at(0.0, GRIT_Y, GRIT_LIFE[1]).x(-GRIT_X, GRIT_X).polar([-PI / 2.0 - GRIT_SPREAD, -PI / 2.0 + GRIT_SPREAD], [GRIT_V[0] * (1.0 - GRIT_EDGE), GRIT_V[1]]);
        e = e.union(bounds::grit(&f, 0.0, GRIT_SIZE));
    }
    let puffs_n = n("smoke_puffs");
    if puffs_n > 0.0 {
        let (cr, sr) = trig_range([PI * COLUMN_ARC[0], PI * COLUMN_ARC[1]]);
        let col = puffs(
            [cr[0] * COLUMN_R, cr[1] * COLUMN_R],
            [y + sr[0] * COLUMN_R, y + sr[1] * COLUMN_R],
            corners([cr[0] * COLUMN_V[1] * COLUMN_SIDE, cr[1] * COLUMN_V[1] * COLUMN_SIDE], [sr[0] * COLUMN_V[1] - COLUMN_LIFT, sr[1] * COLUMN_V[0]]),
            [COLUMN_RISE[0], COLUMN_RISE[0] + COLUMN_RISE[1] * (puffs_n - 1.0)],
            COLUMN_DRAG,
            COLUMN_LIFE[1],
            COLUMN_A,
            [COLUMN_SIZE[0], COLUMN_SIZE[2], SmokeAdd::DEFAULT.grow],
        );
        e = e.union(col);
    }
    let floor = puffs([-FLOOR_X, FLOOR_X], [FLOOR_Y; 2], corners([-FLOOR_V[1], FLOOR_V[1]], [-FLOOR_VY[1], -FLOOR_VY[0]]), [FLOOR_RISE; 2], FLOOR_DRAG, FLOOR_LIFE[1], FLOOR_A, [FLOOR_SIZE[0], FLOOR_SIZE[2], SmokeAdd::DEFAULT.grow]);
    e = e.union(floor);
    e = e.union(rect([-SCORCH_RX - 1.0, SCORCH_RX + 1.0], [0.0, SCORCH_ROWS + 1.0]).grow(1.0));
    e = e.union(ellipse_reach(0.0, SHOCK_Y, SHOCK_R, SHOCK_R * SHOCK_FLAT).grow(1.0));
    e.union(blast).union(halo_reach(blast, BLAST_PX, bg))
}

// the centres of FIRE puffs (`Particles::update_with`: a sway of up to 30 px/s², a rise of 95, drag 5 and 3.2) of up
// to `size`, with their tongue (1.32 r)
fn fire(f: &Fly, size: f64) -> Extent {
    bounds::drift(f, [-30.0, 30.0], [-95.0; 2], 5.0, 3.2).grow(1.32 * size + 0.5)
}

struct StoneC {
    light: u32,
    body: u32,
    shade: u32,
    dust: u32,
}

struct HomingMissile {
    f: Vec<u32>,
    sm: Vec<u32>,
    r: Rng,
    stone: StoneC,
    ps: Particles,
    // the sparks the missile sheds in flight, lit at the flight's strength
    ps_trail: Particles,
    smoke: Smoke,
    rocks: Bits,
    dusted: Vec<bool>,
    lights: Lights,
    flight_glow: f64,
    blast_glow: f64,
    pal: Vec<(char, u32)>,
    t: f64,
    emit: f64,
    hit: bool,
    fly: f64,
    trail_gap: f64,
    n_fire: usize,
    n_sparks: usize,
    n_embers: usize,
    n_rocks: usize,
    n_grit: usize,
    n_puffs: usize,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let f = fit(&o.ramp("palette"), 9);
    let m = fit(&o.ramp("metal"), 5);
    let sm = fit(&o.ramp("smoke"), 7);
    let r = Rng::new(o.num("seed"));
    let st = o.color("stone");
    let (fly, trail_gap) = (o.num("fly"), o.num("trail_gap"));
    let (n_fire, n_sparks, n_embers) = (o.num("fire") as usize, o.num("sparks") as usize, o.num("embers") as usize);
    let (n_rocks, n_grit, n_puffs) = (o.num("rocks") as usize, o.num("grit") as usize, o.num("smoke_puffs") as usize);
    let stone = StoneC { light: mix(scale(st, 1.35), WHITE, 0.08), body: st, shade: scale(st, 0.64), dust: mix(scale(st, 1.2), hex("#968c96"), 0.3) };
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![f[7], f[6], f[4], f[3]]), ..Default::default() });
    let mut ps_trail = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![f[7], f[6], f[4], f[3]]), ..Default::default() });
    ps_trail.glow[P::SPARK as usize] = o.num("flight_glow");
    for kind in [P::FIRE, P::SPARK, P::EMBER] {
        ps.glow[kind as usize] = o.num("blast_glow");
    }
    let mut smoke = Smoke::new(r.clone());
    let rocks = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    let mut lights = Lights::new();
    let pal = vec![('f', m[1]), ('h', m[4]), ('m', m[3]), ('s', m[1]), ('n', m[0]), ('r', f[2]), ('e', f[3]), ('d', f[1]), ('w', WHITE)];
    // the launch light has no drawn source: it stays a raw light at the flight's strength
    lights.add(PATH[0][0], PATH[0][1], LAUNCH_LIGHT[0], f[4], LAUNCH_LIGHT[1] * o.num("flight_glow"), 0.25);
    for _ in 0..LAUNCH_PUFFS {
        smoke.add(SmokeAdd {
            x: PATH[0][0] + LAUNCH_OFF,
            y: PATH[0][1] + LAUNCH_OFF,
            vx: r.range(LAUNCH_VX[0], LAUNCH_VX[1]),
            vy: r.range(LAUNCH_VY[0], LAUNCH_VY[1]),
            r0: LAUNCH_R[0],
            r1: r.range(LAUNCH_R[1], LAUNCH_R[2]),
            life: r.range(LAUNCH_LIFE[0], LAUNCH_LIFE[1]),
            a: LAUNCH_A,
            warm: 1.0,
            rise: LAUNCH_RISE,
            ..SmokeAdd::DEFAULT
        });
    }
    Box::new(HomingMissile { f, sm, r, stone, ps, ps_trail, smoke, rocks, dusted: Vec::new(), lights, flight_glow: o.num("flight_glow"), blast_glow: o.num("blast_glow"), pal, t: 0.0, emit: 0.0, hit: false, fly, trail_gap, n_fire, n_sparks, n_embers, n_rocks, n_grit, n_puffs })
}

impl HomingMissile {
    fn blast(&mut self) {
        let (f, r, stone) = (&self.f, &self.r, &self.stone);
        let y = BLAST_Y;
        let (n_fire, n_sparks, n_embers, n_rocks, n_grit, n_puffs) = (self.n_fire, self.n_sparks, self.n_embers, self.n_rocks, self.n_grit, self.n_puffs);
        for _ in 0..n_fire {
            let a = r.range(0.0, TAU);
            let d = r.range(0.0, FIRE_D);
            let sp = r.range(FIRE_V[0], FIRE_V[1]);
            let life = r.range(FIRE_LIFE[0], FIRE_LIFE[1]);
            let size = r.range(FIRE_SIZE[0], FIRE_SIZE[1]);
            self.ps.spawn(P::FIRE, js::cos(a) * d, y + js::sin(a) * d, js::cos(a) * sp, js::sin(a) * sp * FIRE_FLAT - FIRE_LIFT, life, 0, size, 0.0, 0);
        }
        for _ in 0..FLAMES {
            let x = r.range(-FLAME_X, FLAME_X);
            let vx = r.range(-FLAME_VX, FLAME_VX);
            let vy = -r.range(FLAME_VY[0], FLAME_VY[1]);
            let life = r.range(FLAME_LIFE[0], FLAME_LIFE[1]);
            let size = r.range(FLAME_SIZE[0], FLAME_SIZE[1]);
            let delay = r.range(0.0, 0.08);
            self.ps.spawn(P::FIRE, x, y, vx, vy, life, 0, size, delay, 0);
        }
        for _ in 0..n_sparks {
            let a = r.range(PI + SPARK_ARC, TAU - SPARK_ARC);
            let sp = r.range(SPARK_V[0], SPARK_V[1]);
            let life = r.range(SPARK_LIFE[0], SPARK_LIFE[1]);
            self.ps.spawn(P::SPARK, 0.0, y, js::cos(a) * sp, js::sin(a) * sp - SPARK_LIFT, life, WHITE, 1.0, 0.0, 0);
        }
        for _ in 0..n_embers {
            let a = r.range(PI, TAU);
            let sp = r.range(EMBER_V[0], EMBER_V[1]);
            let life = r.range(EMBER_LIFE[0], EMBER_LIFE[1]);
            self.ps.spawn(P::EMBER, js::cos(a) * EMBER_R, y + js::sin(a) * EMBER_R, js::cos(a) * sp, js::sin(a) * sp - EMBER_LIFT, life, f[4], 1.0, 0.0, 0);
        }
        for _ in 0..n_rocks {
            let x = r.range(-ROCK_X, ROCK_X);
            let vx = r.range(-ROCK_VX, ROCK_VX);
            let vy = -r.range(ROCK_VY[0], ROCK_VY[1]);
            let life = r.range(ROCK_LIFE[0], ROCK_LIFE[1]);
            let a = r.range(0.0, TAU);
            let va = r.range(-16.0, 16.0);
            let s = r.int(ROCK_S[0], ROCK_S[1]);
            self.rocks.add(Bit { kind: B::CHUNK, x, y: ROCK_Y, vx, vy, g: ROCK_G, drag: ROCK_DRAG, bounce: ROCK_BOUNCE, life, a, va, s, ..Bit::default() });
            self.dusted.push(false);
        }
        for _ in 0..n_grit {
            let u = r.range(-1.0, 1.0);
            let a = -PI / 2.0 + u * GRIT_SPREAD;
            let sp = r.range(GRIT_V[0], GRIT_V[1]) * (1.0 - GRIT_EDGE * u.abs());
            let life = r.range(GRIT_LIFE[0], GRIT_LIFE[1]);
            let col = r.pick(&[stone.light, stone.body, stone.body, stone.shade]);
            let size = if r.chance(0.4) { GRIT_SIZE } else { 1.0 };
            self.ps.spawn(P::GRIT, u * GRIT_X, GRIT_Y, js::cos(a) * sp, js::sin(a) * sp, life, col, size, 0.0, 0);
        }
        // the smoke: a column off the fire and dust rolling out along the floor, lit by the blast at first
        for i in 0..n_puffs {
            let a = r.range(PI * COLUMN_ARC[0], PI * COLUMN_ARC[1]);
            let sp = r.range(COLUMN_V[0], COLUMN_V[1]);
            self.smoke.add(SmokeAdd {
                x: js::cos(a) * COLUMN_R,
                y: y + js::sin(a) * COLUMN_R,
                vx: js::cos(a) * sp * COLUMN_SIDE,
                vy: js::sin(a) * sp - COLUMN_LIFT * (i as f64 / n_puffs as f64),
                r0: COLUMN_SIZE[0],
                r1: r.range(COLUMN_SIZE[1], COLUMN_SIZE[2]),
                life: r.range(COLUMN_LIFE[0], COLUMN_LIFE[1]),
                a: COLUMN_A,
                b: 0.88,
                warm: 1.0,
                rise: COLUMN_RISE[0] + i as f64 * COLUMN_RISE[1],
                drag: COLUMN_DRAG,
                delay: r.range(0.05, 0.35),
                ..SmokeAdd::DEFAULT
            });
        }
        for _ in 0..FLOOR_PUFFS {
            let s = r.sign();
            self.smoke.add(SmokeAdd {
                x: s * r.range(0.0, FLOOR_X),
                y: FLOOR_Y,
                vx: s * r.range(FLOOR_V[0], FLOOR_V[1]),
                vy: -r.range(FLOOR_VY[0], FLOOR_VY[1]),
                r0: FLOOR_SIZE[0],
                r1: r.range(FLOOR_SIZE[1], FLOOR_SIZE[2]),
                life: r.range(FLOOR_LIFE[0], FLOOR_LIFE[1]),
                a: FLOOR_A,
                b: 0.75,
                warm: 0.3,
                rise: FLOOR_RISE,
                drag: FLOOR_DRAG,
                ..SmokeAdd::DEFAULT
            });
        }
    }
}

impl Sim for HomingMissile {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let fly = self.fly;
        if t < fly {
            let r = &self.r;
            // the trail: puffs left behind along the path, hanging where they're dropped, swelling and thinning
            let u = progress(t, fly);
            let [x, y] = at(u);
            let h = heading(u);
            let cx = js::cos(h);
            let cy = js::sin(h);
            let [px, py] = at(progress(js::max(0.0, t - dt), fly));
            // one puff every pixel and a half of flight, wherever along this step it fell, so the trail has no beads
            self.emit += js::hypot(x - px, y - py) / self.trail_gap;
            while self.emit > 1.0 {
                let f = (self.emit - 1.0) / js::max(1e-6, js::hypot(x - px, y - py) / self.trail_gap);
                let ex = x + (px - x) * f;
                let ey = y + (py - y) * f;
                self.smoke.add(SmokeAdd {
                    x: ex - cx * TRAIL_BACK + r.range(-TRAIL_JIT, TRAIL_JIT),
                    y: ey - cy * TRAIL_BACK + r.range(-TRAIL_JIT, TRAIL_JIT),
                    vx: -cx * r.range(TRAIL_V[0], TRAIL_V[1]) + r.range(-TRAIL_JV, TRAIL_JV),
                    vy: -cy * r.range(TRAIL_V[0], TRAIL_V[1]) + r.range(-TRAIL_JV, TRAIL_JV),
                    r0: TRAIL_R[0],
                    r1: r.range(TRAIL_R[1], TRAIL_R[2]),
                    life: r.range(TRAIL_LIFE[0], TRAIL_LIFE[1]),
                    a: TRAIL_A,
                    b: 0.9,
                    warm: 0.8,
                    rise: TRAIL_RISE,
                    drag: TRAIL_DRAG,
                    grow: TRAIL_GROW,
                    ..SmokeAdd::DEFAULT
                });
                self.emit -= 1.0;
            }
            if r.chance(0.35) {
                let a = h + PI + r.range(-TRAIL_SPARK_SPREAD, TRAIL_SPARK_SPREAD);
                let sp = r.range(TRAIL_SPARK_V[0], TRAIL_SPARK_V[1]);
                let life = r.range(TRAIL_SPARK_LIFE[0], TRAIL_SPARK_LIFE[1]);
                self.ps_trail.spawn(P::SPARK, x - cx * TRAIL_BACK, y - cy * TRAIL_BACK, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
        } else if !self.hit {
            self.hit = true;
            self.blast();
        }
        let r = &self.r;
        for (b, dusted) in self.rocks.list.iter().zip(self.dusted.iter_mut()) {
            if b.rest && !*dusted {
                *dusted = true;
                for _ in 0..2 {
                    let x = b.x + r.range(-1.0, 1.0);
                    let vx = r.sign() * r.range(8.0, 30.0);
                    let vy = -r.range(2.0, 14.0);
                    let life = r.range(0.3, 0.6);
                    let size = r.range(1.2, 2.2);
                    self.ps.spawn(P::DUST, x, -0.5, vx, vy, life, self.stone.dust, size, 0.0, 0);
                }
            }
        }
        self.ps.update(dt);
        self.ps_trail.update(dt);
        self.smoke.update(dt);
        // keep `dusted` aligned with the pieces Bits.update drops (life - dt <= 0)
        let mut i = 0;
        let list = &self.rocks.list;
        self.dusted.retain(|_| {
            let keep = list[i].life - dt > 0.0;
            i += 1;
            keep
        });
        self.rocks.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        // the scorch: white-hot where it hit, cooling through the fire to soot, fading late
        if self.hit {
            let (f, stone, t) = (&self.f, &self.stone, self.t);
            let k = t - self.fly;
            let fade = 1.0 - smooth(DURATION - 1.0, DURATION - 0.2, t);
            let rx = SCORCH_RX * js::min(1.0, k / 0.06);
            let mut y = 0.0;
            while y <= SCORCH_ROWS {
                let mut x = (-rx).floor();
                while x <= rx.ceil() {
                    let d = js::hypot((x + 0.5) / rx, (y + 0.5) / 4.0);
                    if d <= 1.0 {
                        let tt = js::pow(clamp01(1.0 - k / 1.4), 1.4) * (1.25 - d) - rand!(x * 31.0 + y, 3) * 0.35;
                        let col = if tt > 0.06 {
                            f[js::max(1.0, js::min(8.0, js::round(tt * 8.0))) as usize]
                        } else if d < 0.5 {
                            hex("#0d0a12")
                        } else {
                            hex("#17121d")
                        };
                        p.dot(x, y, col, fade);
                    }
                    x += 1.0;
                }
                y += 1.0;
            }
            let q = k / SHOCK_TIME;
            if q < 1.0 {
                band(p, 0.0, SHOCK_Y, SHOCK_R * (1.0 - js::pow(1.0 - q, 3.0)), SHOCK_FLAT, js::max(1.0, SHOCK_W * (1.0 - q)), 1.15 - q, &[stone.body, stone.light, f[4], f[7]], |g| js::sin(g) < 0.0, false);
            }
        }
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (f, sm, stone, t) = (&self.f, &self.sm, &self.stone, self.t);
        let list = self.smoke.puffs();
        let wr = [sm[0], mix(f[1], sm[1], 0.5), mix(f[2], sm[2], 0.4), f[3], f[4], f[6], f[7]];
        cloud(p, &list, sm, &wr, CloudOpts { dens: 1.4, max: 0.82, lit: 1.4, ..Default::default() });
        if self.hit {
            let q = (t - self.fly) / SHOCK_TIME;
            if q < 1.0 {
                band(p, 0.0, SHOCK_Y, SHOCK_R * (1.0 - js::pow(1.0 - q, 3.0)), SHOCK_FLAT, js::max(1.0, SHOCK_W * (1.0 - q)), 1.15 - q, &[stone.body, stone.light, f[4], f[7]], |g| js::sin(g) >= 0.0, false);
            }
        }
        let outline = hex("#1a1422");
        for b in &self.rocks.list {
            let r = ROCK_DRAW[0] + b.s * ROCK_DRAW[1];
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
                    outline
                } else if lit < -0.4 {
                    stone.light
                } else if lit > 0.6 {
                    stone.shade
                } else {
                    stone.body
                };
                out.a = fade;
                0
            });
        }
        p.glowing(1.0, |p| {
            self.ps.draw(p, None);
            self.ps_trail.draw(p, None);
        });
        if t < self.fly {
            let u = progress(t, self.fly);
            let [x, y] = at(u);
            let h = heading(u);
            let cx = js::cos(h);
            let cy = js::sin(h);
            let fr = (t * 30.0).floor();
            // the motor: a short white-hot jet that flickers, the missile riding its heading
            let jj = JET[1] + JET[2] * rand!(fr, 7);
            let mut d = 0.0;
            p.glowing(self.flight_glow, |p| while d <= jj {
                let v = d / jj;
                let c = if v < 0.3 { WHITE } else if v < 0.6 { f[6] } else { f[4] };
                p.dot(x - cx * (JET[0] + d), y - cy * (JET[0] + d), c, 1.0);
                if v < 0.5 {
                    p.dot(x - cx * (JET[0] + d) - cy * JET[3], y - cy * (JET[0] + d) + cx * JET[3], f[5], 1.0);
                }
                d += 0.5;
            });
            turn_sprite(p, MISSILE, &self.pal, x, y, h, MISSILE_AT[0], MISSILE_AT[1], 1.0);
        }
        // the hit's flash: a white ball for two frames and a ring of flame
        let k = t - self.fly;
        p.glowing(self.blast_glow, |p| {
            if (0.0..FLASH_TIME).contains(&k) {
                let r = FLASH_R * (0.8 + 0.2 * (1.0 - k / FLASH_TIME));
                p.circle(0.0, BLAST_Y, r + FLASH_RIM, f[3], 1.0);
                p.circle(0.0, BLAST_Y, r, if k < 0.035 { f[7] } else { f[6] }, 1.0);
                p.circle(0.0, BLAST_Y, r * 0.6, if k < 0.035 { WHITE } else { f[7] }, 1.0);
            }
            if (0.0..RING_TIME).contains(&k) {
                let rr = RING_R[0] + RING_R[1] * (1.0 - js::pow(1.0 - k / RING_TIME, 3.0));
                p.ring(0.0, BLAST_Y, rr, js::max(1.0, RING_W[0] * (1.0 - k / RING_TIME) + RING_W[1]), f[5], |_v: f64, ang: f64| if BLAST_Y + js::sin(ang) * rr > 0.0 { 0.0 } else { js::min(1.0, (1.0 - k / RING_TIME) * 1.6) });
            }
        });
        self.lights.draw(p);
    }
}
