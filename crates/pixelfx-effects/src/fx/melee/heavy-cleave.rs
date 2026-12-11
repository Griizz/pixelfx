// The crescent and its cooling ramp are adapted from Sprite Fusion's open-source slash
// (https://www.spritefusion.com/pixel-art-vfx/slash), and the impact star, dust, grit and embers from his
// impact and explosion (https://www.spritefusion.com/pixel-art-vfx), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{along, band as swing_band, between, cracks, cracks_reach, glow_along, lit, neg, on_swing, rock, sliver, smear, sparkle_over, star, stone, trace, Crack, Span, Spike, Stone, Swing, xs, ys};
use pixelfx::core::bounds::{self, ellipse_reach, ray_reach, rect, Fly};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Heavy cleave",
        desc: "A glint over the head, then a thick ember arc accelerates over the top into the floor: a white slam, glowing cracks, dust rolling both ways, grit and rising embers.",
        tags: &["melee", "slash", "cleave", "axe", "heavy", "ground", "fire", "combat", "directional", "one-shot"],
        geometry,
        duration: 1.9,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#2a0c10", "#5c1414", "#a3241a", "#e0481c", "#ff8a2a", "#ffc23d", "#fff0a0", "#ffffff"],
            "stone": "#4a3f69",
            "radius": 37,
            "width": 16,
            "cracks": 4,
            "ring": 46,
            "slam": 1,
            "sparks": 26,
            "dust": 20,
            "grit": 44,
            "stones": 6,
            "embers": 16,
            "seed": 5
        }"##,
        controls: &[
            Control { key: "radius", label: "Arc radius", group: "Arc", help: "How wide the axe's curve is, in pixels.", kind: ControlKind::Num { min: 26.0, max: 44.0, step: 1.0 } },
            Control { key: "width", label: "Arc width", group: "Arc", help: "How thick the ember arc is.", kind: ControlKind::Num { min: 8.0, max: 22.0, step: 0.5 } },
            Control { key: "slam", label: "Slam star size", group: "Slam", help: "How large the white impact star on the floor is.", kind: ControlKind::Num { min: 0.5, max: 1.6, step: 0.05 } },
            Control { key: "ring", label: "Shock ring reach", group: "Slam", help: "How far the shock runs out along the floor, in pixels.", kind: ControlKind::Num { min: 20.0, max: 60.0, step: 1.0 } },
            Control { key: "cracks", label: "Cracks", group: "Slam", help: "Glowing cracks splitting the floor.", kind: ControlKind::Count { min: 1, max: 8 } },
            Control { key: "sparks", label: "Sparks", group: "Debris", help: "Sparks fanned up off the floor.", kind: ControlKind::Count { min: 1, max: 52 } },
            Control { key: "embers", label: "Embers", group: "Debris", help: "Embers lifting off the cut.", kind: ControlKind::Count { min: 0, max: 32 } },
            Control { key: "grit", label: "Grit", group: "Debris", help: "Specks of grit thrown forward.", kind: ControlKind::Count { min: 0, max: 90 } },
            Control { key: "stones", label: "Stones", group: "Debris", help: "Stones thrown up that bounce and settle.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "dust", label: "Dust rolls", group: "Dust", help: "Dust clouds rolling out along the floor.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "palette", label: "Ember colours", group: "Colour", help: "Ramp for the arc, cracks and embers, dark to white-hot.", kind: ControlKind::Palette },
            Control { key: "stone", label: "Stone colour", group: "Colour", help: "Base colour of the dust, grit and stones.", kind: ControlKind::Color },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let rest = pose! { ..READY, weapon: "greatsword", two: true, sa: -1, fx: 11, fy: -21 };
    let over = pose! { ..rest, x: -4, crouch: 2, lean: -2, fx: 1, fy: -42, sa: -2.45, ffx: 8, fbx: -7 };
    let floor = pose! { ..rest, x: 0, crouch: 7, lean: 6, fx: 17, fy: -21, sa: 0.72, ffx: 11, fbx: -10, toeB: true };
    Act {
        targets: vec![TargetDef { x: Some(66.0) }],
        poses: Some(vec![
            key(-0.42, pose! { ..rest, x: -4 }),
            key(-0.3, pose! { ..rest, x: -3, crouch: 4, fx: 13, fy: -29, sa: -1.3 }),
            key(-0.12, pose! { ..over, crouch: 4 }),
            key(0.2, pose! { ..over, crouch: 3 }),
            key_how(0.27, pose! { ..rest, x: -1, y: -2, crouch: 0, lean: 2, fx: 11, fy: -42, sa: -1.45, ffx: 10, ghost: 1 }, "snap"),
            key_how(0.31, pose! { ..rest, x: 0, y: -1, crouch: 3, lean: 4, fx: 18, fy: -33, sa: -0.45, ffx: 12, ghost: 1 }, "snap"),
            key_how(0.335, floor.clone(), "snap"),
            key(0.85, pose! { ..floor, crouch: 6, lean: 5 }),
            key(1.3, pose! { ..rest, x: -2, crouch: 4, lean: 2, fx: 15, fy: -23, sa: 0.1 }),
            key(1.7, pose! { ..rest, x: -4 }),
        ]),
        hits: vec![Hit { t: 0.335, stop: Some(0.2), shake: Some(0.34), amp: Some(3.0), push: Some(3.2), straw: Some(28.0), y: Some(-8.0), ..Hit::DEFAULT }],
        dust: vec![Dust { t: 0.335, x: 18.0, n: Some(8.0), dir: Some(1.0), c: None }, Dust { t: 0.335, x: -12.0, n: Some(5.0), dir: Some(-1.0), c: None }],
        ..Act::DEFAULT
    }
}

const RAISE: f64 = 0.2; // the glint over the head
const SWING: f64 = 0.135; // the arc accelerates over the top
const HIT: f64 = RAISE + SWING;
const HOLD: f64 = 0.05;
const TRAIL: f64 = 0.22;
// fraction of the arc the edge has made
fn head(t: f64) -> f64 {
    ease::in_quad(clamp01((t - RAISE) / SWING))
}
// when the edge passed fraction f
fn passed_at(f: f64) -> f64 {
    RAISE + SWING * clamp01(f).sqrt()
}
const WE: f64 = 5.0;
// the arc: its middle, its squash and turn, where it starts, the echo's share of the radius; the light along it (how far
// in as a share of the width, radius, radius per width, strength) and on its head (how far in, radius, strength); the
// dotted trace's way in
const AT: [f64; 2] = [3.0, -22.0];
const SY: f64 = 0.88;
const ROT: f64 = 0.32;
const A0: f64 = -2.45;
const ECHO: f64 = 0.76;
const RIDE: (f64, f64, f64, f64) = (0.4, 7.0, 0.5, 0.26);
const HEAD_GLOW: (f64, f64, f64) = (5.0, 40.0, 0.5);
const TRACE_IN: f64 = 0.5;
// how far in the cut lands, and the glint over the head (how far in, arm and its peak, strength; light and strength)
const CUT_IN: f64 = 2.0;
const GLINT_IN: f64 = 3.0;
const GLINT: (f64, f64, f64, f64, f64) = (1.0, 7.0, 0.5, 22.0, 0.3);
const GLINT_PEAK: f64 = 1.265;
// the heat gathering at the glint: how far off, how long, size; the embers shed off the edge (how far along, how far in,
// speed across and up, life, size)
const GATHER_D: Span = [14.0, 26.0];
const GATHER_TAIL: f64 = 7.0;
const GATHER_LIFE: Span = [0.14, 0.2];
const SHED_AT: Span = [0.6, 1.0];
const SHED_IN: Span = [0.0, 6.0];
const SHED_VX: Span = [-20.0, 20.0];
const SHED_VY: Span = [-40.0, -10.0];
const SHED_LIFE: Span = [0.5, 1.1];
const SHED_SIZE: Span = [1.0, 2.0];
// the cracks (reach, depth, bias to the right, the light at their points: radius and strength; the embers they breathe:
// speed across and up, life) and the heat light on the floor (height, radius, strength)
const CRACK_REACH: f64 = 40.0;
const CRACK_DEPTH: f64 = 7.0;
const CRACK_BIAS: f64 = 0.4;
const CRACK_GLOW: (f64, f64) = (6.0, 0.2);
const BREATH_VX: Span = [-12.0, 12.0];
const BREATH_VY: Span = [20.0, 50.0];
const BREATH_LIFE: Span = [0.5, 0.9];
const HEAT: (f64, f64, f64) = (-2.0, 34.0, 0.32);
// the floor under the blade (how far out it goes each way and how many rows) and the shock ring (where it starts, its
// height and its centre's height)
const FLOOR_HALF: i32 = 9;
const FLOOR_ROWS: i32 = 2;
const RING_AT: f64 = 6.0;
const RING_SY: f64 = 0.16;
const RING_CY: f64 = 0.5;
// the slam's star: its points' angles, how far each turns, long, middle and short lengths, how much longer they grow, width
// and its growth; the two sizes it pops at (scale, thickness); its glows and the lights
const SPIKE_AT: [f64; 7] = [-PI, -2.7, -2.15, -1.62, -1.05, -0.45, 0.0];
const SPIKE_TURN: f64 = 0.08;
const SPIKE_LEN: (f64, f64, f64) = (20.0, 15.0, 9.0);
const SPIKE_GROW: Span = [0.0, 4.0];
const SPIKE_W: (f64, f64) = (1.6, 0.6);
const POP: [(f64, f64); 2] = [(1.0, 1.0), (1.25, 0.55)];
const POP_GLOWS: [(f64, f64, f64); 2] = [(-6.0, 30.0, 0.8), (-2.0, 10.0, 0.7)];
const LIGHTS: [(f64, f64, f64); 2] = [(-6.0, 26.0, 0.9), (-12.0, 64.0, 0.5)];
// the shards: their angles, how far each turns, radius, speed, arc, how long they fly
const SHARD_AT: [f64; 4] = [-2.5, -1.9, -1.2, -0.6];
const SHARD_TURN: f64 = 0.15;
const SHARD_R: Span = [8.0, 11.0];
const SHARD_V: Span = [80.0, 130.0];
const SHARD_ARC: Span = [0.35, 0.6];
const SHARD_FLY: f64 = 0.11;
// the sparks (aim, speed, lift, life); the dust rolling out (start across, height, speed, rise, life, size)
const SPARK_AIM: Span = [-1.2, 1.35];
const SPARK_V: Span = [140.0, 360.0];
const SPARK_LIFT: f64 = 40.0;
const SPARK_LIFE: Span = [0.15, 0.5];
const ROLL_X: Span = [0.0, 8.0];
const ROLL_Y: Span = [2.0, 6.0];
const ROLL_V: Span = [45.0, 135.0];
const ROLL_RISE: Span = [2.0, 12.0];
const ROLL_LIFE: Span = [1.0, 1.45];
const ROLL_SIZE: Span = [5.0, 8.5];
// the puffs, the fine dust, the grit (aim, speed, start across, life, largest size)
const PUFF_X: Span = [-4.0, 4.0];
const PUFF_Y: Span = [3.0, 8.0];
const PUFF_VX: Span = [-15.0, 15.0];
const PUFF_RISE: Span = [40.0, 90.0];
const PUFF_LIFE: Span = [1.0, 1.45];
const PUFF_SIZE: Span = [4.0, 6.5];
const FINE_X: Span = [-4.0, 4.0];
const FINE_Y: Span = [1.0, 4.0];
const FINE_VX: Span = [-60.0, 60.0];
const FINE_RISE: Span = [8.0, 30.0];
const FINE_LIFE: Span = [0.35, 0.7];
const FINE_SIZE: Span = [2.0, 3.5];
const GRIT_AIM: Span = [-0.7, 1.0];
const GRIT_V: Span = [60.0, 230.0];
const GRIT_X: Span = [-3.0, 3.0];
const GRIT_LIFE: Span = [1.0, 1.5];
const GRIT_SIZE: f64 = 2.0;
// the stones: start across, speed across and up, life, spin, largest size, gravity, drag, bounce; the dust where they land
const STONE_X: Span = [-3.0, 3.0];
const STONE_VX: Span = [-50.0, 110.0];
const STONE_VY: Span = [120.0, 260.0];
const STONE_LIFE: Span = [1.15, 1.5];
const STONE_SPIN: Span = [-14.0, 14.0];
const STONE_BIG: f64 = 2.0;
const STONE_PHYS: (f64, f64, f64) = (1.0, 0.4, 0.3);
const LAND_X: Span = [-1.5, 1.5];
const LAND_V: Span = [8.0, 30.0];
const LAND_RISE: Span = [2.0, 12.0];
const LAND_LIFE: Span = [0.3, 0.6];
const LAND_SIZE: Span = [1.3, 2.4];
// the embers lifting off the cut: start across and height, speed across and up, life, size
const LIFT_X: Span = [-8.0, 8.0];
const LIFT_Y: Span = [1.0, 6.0];
const LIFT_VX: Span = [-50.0, 60.0];
const LIFT_VY: Span = [30.0, 110.0];
const LIFT_LIFE: Span = [0.7, 1.5];
const LIFT_SIZE: Span = [1.0, 2.0];

// the arc: from behind the head, over the top, down into the floor in front, with its echo inside, how far round it is when
// it meets the floor, where the cut lands and where the glint sits over the head
fn strike(o: &Opts) -> (Swing, f64, Swing, f64, [f64; 2]) {
    let a = Swing { cx: AT[0], cy: AT[1], r: o.num("radius"), sy: SY, rot: ROT, a0: A0, dir: 1.0, ..Swing::DEFAULT };
    let mut u1 = 0.0;
    while on_swing(&a, a.r, u1)[1] < -0.5 && u1 < 4.0 {
        u1 += 0.005;
    }
    let e = Swing { r: a.r * ECHO, ..a.clone() };
    let x = on_swing(&a, a.r - CUT_IN, u1)[0];
    let glint = on_swing(&a, a.r - GLINT_IN, 0.0);
    (a, u1, e, x, glint)
}

// the arc and its echo and light, the glint, the slam with its star, shards, ring, cracks and glows, and the embers, sparks,
// dust, grit and stones off it
fn geometry(o: &Opts) -> Geometry {
    let on = |key: &str| o.num(key) > 0.0;
    let (a, u1, echo, x, glint) = strike(o);
    let at = |dx: [f64; 2]| [x + dx[0], x + dx[1]];
    let w = o.num("width");
    let all = [0.0, u1];
    let mut e = swing_band(&a, all, [a.r - w, a.r]).grow(0.5);
    e = e.union(swing_band(&echo, all, [echo.r - WE, echo.r]).grow(0.5));
    e = e.union(lit(swing_band(&a, all, [a.r - RIDE.0 * w; 2]), RIDE.1 + w * RIDE.2, RIDE.3));
    e = e.union(swing_band(&a, all, [a.r - TRACE_IN; 2]).grow(1.0));
    e = e.union(lit(swing_band(&a, all, [a.r - HEAD_GLOW.0; 2]), HEAD_GLOW.1, HEAD_GLOW.2));
    let g = Extent::point(glint[0], glint[1]);
    e = e.union(sparkle_over(g, GLINT.0 + GLINT.1 * GLINT_PEAK, GLINT.2));
    e = e.union(lit(g, GLINT.3, GLINT.4 * GLINT_PEAK));
    e = e.union(g.grow(GATHER_D[1] + GATHER_TAIL + 1.0));
    let shed = swing_band(&a, all, [a.r - SHED_IN[1], a.r]);
    let f = Fly::over(xs(shed), ys(shed), SHED_VX, SHED_VY, SHED_LIFE[1]);
    e = e.union(bounds::ember(&f, SHED_SIZE[1]));
    let floor = rect(at([-FLOOR_HALF as f64, FLOOR_HALF as f64]), [0.0, FLOOR_ROWS as f64]).grow(1.0);
    e = e.union(floor);
    let ring = RING_AT + o.num("ring");
    e = e.union(ellipse_reach(x, RING_CY, ring, ring * RING_SY).grow(1.0));
    if on("cracks") {
        e = e.union(cracks_reach(x, CRACK_REACH, CRACK_DEPTH, 0.0));
        e = e.union(lit(cracks_reach(x, CRACK_REACH, CRACK_DEPTH, 0.0), CRACK_GLOW.0, CRACK_GLOW.1));
        let f = Fly::over(at([-CRACK_REACH - 12.0, CRACK_REACH + 12.0]), [-1.0, CRACK_DEPTH], BREATH_VX, neg(BREATH_VY), BREATH_LIFE[1]);
        e = e.union(bounds::ember(&f, 1.0));
    }
    e = e.union(lit(Extent::point(x, HEAT.0), HEAT.1, HEAT.2));
    let (big, wide) = (POP[1].0 * o.num("slam"), SPIKE_W.0 + SPIKE_W.1);
    for (i, an) in SPIKE_AT.iter().enumerate() {
        let base = if i == 0 || i == 6 { SPIKE_LEN.0 } else if i == 3 { SPIKE_LEN.1 } else { SPIKE_LEN.2 };
        e = e.union(ray_reach(x, -1.0, [an - SPIKE_TURN, an + SPIKE_TURN], (base + SPIKE_GROW[1]) * big, wide + 0.8));
    }
    e = e.union(Extent::point(x, -1.0).grow(2.4 * big + 1.0));
    for (dy, rad, k) in POP_GLOWS {
        e = e.union(lit(Extent::point(x, dy), rad, k));
    }
    for (dy, rad, k) in LIGHTS {
        e = e.union(lit(Extent::point(x, dy), rad, k));
    }
    for an in SHARD_AT {
        let reach = SHARD_R[1] + SHARD_V[1] * SHARD_FLY;
        let turn = SHARD_TURN + SHARD_ARC[1] / 2.0;
        e = e.union(ray_reach(x, -1.0, [an - turn, an + turn], reach, 1.2));
    }
    if on("sparks") {
        e = e.union(super::lib_::spark_reach(at([0.0; 2]), [-1.0; 2], [-PI / 2.0 + SPARK_AIM[0], -PI / 2.0 + SPARK_AIM[1]], SPARK_V, [SPARK_LIFT; 2], SPARK_LIFE[1]));
    }
    if on("dust") {
        let f = Fly::over(at([-ROLL_X[1], ROLL_X[1]]), [-ROLL_Y[1], -ROLL_Y[0]], [-ROLL_V[1], ROLL_V[1]], neg(ROLL_RISE), ROLL_LIFE[1]);
        e = e.union(bounds::smoke(&f, ROLL_SIZE[1], true));
    }
    let puffs = Fly::over(at(PUFF_X), [-PUFF_Y[1], -PUFF_Y[0]], PUFF_VX, neg(PUFF_RISE), PUFF_LIFE[1]);
    e = e.union(bounds::smoke(&puffs, PUFF_SIZE[1], true));
    let fine = Fly::over(at(FINE_X), [-FINE_Y[1], -FINE_Y[0]], FINE_VX, neg(FINE_RISE), FINE_LIFE[1]);
    e = e.union(bounds::dust(&fine, FINE_SIZE[1]));
    if on("grit") {
        let f = Fly::over(at(GRIT_X), [-1.0; 2], [0.0; 2], [0.0; 2], GRIT_LIFE[1]).polar([-PI / 2.0 + GRIT_AIM[0], -PI / 2.0 + GRIT_AIM[1]], GRIT_V);
        e = e.union(bounds::grit(&f, 0.0, GRIT_SIZE));
    }
    if on("stones") {
        let f = Fly::over(at(STONE_X), [-2.0; 2], STONE_VX, neg(STONE_VY), STONE_LIFE[1]);
        let stones = bounds::bits(B::CHUNK, &f, STONE_PHYS.0, STONE_PHYS.1, STONE_PHYS.2, STONE_BIG, 0.6 + STONE_BIG * 0.75 + 1.5);
        let land = Fly::over(xs(stones.grow(LAND_X[1])), [-0.5; 2], [-LAND_V[1], LAND_V[1]], neg(LAND_RISE), LAND_LIFE[1]);
        e = e.union(bounds::dust(&land, LAND_SIZE[1]));
        e = e.union(stones);
    }
    if on("embers") {
        let f = Fly::over(at(LIFT_X), [-LIFT_Y[1], -LIFT_Y[0]], LIFT_VX, neg(LIFT_VY), LIFT_LIFE[1]);
        e = e.union(bounds::ember(&f, LIFT_SIZE[1]));
    }
    e.slack().geometry()
}

#[derive(Clone, Copy)]
struct Knobs {
    w: f64,
    ring: f64,
    slam: f64,
    sparks: usize,
    dust: usize,
    grit: usize,
    stones: usize,
    embers: usize,
}

struct Shard {
    a: f64,
    r: f64,
    v: f64,
    arc: f64,
}

struct HeavyCleave {
    c: Vec<u32>,
    r: Rng,
    st: Stone,
    ps: Particles,
    bits: Bits,
    dusted: Vec<bool>,
    lights: Lights,
    a: Swing,
    e: Swing,
    u1: f64,
    x: f64,
    glint: [f64; 2],
    lines: Vec<Crack>,
    spikes: Vec<Spike>,
    shards: Vec<Shard>,
    t: f64,
    hit: bool,
    k: Knobs,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let st = stone(o.color("stone"));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[6], c[5], c[4], c[3]]), ..Default::default() });
    let bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    let (a, u1, e, x, glint) = strike(o);
    let lines = cracks(&r, x, o.num("cracks") as usize, CRACK_REACH, CRACK_DEPTH, CRACK_BIAS);
    // the impact star: long spikes along the floor, shorter ones up
    let spikes = SPIKE_AT
        .iter()
        .enumerate()
        .map(|(i, &an)| {
            let an = an + r.range(-SPIKE_TURN, SPIKE_TURN);
            let len = (if i == 0 || i == 6 {
                SPIKE_LEN.0
            } else if i == 3 {
                SPIKE_LEN.1
            } else {
                SPIKE_LEN.2
            }) + between(&r, SPIKE_GROW);
            let w = SPIKE_W.0 + r.range(0.0, SPIKE_W.1);
            Spike { a: an, len, w }
        })
        .collect();
    let shards = SHARD_AT
        .iter()
        .map(|&an| {
            let an = an + r.range(-SHARD_TURN, SHARD_TURN);
            let rr = between(&r, SHARD_R);
            let v = between(&r, SHARD_V);
            let arc = between(&r, SHARD_ARC);
            Shard { a: an, r: rr, v, arc }
        })
        .collect();
    let k = Knobs {
        w: o.num("width"),
        ring: o.num("ring"),
        slam: o.num("slam"),
        sparks: o.num("sparks") as usize,
        dust: o.num("dust") as usize,
        grit: o.num("grit") as usize,
        stones: o.num("stones") as usize,
        embers: o.num("embers") as usize,
    };
    Box::new(HeavyCleave { c, r, st, ps, bits, dusted: Vec::new(), lights: Lights::new(), a, e, u1, x, glint, lines, spikes, shards, t: 0.0, hit: false, k })
}

impl HeavyCleave {
    fn arc(&self, p: &mut Painter, s: &Swing, w0: f64, lag: f64, rim: bool) {
        let (c, u1) = (&self.c, self.u1);
        let n = c.len();
        let nf = n as f64;
        let tt = self.t - lag;
        let uu = u1 * head(tt);
        let t_ = u1 * smooth(HIT + HOLD, HIT + HOLD + TRAIL, tt);
        if uu < 0.02 || t_ >= uu - 0.02 {
            return;
        }
        let gone = smooth(HIT + HOLD, HIT + HOLD + TRAIL, tt);
        let shrink = 1.0 - 0.75 * gone;
        smear(
            p,
            s,
            t_,
            uu,
            w0,
            |u, r, out, _| {
                let age = js::max(0.0, tt - passed_at(u / u1));
                let v = (u - t_) / (uu - t_);
                let w = w0 * shrink * js::pow(js::sin(PI * js::pow(v, 2.2)), 0.6);
                if w < 0.4 {
                    return 0;
                }
                let q = (s.r - r) / w;
                if q < 0.0 || q > 1.0 {
                    return 0;
                }
                let ci = if rim && q < 0.22 && age < 0.12 {
                    0.0
                } else {
                    js::round(q * (nf - 1.0) * 0.62 + age * 7.0 + js::max(0.0, tt - HIT) * 10.0 - v * 0.8 + (if rim { 0.7 } else { 1.7 }))
                };
                out.c = c[n - 1 - clamp(ci, 0.0, nf - 1.0) as usize];
                out.a = js::min(1.0, v / 0.35) * (1.2 - gone);
                0
            },
            0.0,
            1.0,
        );
        if rim {
            glow_along(p, s, s.r - w0 * RIDE.0, t_, uu, RIDE.1 + w0 * RIDE.2, c[4], |u: f64| RIDE.3 * js::exp(-js::max(0.0, tt - passed_at(u / u1)) / 0.2) * ((u - t_) / (uu - t_)), 0.0, 0.35);
        }
    }
}

impl Sim for HeavyCleave {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let (r, c, t, st, x, glint, u1, a, k) = (&self.r, &self.c, self.t, &self.st, self.x, self.glint, self.u1, &self.a, self.k);
        // heat gathers to the raised blade
        if t < RAISE - 0.04 && r.chance(0.35) {
            let an = r.range(0.0, TAU);
            let d = between(r, GATHER_D);
            let tl = between(r, GATHER_LIFE);
            let v = (d * 3.0) / (js::exp(3.0 * tl) - 1.0);
            let col = if r.chance(0.5) { c[5] } else { c[4] };
            self.ps.spawn(P::STREAK, glint[0] + js::cos(an) * d, glint[1] + js::sin(an) * d, -js::cos(an) * v, -js::sin(an) * v, tl, col, 1.0, 0.0, 0);
        }
        // embers shed off the edge as it comes over
        if t > RAISE && t < HIT && r.chance(0.7) {
            let u = u1 * head(t) * between(r, SHED_AT);
            let [ex, ey] = on_swing(a, a.r - between(r, SHED_IN), u);
            let vx = between(r, SHED_VX);
            let vy = between(r, SHED_VY);
            let life = between(r, SHED_LIFE);
            let size = between(r, SHED_SIZE);
            self.ps.spawn(P::EMBER, ex, ey, vx, vy, life, c[4], size, 0.0, 0);
        }
        if !self.hit && t >= HIT {
            self.hit = true;
            self.lights.add(x, LIGHTS[0].0, LIGHTS[0].1, WHITE, LIGHTS[0].2, 0.1);
            self.lights.add(x, LIGHTS[1].0, LIGHTS[1].1, c[4], LIGHTS[1].2, 0.8);
            // sparks fan up off the floor, most of them forward
            for _ in 0..k.sparks {
                let an = -PI / 2.0 + between(r, SPARK_AIM);
                let sp = between(r, SPARK_V);
                let life = between(r, SPARK_LIFE);
                self.ps.spawn(P::SPARK, x, -1.0, js::cos(an) * sp, js::sin(an) * sp - SPARK_LIFT, life, WHITE, 1.0, 0.0, 0);
            }
            // dust rolls out both ways along the floor
            for i in 0..k.dust {
                let s = if i % 2 != 0 { -1.0 } else { 1.0 };
                let px = x + s * between(r, ROLL_X);
                let py = -between(r, ROLL_Y);
                let vx = s * between(r, ROLL_V);
                let vy = -between(r, ROLL_RISE);
                let life = between(r, ROLL_LIFE);
                let size = between(r, ROLL_SIZE);
                let delay = r.range(0.0, 0.07);
                self.ps.spawn(P::SMOKE, px, py, vx, vy, life, st.dust, size, delay, PF::BIG);
            }
            for _ in 0..4 {
                let px = x + between(r, PUFF_X);
                let py = -between(r, PUFF_Y);
                let vx = between(r, PUFF_VX);
                let vy = -between(r, PUFF_RISE);
                let life = between(r, PUFF_LIFE);
                let size = between(r, PUFF_SIZE);
                let delay = r.range(0.02, 0.1);
                self.ps.spawn(P::SMOKE, px, py, vx, vy, life, st.dust, size, delay, PF::BIG);
            }
            for _ in 0..8 {
                let px = x + between(r, FINE_X);
                let py = -between(r, FINE_Y);
                let vx = between(r, FINE_VX);
                let vy = -between(r, FINE_RISE);
                let life = between(r, FINE_LIFE);
                let size = between(r, FINE_SIZE);
                self.ps.spawn(P::DUST, px, py, vx, vy, life, st.dust, size, 0.0, 0);
            }
            // grit and a few stones thrown up, forward
            for _ in 0..k.grit {
                let an = -PI / 2.0 + between(r, GRIT_AIM);
                let sp = between(r, GRIT_V);
                let px = x + between(r, GRIT_X);
                let life = between(r, GRIT_LIFE);
                let col = r.pick(&[st.light, st.body, st.body, st.shade]);
                let size = if r.chance(0.35) { GRIT_SIZE } else { 1.0 };
                self.ps.spawn(P::GRIT, px, -1.0, js::cos(an) * sp, js::sin(an) * sp, life, col, size, 0.0, 0);
            }
            for _ in 0..k.stones {
                let bx = x + between(r, STONE_X);
                let vx = between(r, STONE_VX);
                let vy = -between(r, STONE_VY);
                let life = between(r, STONE_LIFE);
                let an = r.range(0.0, TAU);
                let va = between(r, STONE_SPIN);
                let s = r.int(1.0, STONE_BIG);
                self.bits.add(Bit { kind: B::CHUNK, x: bx, y: -2.0, vx, vy, g: STONE_PHYS.0, drag: STONE_PHYS.1, bounce: STONE_PHYS.2, life, a: an, va, s, ..Bit::default() });
                self.dusted.push(false);
            }
            // embers lift off the cut
            for _ in 0..k.embers {
                let px = x + between(r, LIFT_X);
                let py = -between(r, LIFT_Y);
                let vx = between(r, LIFT_VX);
                let vy = -between(r, LIFT_VY);
                let life = between(r, LIFT_LIFE);
                let size = between(r, LIFT_SIZE);
                self.ps.spawn(P::EMBER, px, py, vx, vy, life, c[4], size, 0.0, 0);
            }
        }
        // the cracks breathe embers while they're hot
        if self.hit && t < HIT + 0.6 && r.chance(0.12) {
            let cr = &self.lines[r.pick_index(self.lines.len())];
            let pt = cr.pts[r.pick_index(cr.pts.len())];
            let vx = between(r, BREATH_VX);
            let vy = -between(r, BREATH_VY);
            let life = between(r, BREATH_LIFE);
            self.ps.spawn(P::EMBER, pt[0], pt[1] - 1.0, vx, vy, life, c[4], 1.0, 0.0, 0);
        }
        // Bits has no room for the JS `dusted` mark: keep it alongside, dropping what update() removes
        let keep: Vec<bool> = self.bits.list.iter().map(|b| b.life - dt > 0.0).collect();
        let mut k = keep.iter();
        self.dusted.retain(|_| *k.next().unwrap());
        self.bits.update(dt);
        for (i, b) in self.bits.list.iter().enumerate() {
            if b.rest && !self.dusted[i] {
                self.dusted[i] = true;
                for _ in 0..2 {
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
        let (c, t, st, x0) = (&self.c, self.t, &self.st, self.x);
        let q = t - HIT;
        if q >= 0.0 {
            // the floor under the blade: white hot, cooling through the ramp to soot
            let fade = 1.0 - smooth(1.0, 1.5, q);
            for y in 0..=FLOOR_ROWS {
                let y = y as f64;
                for x in -FLOOR_HALF..=FLOOR_HALF {
                    let x = x as f64;
                    let d = js::hypot((x + 0.5) / 9.0, (y + 0.5) / 3.5);
                    if d > 1.0 {
                        continue;
                    }
                    let tt = js::pow(clamp01(1.0 - q / 0.8), 1.4) * (1.2 - d) - rand!(x, y, 3) * 0.3;
                    if tt > 0.08 {
                        p.dot(x0 + x, y, c[clamp(js::round(tt * 9.0), 1.0, 7.0) as usize], fade);
                    } else {
                        p.dot(x0 + x, y, if d < 0.5 { st.dark } else { st.shade }, (if d < 0.9 - rand!(x, y, 9) * 0.3 { 1.0 } else { 1.0 - d }) * fade);
                    }
                }
            }
            // the shock runs out along the floor: the far half behind the fighter
            let k = q / 0.45;
            if k < 1.0 {
                band(p, x0, RING_CY, RING_AT + self.k.ring * ease::out_cubic(k), RING_SY, js::max(1.0, 3.0 * (1.0 - k)), 1.15 - k, &[st.body, st.light, c[4], c[6]], |g| js::sin(g) < 0.0, false);
            }
        }
        self.ps.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t, st, x0, glint, u1) = (&self.c, self.t, &self.st, self.x, self.glint, self.u1);
        let q = t - HIT;
        // the glint over the head: the raised blade catching the light
        if t < RAISE + 0.03 {
            let g = ease::out_back(clamp01(t / 0.1)) * (1.0 + 0.15 * js::sin(t * 60.0)) * (if t > RAISE { 1.0 - (t - RAISE) / 0.03 } else { 1.0 });
            sparkle(p, glint[0], glint[1], GLINT.0 + GLINT.1 * g, c[6], c[4], GLINT.2);
            p.glow(glint[0], glint[1], GLINT.3, c[4], GLINT.4 * g);
        }
        if q >= 0.0 {
            p.on(Layer::Back);
            // cracks race out from the cut and split down into the floor: white hot, cooling down the ramp to dark
            let heat = js::pow(clamp01(1.0 - q / 1.2), 1.2);
            let fade = 1.0 - smooth(1.15, 1.5, q);
            for cr in &self.lines {
                let reach = CRACK_REACH * ease::out_cubic(clamp01((q - cr.at * 0.1) / 0.13)) * (if cr.fork { 0.3 } else { 1.0 });
                if reach <= 0.0 {
                    continue;
                }
                along(&cr.pts, reach, |xa, ya, xb, yb, d| {
                    let h = heat * (1.0 - d / 46.0) - (if cr.fork { 0.12 } else { 0.0 });
                    let col = if h > 0.72 {
                        WHITE
                    } else if h > 0.08 {
                        c[clamp(js::round(h * 8.0), 1.0, 6.0) as usize]
                    } else {
                        st.dark
                    };
                    if yb > 0.5 {
                        p.line(xa + 1.0, ya, xb + 1.0, yb, st.dark, fade);
                    }
                    p.line(xa, ya, xb, yb, col, fade);
                    if h > 0.25 && js::i32(d) % 6 < 2 {
                        p.glow(xb, yb, CRACK_GLOW.0, c[4], CRACK_GLOW.1 * h * fade);
                    }
                });
            }
            if heat > 0.0 {
                p.glow(x0, HEAT.0, HEAT.1, c[4], HEAT.2 * heat * fade);
            }
            p.on(Layer::Base);
            // the near half of the shock ring
            let k = q / 0.45;
            if k < 1.0 {
                band(p, x0, RING_CY, RING_AT + self.k.ring * ease::out_cubic(k), RING_SY, js::max(1.0, 3.0 * (1.0 - k)), 1.15 - k, &[st.body, st.light, c[4], c[6]], |g| js::sin(g) >= 0.0, false);
            }
        }
        // the arc and its echo, then a dotted trace of embers where it has been
        self.arc(p, &self.e, WE, 0.02, false);
        self.arc(p, &self.a, self.k.w, 0.0, true);
        let a = &self.a;
        let tail = u1 * smooth(HIT + HOLD, HIT + HOLD + TRAIL, t);
        let th = 0.8 * (1.0 - clamp01((t - HIT - HOLD) / (TRAIL + 0.25)));
        if tail > 0.02 && th > 0.0 {
            trace(p, a, a.r - TRACE_IN, 0.0, tail, c[3], |u: f64| th * (0.4 + 0.6 * u / u1), 0.0, 0.6);
        }
        if t > RAISE && t < HIT + 0.05 {
            let [hx, hy] = on_swing(a, a.r - HEAD_GLOW.0, u1 * head(t));
            p.glow(hx, hy, HEAD_GLOW.1, c[4], HEAD_GLOW.2);
        }
        // the white slam: an impact star flat on the floor, then slivers flying off and a hot pool
        if (0.0..0.035).contains(&q) {
            star(p, x0, -1.0, &self.spikes, POP[0].0 * self.k.slam, POP[0].1, WHITE, c[6], c[7], c[5]);
        } else if (0.035..0.07).contains(&q) {
            star(p, x0, -1.0, &self.spikes, POP[1].0 * self.k.slam, POP[1].1, c[7], c[6], c[6], c[4]);
        }
        if (0.05..0.16).contains(&q) {
            let k = (q - 0.05) / 0.11;
            for s in &self.shards {
                sliver(p, x0, -1.0, s.a, s.r + s.v * (q - 0.05), s.arc * (1.0 - 0.4 * k), if k < 0.4 { c[6] } else if k < 0.7 { c[5] } else { c[4] }, 1.0 - k);
            }
        }
        if (0.0..0.2).contains(&q) {
            let pop = js::exp(-q / 0.05);
            p.glow(x0, POP_GLOWS[0].0, POP_GLOWS[0].1, c[5], POP_GLOWS[0].2 * pop);
            p.glow(x0, POP_GLOWS[1].0, POP_GLOWS[1].1, WHITE, POP_GLOWS[1].2 * pop);
        }
        for b in &self.bits.list {
            rock(p, b, st);
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
