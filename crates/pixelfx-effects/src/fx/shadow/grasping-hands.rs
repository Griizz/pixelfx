use super::lib_::{floor_pool, puff_reach, ring_fast, vapour, Drops, PuffLight, Puffs, PuffsOpts, Ripple, DROP_DRAG, PK};
use pixelfx::core::bounds::{self, box_reach, glow_reach, halo_reach, rect, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Grasping hands",
        desc: "Shadow arms burst up out of a dark pool with a splash, clench their hands into claws, strain, and are dragged back under, fingers clawing at the air.",
        tags: &["shadow", "hands", "arms", "grab", "ground", "dark", "magic", "one-shot"],
        canvas: reach!(extent),
        duration: 3.1,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        // palette: VOID
        options: r##"{ "palette": ["#06040b", "#150c26", "#2a1150", "#461a84", "#6f2cc0", "#9d5cec", "#cfa6ff", "#f6eaff"], "pool": 42, "length": 1, "width": 1, "bend": 1, "splash": 12, "clench": 6, "mist": 1, "motes": 1, "pool_glow": 1, "arms_glow": 1, "splash_glow": 1, "seed": 5 }"##,
        controls: &[
            Control { key: "pool", label: "Pool width", group: "Pool", help: "Radius of the dark pool the arms rise from.", kind: ControlKind::Num { min: 20.0, max: 70.0, step: 1.0 } },
            Control { key: "mist", label: "Dark breath", group: "Pool", help: "How much dark mist and haze rises off the pool.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "motes", label: "Rising motes", group: "Pool", help: "How many bright motes rise off the pool.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control::glow("pool_glow", "Pool"),
            Control { key: "length", label: "Arm length", group: "Arms", help: "How tall the arms rise.", kind: ControlKind::Num { min: 0.6, max: 1.4, step: 0.05 } },
            Control { key: "width", label: "Arm width", group: "Arms", help: "How thick the arms are.", kind: ControlKind::Num { min: 0.6, max: 1.6, step: 0.05 } },
            Control { key: "bend", label: "Elbow bend", group: "Arms", help: "How sharply the arms bend at the elbow.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control::glow("arms_glow", "Arms"),
            Control { key: "splash", label: "Splash drops", group: "Splash", help: "Drops thrown up as the arms burst out.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "clench", label: "Clench sparks", group: "Splash", help: "Sparks at each fist as the hands clench.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control::glow("splash_glow", "Splash"),
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const OPEN: f64 = 0.32;
const SHUT: f64 = 2.35;
const LX: f64 = -0.6;
const LY: f64 = -0.8;

struct Arm {
    x: f64,
    y: f64,
    back: bool,
    l: f64,
    w: f64,
    lean: f64,
    bend: f64,
    curve: f64,
    curl: f64,
    t0: f64,
    td: f64,
    ph: f64,
    up: bool,
    shut: bool,
    down: bool,
    snap: Option<(f64, f64, f64)>,
}

#[derive(Clone, Copy)]
struct Pt {
    x: f64,
    y: f64,
    th: f64,
    w: f64,
}

// an arm at t: it rises out of the pool along its own shape, bent at the elbow, swaying; returns its spine
fn arm(a: &Arm, t: f64) -> Option<Vec<Pt>> {
    let e = clamp01((t - a.t0) / 0.22);
    let d = clamp01((t - a.td) / 0.34);
    if e <= 0.0 || d >= 1.0 {
        return None;
    }
    let rise = ease::out_back_s(e, 1.6) * (1.0 - ease::in_quad(d));
    let hidden = (1.0 - rise) * a.l;
    let grip = grip_of(a, t);
    let strain = if t > a.t0 + 0.5 && t < a.td { js::sin(t * 47.0 + a.ph) * 0.03 } else { 0.0 };
    let elbow = a.bend * (0.3 + 0.7 * grip) * (1.0 - d) + strain;
    let lean = a.lean + 0.06 * js::sin(t * 2.2 + a.ph) + d * a.lean * 0.6;
    let mut th = -PI / 2.0 + lean;
    let mut x = a.x - js::cos(th) * hidden;
    let mut y = a.y - js::sin(th) * hidden;
    let mut pts = Vec::new();
    let n = (a.l / 0.5).ceil() as usize;
    for i in 0..=n {
        let s = i as f64 * 0.5;
        let u = s / a.l;
        pts.push(Pt { x, y, th, w: a.w * (1.0 - 0.5 * u) + 0.4 });
        th += 0.5 * ((elbow * js::exp(-js::pow((u - 0.52) / 0.07, 2.0))) / (0.07 * PI.sqrt() * a.l) + a.curve / a.l);
        x += js::cos(th) * 0.5;
        y += js::sin(th) * 0.5;
    }
    Some(pts)
}
// how closed the hand is: opens as it rises, snaps shut into a claw, splays as it's dragged down
fn grip_of(a: &Arm, t: f64) -> f64 {
    let shut = ease::out_back_s(clamp01((t - a.t0 - 0.3) / 0.12), 2.2);
    let splay = smooth(a.td, a.td + 0.12, t);
    shut * (1.0 - splay) - 0.35 * splay
}

// the arm in cross-sections, lit like the tendrils: a near-black body, a bright edge toward the light
fn draw_arm(p: &mut Painter, a: &Arm, pts: &[Pt], c: &[u32]) {
    let surf = a.y;
    for q in pts {
        if q.y > surf {
            continue;
        }
        let nx = -js::sin(q.th);
        let ny = js::cos(q.th);
        let ks = if nx * LX + ny * LY >= 0.0 { 1.0 } else { -1.0 };
        let mut v = -q.w;
        while v <= q.w {
            let x = q.x + nx * v;
            let y = q.y + ny * v;
            let u = (v / q.w) * ks;
            if y <= surf {
                p.px(x, y, if u > 0.55 { c[2] } else if u > -0.45 { c[1] } else { c[0] });
            }
            v += 0.5;
        }
    }
    for q in pts {
        if q.y > surf {
            continue;
        }
        let nx = -js::sin(q.th);
        let ny = js::cos(q.th);
        let f = nx * LX + ny * LY;
        let ks = if f >= 0.0 { 1.0 } else { -1.0 };
        let l = ks * q.w;
        if q.y - ny * l <= surf {
            p.px(q.x - nx * l, q.y - ny * l, c[3]);
        }
        if q.y + ny * l <= surf {
            p.px(q.x + nx * l, q.y + ny * l, if f.abs() > 0.8 { c[7] } else { c[6] });
        }
    }
    if let Some(base) = pts.iter().find(|q| q.y <= surf) {
        p.line(base.x - base.w - 1.5, surf, base.x + base.w + 1.5, surf, c[5], 1.0);
    }
}

// a hand on the arm's end: a palm, four fingers and a thumb, each two bones with a lit edge and a pale claw
fn draw_hand(p: &mut Painter, a: &Arm, pts: &[Pt], c: &[u32], t: f64) {
    let tip = pts[pts.len() - 1];
    if tip.y > a.y - 2.0 {
        return;
    }
    let th = tip.th;
    let dx = js::cos(th);
    let dy = js::sin(th);
    let nx = -dy;
    let ny = dx;
    let g = grip_of(a, t);
    let side = a.curl;
    let cx = tip.x + dx * 2.6;
    let cy = tip.y + dy * 2.6;
    // the palm is dark; the fingers' lit bones and claws throw the light
    p.glowing(0.0, |p| p.shade(cx - 5.0, cy - 5.0, cx + 5.0, cy + 5.0, |x, y, _| {
        let aa = (x - cx) * dx + (y - cy) * dy;
        let b = (x - cx) * nx + (y - cy) * ny;
        let d = js::pow(aa / 3.0, 2.0) + js::pow(b / 2.7, 2.0);
        if d > 1.25 {
            return 0;
        }
        if d > 1.0 {
            return if b * side < 0.0 { c[6] } else { c[3] };
        }
        if b * side < -1.0 {
            c[2]
        } else {
            c[1]
        }
    }));
    let bone = |p: &mut Painter, x0: f64, y0: f64, ang: f64, len: f64, last: bool| -> [f64; 2] {
        let x1 = x0 + js::cos(ang) * len;
        let y1 = y0 + js::sin(ang) * len;
        let ox = js::round(-(-js::sin(ang) * side));
        let oy = js::round(-(js::cos(ang) * side));
        p.glowing(0.0, |p| p.line(x0, y0, x1, y1, c[1], 1.0));
        p.line(x0 + ox, y0 + oy, x1 + ox, y1 + oy, c[5], 1.0);
        if last {
            p.px(x1, y1, WHITE);
            p.px(x1 + js::cos(ang), y1 + js::sin(ang), c[7]);
        }
        [x1, y1]
    };
    let spread = 1.0 - 0.65 * js::max(0.0, g);
    let curl = g * 1.2;
    for (i, o) in [-2.2, -0.75, 0.75, 2.2].into_iter().enumerate() {
        let bx = cx + dx * 2.6 + nx * o * 0.9;
        let by = cy + dy * 2.6 + ny * o * 0.9;
        let len = if i == 0 || i == 3 { 2.6 } else { 3.2 };
        let a0 = th + o * 0.2 * spread;
        let [jx, jy] = bone(p, bx, by, a0 + curl * side * 0.6, len, false);
        bone(p, jx, jy, a0 + curl * side * 1.5, len * 0.85, true);
    }
    let [jx, jy] = bone(p, cx - nx * side * 2.4, cy - ny * side * 2.4, th - side * (1.0 - 0.6 * g), 2.4, false);
    bone(p, jx, jy, th - side * (0.6 - 1.4 * g), 2.0, true);
}

fn rx(tt: f64, pool: f64) -> f64 {
    pool * ease::out_cubic(clamp01(tt / OPEN)) * (1.0 - ease::in_cubic(clamp01((tt - SHUT) / 0.45)))
}

// the arms' layout (x, the surface's y, which way they lean) and each arm's own spread round it, then the ranges an
// arm's length, width, lean, elbow bend and curve are drawn from (the back arms first, then the front)
const LAY: [[f64; 3]; 4] = [[-20.0, -2.5, 1.0], [17.0, -2.5, -1.0], [-30.0, 2.5, 1.0], [28.0, 2.5, -1.0]];
const STRAY: f64 = 3.0;
const LEN: [(f64, f64); 2] = [(44.0, 52.0), (36.0, 44.0)];
const WIDTH: [(f64, f64); 2] = [(3.2, 3.8), (3.6, 4.2)];
const LEAN: (f64, f64) = (0.16, 0.3);
const BEND: (f64, f64) = (0.35, 0.6);
const CURVE: (f64, f64) = (0.05, 0.15);
// an arm sways its lean by this much and strains its elbow by this; its hand reaches this far past the wrist
const SWAY: f64 = 0.06;
const STRAIN: f64 = 0.03;
const HAND: f64 = 15.0;
// when the arms come up (a start, the step between arms, the spread) and are dragged down, in the order they go
const RISES: (f64, f64, f64) = (0.3, 0.06, 0.03);
const DRAGS: (f64, f64, f64) = (1.45, 0.09, 0.05);
const ORDER_UP: [f64; 4] = [1.0, 3.0, 0.0, 2.0];
const ORDER_DOWN: [f64; 4] = [2.0, 0.0, 3.0, 1.0];
// the fist clenches this long after the arm comes up; how far past the wrist the fist is, the snap's ring (radius,
// growth), the sparks (speed, life, lift) and the puff (rise, life, size)
const CLENCH_AT: f64 = 0.36;
const FIST_OUT: f64 = 4.0;
const SNAP_RING: (f64, f64) = (2.0, 5.0);
const CLENCH_V: (f64, f64) = (60.0, 130.0);
const CLENCH_LIFE: (f64, f64) = (0.12, 0.3);
const CLENCH_LIFT: f64 = 20.0;
const CLENCH_PUFF: (f64, f64, f64) = (-12.0, 0.6, 3.5);
// the splash: spread, sideways speed, upward speed, the drops' gravity share
const SPLASH_X: f64 = 2.0;
const SPLASH_VX: f64 = 70.0;
const SPLASH_VY: (f64, f64) = (90.0, 220.0);
const DROP_G: f64 = 0.8;
// the lit pixels that can sit within one block of the halo's cells: a hand's, a splash drop's, a clench spark's, the
// snap rings', a rising mote's
const HAND_PX: f64 = 80.0;
const DROP_PX: f64 = 4.0;
const SPARK_PX: f64 = 8.0;
const SNAP_PX: f64 = 100.0;
const MOTE_PX: f64 = 12.0;
// the glows the pool throws on the floor, which have no drawn source (y, share of the pool's radius, added radius,
// strength)
const POOL_GLOWS: [(f64, f64, f64, f64); 3] = [(-16.0, 0.0, 80.0, 0.2), (-8.0, 1.7, 12.0, 0.3), (0.0, 1.15, 0.0, 0.16)];
// the breath off the pool: how far across it spreads (of its radius), then for the mist puffs, the motes and the
// vapour: sideways speed, rise, life, size
const MIST_X: f64 = 0.8;
const MIST_VX: f64 = 8.0;
const MIST_Y: (f64, f64) = (1.0, 4.0);
const MIST_VY: (f64, f64) = (14.0, 28.0);
const MIST_LIFE: (f64, f64) = (0.6, 0.85);
const MIST_SIZE: (f64, f64) = (3.0, 6.0);
const MOTE_Y: f64 = 2.0;
const MOTE_VY: (f64, f64) = (30.0, 70.0);
const MOTE_LIFE: (f64, f64) = (0.5, 0.9);
const MOTE_SIZE: (f64, f64) = (0.6, 1.0);
const VAPOUR_X: f64 = 0.7;
const VAPOUR_VX: f64 = 6.0;
const VAPOUR_Y: (f64, f64) = (2.0, 8.0);
const VAPOUR_VY: (f64, f64) = (10.0, 22.0);
const VAPOUR_LIFE: (f64, f64) = (0.6, 0.9);
const VAPOUR_SIZE: (f64, f64) = (3.0, 6.0);

// an arm drawn at the corners of what its shape is drawn from, through its life: the box of its spine and hand, and the
// boxes (x, y) of its fist at the clench
fn arms_reach(o: &Opts) -> (Extent, [[f64; 2]; 2], Extent) {
    let (len_k, width_k, bend_k) = (o.num("length"), o.num("width"), o.num("bend"));
    let mut all = Extent::ZERO;
    let mut hands = Extent::ZERO;
    let mut fist = [[f64::INFINITY, f64::NEG_INFINITY]; 2];
    for (i, &[x, y, toward]) in LAY.iter().enumerate() {
        let b = (y >= 0.0) as usize;
        let w = WIDTH[b].1 * width_k + 0.4;
        for pick in 0..16u32 {
            let at = |bit: u32, lo: f64, hi: f64| if pick >> bit & 1 == 0 { lo } else { hi };
            let a = Arm {
                x,
                y,
                back: y < 0.0,
                l: at(0, LEN[b].0, LEN[b].1) * len_k,
                w: WIDTH[b].1 * width_k,
                lean: -toward * at(1, LEAN.0 - SWAY, LEAN.1 + SWAY),
                bend: toward * at(2, BEND.0 * bend_k - STRAIN, BEND.1 * bend_k + STRAIN),
                curve: toward * at(3, CURVE.0, CURVE.1),
                curl: toward,
                t0: RISES.0 + ORDER_UP[i] * RISES.1,
                td: DRAGS.0 + ORDER_DOWN[i] * DRAGS.1 + DRAGS.2,
                ph: 0.0,
                up: false,
                shut: false,
                down: false,
                snap: None,
            };
            let mut t = a.t0;
            while t < a.td + 0.34 {
                if let Some(pts) = arm(&a, t) {
                    for q in pts.iter().filter(|q| q.y <= y) {
                        all = all.union(Extent::point(q.x, q.y).grow(w + 1.5));
                    }
                    let tip = pts[pts.len() - 1];
                    if tip.y <= y - 2.0 {
                        all = all.union(Extent::point(tip.x, tip.y).grow(HAND));
                        hands = hands.union(Extent::point(tip.x, tip.y).grow(HAND));
                    }
                }
                t += 0.03;
            }
            // the fist, where the first step past the clench finds it
            for t in [a.t0 + CLENCH_AT, a.t0 + CLENCH_AT + SIM_STEP] {
                if let Some(pts) = arm(&a, t) {
                    let q = pts[pts.len() - 1];
                    let (sx, sy) = (q.x + js::cos(q.th) * FIST_OUT, q.y + js::sin(q.th) * FIST_OUT);
                    fist = [[fist[0][0].min(sx), fist[0][1].max(sx)], [fist[1][0].min(sy), fist[1][1].max(sy)]];
                }
            }
        }
    }
    // each arm strays from its place
    (all.plus(rect([-STRAY, STRAY], [0.0; 2])), [[fist[0][0] - STRAY, fist[0][1] + STRAY], fist[1]], hands.plus(rect([-STRAY, STRAY], [0.0; 2])))
}

// the pool and its glows, the arms and their fists, the splash and what it throws, the breath rising off the pool, and
// the light they throw
fn extent(o: &Opts) -> Extent {
    let (pool, g) = (o.num("pool"), o.num("pool_glow"));
    let (ag, sg) = (o.num("arms_glow"), o.num("splash_glow"));
    let ry = pool * 0.17 + 0.6;
    let floor = box_reach(-pool - 3.0, -ry - 2.0, pool + 3.0, ry + 2.0);
    let glows = POOL_GLOWS.iter().map(|&(y, per, base, k)| glow_reach(0.0, y, per * pool + base, k * g)).fold(Extent::ZERO, Extent::union);
    let (arms, fist, hands) = arms_reach(o);
    let fists = rect(fist[0], fist[1]);
    let snap = fists.grow(SNAP_RING.0 + SNAP_RING.1 + 1.0);
    // sparks from the fist, and the dark puff it breathes
    let spark = Fly::over(fist[0], fist[1], [0.0; 2], [0.0; 2], CLENCH_LIFE.1).polar([0.0, TAU], [CLENCH_V.0, CLENCH_V.1]).push([0.0; 2], [-CLENCH_LIFT; 2]);
    let puff = Fly::over(fist[0], fist[1], [0.0; 2], [CLENCH_PUFF.0; 2], CLENCH_PUFF.1);
    let sparks = bounds::spark(&spark, 0.0);
    let clench = sparks.union(puff_reach(PK::SOOT, &puff, CLENCH_PUFF.2));
    // the splash: drops thrown from each arm's place, flying until they land (a fall from at most the arm's y - 1),
    // and the light over it
    let xs = [LAY.iter().map(|a| a[0]).fold(f64::INFINITY, f64::min) - STRAY - SPLASH_X, LAY.iter().map(|a| a[0]).fold(f64::NEG_INFINITY, f64::max) + STRAY + SPLASH_X];
    let (up, down) = (SPLASH_VY.1, LAY.iter().map(|a| a[1]).fold(f64::NEG_INFINITY, f64::max) - 1.0);
    let (gd, fall) = (GRAVITY * DROP_G, (up + (up * up + 2.0 * GRAVITY * DROP_G * down.max(0.0)).sqrt()) / (GRAVITY * DROP_G));
    let drops = Extent::new(
        -(xs[0] + fly_span(-SPLASH_VX, 0.0, DROP_DRAG, fall)[0]),
        -(LAY.iter().map(|a| a[1]).fold(f64::INFINITY, f64::min) - 1.0 + sim_span(-up, gd, 0.0, fall)[0]),
        xs[1] + fly_span(SPLASH_VX, 0.0, DROP_DRAG, fall)[1],
        down.max(0.0),
    )
    .grow(2.0);
    // breath off the pool: soot, motes and vapour from anywhere across the pool
    let mist = Fly::over([-MIST_X * pool, MIST_X * pool], [-MIST_Y.1, -MIST_Y.0], [-MIST_VX, MIST_VX], [-MIST_VY.1, -MIST_VY.0], MIST_LIFE.1);
    let motes = Fly::over([-MIST_X * pool, MIST_X * pool], [-MOTE_Y; 2], [-MIST_VX, MIST_VX], [-MOTE_VY.1, -MOTE_VY.0], MOTE_LIFE.1);
    let vapour_f = Fly::over([-VAPOUR_X * pool, VAPOUR_X * pool], [-VAPOUR_Y.1, -VAPOUR_Y.0], [-VAPOUR_VX, VAPOUR_VX], [-VAPOUR_VY.1, -VAPOUR_VY.0], VAPOUR_LIFE.1);
    let breath = puff_reach(PK::SOOT, &mist, MIST_SIZE.1).union(bounds::mote(&motes, MOTE_SIZE.1)).union(vapour(&vapour_f, VAPOUR_SIZE.1, g));
    let motes_lit = halo_reach(bounds::mote(&motes, MOTE_SIZE.1), MOTE_PX * o.num("motes"), g);
    let lit_by = halo_reach(hands, HAND_PX, ag)
        .union(halo_reach(sparks, SPARK_PX * o.num("clench"), sg))
        .union(halo_reach(snap, SNAP_PX, sg))
        .union(halo_reach(drops, DROP_PX * o.num("splash"), sg))
        .union(motes_lit);
    floor.union(glows).union(arms).union(snap).union(clench).union(drops).union(breath).union(lit_by)
}

struct Splat {
    x: f64,
    t0: f64,
}

struct GraspingHands {
    c: Vec<u32>,
    dim: Vec<u32>,
    r: Rng,
    ps: Particles,
    puffs: Puffs,
    drops: Drops,
    ripples: Vec<Ripple>,
    splats: Vec<Splat>,
    arms: Vec<Arm>,
    t: f64,
    acc: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let dim = vec![c[0], c[0], c[1], c[1], c[3], c[4], c[5], c[6]];
    let r = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[7], c[6], c[5], c[4]]), haze: Some(c[4]), ..Default::default() });
    let puffs = Puffs::new(PuffsOpts {
        rng: r.clone(),
        flame: vec![c[7], c[6], c[5], c[4], c[3], c[2], c[1], c[1], c[0]],
        soot: vec![mix(c[3], c[2], 0.55), mix(c[2], c[1], 0.5)],
        cap: mix(c[4], c[2], 0.5),
        rim: vec![c[6], c[5], c[4]],
        floor: Some(Box::new(|_| 0.0)),
    });
    let drops = Drops::new(None, DROP_G);
    // four arms: two at the back, taller and dimmer, two in front; elbows bending toward the middle
    let (len_k, width_k, bend_k) = (o.num("length"), o.num("width"), o.num("bend"));
    let arms = LAY
        .iter()
        .enumerate()
        .map(|(i, &[x, y, toward])| Arm {
            x: x + r.range(-STRAY, STRAY),
            y,
            back: y < 0.0,
            l: (if y < 0.0 { r.range(LEN[0].0, LEN[0].1) } else { r.range(LEN[1].0, LEN[1].1) }) * len_k,
            w: (if y < 0.0 { r.range(WIDTH[0].0, WIDTH[0].1) } else { r.range(WIDTH[1].0, WIDTH[1].1) }) * width_k,
            lean: -toward * r.range(LEAN.0, LEAN.1),
            bend: toward * r.range(BEND.0, BEND.1) * bend_k,
            curve: toward * r.range(CURVE.0, CURVE.1),
            curl: toward,
            t0: RISES.0 + ORDER_UP[i] * RISES.1 + r.range(0.0, RISES.2),
            td: DRAGS.0 + ORDER_DOWN[i] * DRAGS.1 + r.range(0.0, DRAGS.2),
            ph: r.range(0.0, TAU),
            up: false,
            shut: false,
            down: false,
            snap: None,
        })
        .collect();
    Box::new(GraspingHands { c, dim, r, ps, puffs, drops, ripples: Vec::new(), splats: Vec::new(), arms, t: 0.0, acc: 0.0 })
}

impl GraspingHands {
    fn splash(&mut self, x: f64, y: f64, n: usize, k: f64) {
        let r = &self.r;
        for _ in 0..n {
            let dx = x + r.range(-SPLASH_X, SPLASH_X);
            let vx = r.range(-SPLASH_VX, SPLASH_VX) * k;
            let vy = -r.range(SPLASH_VY.0, SPLASH_VY.1) * k;
            let s = if r.chance(0.4) { 2.0 } else { 1.0 };
            self.drops.add(dx, y - 1.0, vx, vy, s);
        }
        self.ripples.push(Ripple { x, t0: self.t, life: 0.7, w: 1.0 });
    }
}

impl Sim for GraspingHands {
    fn update(&mut self, dt: f64, o: &Opts) {
        self.t += dt;
        let t = self.t;
        let r = self.r.clone();
        let (pool, mist, motes, n_up) = (o.num("pool"), o.num("mist"), o.num("motes"), o.num("splash") as usize);
        for i in 0..self.arms.len() {
            if !self.arms[i].up && t >= self.arms[i].t0 {
                self.arms[i].up = true;
                let (x, y) = (self.arms[i].x, self.arms[i].y);
                self.splash(x, y, n_up, 1.0);
            }
            if !self.arms[i].shut && t >= self.arms[i].t0 + CLENCH_AT {
                // the clench: a snap of light at the fist, a puff of dark breath, a few sparks
                self.arms[i].shut = true;
                if let Some(pts) = arm(&self.arms[i], t) {
                    let q = pts[pts.len() - 1];
                    let (sx, sy) = (q.x + js::cos(q.th) * FIST_OUT, q.y + js::sin(q.th) * FIST_OUT);
                    self.arms[i].snap = Some((sx, sy, t));
                    for _ in 0..o.num("clench") as usize {
                        let a = r.range(0.0, TAU);
                        let sp = r.range(CLENCH_V.0, CLENCH_V.1);
                        let life = r.range(CLENCH_LIFE.0, CLENCH_LIFE.1);
                        self.ps.spawn(P::SPARK, sx, sy, js::cos(a) * sp, js::sin(a) * sp - CLENCH_LIFT, life, WHITE, 1.0, 0.0, 0);
                    }
                    self.puffs.spawn(PK::SOOT, sx, sy, 0.0, CLENCH_PUFF.0, CLENCH_PUFF.1, CLENCH_PUFF.2, 0.0, false);
                }
            }
            if !self.arms[i].down && t >= self.arms[i].td + 0.28 {
                self.arms[i].down = true;
                let (x, y) = (self.arms[i].x, self.arms[i].y);
                self.splash(x, y, n_up * 2 / 3, 0.7);
            }
        }
        let rr = rx(t, pool);
        if rr > 8.0 && t < SHUT - 0.4 {
            self.acc += dt * 8.0 * mist;
            while self.acc > 1.0 {
                let x = r.range(-MIST_X, MIST_X) * rr;
                let y = -r.range(MIST_Y.0, MIST_Y.1);
                let vx = r.range(-MIST_VX, MIST_VX);
                let vy = -r.range(MIST_VY.0, MIST_VY.1);
                let life = r.range(MIST_LIFE.0, MIST_LIFE.1);
                let size = r.range(MIST_SIZE.0, MIST_SIZE.1);
                self.puffs.spawn(PK::SOOT, x, y, vx, vy, life, size, 0.0, false);
                self.acc -= 1.0;
            }
            if r.chance(dt * 12.0 * motes) {
                let x = r.range(-MIST_X, MIST_X) * rr;
                let vx = r.range(-MIST_VX, MIST_VX);
                let vy = -r.range(MOTE_VY.0, MOTE_VY.1);
                let life = r.range(MOTE_LIFE.0, MOTE_LIFE.1);
                let col = r.pick(&[self.c[7], self.c[6], self.c[5]]);
                let size = r.range(MOTE_SIZE.0, MOTE_SIZE.1);
                self.ps.spawn(P::MOTE, x, -MOTE_Y, vx, vy, life, col, size, 0.0, 0);
            }
            if r.chance(dt * 6.0 * mist) {
                let x = r.range(-VAPOUR_X, VAPOUR_X) * rr;
                let y = -r.range(VAPOUR_Y.0, VAPOUR_Y.1);
                let vx = r.range(-VAPOUR_VX, VAPOUR_VX);
                let vy = -r.range(VAPOUR_VY.0, VAPOUR_VY.1);
                let life = r.range(VAPOUR_LIFE.0, VAPOUR_LIFE.1);
                let col = if r.chance(0.5) { self.c[3] } else { self.c[4] };
                let size = r.range(VAPOUR_SIZE.0, VAPOUR_SIZE.1);
                self.ps.spawn(P::VAPOUR, x, y, vx, vy, life, col, size, 0.0, 0);
            }
            if r.chance(dt * 3.0) {
                self.ripples.push(Ripple { x: r.range(-0.7, 0.7) * rr, t0: t, life: 0.6, w: 0.5 });
            }
        }
        self.ripples.retain(|q| !(t - q.t0 > q.life));
        self.splats.retain(|q| !(t - q.t0 > 0.6));
        let (ripples, splats) = (&mut self.ripples, &mut self.splats);
        self.drops.update(dt, |x, _y, _v, _s| {
            if x.abs() < rx(t, pool) * 0.95 {
                ripples.push(Ripple { x, t0: t, life: 0.5, w: 0.6 });
            } else {
                splats.push(Splat { x, t0: t });
            }
        });
        self.puffs.update(dt);
        self.ps.update(dt);
        // the sparks are the splash's, the motes and the haze the pool's
        self.ps.glow[P::SPARK as usize] = o.num("splash_glow");
        self.ps.glow[P::MOTE as usize] = o.num("pool_glow");
        self.ps.glow[P::VAPOUR as usize] = o.num("pool_glow");
    }

    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let (c, t) = (&self.c, self.t);
        let pool = o.num("pool");
        let r = rx(t, pool);
        let k = r / pool;
        let g = o.num("pool_glow");
        floor_pool(p, c, r, t, &self.ripples);
        if k > 0.0 {
            let [a, b, d] = POOL_GLOWS;
            p.glow(0.0, a.0, a.1 * r + a.2, c[4], a.3 * k * g);
            p.glow(0.0, b.0, b.1 * r + b.2, c[4], b.3 * k * g);
            p.glow(0.0, d.0, d.1 * r + d.2, c[5], d.3 * k * g);
        }
        p.on(Layer::Front);
        self.puffs.draw(p, PK::SOOT, Some(PuffLight { x: 0.0, y: 6.0, k, reach: 70.0 }));
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Back)));
        p.on(Layer::Back);
        // the hands throw light, the arms none; one scope for all of them makes the light once
        let arms: Vec<(&Arm, Vec<Pt>)> = self.arms.iter().filter(|a| a.back).filter_map(|a| arm(a, t).map(|pts| (a, pts))).collect();
        p.glowing(o.num("arms_glow"), |p| {
            for (a, pts) in &arms {
                p.glowing(0.0, |p| draw_arm(p, a, pts, &self.dim));
                draw_hand(p, a, pts, &self.dim, t);
            }
        });
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let (c, t) = (&self.c, self.t);
        let arms: Vec<(&Arm, Vec<Pt>)> = self.arms.iter().filter(|a| !a.back).filter_map(|a| arm(a, t).map(|pts| (a, pts))).collect();
        p.glowing(o.num("arms_glow"), |p| {
            for (a, pts) in &arms {
                p.glowing(0.0, |p| draw_arm(p, a, pts, c));
                draw_hand(p, a, pts, c, t);
            }
        });
        for a in &self.arms {
            if let Some((sx, sy, t0)) = a.snap {
                if t - t0 < 0.22 {
                    let u = (t - t0) / 0.22;
                    p.glowing(o.num("splash_glow"), |p| ring_fast(p, sx, sy, SNAP_RING.0 + SNAP_RING.1 * ease::out_cubic(u), 1.0, if u < 0.4 { c[6] } else if u < 0.7 { c[5] } else { c[3] }, 1.0));
                }
            }
        }
        p.glowing(o.num("splash_glow"), |p| self.drops.draw(p, c[1], c[5]));
        for s in &self.splats {
            let a = 1.0 - (t - s.t0) / 0.6;
            p.dot(s.x, -0.5, c[1], a * 1.5);
            p.dot(s.x + 1.0, -0.5, c[2], a);
            p.dot(s.x, -1.5, c[5], a);
        }
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Front)));
    }
}
