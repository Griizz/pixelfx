// The rocks, grit, rolling dust and floor ring are adapted from Sprite Fusion's open-source explosion, and the
// dome from his ice nova (https://www.spritefusion.com/pixel-art-vfx), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{along, band as swing_band, between, cracks, lit, on_swing, rock, smear, stone, xs, Crack, Span, Stone, Swing};
use pixelfx::core::bounds::{self, ellipse_reach, glow_radius, ray_reach, rect, Fly};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Hammer smash",
        desc: "A hammer drops in front in a wedge of motion: a white slam with rays, a dome of force, a dent with cracks, rocks thrown up that bounce and settle, and dust.",
        tags: &["melee", "smash", "hammer", "heavy", "ground", "shockwave", "debris", "combat", "directional", "one-shot"],
        geometry,
        duration: 2.0,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#141834", "#242c5c", "#38479a", "#5a72d0", "#8fa8f0", "#c4d4ff", "#eef3ff", "#ffffff"],
            "stone": "#4a3f69",
            "width": 13,
            "ring": 50,
            "dome": 30,
            "cracks": 5,
            "rocks": 15,
            "chips": 11,
            "grit": 40,
            "sparks": 24,
            "dust": 20,
            "puffs": 7,
            "seed": 9
        }"##,
        controls: &[
            Control { key: "width", label: "Hammer width", group: "Hammer", help: "How broad the hammer head's smear is, in pixels.", kind: ControlKind::Num { min: 8.0, max: 18.0, step: 0.5 } },
            Control { key: "ring", label: "Floor ring reach", group: "Shockwave", help: "How far the ring races out along the floor, in pixels.", kind: ControlKind::Num { min: 20.0, max: 56.0, step: 1.0 } },
            Control { key: "dome", label: "Dome size", group: "Shockwave", help: "How far the dome of force swells, in pixels.", kind: ControlKind::Num { min: 14.0, max: 40.0, step: 1.0 } },
            Control { key: "cracks", label: "Cracks", group: "Dent", help: "Cracks splitting the floor from the dent.", kind: ControlKind::Count { min: 1, max: 8 } },
            Control { key: "rocks", label: "Rocks", group: "Debris", help: "Rocks thrown up that bounce and settle.", kind: ControlKind::Count { min: 1, max: 30 } },
            Control { key: "chips", label: "Hot chips", group: "Debris", help: "Glowing chips struck off the stone.", kind: ControlKind::Count { min: 1, max: 22 } },
            Control { key: "grit", label: "Grit", group: "Debris", help: "Specks of grit thrown out.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "sparks", label: "Sparks", group: "Debris", help: "Sparks struck off the stone.", kind: ControlKind::Count { min: 1, max: 48 } },
            Control { key: "dust", label: "Dust rolls", group: "Dust", help: "Dust clouds rolling out along the floor.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "puffs", label: "Dust puffs", group: "Dust", help: "Big puffs lifting off the dent.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "palette", label: "Force colours", group: "Colour", help: "Ramp for the slam, dome and rays, dark to light.", kind: ControlKind::Palette },
            Control { key: "stone", label: "Stone colour", group: "Colour", help: "Base colour of the rocks and dust.", kind: ControlKind::Color },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    // both hands low on the shaft, the head resting on the floor in front; it comes up, over and down
    let rest = pose! { ..READY, weapon: "hammer", two: true, sa: 0.62, fx: 11, fy: -21, crouch: 3 };
    let top = pose! { ..rest, x: -3, crouch: 0, lean: -3, fx: 3, fy: -41, sa: -2.1, ffx: 8, ffy: -8, fbx: -5, toeB: true };
    let slam = pose! { ..rest, x: -1, crouch: 7, lean: 6, fx: 14, fy: -19, sa: 0.62, ffx: 11, fbx: -10 };
    Act {
        targets: vec![TargetDef { x: Some(66.0) }],
        poses: Some(vec![
            key(-0.72, pose! { ..rest, x: -3 }),
            key(-0.44, pose! { ..rest, x: -3, crouch: 5, lean: -1, fx: 16, fy: -28, sa: -0.9 }),
            key(-0.2, top.clone()),
            key(-0.03, pose! { ..top, y: -2 }),
            key_how(0.06, pose! { ..rest, x: 0, y: -3, crouch: -1, lean: 2, fx: 13, fy: -41, sa: -1.2, ffx: 11, ffy: -8, ghost: 1 }, "snap"),
            key_how(0.11, pose! { ..rest, x: 0, y: -1, crouch: 3, lean: 5, fx: 19, fy: -30, sa: -0.15, ffx: 13, ghost: 1 }, "snap"),
            key_how(0.15, slam.clone(), "snap"),
            key(0.62, pose! { ..slam, crouch: 6, lean: 5 }),
            key(1.02, pose! { ..rest, x: -2, crouch: 5, lean: 2, fx: 14, fy: -24, sa: 0.3 }),
            key(1.4, pose! { ..rest, x: -3 }),
        ]),
        hits: vec![Hit { t: 0.15, stop: Some(0.2), shake: Some(0.34), amp: Some(3.0), push: Some(3.0), straw: Some(26.0), y: Some(-8.0), ..Hit::DEFAULT }],
        dust: vec![Dust { t: 0.15, x: 10.0, n: Some(8.0), dir: None, c: None }, Dust { t: 0.15, x: -12.0, n: Some(5.0), dir: Some(-1.0), c: None }],
        ..Act::DEFAULT
    }
}

const DROP: f64 = 0.15; // the hammer comes over and down, gathering speed
fn head(t: f64) -> f64 {
    let x = clamp01((t + 0.03) / (DROP + 0.03));
    0.28 * x + 0.72 * x * x
}

#[derive(Clone, Copy)]
struct Knobs {
    hw: f64,
    ring: f64,
    dome: f64,
    rocks: usize,
    chips: usize,
    grit: usize,
    sparks: usize,
    dust: usize,
    puffs: usize,
}

// the hammer head's path: its middle, radius and where it starts; the speed lines' offsets off the head's middle (near and far)
const AT: [f64; 2] = [5.0, -25.0];
const R: f64 = 32.0;
const A0: f64 = -2.25;
const LINE_NEAR: (f64, f64) = (2.0, 5.0);
const HEAD_GLOW: (f64, f64) = (34.0, 0.5);
// the dent (how far out it goes each way and how deep), the cracks (reach, depth, how far the shade line sits below),
// the floor ring (where it starts, its height and its centre's height)
const DENT_HALF: i32 = 11;
const DENT_DEPTH: f64 = 3.2;
const CRACK_REACH: f64 = 24.0;
const CRACK_DEPTH: f64 = 6.0;
const CRACK_DROP: f64 = 3.0;
const RING_AT: f64 = 6.0;
const RING_SY: f64 = 0.16;
const RING_CY: f64 = 0.5;
// the dome (where it starts, the arc its glows sit on as a start and a share of a half turn, their radius and strength)
const DOME_AT: f64 = 12.0;
const DOME_ARC: (f64, f64) = (0.08, 0.84);
const DOME_GLOW: (f64, f64) = (14.0, 0.36);
// the rays: each one's angle off straight up and its length, how far they jitter and vary
const RAYS: [(f64, f64); 7] = [(-0.95, 12.0), (-0.6, 18.0), (-0.3, 26.0), (-0.05, 34.0), (0.22, 26.0), (0.5, 18.0), (0.85, 12.0)];
const RAY_TURN: f64 = 0.06;
const RAY_LONG: Span = [0.9, 1.1];
const RAY_GLOW: (f64, f64) = (4.0, 0.18);
// the slam's flat flash (half width and height, on the first frame and the second), the glows at the hit and the lights
const SLAM_RX: (f64, f64) = (16.0, 12.0);
const SLAM_RY: (f64, f64) = (3.0, 2.0);
const GLOWS: [(f64, f64, f64); 2] = [(-5.0, 26.0, 0.3), (-1.0, 16.0, 0.28)];
const LIGHTS: [(f64, f64, f64); 2] = [(-5.0, 16.0, 0.35), (-10.0, 64.0, 0.42)];
// the rocks: start across, speed across and up, life, spin, sizes, gravity, drag and bounce
const ROCK_X: Span = [0.0, 5.0];
const ROCK_VX: Span = [20.0, 105.0];
const ROCK_VY: Span = [110.0, 300.0];
const ROCK_LIFE: Span = [1.25, 1.65];
const ROCK_SPIN: Span = [-16.0, 16.0];
const ROCK_SIZES: [f64; 5] = [1.0, 1.0, 2.0, 2.0, 3.0];
const ROCK_PHYS: (f64, f64, f64) = (1.0, 0.35, 0.38);
// the dust each rock kicks up when it lands: across, speed, rise, life, size
const LAND_X: Span = [-1.5, 1.5];
const LAND_V: Span = [8.0, 35.0];
const LAND_RISE: Span = [2.0, 14.0];
const LAND_LIFE: Span = [0.3, 0.6];
const LAND_SIZE: Span = [1.3, 2.6];
// the hot chips: aim spread, speed, start across, life, gravity, drag and bounce, how far their trail is dragged back
// along their speed and their glow
const CHIP_AIM: f64 = 1.2;
const CHIP_V: Span = [90.0, 230.0];
const CHIP_X: Span = [-4.0, 4.0];
const CHIP_LIFE: Span = [0.9, 1.5];
const CHIP_PHYS: (f64, f64, f64) = (0.9, 0.5, 0.35);
const CHIP_TRAIL: f64 = 0.012;
const CHIP_GLOW: (f64, f64) = (4.0, 0.35);
// the grit: aim spread, speed, start across, life, its largest size
const GRIT_AIM: f64 = 1.1;
const GRIT_V: Span = [50.0, 210.0];
const GRIT_X: Span = [-4.0, 4.0];
const GRIT_LIFE: Span = [0.9, 1.5];
const GRIT_SIZE: f64 = 2.0;
// the force motes along the floor: how far out they start, speed, height, rise, life, size
const MOTE_AT: f64 = 6.0;
const MOTE_V: Span = [120.0, 260.0];
const MOTE_Y: Span = [1.0, 4.0];
const MOTE_RISE: Span = [0.0, 30.0];
const MOTE_LIFE: Span = [0.18, 0.34];
const MOTE_SIZE: f64 = 0.8;
// the sparks: aim spread, speed, life, start (across, up), lift
const SPARK_AIM: f64 = 1.4;
const SPARK_V: Span = [150.0, 380.0];
const SPARK_LIFE: Span = [0.12, 0.42];
const SPARK_AT: (f64, f64) = (6.0, 4.0);
const SPARK_LIFT: f64 = 30.0;
// the dust rolling out along the floor: start across, height, speed, rise, life, size
const ROLL_X: Span = [2.0, 10.0];
const ROLL_Y: Span = [2.0, 7.0];
const ROLL_V: Span = [40.0, 125.0];
const ROLL_RISE: Span = [2.0, 14.0];
const ROLL_LIFE: Span = [0.95, 1.5];
const ROLL_SIZE: Span = [6.0, 9.0];
// the puffs off the dent
const PUFF_X: Span = [-6.0, 6.0];
const PUFF_Y: Span = [3.0, 9.0];
const PUFF_V: Span = [-20.0, 20.0];
const PUFF_RISE: Span = [30.0, 80.0];
const PUFF_LIFE: Span = [1.0, 1.4];
const PUFF_SIZE: Span = [5.0, 7.5];
// the fine dust
const FINE_X: Span = [-6.0, 6.0];
const FINE_Y: Span = [1.0, 4.0];
const FINE_V: Span = [-70.0, 70.0];
const FINE_RISE: Span = [8.0, 30.0];
const FINE_LIFE: Span = [0.35, 0.7];
const FINE_SIZE: Span = [2.0, 3.5];

// the head's path, how far round it is when it meets the floor, how far in the middle of its smear runs and where it lands
fn strike(o: &Opts) -> (Swing, f64, f64, f64) {
    let a = Swing { cx: AT[0], cy: AT[1], r: R, sy: 1.0, rot: 0.0, a0: A0, dir: 1.0, ..Swing::DEFAULT };
    let mut u1 = 0.0;
    while on_swing(&a, a.r, u1)[1] < -0.5 && u1 < 4.0 {
        u1 += 0.005;
    }
    let hw = o.num("width");
    let rm = a.r - hw / 2.0;
    let x = on_swing(&a, rm, u1)[0];
    (a, u1, rm, x)
}

// the smear and its lines and glow, the dent, cracks, ring, dome, rays and slam at the landing, and the rocks, chips,
// grit, motes, sparks and dust thrown off it
fn geometry(o: &Opts) -> Geometry {
    let on = |key: &str| o.num(key) > 0.0;
    let (a, u1, rm, x) = strike(o);
    let hw = o.num("width");
    let at = |dx: [f64; 2]| [x + dx[0], x + dx[1]];
    let head = swing_band(&a, [0.0, u1], [rm; 2]);
    let mut e = swing_band(&a, [0.0, u1], [rm - hw / 2.0 - LINE_NEAR.1, rm + hw / 2.0 + LINE_NEAR.1]).grow(2.0);
    e = e.union(lit(head, HEAD_GLOW.0, HEAD_GLOW.1));
    let half = DENT_HALF as f64;
    e = e.union(rect(at([-half, half]), [-2.0, DENT_DEPTH + 1.0]).grow(1.0));
    if on("cracks") {
        e = e.union(super::lib_::cracks_reach(x, CRACK_REACH, CRACK_DEPTH, CRACK_DROP));
    }
    let ring = RING_AT + o.num("ring");
    e = e.union(ellipse_reach(x, RING_CY, ring, ring * RING_SY).grow(1.0));
    let r = DOME_AT + o.num("dome");
    e = e.union(rect(at([-r - 1.0, r + 1.0]), [-r - 1.0, 0.0]).grow(1.0));
    let arc = DOME_ARC.0 * PI;
    e = e.union(lit(rect(at([-r * js::cos(arc), r * js::cos(arc)]), [-r, -r * js::sin(arc)]), DOME_GLOW.0, DOME_GLOW.1));
    for (d, l) in RAYS {
        let long = l * RAY_LONG[1];
        e = e.union(ray_reach(x, -1.0, [-PI / 2.0 + d - RAY_TURN, -PI / 2.0 + d + RAY_TURN], long, 1.0));
        e = e.union(lit(ray_reach(x, -1.0, [-PI / 2.0 + d - RAY_TURN, -PI / 2.0 + d + RAY_TURN], long, 0.0), RAY_GLOW.0, RAY_GLOW.1));
    }
    e = e.union(ellipse_reach(x, 0.0, SLAM_RX.0 + 2.0, SLAM_RY.0 + 1.0).grow(1.0));
    for (dy, rad, k) in GLOWS {
        e = e.union(lit(Extent::point(x, dy), rad, k));
    }
    for (dy, rad, k) in LIGHTS {
        e = e.union(lit(Extent::point(x, dy), rad, k));
    }
    if on("rocks") {
        let f = Fly::over(at([-ROCK_X[1], ROCK_X[1]]), [-2.0; 2], [-ROCK_VX[1], ROCK_VX[1]], [-ROCK_VY[1], -ROCK_VY[0]], ROCK_LIFE[1]);
        let big = ROCK_SIZES.iter().fold(0.0_f64, |m, s| m.max(*s));
        let rocks = bounds::bits(B::CHUNK, &f, ROCK_PHYS.0, ROCK_PHYS.1, ROCK_PHYS.2, big, 0.6 + big * 0.75 + 1.5);
        let land = Fly::over(xs(rocks.grow(LAND_X[1])), [-0.5; 2], [-LAND_V[1], LAND_V[1]], [-LAND_RISE[1], -LAND_RISE[0]], LAND_LIFE[1]);
        e = e.union(bounds::dust(&land, LAND_SIZE[1]));
        e = e.union(rocks);
    }
    if on("chips") {
        let f = Fly::over(at(CHIP_X), [-2.0; 2], [0.0; 2], [0.0; 2], CHIP_LIFE[1]).polar([-PI / 2.0 - CHIP_AIM, -PI / 2.0 + CHIP_AIM], CHIP_V);
        let draw = (CHIP_TRAIL * CHIP_V[1] + 1.0).max(glow_radius(CHIP_GLOW.0, CHIP_GLOW.1) + 0.5);
        e = e.union(bounds::bits(B::SHARD, &f, CHIP_PHYS.0, CHIP_PHYS.1, CHIP_PHYS.2, 1.0, draw));
    }
    if on("grit") {
        let f = Fly::over(at(GRIT_X), [-1.0; 2], [0.0; 2], [0.0; 2], GRIT_LIFE[1]).polar([-PI / 2.0 - GRIT_AIM, -PI / 2.0 + GRIT_AIM], GRIT_V);
        e = e.union(bounds::grit(&f, 0.0, GRIT_SIZE));
    }
    let motes = Fly::over(at([-MOTE_AT, MOTE_AT]), [-MOTE_Y[1], -MOTE_Y[0]], [-MOTE_V[1], MOTE_V[1]], [-MOTE_RISE[1], -MOTE_RISE[0]], MOTE_LIFE[1]);
    e = e.union(bounds::mote(&motes, MOTE_SIZE));
    if on("sparks") {
        e = e.union(super::lib_::spark_reach(at([-SPARK_AT.0, SPARK_AT.0]), [-2.0 - SPARK_AT.1, -2.0 + SPARK_AT.1], [-PI / 2.0 - SPARK_AIM, -PI / 2.0 + SPARK_AIM], SPARK_V, [SPARK_LIFT; 2], SPARK_LIFE[1]));
    }
    if on("dust") {
        let f = Fly::over(at([-ROLL_X[1], ROLL_X[1]]), [-ROLL_Y[1], -ROLL_Y[0]], [-ROLL_V[1], ROLL_V[1]], [-ROLL_RISE[1], -ROLL_RISE[0]], ROLL_LIFE[1]);
        e = e.union(bounds::smoke(&f, ROLL_SIZE[1], true));
    }
    if on("puffs") {
        let f = Fly::over(at(PUFF_X), [-PUFF_Y[1], -PUFF_Y[0]], PUFF_V, [-PUFF_RISE[1], -PUFF_RISE[0]], PUFF_LIFE[1]);
        e = e.union(bounds::smoke(&f, PUFF_SIZE[1], true));
    }
    let fine = Fly::over(at(FINE_X), [-FINE_Y[1], -FINE_Y[0]], FINE_V, [-FINE_RISE[1], -FINE_RISE[0]], FINE_LIFE[1]);
    e = e.union(bounds::dust(&fine, FINE_SIZE[1]));
    e.slack().geometry()
}

struct Ray {
    a: f64,
    l: f64,
}

struct HammerSmash {
    c: Vec<u32>,
    soot: u32,
    hot: [u32; 4],
    r: Rng,
    st: Stone,
    ps: Particles,
    bits: Bits,
    dusted: Vec<bool>,
    chips: Bits,
    lights: Lights,
    a: Swing,
    u1: f64,
    x: f64,
    lines: Vec<Crack>,
    rays: Vec<Ray>,
    rm: f64,
    t: f64,
    hit: bool,
    k: Knobs,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let st = stone(o.color("stone"));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), ..Default::default() });
    let bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    let chips = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    // the hammer head's path: round the shoulders, from overhead down to the floor in front
    let (a, u1, rm, x) = strike(o);
    let hw = o.num("width");
    let lines = cracks(&r, x, o.num("cracks") as usize, CRACK_REACH, CRACK_DEPTH, 0.0);
    let rays = RAYS
        .iter()
        .map(|&(d, base)| {
            let an = -PI / 2.0 + d + r.range(-RAY_TURN, RAY_TURN);
            Ray { a: an, l: base * between(&r, RAY_LONG) }
        })
        .collect();
    let soot = hex("#0d0a12");
    let hot = [hex("#fff3a6"), hex("#ffc23d"), hex("#ff8a2a"), hex("#c9281f")];
    let k = Knobs {
        hw,
        ring: o.num("ring"),
        dome: o.num("dome"),
        rocks: o.num("rocks") as usize,
        chips: o.num("chips") as usize,
        grit: o.num("grit") as usize,
        sparks: o.num("sparks") as usize,
        dust: o.num("dust") as usize,
        puffs: o.num("puffs") as usize,
    };
    Box::new(HammerSmash { c, soot, hot, r, st, ps, bits, dusted: Vec::new(), chips, lights: Lights::new(), a, u1, x, lines, rays, rm, t: 0.0, hit: false, k })
}

impl HammerSmash {
    // the smear: the hammer head's path as a comet, a hard white leading face, tapering to a hair behind it,
    // cooling along the taper (edges first), with speed lines trailing along the arc
    fn wedge(&self, p: &mut Painter) {
        let (c, t, a, u1, rm, hw) = (&self.c, self.t, &self.a, self.u1, self.rm, self.k.hw);
        let n = c.len();
        let nf = n as f64;
        let h = head(t);
        let uu = u1 * h;
        let after = smooth(DROP, DROP + 0.07, t);
        let lag_u = js::max(0.0, uu - (0.3 + 1.05 * h));
        let tt = lag_u + (uu - lag_u) * after * 0.8;
        if uu - tt < 0.03 || after >= 1.0 {
            return;
        }
        let len = (uu - tt) * rm;
        smear(
            p,
            a,
            tt,
            uu,
            hw + 1.0,
            |u, r, out, _| {
                let lead = (uu - u) * rm;
                let f = lead / len;
                let w = hw * (if lead < 3.0 { 1.0 } else { js::pow(1.0 - (lead - 3.0) / js::max(1.0, len - 3.0), 0.85) }) * (1.0 - after * 0.5);
                let off = (r - rm) / (w / 2.0 + 0.01);
                if w < 0.6 || off.abs() > 1.0 {
                    return 0;
                }
                let ci = if lead < 2.0 { 0.0 } else { js::round(1.0 + f * 3.4 + off.abs() * 1.4 - (if off > 0.55 { 1.0 } else { 0.0 }) + after * 3.0) };
                if ci > nf - 3.0 {
                    return 0;
                }
                out.c = c[n - 1 - js::max(0.0, ci) as usize];
                0
            },
            0.0,
            1.0,
        );
        // speed lines trail the head along the arc, dotted out at their ends
        if after < 0.6 {
            for [dr, l0, l] in [[-hw / 2.0 - LINE_NEAR.0, 3.0, 26.0], [-hw / 2.0 - LINE_NEAR.1, 9.0, 16.0], [hw / 2.0 + LINE_NEAR.0, 2.0, 30.0], [hw / 2.0 + LINE_NEAR.1, 8.0, 18.0], [-1.0, len + 2.0, 14.0], [3.0, len + 4.0, 9.0]] {
                let r = rm + dr;
                let mut d = l0;
                while d < l0 + l * (1.0 - after) {
                    let u = uu - d / r;
                    let k = (d - l0) / l;
                    if u < 0.0 {
                        break;
                    }
                    let [px, py] = on_swing(a, r, u);
                    p.dot(px, py, if k < 0.25 { c[6] } else if k < 0.6 { c[5] } else { c[4] }, (1.0 - k) * (1.0 - after));
                    d += 0.5;
                }
            }
        }
        let [hx, hy] = on_swing(a, rm, uu);
        p.glow(hx, hy, HEAD_GLOW.0, c[4], HEAD_GLOW.1 * (1.0 - smooth(DROP - 0.03, DROP, t)));
    }
}

impl Sim for HammerSmash {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let (r, c, t, st, x, hot, k) = (&self.r, &self.c, self.t, &self.st, self.x, self.hot, self.k);
        if !self.hit && t >= DROP {
            self.hit = true;
            self.lights.add(x, LIGHTS[0].0, LIGHTS[0].1, WHITE, LIGHTS[0].2, 0.08);
            self.lights.add(x, LIGHTS[1].0, LIGHTS[1].1, c[4], LIGHTS[1].2, 0.6);
            // rocks thrown up out of the dent: they tumble, land, bounce and settle
            for _ in 0..k.rocks {
                let s = r.sign();
                let bx = x + s * between(r, ROCK_X);
                let vx = s * between(r, ROCK_VX);
                let vy = -between(r, ROCK_VY);
                let life = between(r, ROCK_LIFE);
                let an = r.range(0.0, TAU);
                let va = between(r, ROCK_SPIN);
                let sz = r.pick(&ROCK_SIZES);
                self.bits.add(Bit { kind: B::CHUNK, x: bx, y: -2.0, vx, vy, g: ROCK_PHYS.0, drag: ROCK_PHYS.1, bounce: ROCK_PHYS.2, life, a: an, va, s: sz, ..Bit::default() });
                self.dusted.push(false);
            }
            // hot chips struck off the stone: they bounce, settle and cool through the ramp
            for _ in 0..k.chips {
                let an = -PI / 2.0 + r.range(-CHIP_AIM, CHIP_AIM);
                let sp = between(r, CHIP_V);
                let bx = x + between(r, CHIP_X);
                let life = between(r, CHIP_LIFE);
                self.chips.add(Bit { kind: B::SHARD, x: bx, y: -2.0, vx: js::cos(an) * sp, vy: js::sin(an) * sp, g: CHIP_PHYS.0, drag: CHIP_PHYS.1, bounce: CHIP_PHYS.2, life, s: 1.0, ..Bit::default() });
            }
            for _ in 0..k.grit {
                let an = -PI / 2.0 + r.range(-GRIT_AIM, GRIT_AIM);
                let sp = between(r, GRIT_V);
                let px = x + between(r, GRIT_X);
                let life = between(r, GRIT_LIFE);
                let col = r.pick(&[st.light, st.body, st.body, st.shade]);
                let size = if r.chance(0.4) { GRIT_SIZE } else { 1.0 };
                self.ps.spawn(P::GRIT, px, -1.0, js::cos(an) * sp, js::sin(an) * sp, life, col, size, 0.0, 0);
            }
            // force motes skid out along the floor, sparks off the stone
            for i in 0..14 {
                let s = if i % 2 != 0 { -1.0 } else { 1.0 };
                let sp = between(r, MOTE_V);
                let py = -between(r, MOTE_Y);
                let vy = -between(r, MOTE_RISE);
                let life = between(r, MOTE_LIFE);
                let col = if r.chance(0.5) { c[6] } else { c[5] };
                let delay = r.range(0.02, 0.05);
                self.ps.spawn(P::MOTE, x + s * MOTE_AT, py, s * sp, vy, life, col, MOTE_SIZE, delay, 0);
            }
            for _ in 0..k.sparks {
                let an = -PI / 2.0 + r.range(-SPARK_AIM, SPARK_AIM);
                let sp = between(r, SPARK_V);
                let life = between(r, SPARK_LIFE);
                let delay = r.range(0.035, 0.08);
                self.ps.spawn(P::SPARK, x + js::cos(an) * SPARK_AT.0, -2.0 + js::sin(an) * SPARK_AT.1, js::cos(an) * sp, js::sin(an) * sp - SPARK_LIFT, life, 0, 1.0, delay, 0);
            }
            // dust rolls out both ways along the floor, and a puff lifts off the dent
            for i in 0..k.dust {
                let s = if i % 2 != 0 { -1.0 } else { 1.0 };
                let px = x + s * between(r, ROLL_X);
                let py = -between(r, ROLL_Y);
                let vx = s * between(r, ROLL_V);
                let vy = -between(r, ROLL_RISE);
                let life = between(r, ROLL_LIFE);
                let size = between(r, ROLL_SIZE);
                let delay = r.range(0.02, 0.08);
                self.ps.spawn(P::SMOKE, px, py, vx, vy, life, st.dust, size, delay, PF::BIG);
            }
            for _ in 0..k.puffs {
                let px = x + between(r, PUFF_X);
                let py = -between(r, PUFF_Y);
                let vx = between(r, PUFF_V);
                let vy = -between(r, PUFF_RISE);
                let life = between(r, PUFF_LIFE);
                let size = between(r, PUFF_SIZE);
                let delay = r.range(0.04, 0.14);
                self.ps.spawn(P::SMOKE, px, py, vx, vy, life, st.dust, size, delay, PF::BIG);
            }
            for _ in 0..8 {
                let px = x + between(r, FINE_X);
                let py = -between(r, FINE_Y);
                let vx = between(r, FINE_V);
                let vy = -between(r, FINE_RISE);
                let life = between(r, FINE_LIFE);
                let size = between(r, FINE_SIZE);
                self.ps.spawn(P::DUST, px, py, vx, vy, life, st.dust, size, 0.0, 0);
            }
        }
        // Bits has no room for the JS `dusted` mark: keep it alongside, dropping what update() removes
        let keep: Vec<bool> = self.bits.list.iter().map(|b| b.life - dt > 0.0).collect();
        let mut k = keep.iter();
        self.dusted.retain(|_| *k.next().unwrap());
        self.bits.update(dt);
        self.chips.update(dt);
        // settled rocks catch the light now and then
        if self.hit && t > DROP + 0.4 && t < DROP + 1.2 && r.chance(0.08) {
            let i = r.pick_index(self.bits.list.len());
            if let Some(b) = self.bits.list.get(i) {
                if b.rest {
                    let px = b.x + r.range(-1.0, 1.0);
                    let life = r.range(0.25, 0.45);
                    let col = if r.chance(0.5) { hot[0] } else { WHITE };
                    let size = r.range(0.6, 1.6);
                    self.ps.spawn(P::STAR, px, b.y - 1.5 - b.s, 0.0, -2.0, life, col, size, 0.0, 0);
                }
            }
        }
        // rocks that land kick up a little dust
        for (i, b) in self.bits.list.iter().enumerate() {
            if b.rest && !self.dusted[i] {
                self.dusted[i] = true;
                for _ in 0..3 {
                    let px = b.x + between(r, LAND_X);
                    let vx = r.sign() * between(r, LAND_V);
                    let vy = -between(r, LAND_RISE);
                    let life = between(r, LAND_LIFE);
                    let size = between(r, LAND_SIZE);
                    self.ps.spawn(P::DUST, px, -0.5, vx, vy, life, st.dust, size, 0.0, 0);
                }
            }
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t, st, x0, soot) = (&self.c, self.t, &self.st, self.x, self.soot);
        let q = t - DROP;
        if q >= 0.0 {
            // the dent: the floor's top knocked down into a shallow pit, its surface lit at the bottom, chipped lips
            let fade = 1.0 - smooth(1.3, 1.7, q);
            for xi in -DENT_HALF..=DENT_HALF {
                let x = xi as f64;
                let u = x / 10.0;
                let d = if x.abs() > 10.0 { 0.0 } else { js::round(DENT_DEPTH * (1.0 - u * u) + (rand!(x, 4) - 0.5) * 0.8) };
                let mut y = 0.0;
                while y < d {
                    p.dot(x0 + x, y, if y == 0.0 { soot } else { st.dark }, fade);
                    y += 1.0;
                }
                if d > 0.0 {
                    p.dot(x0 + x, d, if x.abs() < 7.0 { st.light } else { st.body }, fade);
                }
                if x.abs() >= 8.0 {
                    p.dot(x0 + x, -1.0, if x.abs() >= 10.0 { st.body } else { st.light }, fade);
                }
                if x.abs() == 9.0 && rand!(x, 7) < 0.7 {
                    p.dot(x0 + x, -2.0, st.body, fade);
                }
            }
            // the floor ring's far half
            let k = q / 0.5;
            if k < 1.0 {
                band(p, x0, RING_CY, RING_AT + self.k.ring * ease::out_cubic(k), RING_SY, js::max(1.0, 2.0 * (1.0 - k)), 1.15 - k, &[st.body, c[3], c[5], c[7]], |g| js::sin(g) < 0.0, false);
            }
        }
        self.ps.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t, st, x0, soot, hot) = (&self.c, self.t, &self.st, self.x, self.soot, self.hot);
        let q = t - DROP;
        self.wedge(p);
        if q >= 0.0 {
            p.on(Layer::Back);
            // cracks split out of the dent: a white flash, then dark lines that fade with the dent
            let fade = 1.0 - smooth(1.3, 1.7, q);
            for cr in &self.lines {
                let reach = 30.0 * ease::out_cubic(clamp01((q - cr.at * 0.06) / 0.08)) * (if cr.fork { 0.3 } else { 1.0 });
                if reach > 0.0 {
                    along(&cr.pts, reach, |xa, ya, xb, yb, _| {
                        if q >= 0.12 {
                            p.line(xa, ya + CRACK_DROP, xb, yb + CRACK_DROP, st.shade, fade);
                        }
                        p.line(xa, ya + 2.0, xb, yb + 2.0, if q < 0.05 { WHITE } else if q < 0.12 { c[5] } else { soot }, fade);
                    });
                }
            }
            p.on(Layer::Base);
            // the near half of the floor ring
            let k = q / 0.5;
            if k < 1.0 {
                band(p, x0, RING_CY, RING_AT + self.k.ring * ease::out_cubic(k), RING_SY, js::max(1.0, 2.0 * (1.0 - k)), 1.15 - k, &[st.body, c[3], c[5], c[7]], |g| js::sin(g) >= 0.0, false);
            }
            // the dome of force swells off the floor, thins to dots and fades
            let d = (q - 0.045) / 0.4;
            if (0.0..1.0).contains(&d) {
                // solid steps through the shell (white rim, two blues inside); it dissolves as a whole at the end
                let r = DOME_AT + self.k.dome * ease::out_cubic(d);
                let th = js::max(1.0, 3.6 * js::pow(1.0 - d, 0.8));
                let a = if d < 0.6 { 1.0 } else { (1.0 - d) / 0.4 };
                p.shade(x0 - r - 1.0, -r - 1.0, x0 + r + 1.0, 0.0, |x, y, out| {
                    let e = r - js::hypot(x - x0, y);
                    if e < 0.0 || e > th || y > -0.5 {
                        return 0;
                    }
                    let v = e / th;
                    out.c = if d < 0.1 {
                        if v < 0.6 {
                            WHITE
                        } else {
                            c[6]
                        }
                    } else if v < 0.34 {
                        if d < 0.45 {
                            WHITE
                        } else {
                            c[6]
                        }
                    } else if v < 0.67 {
                        c[5]
                    } else {
                        c[4]
                    };
                    out.a = a;
                    0
                });
                for i in 0..7 {
                    let g = -PI * (DOME_ARC.0 + (i as f64 / 6.0) * DOME_ARC.1);
                    p.glow(x0 + js::cos(g) * r, js::sin(g) * r, DOME_GLOW.0, c[4], DOME_GLOW.1 * (1.0 - d));
                }
            }
            // rays of light shoot up out of the slam
            if q < 0.2 {
                for ry in &self.rays {
                    let d1 = ry.l * ease::out_cubic(js::min(1.0, q / 0.05));
                    let d0 = ry.l * smooth(0.04, 0.2, q);
                    let ca = js::cos(ry.a);
                    let sa = js::sin(ry.a);
                    if d1 - d0 < 1.0 {
                        continue;
                    }
                    let (c5, c6) = (c[5], c[6]);
                    p.line(x0 + ca * (2.0 + d0), -1.0 + sa * (2.0 + d0), x0 + ca * d1, -1.0 + sa * d1, move |u: f64| if u < 0.5 { WHITE } else if u < 0.8 { c6 } else { c5 }, 1.0);
                    p.glow_line(x0 + ca * d0, -1.0 + sa * d0, x0 + ca * d1, -1.0 + sa * d1, RAY_GLOW.0, c[5], RAY_GLOW.1 * (1.0 - q / 0.2));
                }
            }
            p.on(Layer::Back);
            // the white slam: a flat flash on the floor for two frames
            if q < 0.07 {
                let hh = q < 0.035;
                let rx = if hh { SLAM_RX.0 } else { SLAM_RX.1 };
                let ry = if hh { SLAM_RY.0 } else { SLAM_RY.1 };
                p.ellipse(x0, 0.0, rx + 2.0, ry + 1.0, if hh { c[6] } else { c[5] }, 1.0);
                p.ellipse(x0, 0.0, rx, ry, if hh { WHITE } else { c[7] }, 1.0);
            }
            p.on(Layer::Base);
            if q < 0.2 {
                let pop = js::exp(-q / 0.05);
                p.glow(x0, GLOWS[0].0, GLOWS[0].1, c[5], GLOWS[0].2 * pop);
            }
            // the struck stone stays warm for a moment
            p.glow(x0, GLOWS[1].0, GLOWS[1].1, hot[2], GLOWS[1].2 * js::exp(-q / 0.35));
        }
        for b in &self.bits.list {
            rock(p, b, st);
        }
        for b in &self.chips.list {
            let k = b.life / b.max;
            let col = if k > 0.7 {
                hot[0]
            } else if k > 0.45 {
                hot[1]
            } else if k > 0.25 {
                hot[2]
            } else {
                hot[3]
            };
            p.dot(b.x, b.y, col, js::min(1.0, k * 4.0));
            if !b.rest {
                p.dot(b.x - b.vx * CHIP_TRAIL, b.y - b.vy * CHIP_TRAIL, hot[3], js::min(1.0, k * 4.0));
            }
            p.glow(b.x, b.y, CHIP_GLOW.0, col, CHIP_GLOW.1 * k);
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
