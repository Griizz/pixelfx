// The hold-then-break (it closes round the character, holds with glints, cracks, then bursts into tumbling
// pieces, mist and light) is adapted from Sprite Fusion's open-source ice freeze (https://www.spritefusion.com/pixel-art-vfx/ice),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{draw_leaf, draw_rock, floor_crack, leaf_reach, rock_r, stone_shape, FLOOR_DEPTH, FLOOR_STEP};
use pixelfx::core::bounds::{box_reach, dust, glow_reach, grit, halo_reach, mote, reach as around, rect, smoke, twinkle, Fly};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

const DUR: f64 = 2.7;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Root snare",
        desc: "The floor cracks and roots burst up round the character, spiralling round its legs; they cinch tight with a snap, hold, then crack and crumble into bark and dust.",
        tags: &["nature", "roots", "plant", "snare", "root", "status", "actor", "one-shot"],
        canvas: reach!(extent),
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#140c08", "#2a1a10", "#46301e", "#64462a", "#86623a", "#a8824e", "#ccaa70", "#ecd6a0"],
            "glow": ["#123818", "#2f7a2a", "#6cb83a", "#c8f070"],
            "roots": 5,
            "reach": 1,
            "length": 1,
            "turns": 1,
            "chips": 4,
            "snap_dust": 8,
            "crumble": 4,
            "mist": 10,
            "roots_glow": 1,
            "seed": 7
        }"##,
        steps: &[("reach", Step::Num(0.05)), ("length", Step::Num(0.05)), ("turns", Step::Num(0.05))],
        controls: &[
            Control { key: "roots", label: "Roots", group: "Roots", help: "Roots bursting up round the character.", kind: ControlKind::Count { min: 3, max: 8 } },
            Control { key: "reach", label: "Reach", group: "Roots", help: "How far out from the feet the roots break the floor.", kind: ControlKind::Num { min: 0.6, max: 1.4, step: 0.05 } },
            Control { key: "length", label: "Length", group: "Roots", help: "How high the roots climb the legs.", kind: ControlKind::Num { min: 0.6, max: 1.5, step: 0.05 } },
            Control { key: "turns", label: "Spiral turns", group: "Roots", help: "How many times each root winds round the legs.", kind: ControlKind::Num { min: 0.6, max: 1.6, step: 0.05 } },
            Control { key: "palette", label: "Bark colours", group: "Roots", help: "Ramp of the bark, dark to bright.", kind: ControlKind::Palette },
            Control { key: "glow", label: "Glow colours", group: "Roots", help: "Ramp of the mossy light seeping from the cracks.", kind: ControlKind::Palette },
            Control::glow("roots_glow", "Roots"),
            Control { key: "chips", label: "Burst chips", group: "Debris", help: "Chips of floor thrown up as each root bursts out.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "snap_dust", label: "Snap dust", group: "Debris", help: "Dust shaken out when the roots cinch tight.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "crumble", label: "Crumble spacing", group: "Debris", help: "Gap between bark pieces along each root when it breaks; smaller means more pieces.", kind: ControlKind::Count { min: 2, max: 10 } },
            Control { key: "mist", label: "Mist", group: "Debris", help: "Puffs of mist as the roots crumble.", kind: ControlKind::Count { min: 0, max: 24 } },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let grab = pose! { turn: 0.9, crouch: 3, fx: -12, fy: -34, bx: 12, by: -28, ffx: -2, fbx: 3 };
    Act {
        poses: Some(vec![
            key(-0.24, pose! { ..READY, ffx: -2, fbx: 3 }),
            key(0.3, pose! { turn: 0.9, lean: -1, crouch: 2, fx: -10, fy: -24, bx: 11, by: -24, ffx: -2, fbx: 3 }),
            key_how(0.62, grab.clone(), "snap"),
            key(0.86, pose! { ..grab, lean: -3, fy: -37, by: -27 }),
            key(1.1, pose! { ..grab, lean: 3, fy: -27, by: -37 }),
            key(1.34, pose! { ..grab, lean: -3, fy: -37, by: -27 }),
            key(1.58, pose! { ..grab, lean: 3, fy: -27, by: -37 }),
            key(1.75, pose! { ..grab, crouch: 6 }),
            key_how(1.8, pose! { turn: 1.1, crouch: -1, y: -3, fx: -14, fy: -36, bx: 15, by: -36, ffx: -3, ffy: -6, fbx: 4, fby: -6 }, "snap"),
            key(2.05, pose! { ..READY, y: 0, crouch: 5 }),
            key(2.7, pose! { ..READY, ffx: -2, fbx: 3 }),
        ]),
        hits: vec![
            Hit { t: 0.62, stop: Some(0.05), shake: Some(0.1), amp: Some(1.0), ..Hit::DEFAULT },
            Hit { t: 1.75, stop: Some(0.04), shake: Some(0.14), amp: Some(2.0), ..Hit::DEFAULT },
        ],
        ..Act::DEFAULT
    }
}

const SY: f64 = 0.34;
const CINCH: f64 = 0.62;
const BREAK: f64 = 1.75;
const NP: usize = 48;
// the roots: where they start and end out from the feet, how high they climb, how many turns, how far they cinch in,
// their width (at the foot, what it thins by, the edge beyond it), their buds' leaves
const R0: [f64; 2] = [14.0, 19.0];
const LEG: [f64; 2] = [8.0, 10.0];
const H: [f64; 2] = [13.0, 21.0];
const TURNS: [f64; 2] = [1.1, 1.6];
const CINCH_BY: f64 = 1.6;
const ROOT_W: [f64; 2] = [1.4, 3.6];
const ROOT_EDGE: f64 = 0.35;
const LEAF: [f64; 2] = [5.0, 1.6];
const LEAF_AT: [f64; 2] = [2.0, -2.0];
// the cracks in the floor (length) and the light it holds in (height, radius, strength): light with no pixels of its own
const CRACK_LEN: [f64; 2] = [18.0, 26.0];
const HOLD_A: [f64; 3] = [-12.0, 30.0, 0.3];
const HOLD_B: [f64; 3] = [-1.0, 22.0, 0.16];
// the glints as they cinch, and the light where each root bursts (height, radius, strength; raw, at the roots' glow)
const SNAP_SPARKS: [[f64; 2]; 3] = [[-8.0, -6.0], [8.0, -10.0], [-7.0, -15.0]];
const SNAP_ARM: f64 = 5.0;
// the pixels that can sit within one block of the halo's cells: the lit seams along the cracks, a root's flash
const SEAM_PX: f64 = 60.0;
const ROOT_PX: f64 = 40.0;
const BURST_LIGHT: [f64; 3] = [-4.0, 20.0, 0.35];
// grit as the floor opens (spread, sideways speed, rise, life)
const OPEN_GRIT: [f64; 5] = [22.0, 20.0, 30.0, 90.0, 0.9];
const OPEN_GRIT_FROM: f64 = 4.0;
// chips thrown up as a root bursts: sideways speed, rise, size, life
const BURST_VX: f64 = 60.0;
const BURST_VY: [f64; 2] = [60.0, 160.0];
const BURST_S: [f64; 2] = [1.2, 2.0];
const BURST_LIFE: [f64; 2] = [0.6, 0.9];
const BURST_DUST_VX: f64 = 25.0;
const BURST_DUST_VY: [f64; 2] = [4.0, 18.0];
const BURST_DUST_LIFE: [f64; 2] = [0.4, 0.8];
const BURST_DUST_SIZE: [f64; 2] = [2.0, 3.5];
// the dust and stars shaken out as they cinch, and the motes while they hold
const SNAP_DUST_X: f64 = 12.0;
const SNAP_DUST_Y: f64 = 4.0;
const SNAP_DUST_VX: [f64; 2] = [20.0, 60.0];
const SNAP_DUST_VY: [f64; 2] = [4.0, 14.0];
const SNAP_DUST_LIFE: [f64; 2] = [0.5, 0.9];
const SNAP_DUST_SIZE: [f64; 2] = [2.0, 3.5];
const STAR_X: f64 = 9.0;
const STAR_Y: [f64; 2] = [4.0, 20.0];
const STAR_VY: f64 = -4.0;
const STAR_LIFE: [f64; 2] = [0.25, 0.5];
const STAR_SIZE: [f64; 2] = [0.8, 1.8];
const MOTE_X: f64 = 9.0;
const MOTE_Y: [f64; 2] = [3.0, 18.0];
const MOTE_VX: f64 = 6.0;
const MOTE_VY: [f64; 2] = [14.0, 30.0];
const MOTE_LIFE: [f64; 2] = [0.5, 0.9];
// the crumble: sideways speed (and how much more the farther out it is), rise, life, grit and mist
const CRUMBLE_VX: [f64; 2] = [25.0, 85.0];
const CRUMBLE_PULL: f64 = 3.0;
const CRUMBLE_VY: [f64; 2] = [50.0, 150.0];
const CRUMBLE_LIFE: [f64; 2] = [0.7, 0.95];
const CRUMBLE_S: [f64; 2] = [1.5, 3.0];
const CRUMBLE_GRIT_VX: f64 = 40.0;
const CRUMBLE_GRIT_VY: [f64; 2] = [20.0, 80.0];
const CRUMBLE_GRIT_LIFE: [f64; 2] = [0.6, 0.9];
const MIST_X: f64 = 12.0;
const MIST_Y: [f64; 2] = [2.0, 16.0];
const MIST_VX: f64 = 25.0;
const MIST_VY: [f64; 2] = [5.0, 20.0];
const MIST_LIFE: [f64; 2] = [0.6, 0.9];
const MIST_SIZE: [f64; 2] = [3.0, 5.0];
// how chips fall: gravity, the speed past which they bounce, what they keep going up and sideways
const CHIP_G: f64 = 950.0;
const CHIP_BOUNCE: [f64; 3] = [110.0, 0.3, 0.5];

// how far a chip thrown out to the right gets, falling and bouncing, from the corners of where it starts
fn chip_reach(x: f64, y: [f64; 2], vx: f64, up: [f64; 2], life: f64, size: f64) -> Extent {
    let dt = 1.0 / 240.0;
    let mut e = Extent::ZERO;
    for y in y {
        for up in up {
            let mut c = Chip { x, y, vx, vy: -up, a: 0.0, va: 0.0, s: size, pts: Vec::new(), life };
            e = e.union(Extent::point(c.x, c.y));
            for _ in 0..(life / dt) as usize {
                c.fall(dt);
                e = e.union(Extent::point(c.x, c.y));
            }
        }
    }
    let both = e.union(Extent::new(e.r, e.t, e.l, e.b));
    both.grow(rock_r(size))
}

// the roots and what clings to them, the cracks and the light, the chips and dust thrown out
fn extent(o: &Opts) -> Extent {
    let (reach, length) = (o.num("reach"), o.num("length"));
    let (r0, rad) = (R0[1] * reach, (R0[1] * reach).max(LEG[1]));
    let rise = H[1] * length + rad * SY;
    let w = (ROOT_W[0] + ROOT_W[1]) / 2.0 + ROOT_EDGE;
    // roots, the flash along them, buds' leaves
    let mut e = rect([-rad, rad], [-rise, 0.0]).grow(w + 2.0);
    e = e.union(box_reach(-rad, -rise, rad, rad * SY));
    e = e.union(rect([-rad + LEAF_AT[0], rad + LEAF_AT[0]], [-rise + LEAF_AT[1], rad * SY + LEAF_AT[1]]).grow(leaf_reach(LEAF[0])));
    // cracks, glints and the light they cast
    let gl = o.num("roots_glow");
    let c = CRACK_LEN[1] + FLOOR_STEP[1];
    let seams = box_reach(-c, 0.0, c, FLOOR_DEPTH + 1.0);
    e = e.union(seams);
    for side in [-1.0, 1.0] {
        e = e.union(glow_reach(side * r0, BURST_LIGHT[0], BURST_LIGHT[1], BURST_LIGHT[2] * gl));
    }
    for l in [HOLD_A, HOLD_B] {
        e = e.union(glow_reach(0.0, l[0], l[1], l[2] * gl));
    }
    e = e.union(halo_reach(seams, SEAM_PX, gl));
    let mut glints = Extent::ZERO;
    for [x, y] in SNAP_SPARKS {
        glints = glints.union(around(x, y, SNAP_ARM + 1.0));
    }
    // the white flash along the roots as they let go
    let flash = rect([-rad, rad], [-rise, 0.0]).plus(around(0.0, 0.0, 1.0));
    e = e.union(halo_reach(glints.union(flash), ROOT_PX * o.num("roots"), gl));
    e = e.union(glints);
    // grit as the floor opens, the dust at each burst, motes and stars while it holds
    let g = OPEN_GRIT;
    e = e.union(grit(&Fly::over([-g[0], g[0]], [-1.0; 2], [-g[1], g[1]], [-g[3], -g[2]], g[4]), 0.0, 1.0));
    let f = Fly::over([-r0, r0], [-1.0; 2], [-BURST_DUST_VX, BURST_DUST_VX], [-BURST_DUST_VY[1], -BURST_DUST_VY[0]], BURST_DUST_LIFE[1]);
    e = e.union(dust(&f, BURST_DUST_SIZE[1]));
    let f = Fly::over([-MOTE_X, MOTE_X], [-MOTE_Y[1], -MOTE_Y[0]], [-MOTE_VX, MOTE_VX], [-MOTE_VY[1], -MOTE_VY[0]], MOTE_LIFE[1]);
    e = e.union(mote(&f, 0.6));
    let f = Fly::over([-STAR_X, STAR_X], [-STAR_Y[1], -STAR_Y[0]], [0.0; 2], [STAR_VY; 2], STAR_LIFE[1]);
    e = e.union(twinkle(&f, STAR_SIZE[1]));
    if o.num("snap_dust") > 0.0 {
        let f = Fly::over([-SNAP_DUST_X, SNAP_DUST_X], [-SNAP_DUST_Y, 0.0], [-SNAP_DUST_VX[1], SNAP_DUST_VX[1]], [-SNAP_DUST_VY[1], -SNAP_DUST_VY[0]], SNAP_DUST_LIFE[1]);
        e = e.union(dust(&f, SNAP_DUST_SIZE[1]));
    }
    if o.num("mist") > 0.0 {
        let f = Fly::over([-MIST_X, MIST_X], [-MIST_Y[1], -MIST_Y[0]], [-MIST_VX, MIST_VX], [-MIST_VY[1], -MIST_VY[0]], MIST_LIFE[1]);
        e = e.union(smoke(&f, MIST_SIZE[1], false));
    }
    // chips and grit the roots crumble into
    let broke = js::min(CRUMBLE_LIFE[1], DUR - 0.05 - BREAK);
    if o.num("chips") > 0.0 {
        e = e.union(chip_reach(r0, [-1.0; 2], BURST_VX, BURST_VY, BURST_LIFE[1], BURST_S[1]));
    }
    for i in 2..NP {
        let s = i as f64 / NP as f64;
        let rs = lerp(r0, LEG[1] - CINCH_BY, ease::out_cubic(js::min(1.0, s * 3.5)));
        let top = -(H[1] * length) * js::pow(s, 1.05) - rs * SY;
        e = e.union(chip_reach(rs, [js::min(top, -1.0), -1.0], CRUMBLE_VX[1] + CRUMBLE_PULL * rs, CRUMBLE_VY, broke, CRUMBLE_S[1]));
    }
    let f = Fly::over([-rad, rad], [-rise, -1.0], [-CRUMBLE_GRIT_VX, CRUMBLE_GRIT_VX], [-CRUMBLE_GRIT_VY[1], -CRUMBLE_GRIT_VY[0]], js::min(CRUMBLE_GRIT_LIFE[1], DUR - 0.05 - BREAK));
    e = e.union(grit(&f, 0.0, 2.0));
    e
}

struct Root {
    th0: f64,
    dir: f64,
    turns: f64,
    r0: f64,
    leg: f64,
    h: f64,
    at: f64,
    buds: [f64; 2],
    burst: bool,
}

#[derive(Clone, Copy)]
struct Pt {
    x: f64,
    y: f64,
    z: f64,
    s: f64,
}

// one root: from the floor outside the feet it spirals in round the legs and climbs, thinning to its tip
fn path(r: &Root, cinch: f64) -> Vec<Pt> {
    let mut pts = Vec::with_capacity(NP + 1);
    for i in 0..=NP {
        let s = i as f64 / NP as f64;
        let th = r.th0 + r.dir * TAU * r.turns * s;
        let rad = lerp(r.r0, r.leg - cinch * CINCH_BY, ease::out_cubic(js::min(1.0, s * 3.5)));
        pts.push(Pt { x: js::cos(th) * rad, y: -r.h * js::pow(s, 1.05) + js::sin(th) * rad * SY, z: js::sin(th), s });
    }
    pts
}

// a stroke of bark along the path
fn root(p: &mut Painter, pts: &[Pt], g: f64, c: &[u32], back: bool, a: f64) {
    let n = (NP as f64 * g).floor();
    let mut i = 0usize;
    while (i as f64) < n {
        let pa = pts[i];
        let pb = pts[i + 1];
        let front = (pa.z + pb.z) / 2.0 >= 0.0;
        if front == back {
            i += 1;
            continue;
        }
        let dx = pb.x - pa.x;
        let dy = pb.y - pa.y;
        let l = js::hypot(dx, dy);
        let l = if l != 0.0 && !l.is_nan() { l } else { 1.0 };
        let nx = -dy / l;
        let ny = dx / l;
        let up = if nx * -0.6 + ny * -0.8 > 0.0 { 1.0 } else { -1.0 };
        let w = (ROOT_W[0] + ROOT_W[1] * js::pow(1.0 - pa.s, 0.8)) / 2.0 + ROOT_EDGE;
        let dim = if back { 1 } else { 0 };
        let mut y = (js::min(pa.y, pb.y) - w - 1.0).floor();
        while y <= (js::max(pa.y, pb.y) + w + 1.0).ceil() {
            if y > 0.0 {
                y += 1.0;
                continue;
            }
            let mut x = (js::min(pa.x, pb.x) - w - 1.0).floor();
            while x <= (js::max(pa.x, pb.x) + w + 1.0).ceil() {
                let px = x + 0.5 - pa.x;
                let py = y + 0.5 - pa.y;
                let u = (px * dx + py * dy) / (l * l);
                if u < -0.2 || u > 1.2 {
                    x += 1.0;
                    continue;
                }
                let d = px * nx + py * ny;
                if d.abs() > w {
                    x += 1.0;
                    continue;
                }
                let side = js::sign(d) * up;
                let q = d.abs() / w;
                let mut i2: i64 = if q > 0.72 {
                    if side > 0.0 {
                        7
                    } else {
                        1
                    }
                } else if side > 0.0 {
                    if q > 0.3 {
                        6
                    } else {
                        5
                    }
                } else if q > 0.35 {
                    2
                } else {
                    3
                };
                if q < 0.25 && rand!(js::round(pa.s * 40.0), 3) < 0.4 {
                    i2 = 4;
                }
                p.dot(x, y, c[std::cmp::max(1, i2 - dim) as usize], a);
                x += 1.0;
            }
            y += 1.0;
        }
        // rootlet hairs off its underside now and then
        if i % 7 == 3 && w > 1.2 {
            p.dot(pa.x - nx * up * (w + 1.0), pa.y - ny * up * (w + 1.0), c[(2 - dim) as usize], a);
        }
        i += 1;
    }
}

struct Chip {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    a: f64,
    va: f64,
    s: f64,
    pts: Vec<[f64; 2]>,
    life: f64,
}

impl Chip {
    // gravity, then a bounce off the floor if it hits hard, or a stop if it lands soft
    fn fall(&mut self, dt: f64) {
        self.vy += CHIP_G * dt;
        self.x += self.vx * dt;
        self.y += self.vy * dt;
        self.a += self.va * dt;
        if self.y > 0.0 && self.vy > 0.0 {
            if self.vy > CHIP_BOUNCE[0] {
                self.y = 0.0;
                self.vy *= -CHIP_BOUNCE[1];
                self.vx *= CHIP_BOUNCE[2];
            } else {
                self.y = 0.0;
                self.va = 0.0;
                self.vx = 0.0;
                self.vy = 0.0;
            }
        }
    }
}

struct RootSnare {
    c: Vec<u32>,
    g: Vec<u32>,
    r: Rng,
    ps: Particles,
    glow: f64,
    lights: Lights,
    chips: Vec<Chip>,
    roots: Vec<Root>,
    cracks: Vec<Vec<[f64; 2]>>,
    t: f64,
    cinched: bool,
    broken: bool,
    chips_n: usize,
    snap_dust: usize,
    crumble: usize,
    mist: usize,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let g = fit(&o.ramp("glow"), 4);
    let r = Rng::new(o.num("seed"));
    let glow = o.num("roots_glow");
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![g[3], g[2], g[1], g[0]]), ..Default::default() });
    // the motes and stars that rise off the roots as they hold
    ps.glow[P::MOTE as usize] = glow;
    ps.glow[P::STAR as usize] = glow;
    let n = o.num("roots") as usize;
    let (reach, length, turns) = (o.num("reach"), o.num("length"), o.num("turns"));
    let roots = (0..n)
        .map(|i| {
            let fi = i as f64;
            let th0 = (fi / n as f64) * TAU + r.range(-0.3, 0.3);
            let dir = if i % 2 != 0 { 1.0 } else { -1.0 };
            let turns = r.range(TURNS[0], TURNS[1]) * turns;
            let r0 = r.range(R0[0], R0[1]) * reach;
            let leg = r.range(LEG[0], LEG[1]);
            let h = r.range(H[0], H[1]) * length;
            let at = 0.16 + fi * (0.07 * (5.0 / n as f64)) + r.range(0.0, 0.04);
            let b0 = r.range(0.35, 0.55);
            let b1 = r.range(0.6, 0.85);
            Root { th0, dir, turns, r0, leg, h, at, buds: [b0, b1], burst: false }
        })
        .collect();
    let l0 = r.range(CRACK_LEN[0], CRACK_LEN[1]);
    let c0 = floor_crack(&r, -1.0, l0);
    let l1 = r.range(CRACK_LEN[0], CRACK_LEN[1]);
    let c1 = floor_crack(&r, 1.0, l1);
    Box::new(RootSnare { c, g, r, ps, glow, lights: Lights::new(), chips: Vec::new(), roots, cracks: vec![c0, c1], t: 0.0, cinched: false, broken: false, chips_n: o.num("chips") as usize, snap_dust: o.num("snap_dust") as usize, crumble: o.num("crumble") as usize, mist: o.num("mist") as usize })
}

impl RootSnare {
    fn grow(&self, r: &Root) -> f64 {
        ease::out_cubic(clamp01((self.t - r.at) / 0.32))
    }
    fn squeeze(&self) -> f64 {
        let t = self.t;
        smooth(CINCH - 0.03, CINCH + 0.05, t) * (1.0 - 0.4 * smooth(CINCH + 0.05, CINCH + 0.25, t))
    }
}

impl Sim for RootSnare {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (c, g, r) = (self.c.clone(), self.g.clone(), self.r.clone());
        let f = js::min(1.0, dt * 120.0);
        if t < 0.4 && r.chance(0.3 * f) {
            let sd = r.sign();
            let x = sd * r.range(OPEN_GRIT_FROM, OPEN_GRIT[0]);
            let vx = r.range(-OPEN_GRIT[1], OPEN_GRIT[1]);
            let vy = -r.range(OPEN_GRIT[2], OPEN_GRIT[3]);
            let life = r.range(0.5, OPEN_GRIT[4]);
            let col = r.pick(&[c[5], c[4]]);
            self.ps.spawn(P::GRIT, x, -1.0, vx, vy, life, col, 1.0, 0.0, 0);
        }
        for ri in 0..self.roots.len() {
            if !self.roots[ri].burst && t >= self.roots[ri].at {
                self.roots[ri].burst = true;
                let x = js::cos(self.roots[ri].th0) * self.roots[ri].r0;
                for _ in 0..self.chips_n {
                    let vx = r.range(-BURST_VX, BURST_VX);
                    let vy = -r.range(BURST_VY[0], BURST_VY[1]);
                    let a = r.range(0.0, TAU);
                    let va = r.range(-15.0, 15.0);
                    let s = r.range(BURST_S[0], BURST_S[1]);
                    let pts = stone_shape(&r, None);
                    let life = r.range(BURST_LIFE[0], BURST_LIFE[1]);
                    self.chips.push(Chip { x, y: -1.0, vx, vy, a, va, s, pts, life });
                }
                for _ in 0..3 {
                    let vx = r.range(-BURST_DUST_VX, BURST_DUST_VX);
                    let vy = -r.range(BURST_DUST_VY[0], BURST_DUST_VY[1]);
                    let life = r.range(BURST_DUST_LIFE[0], BURST_DUST_LIFE[1]);
                    let size = r.range(BURST_DUST_SIZE[0], BURST_DUST_SIZE[1]);
                    self.ps.spawn(P::DUST, x, -1.0, vx, vy, life, c[5], size, 0.0, 0);
                }
                self.lights.add(x, BURST_LIGHT[0], BURST_LIGHT[1], g[2], BURST_LIGHT[2] * self.glow, 0.3);
            }
        }
        if !self.cinched && t >= CINCH {
            self.cinched = true;
            for _ in 0..self.snap_dust {
                let x = r.range(-SNAP_DUST_X, SNAP_DUST_X);
                let y = -r.range(0.0, SNAP_DUST_Y);
                let vx = r.sign() * r.range(SNAP_DUST_VX[0], SNAP_DUST_VX[1]);
                let vy = -r.range(SNAP_DUST_VY[0], SNAP_DUST_VY[1]);
                let life = r.range(SNAP_DUST_LIFE[0], SNAP_DUST_LIFE[1]);
                let size = r.range(SNAP_DUST_SIZE[0], SNAP_DUST_SIZE[1]);
                self.ps.spawn(P::DUST, x, y, vx, vy, life, c[5], size, 0.0, 0);
            }
            for _ in 0..6 {
                let x = r.range(-STAR_X, STAR_X);
                let y = -r.range(STAR_Y[0], STAR_Y[1]);
                let life = r.range(STAR_LIFE[0], STAR_LIFE[1]);
                let size = r.range(STAR_SIZE[0], STAR_SIZE[1]);
                let delay = r.range(0.0, 0.1);
                self.ps.spawn(P::STAR, x, y, 0.0, STAR_VY, life, g[3], size, delay, 0);
            }
        }
        // while it holds, motes of green rise off the roots
        if t > CINCH && t < BREAK && r.chance(0.06 * f) {
            let x = r.range(-MOTE_X, MOTE_X);
            let y = -r.range(MOTE_Y[0], MOTE_Y[1]);
            let vx = r.range(-MOTE_VX, MOTE_VX);
            let vy = -r.range(MOTE_VY[0], MOTE_VY[1]);
            let life = r.range(MOTE_LIFE[0], MOTE_LIFE[1]);
            self.ps.spawn(P::MOTE, x, y, vx, vy, life, g[3], 0.6, 0.0, 0);
        }
        if !self.broken && t >= BREAK {
            self.broken = true;
            // every root crumbles into bark chunks and splinters along its length
            for ri in 0..self.roots.len() {
                let pts = path(&self.roots[ri], 1.0);
                let mut i = 2;
                while i < NP {
                    let q = pts[i];
                    let w = ROOT_W[0] + ROOT_W[1] * js::pow(1.0 - q.s, 0.8);
                    let sg = js::sign(q.x);
                    let sg = if sg != 0.0 && !sg.is_nan() { sg } else { 1.0 };
                    let vx = sg * r.range(CRUMBLE_VX[0], CRUMBLE_VX[1]) + q.x * CRUMBLE_PULL;
                    let vy = -r.range(CRUMBLE_VY[0], CRUMBLE_VY[1]);
                    let a = r.range(0.0, TAU);
                    let va = r.range(-10.0, 10.0);
                    let s = clamp(w * 0.75, CRUMBLE_S[0], CRUMBLE_S[1]);
                    let cpts = stone_shape(&r, None);
                    let life = js::min(r.range(CRUMBLE_LIFE[0], CRUMBLE_LIFE[1]), DUR - 0.05 - t);
                    self.chips.push(Chip { x: q.x, y: js::min(q.y, -1.0), vx, vy, a, va, s, pts: cpts, life });
                    if i % 10 == 2 {
                        let vx = r.range(-CRUMBLE_GRIT_VX, CRUMBLE_GRIT_VX);
                        let vy = -r.range(CRUMBLE_GRIT_VY[0], CRUMBLE_GRIT_VY[1]);
                        let life = js::min(r.range(CRUMBLE_GRIT_LIFE[0], CRUMBLE_GRIT_LIFE[1]), DUR - 0.05 - t);
                        let col = r.pick(&[c[4], c[3], c[2]]);
                        let size = if r.chance(0.3) { 2.0 } else { 1.0 };
                        self.ps.spawn(P::GRIT, q.x, js::min(q.y, -1.0), vx, vy, life, col, size, 0.0, 0);
                    }
                    i += self.crumble;
                }
            }
            for _ in 0..self.mist {
                let x = r.range(-MIST_X, MIST_X);
                let y = -r.range(MIST_Y[0], MIST_Y[1]);
                let vx = r.range(-MIST_VX, MIST_VX);
                let vy = -r.range(MIST_VY[0], MIST_VY[1]);
                let life = js::min(r.range(MIST_LIFE[0], MIST_LIFE[1]), DUR - 0.05 - t);
                let size = r.range(MIST_SIZE[0], MIST_SIZE[1]);
                self.ps.spawn(P::SMOKE, x, y, vx, vy, life, c[5], size, 0.0, 0);
            }
        }
        let mut i = self.chips.len();
        while i > 0 {
            i -= 1;
            let ch = &mut self.chips[i];
            ch.life -= dt;
            if ch.life <= 0.0 {
                self.chips.remove(i);
                continue;
            }
            ch.fall(dt);
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, g, t) = (&self.c, &self.g, self.t);
        // cracks run out from the feet, a mossy light seeping up from them
        let open = ease::out_cubic(clamp01(t / 0.25));
        let hot = smooth(0.0, 0.3, t) * (1.0 - smooth(0.5, 1.4, t));
        let fade = 1.0 - smooth(DUR - 0.6, DUR - 0.15, t);
        p.glowing(self.glow * hot, |p| {
            for cr in &self.cracks {
                let m = js::max(2.0, (cr.len() as f64 * open).ceil()) as usize;
                for k in 1..m {
                    let [x0, y0] = cr[k - 1];
                    let [x1, y1] = cr[k];
                    p.glowing(0.0, |p| p.line(x0, y0 + 1.0, x1, y1 + 1.0, c[0], fade));
                    p.line(x0, y0, x1, y1, if hot > 0.5 { g[3] } else if hot > 0.2 { g[2] } else { c[1] }, fade);
                }
            }
        });
        let hold = smooth(0.3, CINCH, t) * (1.0 - smooth(BREAK, BREAK + 0.3, t)) * (0.8 + 0.2 * js::sin(t * 8.0));
        if hold > 0.0 {
            p.glow(0.0, HOLD_A[0], HOLD_A[1], g[2], HOLD_A[2] * hold * self.glow);
            p.glow(0.0, HOLD_B[0], HOLD_B[1], g[3], HOLD_B[2] * hold * self.glow);
        }
        if t < BREAK {
            for r in &self.roots {
                if t > r.at {
                    root(p, &path(r, self.squeeze()), self.grow(r), c, true, 1.0);
                }
            }
        }
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Back)));
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, g, t) = (&self.c, &self.g, self.t);
        if t < BREAK {
            for r in &self.roots {
                if t <= r.at {
                    continue;
                }
                let pts = path(r, self.squeeze());
                let gr = self.grow(r);
                root(p, &pts, gr, c, false, 1.0);
                // buds open into small leaves once it has hold of them
                for &b in &r.buds {
                    let q = pts[(b * NP as f64).floor() as usize];
                    let lk = clamp01((t - CINCH - 0.1 - b * 0.2) / 0.25);
                    if b > gr || lk <= 0.0 || q.z < 0.0 {
                        continue;
                    }
                    draw_leaf(p, q.x + LEAF_AT[0], q.y + LEAF_AT[1], LEAF[0] * lk, LEAF[1], -0.6 + js::sin(t * 5.0 + b * 9.0) * 0.2, 0.3, &[g[0], g[1], g[2], g[3]], 1.0);
                }
            }
            // the snap as they cinch
            let e = t - CINCH;
            if e > 0.0 && e < 0.12 {
                p.glowing(self.glow, |p| {
                    for [x, y] in SNAP_SPARKS {
                        sparkle(p, x, y, SNAP_ARM * (1.0 - e / 0.12), c[7], g[3], 0.0);
                    }
                });
            }
            // the white flash just before they go
            let w = BREAK - t;
            if w > 0.0 && w < 0.05 {
                p.glowing(self.glow, |p| {
                    for r in &self.roots {
                        for q in path(r, 1.0) {
                            if q.z >= 0.0 {
                                p.px(q.x, q.y, WHITE);
                            }
                        }
                    }
                });
            }
        }
        let bark = [c[0], c[1], c[2], c[2], c[3], c[4], c[5]];
        for ch in &self.chips {
            draw_rock(p, ch.x, ch.y, ch.s, ch.a, &ch.pts, &bark, js::min(1.0, ch.life / 0.25), false);
        }
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Front)));
        self.lights.draw(p);
    }
}
