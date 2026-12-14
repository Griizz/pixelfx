use super::lib_::{cull, fade_edges, fan, lobe, outline, pool, slices, Pen, Roll, SPARK_R};
use pixelfx::core::bounds::{self, box_reach, drift, glow_reach, halo_reach, reach, sweep, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 5.0;
const SIZE: [f64; 2] = [260.0, 176.0];
const ORIGIN: [f64; 2] = [130.0, 156.0];

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Smoke bomb",
        desc: "A round canister clinks down, fuse sparking, and pops: thick grey-violet smoke gushes out, rolls along the floor, billows into a cloud that hides all, then thins to wisps.",
        tags: &["smoke", "smoke-bomb", "ninja", "vanish", "escape", "ground", "one-shot"],
        canvas: reach!(extent),
        duration: D,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#0e0b14", "#1e1828", "#30283e", "#463c58", "#62567a", "#867a9e", "#aea4c4"],
            "canister": ["#16121e", "#2a2434", "#443c52", "#686078", "#9c94ac"],
            "sparks": ["#fff3a6", "#ffe26b", "#ff8a2a", "#f2561d"],
            "puffs": 52,
            "billow": 1,
            "breeze": 6,
            "wisps": 1,
            "popSparks": 30,
            "grit": 26,
            "pop_glow": 1,
            "seed": 3
        }"##,
        controls: &[
            Control { key: "puffs", label: "Smoke puffs", group: "Smoke", help: "Lobes of smoke gushing out of the canister.", kind: ControlKind::Count { min: 12, max: 100 } },
            Control { key: "billow", label: "Billow size", group: "Smoke", help: "How big each smoke lobe swells.", kind: ControlKind::Num { min: 0.5, max: 1.25, step: 0.05 } },
            Control { key: "breeze", label: "Breeze", group: "Smoke", help: "Sideways wind that takes the cloud late on.", kind: ControlKind::Num { min: -20.0, max: 20.0, step: 1.0 } },
            Control { key: "wisps", label: "Wisp density", group: "Smoke", help: "Wisps shed as the cloud thins.", kind: ControlKind::Num { min: 0.0, max: 4.0, step: 0.1 } },
            Control { key: "popSparks", label: "Pop sparks", group: "Pop", help: "Sparks thrown out when the canister pops.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "grit", label: "Pop grit", group: "Pop", help: "Specks of grit thrown up by the pop.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control::glow("pop_glow", "Pop"),
            Control { key: "palette", label: "Smoke palette", group: "Colour", help: "Smoke colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "canister", label: "Canister palette", group: "Colour", help: "Colours of the canister, dark to bright.", kind: ControlKind::Palette },
            Control { key: "sparks", label: "Spark colours", group: "Colour", help: "Colours of the fuse and pop sparks.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const POP: f64 = 0.95;
const R0: f64 = 4.0;
const OY: f64 = ORIGIN[1];
const X0: f64 = -ORIGIN[0] + 3.0;
const X1: f64 = SIZE[0] - ORIGIN[0] - 3.0;
const Y0: f64 = -ORIGIN[1] + 3.0;
const Y1: f64 = SIZE[1] - ORIGIN[1] - 3.0;

// what reaches, as drawn and rolled: the canister's flight (followed in `extent`: it is thrown, bounces, pops and
// is jolted), its fuse and the sparks and dust it sheds, the pop (flash, flare, pool, lights, sparks, grit), the
// lobes of smoke (each kind slides out, billows and rises, a breeze takes them late; seen until they have thinned
// out) and the wisps they shed
const THROW: Can = Can { x: -70.0, y: -60.0, vx: 125.0, vy: -80.0, va: 7.0, a: 0.0, rest: false };
const JOLT: [f64; 3] = [-95.0, 25.0, 9.0];
const CAN_PAD: f64 = 2.5;
const CLINK_SP_VX: [f64; 2] = [-70.0, 70.0];
const CLINK_SP_VY: [f64; 2] = [40.0, 110.0];
const CLINK_SP_LIFE: [f64; 2] = [0.06, 0.14];
const CLINK_DUST_AT: f64 = 2.0;
const CLINK_DUST_VX: [f64; 2] = [10.0, 40.0];
const CLINK_DUST_VY: [f64; 2] = [4.0, 14.0];
const CLINK_DUST_LIFE: [f64; 2] = [0.3, 0.55];
const CLINK_DUST_SIZE: [f64; 2] = [1.4, 2.4];
const FUSE_SP_VX: [f64; 2] = [-50.0, 50.0];
const FUSE_SP_VY: [f64; 2] = [30.0, 100.0];
const FUSE_SP_LIFE: [f64; 2] = [0.08, 0.18];
const FUSE_VAP_VX: [f64; 2] = [-4.0, 4.0];
const FUSE_VAP_VY: [f64; 2] = [10.0, 18.0];
const FUSE_VAP_LIFE: [f64; 2] = [0.5, 0.8];
const FUSE_VAP_SIZE: [f64; 2] = [1.0, 1.8];
const SPENT_VX: [f64; 2] = [-3.0, 3.0];
const SPENT_VY: [f64; 2] = [8.0, 16.0];
const SPENT_LIFE: [f64; 2] = [0.6, 0.9];
const SPENT_SIZE: [f64; 2] = [1.5, 2.5];
const POP_Y: f64 = -5.0;
const POP_LIGHT: [f64; 3] = [-9.0, 64.0, 0.75];
const POP_SPARK_A: [f64; 2] = [-PI - 0.35, 0.35];
const POP_SPARK_SP: [f64; 2] = [120.0, 300.0];
const POP_SPARK_LIFT: f64 = -40.0;
const POP_SPARK_LIFE: [f64; 2] = [0.15, 0.4];
const POP_GRIT_FAN: f64 = 0.9;
const POP_GRIT_SP: [f64; 2] = [80.0, 220.0];
const POP_GRIT_SLOW: f64 = 0.35;
const POP_GRIT_AT: f64 = 4.0;
const POP_GRIT_LIFE: [f64; 2] = [0.9, 1.6];
const FLASH_R: f64 = 6.5;
const FLARE_L: f64 = 22.0;
const POOL: [f64; 2] = [50.0, 8.0];
const LOBE_AT: f64 = 2.0;
const LOBE_FLAT: f64 = 0.25;
const LOBE_TALL: f64 = 0.6;
const LOBE_SP: [[f64; 2]; 4] = [[70.0, 170.0], [0.0, 25.0], [45.0, 95.0], [20.0, 60.0]];
const LOBE_R1: [[f64; 2]; 4] = [[12.0, 17.0], [16.0, 22.0], [13.0, 18.0], [14.0, 19.0]];
const LOBE_R0: [f64; 2] = [5.0, 8.0];
const LOBE_DRAG: [f64; 2] = [2.4, 1.6];
const LIFT: [[f64; 2]; 4] = [[0.0, 14.0], [3.0, 9.0], [6.0, 12.0], [0.0, 10.0]];
const LIFT_WIN: [[f64; 2]; 4] = [[0.7, 1.6], [0.8, 1.8], [0.3, 1.4], [0.8, 1.6]];
const LOBE_F: [f64; 2] = [-0.45, 0.4];
const THIN: [f64; 3] = [2.5, 3.9, 0.6];
const WOBBLE: f64 = 0.05;
const SWELL: f64 = 0.35;
const LOBE_Y: [f64; 3] = [0.92, 2.5, 1.92];
const ALPHA: [f64; 3] = [0.97, 1.4, 0.01];
const FADE_TOP: [f64; 2] = [34.0, 6.0];
const WIND_WIN: [f64; 2] = [1.8, 3.2];
const WISP_VX: [f64; 2] = [-6.0, 10.0];
const WISP_VY: [f64; 2] = [8.0, 20.0];
const WISP_LIFE: [f64; 2] = [1.0, 1.6];
const WISP_SIZE: [f64; 2] = [0.3, 0.45];
const WISP_DROP: f64 = 1.4;
const WISP_K: [f64; 2] = [0.12, 0.85];

#[derive(Clone, Copy)]
struct Can {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    va: f64,
    a: f64,
    rest: bool,
}

// the canister's flight: it arcs down, bounces with a clink, rolls and stops. hit(x, speed) on each bounce
fn step(c: &mut Can, dt: f64, hit: Option<&mut dyn FnMut(f64, f64)>) {
    if c.rest {
        return;
    }
    c.vy += 900.0 * dt;
    c.x += c.vx * dt;
    c.y += c.vy * dt;
    if c.y >= -R0 && c.vy > 0.0 {
        c.y = -R0;
        if c.vy > 80.0 {
            if let Some(h) = hit {
                h(c.x, c.vy);
            }
            c.vy = -c.vy * 0.38;
            c.vx *= 0.78;
        } else {
            c.vy = 0.0;
        }
    }
    if c.vy == 0.0 && c.y >= -R0 - 0.01 {
        c.vx -= c.vx * 3.0 * dt;
        if c.vx.abs() < 2.0 {
            c.vx = 0.0;
            c.rest = true;
        }
    }
    c.a += (if c.vy == 0.0 { c.vx / R0 } else { c.va }) * dt;
}

// where the canister starts, thrown in from the left so that it comes to rest on the anchor: its path is run once to see
// where it stops
fn can_start() -> Can {
    let mut sim = THROW;
    let mut i = 0;
    while i < 2400 && !sim.rest {
        step(&mut sim, 1.0 / 240.0, None);
        i += 1;
    }
    Can { x: THROW.x - sim.x, ..THROW }
}

// where the canister goes, the steps a sim can take: its x and y over the whole flight, and its x from the pop on
fn can_span() -> ([f64; 2], [f64; 2], [f64; 2]) {
    let span = |r: &mut [f64; 2], v: f64| *r = [js::min(r[0], v), js::max(r[1], v)];
    let (mut xs, mut ys, mut pop) = ([f64::MAX, f64::MIN], [f64::MAX, f64::MIN], [f64::MAX, f64::MIN]);
    for dt in [SIM_STEP, 1.0 / 60.0, 1.0 / 30.0] {
        let (mut c, mut t) = (can_start(), 0.0);
        loop {
            t += dt;
            step(&mut c, dt, None);
            span(&mut xs, c.x);
            span(&mut ys, c.y);
            if t >= POP {
                break;
            }
        }
        span(&mut pop, c.x);
        for side in [-1.0, 1.0] {
            let mut j = Can { vy: JOLT[0], vx: JOLT[1] * side, va: JOLT[2] * side, rest: false, ..c };
            let mut t = t;
            while t < D {
                t += dt;
                step(&mut j, dt, None);
                span(&mut xs, j.x);
                span(&mut ys, j.y);
                span(&mut pop, j.x);
            }
        }
    }
    ([xs[0] - 2.0, xs[1] + 2.0], [ys[0] - 2.0, ys[1] + 2.0], [pop[0] - 2.0, pop[1] + 2.0])
}

// the highest a lobe can show: its top pixel is above its centre by its radius, and a lobe fades out towards the top of
// the canvas until it is no longer seen (as a reach from the floor, up)
fn top_seen() -> f64 {
    let mut v = -OY + FADE_TOP[1];
    while ALPHA[0] * (1.0 - smooth(-OY + FADE_TOP[0], -OY + FADE_TOP[1], v)) <= ALPHA[2] {
        v += 0.01;
    }
    -v + 1.0
}

fn extent(o: &Opts) -> Extent {
    let pen = Pen::fade(X0, Y0, X1, Y1);
    let on = |k: &str| o.num(k) > 0.0;
    let (billow, breeze) = (o.num("billow"), o.num("breeze").abs());
    let pg = o.num("pop_glow");
    let (xs, ys, pop) = can_span();
    // the canister, its fuse and its glow, and what it spits, drops and smokes
    let can = CAN_PAD + R0 + 0.5;
    let mut e = sweep(box_reach(-can, -can, can, can), xs, ys).union(sweep(halo_reach(reach(0.0, 0.0, R0 + CAN_PAD), 2.0, pg), xs, ys));
    let tip = ([xs[0] - R0 - CAN_PAD, xs[1] + R0 + CAN_PAD], [ys[0] - R0 - CAN_PAD, ys[1] + R0 + CAN_PAD]);
    let spit = Fly::over(tip.0, tip.1, FUSE_SP_VX, [-FUSE_SP_VY[1], -FUSE_SP_VY[0]], FUSE_SP_LIFE[1]);
    let spit = pen.clip(bounds::spark(&spit, 0.0), SPARK_R);
    e = e.union(spit).union(halo_reach(spit, 3.0, pg));
    let thread = Fly::over(tip.0, [tip.1[0] - 1.0, tip.1[1] - 1.0], FUSE_VAP_VX, [-FUSE_VAP_VY[1], -FUSE_VAP_VY[0]], FUSE_VAP_LIFE[1]);
    e = e.union(pen.clip_soft(bounds::dust(&thread, FUSE_VAP_SIZE[1]), FUSE_VAP_SIZE[1], 1.5 * FUSE_VAP_SIZE[1] + 0.5));
    let smoulder = Fly::over(xs, [ys[0] - 3.0, ys[1] - 3.0], SPENT_VX, [-SPENT_VY[1], -SPENT_VY[0]], SPENT_LIFE[1]);
    e = e.union(pen.clip_soft(bounds::dust(&smoulder, SPENT_SIZE[1]), SPENT_SIZE[1], 1.5 * SPENT_SIZE[1] + 0.5));
    let clink = Fly::over(xs, [-1.0; 2], CLINK_SP_VX, [-CLINK_SP_VY[1], -CLINK_SP_VY[0]], CLINK_SP_LIFE[1]);
    let clink = pen.clip(bounds::spark(&clink, 0.0), SPARK_R);
    e = e.union(clink).union(halo_reach(clink, 3.0, pg));
    let kick = Fly::over([xs[0] - CLINK_DUST_AT, xs[1] + CLINK_DUST_AT], [-0.5; 2], [-CLINK_DUST_VX[1], CLINK_DUST_VX[1]], [-CLINK_DUST_VY[1], -CLINK_DUST_VY[0]], CLINK_DUST_LIFE[1]);
    e = e.union(pen.clip_soft(bounds::dust(&kick, CLINK_DUST_SIZE[1]), CLINK_DUST_SIZE[1], 1.5 * CLINK_DUST_SIZE[1] + 0.5));
    // the pop where the canister was
    let flash = reach(0.0, POP_Y, FLASH_R).union(reach(0.0, POP_Y, FLARE_L + 1.0));
    e = e.union(sweep(flash, pop, [0.0; 2])).union(sweep(halo_reach(flash, 300.0, pg), pop, [0.0; 2]));
    e = e.union(sweep(glow_reach(0.0, POP_LIGHT[0], POP_LIGHT[1], POP_LIGHT[2] * pg), pop, [0.0; 2]));
    e = e.union(sweep(box_reach(-POOL[0], 1.0 - POOL[1], POOL[0], 1.0 + POOL[1]), pop, [0.0; 2]));
    if on("popSparks") {
        let f = fan([0.0, POP_Y], POP_SPARK_A, [0.0; 2], POP_SPARK_SP, 1.0, POP_SPARK_LIFT, POP_SPARK_LIFE[1]).x(pop[0], pop[1]);
        let sparks = pen.clip(bounds::spark(&f, 0.0), SPARK_R);
        e = e.union(sparks).union(halo_reach(sparks, 3.0, pg));
    }
    if on("grit") {
        e = e.union(slices([0.0, 1.0], 6, |u| {
            let f = Fly::at(0.0, -1.0, POP_GRIT_LIFE[1]).x(pop[0] - POP_GRIT_AT * u[1], pop[1] + POP_GRIT_AT * u[1]).polar([-PI / 2.0 - POP_GRIT_FAN * u[1], -PI / 2.0 + POP_GRIT_FAN * u[1]], [POP_GRIT_SP[0] * (1.0 - POP_GRIT_SLOW * u[1]), POP_GRIT_SP[1] * (1.0 - POP_GRIT_SLOW * u[0])]);
            pen.keep(bounds::grit(&f, 0.0, 2.0).grow(-2.0), 5.5)
        }));
    }
    // the lobes: seen until they have thinned out (a lobe is faint, and drawn no larger, once it has thinned past `thick`)
    let thick = 1.0 - js::pow(ALPHA[2] / ALPHA[0], 1.0 / ALPHA[1]);
    let gone = THIN[1] + THIN[2] * LOBE_F[1];
    let life = gone - POP;
    let swell = (1.0 + WOBBLE) * (1.0 + SWELL * thick);
    let mut run = 0.0;
    for i in 0..1024 {
        run += smooth(WIND_WIN[0], WIND_WIN[1], gone * (i as f64 + 0.5) / 1024.0) * gone / 1024.0;
    }
    let wind = breeze * run;
    let top = top_seen();
    for k in 0..4 {
        let flat = k == 0 || k == 3;
        let sp = LOBE_SP[k];
        let (vx, vh) = if flat { ([-sp[1], sp[1]], [0.0, js::sin(LOBE_FLAT) * sp[1]]) } else { ([-js::sin(LOBE_TALL) * sp[1], js::sin(LOBE_TALL) * sp[1]], [js::cos(LOBE_TALL) * sp[0], sp[1]]) };
        let rmax = LOBE_R1[k][1] * billow * swell;
        let c = drift(&Fly::over([pop[0] - LOBE_AT, pop[1] + LOBE_AT], [1.0; 2], vx, vh, life), [0.0; 2], [0.0, LIFT[k][0] + LIFT[k][1]], LOBE_DRAG[0], LOBE_DRAG[1]);
        let drawn = Extent::new(c.l + wind + rmax + 1.0, js::min(c.b + LOBE_Y[2] * rmax + LOBE_Y[1] + 1.0, top), c.r + wind + rmax + 1.0, LOBE_Y[1] + (1.0 - LOBE_Y[0]) * rmax + 1.0);
        e = e.union(drawn);
        if on("wisps") {
            let rr = LOBE_R1[k][1] * billow * (1.0 + WOBBLE) * (1.0 + SWELL * WISP_K[1]);
            let f = Fly::over([-(c.l + wind) - rr * 0.5, c.r + wind + rr * 0.5], [-(c.b + rr * WISP_DROP), -rr * WISP_DROP], [WISP_VX[0] - breeze, WISP_VX[1] + breeze], [-WISP_VY[1], -WISP_VY[0]], WISP_LIFE[1]);
            let size = rr * WISP_SIZE[1];
            e = e.union(pen.clip_soft(bounds::dust(&f, size), size, 1.5 * size + 0.5));
        }
    }
    e
}

struct Lobe {
    kind: usize,
    t0: f64,
    vx: f64,
    vh: f64,
    d: f64,
    r0: f64,
    r1: f64,
    f: f64,
    wob: f64,
    on: bool,
    x: f64,
    h: f64,
    age: f64,
}

struct SmokeBomb {
    c: Vec<u32>,
    k: Vec<u32>,
    sm: Vec<u32>,
    sparks: Vec<u32>,
    grit: [u32; 3],
    r: Rng,
    ps: Particles,
    pop_glow: f64,
    can: Can,
    lobes: Vec<Lobe>,
    t: f64,
    popped: bool,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let k = fit(&o.ramp("canister"), 5);
    let r = Rng::new(o.num("seed"));
    let sm = vec![c[5], c[4], c[3], c[2], c[1]];
    let sparks = o.ramp("sparks");
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(sparks.clone()), ..Default::default() });
    ps.glow[P::SPARK as usize] = o.num("pop_glow");
    let can = can_start();
    // the smoke, gushing out front-loaded: rollers that slide out low along the floor, a fat core that stays over the
    // canister, a plume driven up, and a low trickle that keeps the base filled; they rise as they billow
    let n = o.num("puffs") as usize;
    let billow = o.num("billow");
    let lobes = (0..n)
        .map(|i| {
            let kind = [0, 0, 1, 1, 2, 3][i % 6];
            let side = r.sign();
            let ang = if kind == 0 || kind == 3 {
                if side > 0.0 { -r.range(0.0, LOBE_FLAT) } else { PI + r.range(0.0, LOBE_FLAT) }
            } else {
                -PI / 2.0 + r.range(-LOBE_TALL, LOBE_TALL)
            };
            let sp = [r.roll(LOBE_SP[0]), r.roll(LOBE_SP[1]), r.roll(LOBE_SP[2]), r.roll(LOBE_SP[3])][kind];
            let r1 = [r.roll(LOBE_R1[0]), r.roll(LOBE_R1[1]), r.roll(LOBE_R1[2]), r.roll(LOBE_R1[3])][kind] * billow;
            let t0 = if kind == 3 { POP + r.range(0.45, 1.5) } else { POP + 0.6 * js::pow(i as f64 / (n as f64 - 1.0), 1.6) + r.range(0.0, 0.03) };
            let d = r.range(-1.0, 1.0);
            let r0 = r.roll(LOBE_R0);
            let f = r.roll(LOBE_F);
            let wob = r.range(0.0, TAU);
            Lobe { kind, t0, vx: js::cos(ang) * sp, vh: -js::sin(ang) * sp, d, r0, r1, f, wob, on: false, x: 0.0, h: 0.0, age: 0.0 }
        })
        .collect();
    Box::new(SmokeBomb { c, k, sm, sparks, grit: [hex("#5a4f6b"), hex("#3e3650"), hex("#776c88")], r, ps, pop_glow: o.num("pop_glow"), can, lobes, t: 0.0, popped: false })
}

fn thin(b: &Lobe, t: f64) -> f64 {
    smooth(THIN[0] + b.f, THIN[1] + b.f * THIN[2], t)
}
fn radius(b: &Lobe, t: f64) -> f64 {
    (b.r0 + (b.r1 - b.r0) * (1.0 - js::exp(-b.age / 0.28))) * (1.0 + WOBBLE * js::sin(t * 3.0 + b.wob)) * (1.0 + SWELL * thin(b, t))
}

impl SmokeBomb {
    fn fuse_tip(&self) -> [f64; 2] {
        let c = &self.can;
        [c.x + js::sin(c.a) * (R0 + 2.5), c.y - js::cos(c.a) * (R0 + 2.5)]
    }
    // far lobes behind, near ones in front; each a cel-shaded ball: a lit crescent on top, a mid tone, a dark underside.
    // The cloud is lit from above, so lobes low in it sit in its shadow a step darker; anything nearing the top of the
    // canvas thins out
    fn clouds(&self, p: &mut Painter, back: bool) {
        let t = self.t;
        let on: Vec<&Lobe> = self.lobes.iter().filter(|b| b.on).collect();
        if on.is_empty() {
            return;
        }
        let mut top: f64 = 0.0;
        for b in &on {
            top = js::min(top, -(b.h + radius(b, t) * LOBE_Y[2]));
        }
        let mut list: Vec<&Lobe> = on.into_iter().filter(|b| (b.d < -0.35) == back).collect();
        list.sort_by(|a, b| (a.d - b.d).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
        for b in list {
            let r = radius(b, t);
            let y = -(b.h + r * LOBE_Y[0]) + b.d * LOBE_Y[1];
            let k = thin(b, t);
            let a = js::min(1.0, b.age / 0.05) * js::pow(1.0 - k, ALPHA[1]) * ALPHA[0] * (1.0 - smooth(-OY + FADE_TOP[0], -OY + FADE_TOP[1], y - r));
            if a <= 0.01 {
                continue;
            }
            let shade = if (y - top) / js::max(20.0, -top) > 0.55 { 1.0 } else { 0.0 };
            lobe(p, b.x, y, r, &self.sm, &self.sm, 0.0, 0.0, a, b.d, js::min(2.0, shade + if k > 0.6 { 1.0 } else { 0.0 }), 1.0);
        }
    }
}

impl Sim for SmokeBomb {
    fn update(&mut self, dt: f64, o: &Opts) {
        self.t += dt;
        let t = self.t;
        {
            let (r, grit) = (&self.r, self.grit);
            let ps = &mut self.ps;
            let mut hit = |x: f64, _sp: f64| {
                // a clink: a few bright specks and a puff of dust
                for _ in 0..3 {
                    let vx = r.roll(CLINK_SP_VX);
                    let vy = -r.roll(CLINK_SP_VY);
                    let life = r.roll(CLINK_SP_LIFE);
                    ps.spawn(P::SPARK, x, -1.0, vx, vy, life, WHITE, 1.0, 0.0, 0);
                }
                for _ in 0..3 {
                    let xx = x + r.range(-CLINK_DUST_AT, CLINK_DUST_AT);
                    let vx = r.sign() * r.roll(CLINK_DUST_VX);
                    let vy = -r.roll(CLINK_DUST_VY);
                    let life = r.roll(CLINK_DUST_LIFE);
                    let sz = r.roll(CLINK_DUST_SIZE);
                    ps.spawn(P::DUST, xx, -0.5, vx, vy, life, grit[2], sz, 0.0, 0);
                }
            };
            step(&mut self.can, dt, Some(&mut hit));
        }
        let (r, c) = (&self.r, &self.c);
        if t < POP {
            // the fuse: sparks spitting off its tip, quicker as it burns down, and a thread of smoke
            let [fx, fy] = self.fuse_tip();
            let hurry = smooth(POP - 0.4, POP, t);
            if r.chance((26.0 + 50.0 * hurry) * dt) {
                let vx = r.roll(FUSE_SP_VX);
                let vy = -r.roll(FUSE_SP_VY);
                let life = r.roll(FUSE_SP_LIFE);
                self.ps.spawn(P::SPARK, fx, fy, vx, vy, life, WHITE, 1.0, 0.0, 0);
            }
            if r.chance(8.0 * dt) {
                let vx = r.roll(FUSE_VAP_VX);
                let vy = -r.roll(FUSE_VAP_VY);
                let life = r.roll(FUSE_VAP_LIFE);
                let sz = r.roll(FUSE_VAP_SIZE);
                self.ps.spawn(P::VAPOUR, fx, fy - 1.0, vx, vy, life, c[5], sz, 0.0, 0);
            }
        } else if !self.popped {
            self.popped = true;
            let cx = self.can.x;
            // the pop: a flash, a soft light that dies fast, sparks and grit, the canister jolted
            for _ in 0..o.num("popSparks") as i64 {
                let a = r.roll(POP_SPARK_A);
                let sp = r.roll(POP_SPARK_SP);
                let life = r.roll(POP_SPARK_LIFE);
                self.ps.spawn(P::SPARK, cx, POP_Y, js::cos(a) * sp, js::sin(a) * sp + POP_SPARK_LIFT, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..o.num("grit") as i64 {
                let u = r.range(-1.0, 1.0);
                let a = -PI / 2.0 + u * POP_GRIT_FAN;
                let sp = r.roll(POP_GRIT_SP) * (1.0 - POP_GRIT_SLOW * u.abs());
                let life = r.roll(POP_GRIT_LIFE);
                let col = r.pick(&self.grit);
                let sz = if r.chance(0.35) { 2.0 } else { 1.0 };
                self.ps.spawn(P::GRIT, cx + u * POP_GRIT_AT, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, col, sz, 0.0, 0);
            }
            self.can.vy = JOLT[0];
            self.can.vx = r.range(-JOLT[1], JOLT[1]);
            self.can.va = r.sign() * JOLT[2];
            self.can.rest = false;
        }
        // the cloud: lobes slide out low, slow, then rise as they billow; a breeze takes them late on
        let wind = o.num("breeze") * smooth(1.8, 3.2, t);
        let cx = self.can.x;
        for b in self.lobes.iter_mut() {
            if !b.on {
                if t < b.t0 {
                    continue;
                }
                b.on = true;
                b.x = cx + r.range(-2.0, 2.0);
                b.h = 1.0;
            }
            b.age += dt;
            b.vx -= b.vx * LOBE_DRAG[0] * dt;
            // rollers hug the floor for a while; everything rises as it billows, gently
            let lift = LIFT[b.kind][0] + LIFT[b.kind][1] * smooth(LIFT_WIN[b.kind][0], LIFT_WIN[b.kind][1], b.age);
            b.vh += lift * dt;
            b.vh -= b.vh * LOBE_DRAG[1] * dt;
            b.x += (b.vx + wind) * dt;
            b.h = js::max(0.0, b.h + b.vh * dt);
            // thinning, it sheds wisps that drift off
            let k = thin(b, t);
            if k > 0.12 && k < 0.85 && r.chance(1.8 * o.num("wisps") * dt) {
                let rr = radius(b, t);
                let life = js::min(r.range(1.0, 1.6), D - 0.15 - t);
                if life > 0.3 {
                    let x = b.x + r.range(-rr, rr) * 0.5;
                    let vx = wind + r.roll(WISP_VX);
                    let vy = -r.roll(WISP_VY);
                    let sz = rr * r.roll(WISP_SIZE);
                    self.ps.spawn(P::VAPOUR, x, -(b.h + rr * WISP_DROP), vx, vy, life, c[4], sz, 0.0, 0);
                }
            }
        }
        // the spent canister keeps smoking a little
        if t > POP + 0.5 && t < 4.1 && r.chance(4.0 * dt) {
            let vx = r.roll(SPENT_VX);
            let vy = -r.roll(SPENT_VY);
            let life = r.roll(SPENT_LIFE);
            let sz = r.roll(SPENT_SIZE);
            self.ps.spawn(P::VAPOUR, self.can.x, self.can.y - 3.0, vx, vy, life, c[4], sz, 0.0, 0);
        }
        self.ps.update(dt);
        cull(&mut self.ps, X0, Y0, X1, Y1);
        fade_edges(&mut self.ps, X0, X1, 20.0, Y1);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Back)));
        p.on(Layer::Front);
        self.clouds(p, true);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        // the canister: live with its fuse burning, then spent; it fades as the last smoke clears
        let fade = 1.0 - smooth(4.3, 4.8, t);
        if fade > 0.0 {
            draw_canister(p, &self.k, &self.can, t < POP, fade);
        }
        if t < POP {
            let [fx, fy] = self.fuse_tip();
            p.glowing(self.pop_glow, |p| p.px(fx, fy, if js::sin(t * 50.0) > 0.0 { WHITE } else { self.sparks[1] }));
        }
        p.on(Layer::Front);
        self.clouds(p, false);
        p.on(Layer::Base);
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Front)));
        // the flash of the pop
        let u = t - POP;
        let cx = self.can.x;
        p.glowing(self.pop_glow, |p| {
            if (0.0..0.067).contains(&u) {
                p.circle(cx, POP_Y, FLASH_R, c[5], 1.0);
                p.circle(cx, POP_Y, 4.5, WHITE, 1.0);
            }
            if (0.0..0.16).contains(&u) {
                flare(p, cx, POP_Y, FLARE_L * (1.0 - u / 0.16), 1.0 - u / 0.16, &[c[3], c[4], c[5], c[6]]);
            }
        });
        // the floor lit by the pop: light with no drawn source
        if (0.0..0.35).contains(&u) {
            pool(p, cx, 1.0, POOL[0], POOL[1], c[6], 0.5 * (1.0 - u / 0.35) * self.pop_glow);
        }
    }
}

// a round canister turned by its roll: dark metal lit from the top left, a red band, an outline, and a fuse on top
// while it's live (spent, its cap is blown off)
fn draw_canister(p: &mut Painter, k: &[u32], c: &Can, live: bool, a: f64) {
    let ca = js::cos(c.a);
    let sa = js::sin(c.a);
    let ol = outline();
    let band = [hex("#3a1418"), hex("#7a2a24"), hex("#b84a34")];
    let (cx0, cy0) = (c.x, c.y);
    p.shade(cx0 - R0 - 2.0, cy0 - R0 - 2.0, cx0 + R0 + 2.0, cy0 + R0 + 2.0, |px, py, out| {
        let dx = px - cx0;
        let dy = py - cy0;
        let d = js::hypot(dx, dy);
        if d > R0 + 1.0 {
            return 0;
        }
        out.a = a;
        if d > R0 {
            return ol;
        }
        let v = -dx * sa + dy * ca;
        let lit = -(dx * 0.6 + dy * 0.8) / R0;
        if v.abs() < 0.9 {
            return band[if lit > 0.3 { 2 } else if lit > -0.4 { 1 } else { 0 }];
        }
        if d < R0 * 0.5 && lit > 0.45 {
            return k[4];
        }
        k[if lit > 0.5 {
            3
        } else if lit > 0.0 {
            2
        } else if lit > -0.5 {
            1
        } else {
            0
        }]
    });
    let cx = c.x + sa * R0;
    let cy = c.y - ca * R0;
    if live {
        p.line(cx, cy, cx + sa * 2.5, cy - ca * 2.5, hex("#8a6a48"), a);
    } else {
        p.dot(cx, cy, k[0], a);
    }
}
