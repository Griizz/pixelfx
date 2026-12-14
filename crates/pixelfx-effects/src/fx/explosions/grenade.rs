// The blast (fire puffs that cool into smoke, sparks, grit, scorch, rings) is adapted from Sprite Fusion's
// open-source explosion (https://www.spritefusion.com/pixel-art-vfx/explosion), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{cull, draw_ps, fade_edges, fan, fire_group, fire_ramp, heat_ramp, outline, pool, scorch, scorch_reach, slices, smoke_over, Pen, Roll, SPARK_R};
use pixelfx::core::bounds::{self, box_reach, ellipse_reach, halo_reach, reach, sweep, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 4.2;
const SIZE: [f64; 2] = [300.0, 200.0];
const ORIGIN: [f64; 2] = [160.0, 170.0];

// what reaches, as drawn and rolled: the lob (a fixed throw, followed in `extent`), the grenade and its fuse, what
// the fuse and the clink shed, the blast (shrapnel, sparks, fire, smoke, embers, shards, grit, dust), the flash,
// flare, ring, band, pool and scorch, and the light the fire, sparks and shrapnel throw
const LOB: Gren = Gren { x: -140.0, y: -70.0, vx: 168.0, vy: -150.0, a: 1.55, va: 9.0, rest: false, s: 0.0, ground: false, lie: 0.0, yaw: 0.0 };
const YAW: f64 = 8.0; // rad/s of the turn that points its long axis at us
const GRIP: f64 = 0.5; // how much of the rolling spin a bounce gives it
const TIP: [f64; 3] = [300.0, 20.0, 0.3]; // spring, damping, spin kept on landing, of the tip onto its side
const SETTLE: f64 = 20.0; // how fast it sinks onto what it rests on
const BODY: [f64; 3] = [5.1, 6.4, 0.6]; // the body's half width, half length and offset down its axis
const LOB_G: f64 = 900.0;
const CLINK_V: f64 = 90.0;
const BOUNCE: [f64; 2] = [0.36, 0.8];
const ROLL_DRAG: f64 = 2.4;
const STOP_V: f64 = 3.0;
const LOB_MARGIN: f64 = 2.0;
const SHADE: f64 = 13.0;
const FUSE_R: f64 = 10.4;
const SHAKE: f64 = 0.8;
// the pixels that can sit within one block of the halo's cells: the fuse's tip, the blast's, a spark's line, a streak
const TIP_PX: f64 = 2.0;
const BLAST_PX: f64 = 1000.0;
const SPARK_PX: f64 = 10.0;
const STREAK_PX: f64 = 8.0;
const FUSE_SP_VX: [f64; 2] = [-50.0, 50.0];
const FUSE_SP_VY: [f64; 2] = [30.0, 110.0];
const FUSE_SP_LIFE: [f64; 2] = [0.08, 0.2];
const FUSE_VAP_VX: [f64; 2] = [-4.0, 4.0];
const FUSE_VAP_VY: [f64; 2] = [10.0, 20.0];
const FUSE_VAP_LIFE: [f64; 2] = [0.5, 0.9];
const FUSE_VAP_SIZE: [f64; 2] = [1.2, 2.0];
const CLINK_DUST_X: [f64; 2] = [-2.0, 2.0];
const CLINK_DUST_VX: [f64; 2] = [10.0, 40.0];
const CLINK_DUST_VY: [f64; 2] = [4.0, 16.0];
const CLINK_DUST_LIFE: [f64; 2] = [0.3, 0.6];
const CLINK_DUST_SIZE: [f64; 2] = [1.5, 2.6];
const CLINK_SPARK_VX: [f64; 2] = [-60.0, 60.0];
const CLINK_SPARK_VY: [f64; 2] = [40.0, 120.0];
const CLINK_SPARK_LIFE: [f64; 2] = [0.08, 0.16];
const BLAST_Y: f64 = -5.0;
const SHRAP_A: [f64; 2] = [-PI + 0.04, -0.04];
const SHRAP_SP: [f64; 2] = [380.0, 640.0];
const SHRAP_LIFE: [f64; 2] = [0.12, 0.26];
const SHRAP_SIZE: [f64; 2] = [0.6, 0.9];
const SPARK_SP: [f64; 2] = [140.0, 360.0];
const SPARK_LIFT: f64 = -60.0;
const SPARK_LIFE: [f64; 2] = [0.2, 0.55];
const BALL_AT: [f64; 2] = [-2.0, 2.0];
const BALL_VX: [f64; 2] = [-15.0, 15.0];
const BALL_VY: [f64; 2] = [-30.0, -8.0];
const BALL_LIFE: [f64; 2] = [0.16, 0.26];
const BALL_SIZE: [f64; 2] = [6.0, 8.0];
const FIRE_A: [f64; 2] = [-PI - 0.2, 0.2];
const FIRE_D: [f64; 2] = [0.0, 6.0];
const FIRE_SP: [f64; 2] = [40.0, 150.0];
const FIRE_FLAT: f64 = 0.8;
const FIRE_LIFT: f64 = -30.0;
const FIRE_LIFE: [f64; 2] = [0.45, 0.9];
const FIRE_SIZE: [f64; 2] = [3.5, 7.0];
const SMOKE_A: [f64; 2] = [-PI, 0.0];
const SMOKE_D: [f64; 2] = [2.0, 10.0];
const SMOKE_VX: f64 = 25.0;
const SMOKE_VY: [f64; 2] = [20.0, 60.0];
const SMOKE_LIFE: [f64; 2] = [1.4, 2.1];
const SMOKE_SIZE: [f64; 2] = [6.0, 10.0];
const EMBER_SP: [f64; 2] = [30.0, 120.0];
const EMBER_LIFT: f64 = -50.0;
const EMBER_LIFE: [f64; 2] = [0.8, 1.8];
const SHARD_A: [f64; 2] = [-PI + 0.2, -0.2];
const SHARD_SP: [f64; 2] = [150.0, 330.0];
const SHARD_LIFE: [f64; 2] = [1.4, 2.1];
const SHARD_VA: [f64; 2] = [-24.0, 24.0];
const SHARD_S: [f64; 2] = [2.0, 3.5];
const SHARD_PHYS: [f64; 3] = [1.0, 0.5, 0.3];
const GRIT_FAN: f64 = 0.8;
const GRIT_SP: [f64; 2] = [100.0, 300.0];
const GRIT_SLOW: f64 = 0.4;
const GRIT_LIFE: [f64; 2] = [1.0, 1.8];
const GRIT_AT: f64 = 4.0;
const GRIT_Y: f64 = -1.0;
const DUST_X: [f64; 2] = [0.0, 6.0];
const DUST_Y: [f64; 2] = [1.0, 4.0];
const DUST_VX: [f64; 2] = [60.0, 180.0];
const DUST_VY: [f64; 2] = [2.0, 10.0];
const DUST_LIFE: [f64; 2] = [1.0, 1.7];
const DUST_SIZE: [f64; 2] = [5.0, 8.0];
const FLASH_Y: f64 = -6.0;
const FLASH_R: f64 = 11.0;
const FLARE_L: f64 = 40.0;
const RING: [f64; 2] = [8.0, 40.0];
const RING_W: f64 = 2.9;
const POOL: [f64; 2] = [70.0, 12.0];
const BAND: [f64; 2] = [70.0, 0.16];
const SCORCH: [f64; 2] = [22.0, 2.0];

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Grenade",
        desc: "A grenade is lobbed in, bounces, rolls to a stop with its fuse fizzing, shudders, then blows: a white flash, shrapnel streaks, sparks, a small fireball and a scorch.",
        tags: &["explosion", "grenade", "shrapnel", "fire", "smoke", "ground", "one-shot"],
        canvas: reach!(extent),
        duration: D,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#4a1712", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "body": ["#141a10", "#2c3a1e", "#4a5c30", "#6e8446", "#9ab06a"],
            "fire": 16,
            "sparks": 60,
            "embers": 30,
            "smoke": 9,
            "dust": 10,
            "shrapnel": 38,
            "shards": 12,
            "grit": 70,
            "blast_glow": 1,
            "sparks_glow": 1,
            "debris_glow": 1,
            "seed": 6
        }"##,
        controls: &[
            Control { key: "fire", label: "Fire puffs", group: "Blast", help: "Puffs in the small fireball.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control::glow("blast_glow", "Blast"),
            Control { key: "sparks", label: "Spark count", group: "Sparks", help: "Sparks thrown out by the blast.", kind: ControlKind::Count { min: 0, max: 150 } },
            Control { key: "embers", label: "Ember count", group: "Sparks", help: "Glowing embers that drift away.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control::glow("sparks_glow", "Sparks"),
            Control { key: "smoke", label: "Smoke puffs", group: "Smoke", help: "Puffs of smoke rising from the blast.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "dust", label: "Floor dust", group: "Smoke", help: "Dust rolling out along the floor.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "shrapnel", label: "Shrapnel streaks", group: "Debris", help: "Hot streaks flying straight and far.", kind: ControlKind::Count { min: 0, max: 100 } },
            Control { key: "shards", label: "Casing shards", group: "Debris", help: "Pieces of the grenade's casing.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "grit", label: "Grit", group: "Debris", help: "Specks of grit thrown up from the floor.", kind: ControlKind::Count { min: 0, max: 200 } },
            Control::glow("debris_glow", "Debris"),
            Control { key: "palette", label: "Fire palette", group: "Colour", help: "Fire colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "body", label: "Casing palette", group: "Colour", help: "Colours of the grenade body, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const BLOW: f64 = 1.62;
const RB: f64 = 6.2;
const X0: f64 = -ORIGIN[0] + 3.0;
const X1: f64 = SIZE[0] - ORIGIN[0] - 3.0;
const Y0: f64 = -ORIGIN[1] + 3.0;
const Y1: f64 = SIZE[1] - ORIGIN[1] - 3.0;

#[derive(Clone, Copy)]
struct Gren {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    a: f64,
    va: f64,
    rest: bool,
    s: f64,
    ground: bool,
    lie: f64,
    yaw: f64,
}

struct Grenade {
    f: Vec<u32>,
    fr: Vec<u32>,
    hr: Vec<u32>,
    gc: Vec<u32>,
    r: Rng,
    ps: Particles,
    glow: [f64; 3],
    bits: Bits,
    dust: u32,
    metal: [u32; 3],
    g: Gren,
    t: f64,
    blown: bool,
    bx: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let f = fit(&o.ramp("palette"), 8);
    let fr = fire_ramp(&f);
    let hr = heat_ramp(&fr);
    let gc = fit(&o.ramp("body"), 5);
    let r = Rng::new(o.num("seed"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![f[6], f[5], f[3], f[2]]), ..Default::default() });
    let glow = [o.num("blast_glow"), o.num("sparks_glow"), o.num("debris_glow")];
    ps.glow[P::FIRE as usize] = glow[0];
    ps.glow[P::SPARK as usize] = glow[1];
    ps.glow[P::EMBER as usize] = glow[1];
    ps.glow[P::MOTE as usize] = glow[2];
    let bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    // the grenade: lobbed from the left, it bounces, rolls and settles
    let g = LOB;
    Box::new(Grenade {
        f,
        fr,
        hr,
        gc,
        r,
        ps,
        glow,
        bits,
        dust: hex("#7d7280"),
        metal: [hex("#3a3c46"), hex("#6a6e7c"), hex("#a8acb8")],
        g,
        t: 0.0,
        blown: false,
        bx: 0.0,
    })
}

// where the fuse's tip is: on top of the grenade, turning with it
fn fuse(x: f64, y: f64, a: f64, yaw: f64) -> [f64; 2] {
    let ca = js::cos(a);
    let sa = js::sin(a);
    let l = 10.4 * js::cos(yaw);
    [x + sa * l, y - ca * l]
}

// how high its centre stands over the floor at angle a: the outlined body (an offset ellipse) or the cap, whichever reaches lower
fn stand(a: f64) -> f64 {
    let (sa, ca) = (js::sin(a), js::cos(a));
    let k = 1.2f64.sqrt();
    let (bu, bv) = (BODY[0] * k * sa, BODY[1] * k * ca);
    let body = BODY[2] * ca + (bu * bu + bv * bv).sqrt();
    let cap = -10.2 * ca + 2.4 * sa.abs();
    js::max(body, cap)
}

// one step of the lob: it falls, bounces (a clink when it lands hard), tips onto its side, rolls and stops; true on a clink
fn roll(g: &mut Gren, dt: f64) -> bool {
    if g.rest {
        return false;
    }
    let mut clink = false;
    if !g.ground {
        g.vy += LOB_G * dt;
        g.x += g.vx * dt;
        g.y += g.vy * dt;
        if g.y >= -RB && g.vy > 0.0 {
            g.y = -RB;
            if g.vy > CLINK_V {
                clink = true;
                g.vy = -g.vy * BOUNCE[0];
                g.vx *= BOUNCE[1];
                g.va += (g.vx / RB - g.va) * GRIP;
            } else {
                // down for good: it will tip forward onto its side
                g.vy = 0.0;
                g.ground = true;
                g.va *= TIP[2];
                g.lie = PI / 2.0 + PI * ((g.a - PI / 2.0) / PI).ceil();
            }
        }
    } else {
        // it tips over onto its side, rocks, and rolls on about its long axis as it slows
        g.vx -= g.vx * ROLL_DRAG * dt;
        g.x += g.vx * dt;
        g.va += (TIP[0] * (g.lie - g.a) - TIP[1] * g.va) * dt;
        if (g.a - g.lie).abs() < 0.15 {
            g.yaw = js::min(PI / 2.0, g.yaw + YAW * dt);
        }
        let k = js::sin(g.yaw);
        g.s += k * k * g.vx / BODY[0] * dt;
        g.y += (-stand(g.a) - g.y) * js::min(1.0, SETTLE * dt);
        if g.vx.abs() < STOP_V && (g.a - g.lie).abs() < 0.01 && g.va.abs() < 0.1 && g.yaw >= PI / 2.0 {
            g.rest = true;
            g.vx = 0.0;
            g.va = 0.0;
        }
    }
    g.a += g.va * dt;
    clink
}

fn extent(o: &Opts) -> Extent {
    let pen = Pen::fade(X0, Y0, X1, Y1);
    let on = |k: &str| o.num(k) > 0.0;
    let soft = |f: &Fly, size: f64, big: bool| pen.clip_soft(bounds::smoke(f, size, big), size, smoke_over(size, big));
    // the lob is the same whatever the options; the frame step is not known, so try the steps a sim can take
    let (mut gx, mut gy, mut bx) = ([f64::MAX, f64::MIN], [f64::MAX, f64::MIN], [f64::MAX, f64::MIN]);
    let span = |r: &mut [f64; 2], v: f64| *r = [js::min(r[0], v), js::max(r[1], v)];
    for dt in [SIM_STEP, 1.0 / 60.0, 1.0 / 30.0] {
        let (mut g, mut t) = (LOB, 0.0);
        while t < BLOW {
            t += dt;
            roll(&mut g, dt);
            span(&mut gx, g.x);
            span(&mut gy, g.y);
        }
        span(&mut bx, g.x);
    }
    let (gx, gy, bx) = ([gx[0] - LOB_MARGIN, gx[1] + LOB_MARGIN], [gy[0] - LOB_MARGIN, gy[1] + LOB_MARGIN], [bx[0] - LOB_MARGIN, bx[1] + LOB_MARGIN]);
    // the grenade, shaking, with its fuse's tip and what it spits and what the clinks kick up
    let mut e = sweep(box_reach(-SHADE - 1.0 - SHAKE, -SHADE - 1.0, SHADE + 1.0 + SHAKE, SHADE + 1.0), gx, gy);
    let fuse = sweep(reach(0.0, 0.0, FUSE_R + SHAKE), gx, gy);
    e = e.union(fuse);
    // what throws light: the fuse's tip, the blast's pixels, the sparks and embers, the streaks
    let (mut lb, mut ls, mut ld) = (Extent::ZERO, Extent::ZERO, Extent::ZERO);
    let tip = ([gx[0] - FUSE_R - SHAKE, gx[1] + FUSE_R + SHAKE], [gy[0] - FUSE_R, gy[1] + FUSE_R]);
    let spit = Fly::over(tip.0, tip.1, FUSE_SP_VX, [-FUSE_SP_VY[1], -FUSE_SP_VY[0]], FUSE_SP_LIFE[1]);
    let part = pen.clip(bounds::spark(&spit, 0.0), SPARK_R);
    ls = ls.union(part);
    e = e.union(part);
    let thread = Fly::over(tip.0, [tip.1[0] - 1.0, tip.1[1] - 1.0], FUSE_VAP_VX, [-FUSE_VAP_VY[1], -FUSE_VAP_VY[0]], FUSE_VAP_LIFE[1]);
    e = e.union(pen.clip_soft(bounds::dust(&thread, FUSE_VAP_SIZE[1]), FUSE_VAP_SIZE[1], 1.5 * FUSE_VAP_SIZE[1] + 0.5));
    let kick = Fly::over([gx[0] + CLINK_DUST_X[0], gx[1] + CLINK_DUST_X[1]], [-0.5; 2], [-CLINK_DUST_VX[1], CLINK_DUST_VX[1]], [-CLINK_DUST_VY[1], -CLINK_DUST_VY[0]], CLINK_DUST_LIFE[1]);
    e = e.union(pen.clip_soft(bounds::dust(&kick, CLINK_DUST_SIZE[1]), CLINK_DUST_SIZE[1], 1.5 * CLINK_DUST_SIZE[1] + 0.5));
    let clink = Fly::over(gx, [-1.0; 2], CLINK_SPARK_VX, [-CLINK_SPARK_VY[1], -CLINK_SPARK_VY[0]], CLINK_SPARK_LIFE[1]);
    let part = pen.clip(bounds::spark(&clink, 0.0), SPARK_R);
    ls = ls.union(part);
    e = e.union(part);
    // the blast, at the rest of the lob
    let y = BLAST_Y;
    e = e.union(scorch_reach(SCORCH[0], SCORCH[1]));
    e = e.union(sweep(ellipse_reach(0.0, 0.5, BAND[0], BAND[0] * BAND[1]), bx, [0.0; 2]));
    e = e.union(sweep(box_reach(-POOL[0], 1.0 - POOL[1], POOL[0], 1.0 + POOL[1]), bx, [0.0; 2]));
    e = e.union(sweep(reach(0.0, FLASH_Y, FLASH_R + 1.2), bx, [0.0; 2]));
    e = e.union(sweep(reach(0.0, FLASH_Y, FLARE_L + 1.0), bx, [0.0; 2]));
    e = e.union(sweep(reach(0.0, FLASH_Y, RING[0] + RING[1] + RING_W), bx, [0.0; 2]));
    lb = lb.union(scorch_reach(SCORCH[0], SCORCH[1])).union(sweep(ellipse_reach(0.0, 0.5, BAND[0], BAND[0] * BAND[1]), bx, [0.0; 2]));
    lb = lb.union(sweep(reach(0.0, FLASH_Y, FLASH_R + 1.2), bx, [0.0; 2])).union(sweep(reach(0.0, FLASH_Y, RING[0] + RING[1] + RING_W), bx, [0.0; 2]));
    if on("shrapnel") {
        let f = Fly::at(0.0, y, SHRAP_LIFE[1]).x(bx[0], bx[1]).polar(SHRAP_A, SHRAP_SP);
        let c = bounds::drift(&f, [0.0; 2], [0.0; 2], 0.6, 0.6);
        let part = pen.keep(c, bounds::mote(&f, SHRAP_SIZE[1]).l - c.l);
        ld = ld.union(part);
        e = e.union(part);
    }
    if on("sparks") {
        let f = fan([bx[0], y], [0.0, TAU], [0.0; 2], SPARK_SP, 1.0, SPARK_LIFT, SPARK_LIFE[1]).x(0.0, bx[1] - bx[0]);
        let part = pen.clip(bounds::spark(&f, 0.0), SPARK_R);
        ls = ls.union(part);
        e = e.union(part);
    }
    let ball = Fly::over([bx[0] + BALL_AT[0], bx[1] + BALL_AT[1]], [y + BALL_AT[0], y + BALL_AT[1]], BALL_VX, BALL_VY, BALL_LIFE[1]);
    let part = fire_group(&pen, &ball, BALL_SIZE[1], 0.0, None);
    lb = lb.union(part);
    e = e.union(part);
    if on("fire") {
        let f = fan([bx[0], y], FIRE_A, FIRE_D, FIRE_SP, FIRE_FLAT, FIRE_LIFT, FIRE_LIFE[1]).x(0.0, bx[1] - bx[0]);
        let part = fire_group(&pen, &f, FIRE_SIZE[1], 0.0, Some(false));
        lb = lb.union(part);
        e = e.union(part);
    }
    if on("smoke") {
        let (c, s) = bounds::trig_range(SMOKE_A);
        let (dx, dy) = (bounds::times(c, SMOKE_D), bounds::times(s, SMOKE_D));
        let f = Fly::over([bx[0] + dx[0], bx[1] + dx[1]], [y + dy[0], y + dy[1]], [c[0] * SMOKE_VX, c[1] * SMOKE_VX], [-SMOKE_VY[1], -SMOKE_VY[0]], SMOKE_LIFE[1]);
        e = e.union(soft(&f, SMOKE_SIZE[1], true));
    }
    if on("embers") {
        let f = fan([bx[0], y], [0.0, TAU], [0.0; 2], EMBER_SP, 1.0, EMBER_LIFT, EMBER_LIFE[1]).x(0.0, bx[1] - bx[0]);
        let part = pen.clip(bounds::ember(&f, 1.0), 4.5);
        ls = ls.union(part);
        e = e.union(part);
    }
    if on("shards") {
        // the loop that drops shards by the sides and the top
        let lands = Pen::cull(X0 + 3.0, Y0 + 3.0, X1 - 3.0, f64::INFINITY);
        let f = fan([bx[0], y], SHARD_A, [0.0; 2], SHARD_SP, 1.0, 0.0, SHARD_LIFE[1]).x(0.0, bx[1] - bx[0]);
        let over = SHARD_S[1] / 2.0 + 1.0;
        e = e.union(lands.clip(bounds::shard(&f, SHARD_PHYS[0], SHARD_PHYS[1], SHARD_PHYS[2], SHARD_S[1]), over));
    }
    if on("grit") {
        e = e.union(slices([0.0, 1.0], 6, |u| {
            let f = Fly::at(0.0, GRIT_Y, GRIT_LIFE[1]).x(bx[0] - GRIT_AT * u[1], bx[1] + GRIT_AT * u[1]).polar([-PI / 2.0 - GRIT_FAN * u[1], -PI / 2.0 + GRIT_FAN * u[1]], [GRIT_SP[0] * (1.0 - GRIT_SLOW * u[1]), GRIT_SP[1] * (1.0 - GRIT_SLOW * u[0])]);
            pen.keep(bounds::grit(&f, 0.0, 2.0).grow(-2.0), 5.5)
        }));
    }
    if on("dust") {
        let f = Fly::over([bx[0] - DUST_X[1], bx[1] + DUST_X[1]], [-DUST_Y[1], -DUST_Y[0]], [-DUST_VX[1], DUST_VX[1]], [-DUST_VY[1], -DUST_VY[0]], DUST_LIFE[1]);
        e = e.union(soft(&f, DUST_SIZE[1], true));
    }
    e = e.union(halo_reach(lb, BLAST_PX, o.num("blast_glow")));
    // the fuse's tip is a pixel or two, so its light reaches little
    e = e.union(halo_reach(fuse, TIP_PX, o.num("blast_glow")));
    e = e.union(halo_reach(ls, SPARK_PX * (o.num("sparks") + o.num("embers")), o.num("sparks_glow")));
    e.union(halo_reach(ld, STREAK_PX * o.num("shrapnel"), o.num("debris_glow")))
}

impl Grenade {
    fn blast(&mut self, o: &Opts) {
        let n = |k: &str| o.num(k) as i64;
        self.blown = true;
        self.bx = self.g.x;
        let (r, f, bx) = (&self.r, &self.f, self.bx);
        let ps = &mut self.ps;
        let y = BLAST_Y;
        // shrapnel: hot streaks flying straight and far, sparks that fall and bounce
        for _ in 0..n("shrapnel") {
            let a = r.roll(SHRAP_A);
            let sp = r.roll(SHRAP_SP);
            let life = r.roll(SHRAP_LIFE);
            let col = r.pick(&[f[7], f[6], f[5]]);
            let sz = r.roll(SHRAP_SIZE);
            ps.spawn(P::MOTE, bx, y, js::cos(a) * sp, js::sin(a) * sp, life, col, sz, 0.0, 0);
        }
        for _ in 0..n("sparks") {
            let a = r.range(0.0, TAU);
            let sp = r.roll(SPARK_SP);
            let life = r.roll(SPARK_LIFE);
            ps.spawn(P::SPARK, bx, y, js::cos(a) * sp, js::sin(a) * sp + SPARK_LIFT, life, WHITE, 1.0, 0.0, 0);
        }
        // a small fireball that cools into smoke
        for _ in 0..4 {
            let x = bx + r.roll(BALL_AT);
            let yy = y + r.roll(BALL_AT);
            let vx = r.roll(BALL_VX);
            let vy = r.roll(BALL_VY);
            let life = r.roll(BALL_LIFE);
            let sz = r.roll(BALL_SIZE);
            ps.spawn(P::FIRE, x, yy, vx, vy, life, 0, sz, 0.0, 0);
        }
        for _ in 0..n("fire") {
            let a = r.roll(FIRE_A);
            let d = r.roll(FIRE_D);
            let sp = r.roll(FIRE_SP);
            let life = r.roll(FIRE_LIFE);
            let sz = r.roll(FIRE_SIZE);
            let fl = if r.chance(0.5) { PF::SMOKES } else { 0 };
            ps.spawn(P::FIRE, bx + js::cos(a) * d, y + js::sin(a) * d, js::cos(a) * sp, js::sin(a) * sp * FIRE_FLAT + FIRE_LIFT, life, 0, sz, 0.0, fl);
        }
        for _ in 0..n("smoke") {
            let a = r.roll(SMOKE_A);
            let d = r.roll(SMOKE_D);
            let vy = -r.roll(SMOKE_VY);
            let life = r.roll(SMOKE_LIFE);
            let sz = r.roll(SMOKE_SIZE);
            let dl = r.range(0.05, 0.3);
            ps.spawn(P::SMOKE, bx + js::cos(a) * d, y + js::sin(a) * d, js::cos(a) * SMOKE_VX, vy, life, 0, sz, dl, PF::BIG);
        }
        for _ in 0..n("embers") {
            let a = r.range(0.0, TAU);
            let sp = r.roll(EMBER_SP);
            let life = r.roll(EMBER_LIFE);
            ps.spawn(P::EMBER, bx, y, js::cos(a) * sp, js::sin(a) * sp + EMBER_LIFT, life, f[3], 1.0, 0.0, 0);
        }
        // the casing in pieces, and the floor's grit and dust
        for _ in 0..n("shards") {
            let a = r.roll(SHARD_A);
            let sp = r.roll(SHARD_SP);
            let life = r.roll(SHARD_LIFE);
            let an = r.range(0.0, TAU);
            let va = r.roll(SHARD_VA);
            let s = r.roll(SHARD_S);
            let c = r.pick(&self.metal);
            self.bits.add(Bit { kind: B::SHARD, x: bx, y, vx: js::cos(a) * sp, vy: js::sin(a) * sp, g: SHARD_PHYS[0], drag: SHARD_PHYS[1], bounce: SHARD_PHYS[2], life, a: an, va, s, c, ..Bit::default() });
        }
        for _ in 0..n("grit") {
            let u = r.range(-1.0, 1.0);
            let a = -PI / 2.0 + u * GRIT_FAN;
            let sp = r.roll(GRIT_SP) * (1.0 - GRIT_SLOW * u.abs());
            let life = r.roll(GRIT_LIFE);
            let col = r.pick(&[hex("#5a4f6b"), hex("#3e3650"), hex("#776c88")]);
            let sz = if r.chance(0.35) { 2.0 } else { 1.0 };
            ps.spawn(P::GRIT, bx + u * GRIT_AT, GRIT_Y, js::cos(a) * sp, js::sin(a) * sp, life, col, sz, 0.0, 0);
        }
        for _ in 0..n("dust") {
            let s = r.sign();
            let x = bx + s * r.roll(DUST_X);
            let yy = -r.roll(DUST_Y);
            let vx = s * r.roll(DUST_VX);
            let vy = -r.roll(DUST_VY);
            let life = r.roll(DUST_LIFE);
            let sz = r.roll(DUST_SIZE);
            let dl = r.range(0.0, 0.05);
            ps.spawn(P::SMOKE, x, yy, vx, vy, life, self.dust, sz, dl, PF::BIG);
        }
    }
}

impl Sim for Grenade {
    fn update(&mut self, dt: f64, o: &Opts) {
        self.t += dt;
        let t = self.t;
        if !self.blown {
            let (r, dust) = (&self.r, self.dust);
            let g = &mut self.g;
            // the lob, the bounces, the roll
            let clink = roll(g, dt);
            if clink {
                // a clink, a puff of dust
                for _ in 0..4 {
                    let x = g.x + r.roll(CLINK_DUST_X);
                    let vx = r.sign() * r.roll(CLINK_DUST_VX);
                    let vy = -r.roll(CLINK_DUST_VY);
                    let life = r.roll(CLINK_DUST_LIFE);
                    let sz = r.roll(CLINK_DUST_SIZE);
                    self.ps.spawn(P::DUST, x, -0.5, vx, vy, life, dust, sz, 0.0, 0);
                }
                for _ in 0..3 {
                    let vx = r.roll(CLINK_SPARK_VX);
                    let vy = -r.roll(CLINK_SPARK_VY);
                    let life = r.roll(CLINK_SPARK_LIFE);
                    self.ps.spawn(P::SPARK, g.x, -1.0, vx, vy, life, WHITE, 1.0, 0.0, 0);
                }
            }
            // the fuse: sparks spitting off its tip, a thread of smoke, faster as it runs down
            let tip = fuse(g.x, g.y, g.a, g.yaw);
            let hurry = smooth(BLOW - 0.5, BLOW, t);
            if r.chance((24.0 + 50.0 * hurry) * dt) {
                let vx = r.range(-50.0, 50.0);
                let vy = -r.range(30.0, 110.0);
                let life = r.range(0.08, 0.2);
                self.ps.spawn(P::SPARK, tip[0], tip[1], vx, vy, life, WHITE, 1.0, 0.0, 0);
            }
            if r.chance(9.0 * dt) {
                let vx = r.range(-4.0, 4.0);
                let vy = -r.range(10.0, 20.0);
                let life = r.range(0.5, 0.9);
                let sz = r.range(1.2, 2.0);
                self.ps.spawn(P::VAPOUR, tip[0], tip[1] - 1.0, vx, vy, life, hex("#8a8494"), sz, 0.0, 0);
            }
            if t >= BLOW {
                self.blast(o);
            }
        }
        self.bits.update(dt);
        let mut i = self.bits.list.len();
        while i > 0 {
            i -= 1;
            let b = &self.bits.list[i];
            if b.x < X0 + 3.0 || b.x > X1 - 3.0 || b.y < Y0 + 3.0 {
                self.bits.list.remove(i);
            }
        }
        self.ps.update(dt);
        cull(&mut self.ps, X0, Y0, X1, Y1);
        fade_edges(&mut self.ps, X0, X1, 24.0, Y1);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (f, t, bx, glow) = (&self.f, self.t, self.bx, self.glow);
        if self.blown {
            let u = t - BLOW;
            p.glowing(glow[0], |p| scorch(p, &self.hr, u, SCORCH[0], 1.6, 1.0 - smooth(D - BLOW - 0.8, D - BLOW - 0.15, u), SCORCH[1]));
            let k = u / 0.4;
            if k < 1.0 {
                p.on(Layer::Back);
                p.glowing(glow[0], |p| band(p, bx, 0.5, BAND[0] * ease::out_cubic(k), BAND[1], js::max(1.0, 3.5 * (1.0 - k)), 1.15 - k, &[hex("#4a3f69"), hex("#6e6390"), f[3], f[6]], |g2| js::sin(g2) < 0.0, false));
            }
        }
        draw_ps(p, &mut self.ps, Pass::Back, &self.fr);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (f, t, bx, g, glow) = (&self.f, self.t, self.bx, self.g, self.glow);
        if !self.blown {
            // the grenade, shuddering in its last half second, the fuse glowing
            let shake = smooth(BLOW - 0.45, BLOW, t);
            let jx = shake * js::sin(t * 90.0) * SHAKE;
            draw_grenade(p, &self.gc, g.x + jx, g.y, g.a, g.s, g.yaw);
            let tip = fuse(g.x + jx, g.y, g.a, g.yaw);
            p.glowing(glow[0], |p| p.px(tip[0], tip[1], if js::sin(t * 50.0) > 0.0 { f[6] } else { f[5] }));
        } else {
            let u = t - BLOW;
            let k = u / 0.4;
            if k < 1.0 {
                p.glowing(glow[0], |p| band(p, bx, 0.5, BAND[0] * ease::out_cubic(k), BAND[1], js::max(1.0, 3.5 * (1.0 - k)), 1.15 - k, &[hex("#4a3f69"), hex("#6e6390"), f[3], f[6]], |g2| js::sin(g2) >= 0.0, false));
            }
        }
        self.bits.draw(p);
        draw_ps(p, &mut self.ps, Pass::Front, &self.fr);
        if self.blown {
            let u = t - BLOW;
            // the flash: a hot disc for two frames, a flare, a ring of light
            if u < 0.07 {
                let k2 = 1.0 - u / 0.07;
                let r = FLASH_R * (0.8 + 0.2 * k2);
                p.glowing(glow[0], |p| {
                    p.circle(bx, FLASH_Y, r + 1.2, f[2], 1.0);
                    p.circle(bx, FLASH_Y, r, if k2 > 0.45 { f[6] } else { f[5] }, 1.0);
                    p.circle(bx, FLASH_Y, r * 0.6, if k2 > 0.45 { WHITE } else { f[6] }, 1.0);
                });
            }
            if u < 0.2 {
                flare(p, bx, FLASH_Y, FLARE_L * js::pow(1.0 - u / 0.2, 1.4), 1.0 - u / 0.2, f);
            }
            if u < 0.3 {
                let k3 = u / 0.3;
                let e = 1.0 - js::pow(1.0 - k3, 3.0);
                let r = RING[0] + RING[1] * e;
                p.glowing(glow[0], |p| p.ring(bx, FLASH_Y, r, js::max(1.0, 2.5 * (1.0 - k3) + 0.4), f[5], |_v: f64, an: f64| if js::sin(an) * r > 9.0 { 0.0 } else { js::min(1.0, (1.0 - k3) * 1.6) }));
            }
            pool(p, bx, 1.0, POOL[0], POOL[1], f[3], 0.55 * js::max(0.0, 1.0 - u / 0.6) * glow[0]);
        }
    }
}

// a pineapple grenade turned by a (about 11 x 15 px): an oval body with grooves, lit from the top left, an
// outline, a metal cap with a ring pin, a lever down its side; s rolls it about its long axis (lever, pin, grooves),
// yaw turns that axis from across the screen (0) to at us (pi/2); each pixel marches a ray through the solids
fn draw_grenade(p: &mut Painter, gc: &[u32], x: f64, y: f64, a: f64, s: f64, yaw: f64) {
    let ca = js::cos(a);
    let sa = js::sin(a);
    let (cs, ss) = (js::cos(s), js::sin(s));
    let (cy, sy) = (js::cos(yaw), js::sin(yaw));
    let m = [hex("#2a2c36"), hex("#5e6270"), hex("#9a9eac"), hex("#d0d4de")];
    let ol = outline();
    let step = TAU / 9.0;
    p.shade(x - 13.0, y - 13.0, x + 13.0, y + 13.0, |px, py, _| {
        let dx = px - x;
        let dy = py - y;
        let u = dx * ca + dy * sa;
        let q = -dx * sa + dy * ca;
        let mut near = f64::MAX; // how close the ray came to the body
        let mut n = 0;
        while n < 49 {
            let z = 12.0 - 0.5 * n as f64;
            n += 1;
            // u across, v along the axis (cap at v < 0), d depth round the axis
            let v = q * cy - z * sy;
            let d = q * sy + z * cy;
            let r = js::hypot(u, d);
            let rad = u * cs + d * ss; // along the lever's side of the axis
            let tan = -u * ss + d * cs;
            // the cap
            if v < -5.0 && v > -10.2 && r < 2.4 {
                return if v < -9.4 || r > 1.7 { m[0] } else if u < -0.6 { m[3] } else { m[2] };
            }
            // the ring pin, opposite the lever
            if tan.abs() < 0.5 {
                let dist = js::hypot(rad + 3.4, v + 8.0);
                if dist < 1.9 && dist > 0.9 {
                    return m[2];
                }
            }
            // the lever
            if tan.abs() < 0.7 && rad > 2.2 && rad < 3.6 && v > -8.6 && v < 2.0 {
                return if rad > 3.0 { m[0] } else { m[1] };
            }
            let e = (u * u + d * d) / (BODY[0] * BODY[0]) + js::pow((v - BODY[2]) / BODY[1], 2.0);
            if e <= 1.0 {
                // grooves cut the body into knobbly segments; light from the top left in world space
                let e2 = js::pow(u / BODY[0], 2.0) + js::pow((q - BODY[2]) / BODY[1], 2.0);
                let lit = -(dx * 0.6 + dy * 0.8) / 6.0;
                let gv = (((v + 30.0) % 3.1) - 1.55).abs() < 0.45;
                let w = js::atan2(d, u) - s;
                let th = PI / 9.0 + js::round((w - PI / 9.0) / step) * step; // nearest groove, round the axis
                let gu = (w - th).abs() * r < 0.45;
                let i = js::max(0.0, js::min(4.0, js::round(2.0 + lit * 1.7 - (if gv || gu { 1.0 } else { 0.0 }) + (if e2 < 0.3 && lit > 0.3 { 1.0 } else { 0.0 }))));
                return gc[i as usize];
            }
            near = js::min(near, e);
        }
        if near <= 1.2 { ol } else { 0 }
    });
}
