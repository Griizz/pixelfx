// The lip's crescent (a thick arc, white on its outer rim, cooling to deep blue underneath, with light along it)
// follows Sprite Fusion's open-source slash (https://www.spritefusion.com/pixel-art-vfx/slash),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{billow, drops_reach, mist_reach, rg, ring_reach, Drop, Drops, Launch, Mist, RippleOpts, Ripples};
use pixelfx::core::bounds::{drift, flake, glow_reach, halo_reach, reach, rect, sweep, times, trig_range, twinkle, Fly};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;
use std::collections::HashMap;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Wave crash",
        desc: "A swell rolls in and steepens, its lip throws forward and curls over a dark barrel, then crashes into a burst of white foam and spray that surges on and fades to lace.",
        tags: &["water", "wave", "crash", "surf", "foam", "spray", "one-shot"],
        canvas: reach!(extent),
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        // palette: WATER
        options: r##"{
            "palette": ["#0a1630", "#123063", "#1b5596", "#2a7fc4", "#45a9e3", "#86d3f5", "#cdf1ff", "#ffffff"],
            "height": 1,
            "drops": 46,
            "spit": 14,
            "foam": 34,
            "fine": 34,
            "mist": 12,
            "sparkles": 10,
            "rings": 1,
            "swell_glow": 1,
            "crash_glow": 1,
            "spray_glow": 1,
            "seed": 6
        }"##,
        steps: &[("height", Step::Num(0.05)), ("rings", Step::Num(0.05))],
        controls: &[
            Control { key: "height", label: "Wave height", group: "Swell", help: "How tall the swell stands before it breaks.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control::glow("swell_glow", "Swell"),
            Control { key: "drops", label: "Burst drops", group: "Crash", help: "Drops flung out where the lip lands.", kind: ControlKind::Count { min: 0, max: 120 } },
            Control { key: "spit", label: "Spit plume", group: "Crash", help: "Drops shot straight up where the lip lands.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "foam", label: "Foam puffs", group: "Crash", help: "Puffs of white foam thrown from the burst.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "rings", label: "Ring reach", group: "Crash", help: "How far the rings spread from the crash.", kind: ControlKind::Num { min: 0.5, max: 2.0, step: 0.05 } },
            Control::glow("crash_glow", "Crash"),
            Control { key: "fine", label: "Fine spray", group: "Spray", help: "Fine spray hanging in the air over the burst.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "mist", label: "Mist", group: "Spray", help: "Soft mist drifting off the whitewater.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "sparkles", label: "Sparkles", group: "Spray", help: "Glints twinkling in the spray.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control::glow("spray_glow", "Spray"),
            Control { key: "palette", label: "Water colours", group: "Colour", help: "Ramp of the water, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const DUR: f64 = 3.2;
const SY: f64 = 0.22;
const G: f64 = 820.0;
const CRASH: f64 = 1.2;
const LIP0: f64 = 0.62;
const EDGE: f64 = 110.0;
const DRAG: f64 = 0.35;
// samples along the swell's time and along the lip for `extent`
const STEPS: usize = 320;
const LIP_STEPS: usize = 48;
// the tip's star (arm, strength), the light under the barrel (left, down, radius, strength) and the whitewater's
// (y, radius, strength)
const SPARKLE: (f64, f64) = (6.0, 0.5);
const BARREL: (f64, f64, f64, f64) = (3.0, 8.0, 16.0, 0.25);
const WASH_LIGHT: (f64, f64, f64) = (-10.0, 34.0, 0.26);
// the pixels the lip, the crest's rim, the burst's flash, the rings, a plink, a drop and the flecks and stars can put
// inside one block of the halo's cells
const LIP_PX: f64 = 250.0;
const RIM_PX: f64 = 60.0;
const FLASH_PX: f64 = 300.0;
const RINGS_PX: f64 = 60.0;
const PLINK_PX: f64 = 6.0;
const DROP_PX: f64 = 20.0;
const FLAKE_PX: f64 = 20.0;
const STAR_PX: f64 = 8.0;
// spray torn off the crest while it stands taller than `TEAR_MIN_H`: from the crest (across, above) and its speed
// back and up, life
const TEAR_MIN_H: f64 = 14.0;
const TEAR_X: [f64; 2] = [-4.0, 3.0];
const TEAR_Y: [f64; 2] = [0.0, 2.0];
const TEAR_VX: [f64; 2] = [20.0, 60.0];
const TEAR_VY: [f64; 2] = [10.0, 40.0];
const TEAR_LIFE: [f64; 2] = [0.5, 0.9];
// drops shed by the lip's tip once its throw passes `TIP_AFTER` (along, speeds across, along, up)
const TIP_AFTER: f64 = 0.3;
const TIP_Z: [f64; 2] = [-3.0, 3.0];
const TIP_VX: [f64; 2] = [30.0, 90.0];
const TIP_VZ: [f64; 2] = [-10.0, 10.0];
const TIP_VH: [f64; 2] = [-20.0, 40.0];
// the burst drops: angle (of a half turn), speed, spread across, along, height, lift; across is `cos * v * scale +
// push` and along `sin * v * scale`
const BURST_A: [f64; 2] = [-0.9, 0.6];
const BURST_V: [f64; 2] = [30.0, 120.0];
const BURST_X: [f64; 2] = [-6.0, 6.0];
const BURST_Z: [f64; 2] = [-4.0, 4.0];
const BURST_H: [f64; 2] = [2.0, 8.0];
const BURST_VH: [f64; 2] = [120.0, 320.0];
const BURST_VX: (f64, f64) = (0.85, 18.0);
const BURST_VZ: f64 = 0.5;
const BURST_SIZE: f64 = 3.0;
// the spit
const SPIT_X: [f64; 2] = [-3.0, 3.0];
const SPIT_Z: [f64; 2] = [-2.0, 2.0];
const SPIT_H: [f64; 2] = [2.0, 6.0];
const SPIT_VX: [f64; 2] = [-15.0, 25.0];
const SPIT_VZ: [f64; 2] = [-8.0, 8.0];
const SPIT_VH: [f64; 2] = [220.0, 300.0];
// foam puffs thrown from the burst: they slow by `PUFF_DRAG`, fall at `PUFF_FALL` and rest on `PUFF_FLOOR`; a billow
// is drawn out to `BILLOW` of its radius
const FOAM_X: [f64; 2] = [-12.0, 10.0];
const FOAM_Y: [f64; 2] = [2.0, 12.0];
const FOAM_VX: [f64; 2] = [-40.0, 130.0];
const FOAM_VY: [f64; 2] = [30.0, 150.0];
const FOAM_R1: [f64; 2] = [1.8, 4.2];
const FOAM_LIFE: [f64; 2] = [0.4, 0.95];
const PUFF_DRAG: f64 = 2.5;
const PUFF_FALL: f64 = 160.0;
const PUFF_FLOOR: f64 = 1.0;
const BILLOW: f64 = 1.2;
// the fine spray (angle as a share of a half turn up, speed, start, life, push to the right)
const FINE_A: [f64; 2] = [0.95, 0.05];
const FINE_V: [f64; 2] = [40.0, 160.0];
const FINE_X: [f64; 2] = [-8.0, 8.0];
const FINE_Y: [f64; 2] = [4.0, 14.0];
const FINE_LIFE: [f64; 2] = [0.6, 1.3];
const FINE_PUSH: f64 = 25.0;
// the burst's mist (start radius, alpha), the stars and the rings
const MIST_R0: f64 = 3.0;
const MIST_A: f64 = 0.26;
const MIST_X: [f64; 2] = [-10.0, 14.0];
const MIST_Y: [f64; 2] = [3.0, 16.0];
const MIST_VX: [f64; 2] = [-20.0, 70.0];
const MIST_VY: [f64; 2] = [6.0, 24.0];
const MIST_R1: [f64; 2] = [9.0, 15.0];
const MIST_LIFE: [f64; 2] = [1.1, 1.7];
const STAR_X: [f64; 2] = [-20.0, 24.0];
const STAR_Y: [f64; 2] = [6.0, 40.0];
const STAR_LIFE: [f64; 2] = [0.3, 0.6];
const STAR_SIZE: [f64; 2] = [1.0, 2.4];
const STAR_VY: f64 = -5.0;
// the ring the crash makes (start, end, life), and the one under each drop that lands (start, end base, end per size)
const BURST_RING: (f64, f64, f64) = (6.0, 40.0, 1.2);
const LAND_RING: (f64, f64, f64) = (0.6, 2.0, 1.8);
// the surge: foam puffs for `SURGE_WINDOW` and mist for `SMIST_WINDOW` after the crash, from the crest
const SURGE_WINDOW: f64 = 1.1;
const SURGE_X: [f64; 2] = [-6.0, 14.0];
const SURGE_Y: [f64; 2] = [1.0, 4.0];
const SURGE_VX: [f64; 2] = [10.0, 40.0];
const SURGE_VY: [f64; 2] = [10.0, 40.0];
const SURGE_R1: [f64; 2] = [1.8, 3.6];
const SURGE_LIFE: [f64; 2] = [0.4, 0.8];
const SMIST_WINDOW: f64 = 0.8;
const SMIST_A: f64 = 0.2;
const SMIST_X: [f64; 2] = [-8.0, 8.0];
const SMIST_Y: [f64; 2] = [2.0, 6.0];
const SMIST_VX: [f64; 2] = [10.0, 40.0];
const SMIST_VY: [f64; 2] = [3.0, 10.0];
const SMIST_R1: [f64; 2] = [7.0, 11.0];
const SMIST_LIFE: [f64; 2] = [0.8, 1.1];

// the body and sea out to `EDGE`, the lip while it throws, the drops and where they land, the foam, mist, spray and
// stars, and the lights
fn extent(o: &Opts) -> Extent {
    let (hs, rk) = (o.num("height"), o.num("rings"));
    let (swg, cg, sg) = (o.num("swell_glow"), o.num("crash_glow"), o.num("spray_glow"));
    let [drops, spit, foam, fine, mist, stars] = ["drops", "spit", "foam", "fine", "mist", "sparkles"].map(|k| o.num(k));
    let ts: Vec<f64> = (0..=STEPS).map(|i| DUR * i as f64 / STEPS as f64).chain([CRASH - 1e-3, CRASH]).collect();
    let span = |v: Vec<f64>| [v.iter().copied().fold(f64::MAX, f64::min), v.iter().copied().fold(f64::MIN, f64::max)];
    let top = ts.iter().map(|&t| crest_h(t, hs)).fold(0.0, f64::max);
    let mut e = rect([-EDGE, EDGE], [-top - 1.0, 3.0]);
    // the lip, while it throws
    let throwing: Vec<f64> = ts.iter().copied().filter(|&t| lip_k(t) > 0.0 && t < CRASH).collect();
    let spark = reach(0.0, 0.0, 2.0 * SPARKLE.0);
    let mut lipped = Extent::ZERO;
    for &t in &throwing {
        for i in 0..=LIP_STEPS {
            let [x, y, w] = lip(i as f64 / LIP_STEPS as f64, t, hs);
            lipped = lipped.union(reach(x, y, 0.5 * w + 1.0));
        }
        let [tx, ty, _] = lip(1.0, t, hs);
        lipped = lipped.union(spark.translate(tx, ty));
        let [bx, by, _] = lip(0.6, t, hs);
        e = e.union(glow_reach(bx - BARREL.0, by + BARREL.1, BARREL.2, BARREL.3 * swg));
    }
    e = e.union(lipped).union(halo_reach(lipped, LIP_PX, swg));
    // the crest's rim lights the swell, the whitewater's light lies on the water
    let mut rim = Extent::ZERO;
    for &t in &ts {
        if t < CRASH {
            let (xc, a) = (crest_x(t), crest_h(t, hs));
            rim = rim.union(rect([xc - 27.0, xc + 27.0], [-a - 1.0, -a + 4.0]));
        } else {
            e = e.union(glow_reach(crest_x(t), WASH_LIGHT.0, WASH_LIGHT.1, WASH_LIGHT.2 * swg));
        }
    }
    e = e.union(halo_reach(rim, RIM_PX, swg));
    // spray torn off the crest
    let tearing: Vec<f64> = ts.iter().copied().filter(|&t| t < CRASH && crest_h(t, hs) > TEAR_MIN_H).collect();
    if !tearing.is_empty() {
        let xs = span(tearing.iter().map(|&t| crest_x(t)).collect());
        let ys = span(tearing.iter().map(|&t| crest_h(t, hs)).collect());
        let fly = Fly::over([xs[0] + TEAR_X[0], xs[1] + TEAR_X[1]], [-ys[1] - TEAR_Y[1], -ys[0] - TEAR_Y[0]], [-TEAR_VX[1], -TEAR_VX[0]], [-TEAR_VY[1], -TEAR_VY[0]], TEAR_LIFE[1]);
        let f = flake(&fly);
        e = e.union(f).union(halo_reach(f, FLAKE_PX, sg));
    }
    // the drops: from the lip's tip, then the burst and the spit; each lands in a ring and a plink
    let x0 = lip(1.0, CRASH - 1e-3, hs)[0];
    let life = Drop::DEFAULT.life;
    let mut launches = Vec::new();
    let tips: Vec<[f64; 3]> = throwing.iter().filter(|&&t| lip_k(t) > TIP_AFTER).map(|&t| lip(1.0, t, hs)).collect();
    launches.push(Launch { x: span(tips.iter().map(|l| l[0]).collect()), z: TIP_Z, h: span(tips.iter().map(|l| -l[1]).collect()), vx: TIP_VX, vz: TIP_VZ, vh: TIP_VH, s: 2.0, life });
    if drops > 0.0 {
        let (cos, sin) = trig_range([BURST_A[0] * PI, BURST_A[1] * PI]);
        let vx = times(cos, BURST_V).map(|v| v * BURST_VX.0 + BURST_VX.1);
        let vz = times(sin, BURST_V).map(|v| v * BURST_VZ);
        launches.push(Launch { x: [x0 + BURST_X[0], x0 + BURST_X[1]], z: BURST_Z, h: BURST_H, vx, vz, vh: BURST_VH, s: BURST_SIZE, life });
    }
    if spit > 0.0 {
        launches.push(Launch { x: [x0 + SPIT_X[0], x0 + SPIT_X[1]], z: SPIT_Z, h: SPIT_H, vx: SPIT_VX, vz: SPIT_VZ, vh: SPIT_VH, s: 2.0, life });
    }
    let (mut lx, mut lz) = ([f64::MAX, f64::MIN], [f64::MAX, f64::MIN]);
    for l in &launches {
        let (fly, x, z) = drops_reach(SY, G, DRAG, l);
        e = e.union(fly).union(halo_reach(fly, DROP_PX, cg));
        (lx, lz) = ([lx[0].min(x[0]), lx[1].max(x[1])], [lz[0].min(z[0]), lz[1].max(z[1])]);
    }
    let land_ring = sweep(ring_reach(0.0, 0.0, LAND_RING.1 + LAND_RING.2 * BURST_SIZE, SY, 0.0), lx, [lz[0] * SY, lz[1] * SY]);
    let plink = sweep(reach(0.0, 0.0, 1.0), lx, [lz[0] * SY, lz[1] * SY]);
    e = e.union(land_ring).union(halo_reach(land_ring, RINGS_PX, cg)).union(plink).union(halo_reach(plink, PLINK_PX, cg));
    // foam puffs: they fall and rest on the water
    let rest = |f: Fly, r1: f64| {
        let d = drift(&f, [0.0; 2], [PUFF_FALL; 2], PUFF_DRAG, PUFF_DRAG);
        Extent { b: d.b.min(-PUFF_FLOOR), ..d }.grow(BILLOW * r1 + 0.5)
    };
    if foam > 0.0 {
        e = e.union(rest(Fly::over([x0 + FOAM_X[0], x0 + FOAM_X[1]], [-FOAM_Y[1], -FOAM_Y[0]], [FOAM_VX[0], FOAM_VX[1]], [-FOAM_VY[1], -FOAM_VY[0]], FOAM_LIFE[1]), FOAM_R1[1]));
    }
    let surge = |w: f64| span(ts.iter().copied().filter(|&t| (CRASH..CRASH + w).contains(&t)).map(crest_x).collect());
    let cx = surge(SURGE_WINDOW);
    e = e.union(rest(Fly::over([cx[0] + SURGE_X[0], cx[1] + SURGE_X[1]], [-SURGE_Y[1], -SURGE_Y[0]], SURGE_VX, [-SURGE_VY[1], -SURGE_VY[0]], SURGE_LIFE[1]), SURGE_R1[1]));
    // mist, from the burst and from the surge
    if mist > 0.0 {
        e = e.union(mist_reach(&Fly::over([x0 + MIST_X[0], x0 + MIST_X[1]], [-MIST_Y[1], -MIST_Y[0]], MIST_VX, [-MIST_VY[1], -MIST_VY[0]], MIST_LIFE[1]), MIST_R1[1], MIST_A));
    }
    let cm = surge(SMIST_WINDOW);
    e = e.union(mist_reach(&Fly::over([cm[0] + SMIST_X[0], cm[1] + SMIST_X[1]], [-SMIST_Y[1], -SMIST_Y[0]], SMIST_VX, [-SMIST_VY[1], -SMIST_VY[0]], SMIST_LIFE[1]), SMIST_R1[1], SMIST_A));
    // fine spray and stars over the burst
    if fine > 0.0 {
        let (cos, sin) = trig_range([-PI * FINE_A[0], -PI * FINE_A[1]]);
        let vx = times(cos, FINE_V).map(|v| v + FINE_PUSH);
        let fly = Fly::over([x0 + FINE_X[0], x0 + FINE_X[1]], [-FINE_Y[1], -FINE_Y[0]], vx, times(sin, FINE_V), FINE_LIFE[1]);
        let f = flake(&fly);
        e = e.union(f).union(halo_reach(f, FLAKE_PX, sg));
    }
    if stars > 0.0 {
        let star = twinkle(&Fly::over([x0 + STAR_X[0], x0 + STAR_X[1]], [-STAR_Y[1], -STAR_Y[0]], [0.0; 2], [STAR_VY; 2], STAR_LIFE[1]), STAR_SIZE[1]);
        e = e.union(star).union(halo_reach(star, STAR_PX, sg));
    }
    // the burst's flash and rings
    let flash = rect([x0 - 14.0, x0 + 14.0], [-11.0, 3.0]);
    let burst = ring_reach(x0, 0.0, BURST_RING.1 * rk, SY, 0.0);
    e.union(flash).union(halo_reach(flash, FLASH_PX, cg)).union(burst).union(halo_reach(burst, RINGS_PX, cg))
}

// the swell: where its crest is, how tall, how steep its face, as it rolls in, crashes and runs on as whitewater
fn crest_x(t: f64) -> f64 {
    if t < CRASH {
        -80.0 + 72.0 * ease::in_out_sine(t / CRASH)
    } else {
        -8.0 + 30.0 * ease::out_cubic(clamp01((t - CRASH) / 1.4))
    }
}
fn crest_h(t: f64, hs: f64) -> f64 {
    let h = if t < CRASH {
        5.0 + 33.0 * ease::in_out_sine(clamp01(t / (CRASH * 0.92)))
    } else {
        38.0 * (1.0 - ease::out_cubic(clamp01((t - CRASH) / 0.45))) + 5.0 * (1.0 - smooth(CRASH, CRASH + 1.6, t))
    };
    h * hs
}
fn face_w(t: f64) -> f64 {
    if t < CRASH {
        24.0 - 16.0 * smooth(0.3, CRASH, t)
    } else {
        8.0 + 14.0 * smooth(CRASH, CRASH + 0.6, t)
    }
}
// the lip: thrown forward off the crest and falling, until its tip hits the water at CRASH
fn lip_k(t: f64) -> f64 {
    clamp01((t - LIP0) / (CRASH - LIP0))
}
fn height(x: f64, tt: f64, hs: f64) -> f64 {
    let xc = crest_x(tt);
    let a = crest_h(tt, hs);
    let dx = x - xc;
    a * js::exp(-js::pow(dx / (if dx < 0.0 { 30.0 } else { face_w(tt) }), 2.0))
}
// a point on the lip at s (0 at the crest, 1 at its tip), and its thickness there
fn lip(s: f64, tt: f64, hs: f64) -> [f64; 3] {
    let k = lip_k(tt);
    let xc = crest_x(tt);
    let a = crest_h(tt, hs);
    [xc + 1.0 + s * 30.0 * js::pow(k, 0.8), -a - 4.0 * s * (1.0 - s) * (1.0 + 4.0 * k) + s * s * a * ease::in_quad(k) * 0.98, (11.0 - 8.5 * s) * (0.5 + 0.5 * k)]
}

struct Puff {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    r0: f64,
    r1: f64,
    life: f64,
    max: f64,
    delay: f64,
}
struct Plink {
    x: f64,
    y: f64,
    age: f64,
}
#[derive(Clone, Copy)]
struct Cell {
    x: f64,
    y: f64,
    c: u32,
    q: f64,
}

struct WaveCrash {
    c: Vec<u32>,
    r: Rng,
    s: f64,
    ps: Particles,
    mist: Mist,
    rings: Ripples,
    puffs: Vec<Puff>,
    plinks: Vec<Plink>,
    drops: Drops,
    t: f64,
    crashed: bool,
    hs: f64,
    rk: f64,
    // the glow of the swell, the crash and the spray
    swg: f64,
    cg: f64,
    sg: f64,
    n: [usize; 6],
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ..Default::default() });
    let sg = o.num("spray_glow");
    ps.glow[P::FLAKE as usize] = sg;
    ps.glow[P::STAR as usize] = sg;
    Box::new(WaveCrash {
        c,
        r,
        s: o.num("seed"),
        ps,
        mist: Mist::new(),
        rings: Ripples::new(SY),
        puffs: Vec::new(),
        plinks: Vec::new(),
        drops: Drops::new(SY, G, DRAG),
        t: 0.0,
        crashed: false,
        hs: o.num("height"),
        rk: o.num("rings"),
        swg: o.num("swell_glow"),
        cg: o.num("crash_glow"),
        sg,
        n: ["drops", "spit", "foam", "fine", "mist", "sparkles"].map(|k| o.num(k) as usize),
    })
}

impl WaveCrash {
    /// JS default delay = 0.
    #[allow(clippy::too_many_arguments)]
    fn puff(&mut self, x: f64, y: f64, vx: f64, vy: f64, r0: f64, r1: f64, life: f64, delay: f64) {
        self.puffs.push(Puff { x, y, vx, vy, r0, r1, life, max: life, delay });
    }

    // the swell's body, column by column
    fn body(&self, p: &mut Painter, fade: f64) {
        let (t, s, hs) = (self.t, self.s, self.hs);
        let c = &self.c;
        let xc = crest_x(t);
        let a0 = crest_h(t, hs);
        let swg = self.swg;
        for xi in -(EDGE as i32)..EDGE as i32 {
            let xx = xi as f64;
            let x = xx + 0.5;
            let h = height(x, t, hs);
            let edge = 1.0 - smooth(EDGE - 24.0, EDGE, x.abs());
            if h < 0.6 || edge <= 0.0 {
                continue;
            }
            let face = x > xc;
            let near = js::exp(-js::pow((x - xc) / 9.0, 2.0));
            let a = fade * edge * 1.4;
            let mut yy = (-h).floor();
            while yy < 0.0 {
                let y = yy + 0.5;
                let u = (y + h) / h;
                let depth = y + h;
                let col = if depth < 1.0 {
                    if near > 0.5 && a0 > 14.0 && noise(x * 0.6 + t * 9.0, s) > -0.35 {
                        WHITE
                    } else if face {
                        c[5]
                    } else {
                        c[6]
                    }
                } else if depth < 2.4 && near > 0.35 && a0 > 14.0 {
                    if noise2(x * 0.5, y * 0.5 + t * 6.0, s + 1.0) > -0.1 {
                        WHITE
                    } else {
                        c[6]
                    }
                } else {
                    // face and back shade differently; blend the two across the crest so there's no seam
                    let win = near * (1.0 - u) * 1.6;
                    let up = noise2((x * 0.9 - y * 0.35) * 0.8, y * 0.12 + t * 5.0, s + 2.0);
                    let wind = noise2(x * 0.18 - t * 2.0, y * 0.9, s + 3.0);
                    let fi = if up > 0.55 && u < 0.85 {
                        6.0
                    } else if win > 0.8 {
                        5.0
                    } else if win > 0.45 || up > 0.3 {
                        4.0
                    } else if win > 0.2 || up > 0.05 {
                        3.0
                    } else if u < 0.6 {
                        2.0
                    } else {
                        1.0
                    };
                    let bi = if u < 0.14 || wind > 0.55 {
                        4.0
                    } else if wind > 0.25 || u < 0.32 {
                        3.0
                    } else if u < 0.7 {
                        2.0
                    } else {
                        1.0
                    };
                    c[js::round(bi + (fi - bi) * smooth(xc - 5.0, xc + 5.0, x)) as usize]
                };
                // the rim along the crest catches the light
                if depth < 2.4 && near > 0.15 {
                    p.glowing(near * swg * js::min(1.0, a0 / 14.0), |p| p.dot(xx, yy, col, a));
                } else {
                    p.glowing(0.0, |p| p.dot(xx, yy, col, a));
                }
                yy += 1.0;
            }
        }
    }

    // the lip: a thick arc thrown off the crest, white along its outer edge, tinted through, dark underneath
    fn curl(&self, p: &mut Painter) {
        let (t, hs) = (self.t, self.hs);
        let c = &self.c;
        let k = lip_k(t);
        if k <= 0.0 || t >= CRASH {
            return;
        }
        let mut cells: Vec<Cell> = Vec::new();
        let mut index: HashMap<i64, usize> = HashMap::new();
        let mut s = 0.0;
        while s <= 1.0 {
            let [x, y, w] = lip(s, t, hs);
            let [x2, y2, _] = lip(js::min(1.0, s + 0.012), t, hs);
            let tx = x2 - x;
            let ty = y2 - y;
            let hl = js::hypot(tx, ty);
            let l = if hl != 0.0 && !hl.is_nan() { hl } else { 1.0 };
            let nx = ty / l;
            let ny = -tx / l;
            let mut q = 0.0;
            while q <= 1.0 {
                let px = x + nx * (q - 0.5) * w;
                let py = y + ny * (q - 0.5) * w;
                let key = (py.floor() * 1024.0 + px.floor()) as i64;
                // q 0 is the outer (upper) rim, 1 the underside
                let col = if q < 0.18 {
                    WHITE
                } else if q < 0.36 {
                    if s > 0.8 {
                        WHITE
                    } else {
                        c[6]
                    }
                } else if q < 0.56 {
                    c[5]
                } else if q < 0.76 {
                    c[4]
                } else {
                    c[3]
                };
                match index.get(&key) {
                    Some(&i) => {
                        if q < cells[i].q {
                            cells[i] = Cell { x: px, y: py, c: col, q };
                        }
                    }
                    None => {
                        index.insert(key, cells.len());
                        cells.push(Cell { x: px, y: py, c: col, q });
                    }
                }
                q += 0.5 / js::max(1.0, w);
            }
            s += 0.012;
        }
        p.glowing(self.swg * k, |p| {
            for cl in &cells {
                p.px(cl.x, cl.y, cl.c);
            }
            // the tip glints as it throws
            let [tx, ty, _] = lip(1.0, t, hs);
            let g = js::sin(PI * clamp01((k - 0.55) / 0.45));
            if g > 0.05 {
                sparkle(p, tx, ty, SPARKLE.0 * g, c[6], c[5], 0.0);
            }
        });
        // light caught under the barrel
        let [bx, by, _] = lip(0.6, t, hs);
        p.glow(bx - BARREL.0, by + BARREL.1, BARREL.2, c[4], BARREL.3 * k * self.swg);
    }

    // the sea it rolls on: a lit line along the surface, dark water under it, glints sliding along
    fn sea(&self, p: &mut Painter, fade: f64) {
        let c = &self.c;
        for xi in -(EDGE as i32)..EDGE as i32 {
            let xx = xi as f64;
            let x = xx + 0.5;
            let edge = 1.0 - smooth(EDGE - 30.0, EDGE, x.abs());
            let a = fade * edge;
            if a <= 0.02 {
                continue;
            }
            let g = noise(x * 0.3 - self.t * 3.0, self.s + 4.0);
            p.dot(xx, 0.0, if g > 0.55 { c[6] } else { c[4] }, a * 1.2);
            p.blend(x, 1.5, c[2], 0.6 * a);
            p.blend(x, 2.5, c[1], 0.45 * a);
        }
    }
}

impl Sim for WaveCrash {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let (t, hs) = (self.t, self.hs);
        let k = lip_k(t);
        let r = self.r.clone();
        let c = self.c.clone();
        // wind tears spray off the crest; the lip's tip sheds drops as it throws
        if t < CRASH && crest_h(t, hs) > TEAR_MIN_H && r.chance(0.5) {
            let xc = crest_x(t);
            let a = crest_h(t, hs);
            let x = xc + rg(&r, TEAR_X);
            let y = -a - rg(&r, TEAR_Y);
            let vx = -rg(&r, TEAR_VX);
            let vy = -rg(&r, TEAR_VY);
            let life = rg(&r, TEAR_LIFE);
            let col = if r.chance(0.5) { WHITE } else { c[6] };
            let size = r.range(0.6, 1.3);
            self.ps.spawn(P::FLAKE, x, y, vx, vy, life, col, size, 0.0, 0);
        }
        if k > TIP_AFTER && t < CRASH && r.chance(0.35) {
            let [x, y, _] = lip(1.0, t, hs);
            let z = rg(&r, TIP_Z);
            let vx = rg(&r, TIP_VX);
            let vz = rg(&r, TIP_VZ);
            let vh = rg(&r, TIP_VH);
            let sz = if r.chance(0.3) { 2.0 } else { 1.0 };
            self.drops.add(Drop { x, z, h: -y, vx, vz, vh, s: sz, ..Drop::DEFAULT });
        }
        if !self.crashed && t >= CRASH {
            self.crashed = true;
            let [x0, _, _] = lip(1.0, CRASH - 1e-3, hs);
            for _ in 0..self.n[0] {
                let a = rg(&r, BURST_A) * PI;
                let v = rg(&r, BURST_V);
                let x = x0 + rg(&r, BURST_X);
                let z = rg(&r, BURST_Z);
                let h = rg(&r, BURST_H);
                let vh = rg(&r, BURST_VH);
                let sz = if r.chance(0.15) {
                    3.0
                } else if r.chance(0.35) {
                    2.0
                } else {
                    1.0
                };
                let delay = r.range(0.0, 0.1);
                self.drops.add(Drop { x, z, h, vx: js::cos(a) * v * BURST_VX.0 + BURST_VX.1, vz: js::sin(a) * v * BURST_VZ, vh, s: sz, delay, ..Drop::DEFAULT });
            }
            // the spit: a plume shot straight up where the lip lands
            for _ in 0..self.n[1] {
                let x = x0 + rg(&r, SPIT_X);
                let z = rg(&r, SPIT_Z);
                let h = rg(&r, SPIT_H);
                let vx = rg(&r, SPIT_VX);
                let vz = rg(&r, SPIT_VZ);
                let vh = rg(&r, SPIT_VH);
                let sz = if r.chance(0.3) { 2.0 } else { 1.0 };
                let delay = r.range(0.04, 0.16);
                self.drops.add(Drop { x, z, h, vx, vz, vh, s: sz, delay, ..Drop::DEFAULT });
            }
            for _ in 0..self.n[2] {
                let x = x0 + rg(&r, FOAM_X);
                let y = -rg(&r, FOAM_Y);
                let vx = rg(&r, FOAM_VX);
                let vy = -rg(&r, FOAM_VY);
                let r0 = r.range(1.0, 2.0);
                let r1 = rg(&r, FOAM_R1);
                let life = rg(&r, FOAM_LIFE);
                let delay = r.range(0.0, 0.14);
                self.puff(x, y, vx, vy, r0, r1, life, delay);
            }
            // fine spray hangs in the air over the burst
            for _ in 0..self.n[3] {
                let a = r.range(-PI * FINE_A[0], -PI * FINE_A[1]);
                let v = rg(&r, FINE_V);
                let x = x0 + rg(&r, FINE_X);
                let y = -rg(&r, FINE_Y);
                let life = rg(&r, FINE_LIFE);
                let col = if r.chance(0.5) { WHITE } else { c[6] };
                let size = r.range(0.6, 1.4);
                let delay = r.range(0.0, 0.1);
                self.ps.spawn(P::FLAKE, x, y, js::cos(a) * v + FINE_PUSH, js::sin(a) * v, life, col, size, delay, 0);
            }
            for _ in 0..self.n[4] {
                let x = x0 + rg(&r, MIST_X);
                let y = -rg(&r, MIST_Y);
                let vx = rg(&r, MIST_VX);
                let vy = -rg(&r, MIST_VY);
                let r1 = rg(&r, MIST_R1);
                let life = rg(&r, MIST_LIFE);
                let col = if r.chance(0.5) { c[6] } else { WHITE };
                let delay = r.range(0.0, 0.2);
                self.mist.add(x, y, vx, vy, MIST_R0, r1, life, col, MIST_A, delay);
            }
            for _ in 0..self.n[5] {
                let x = x0 + rg(&r, STAR_X);
                let y = -rg(&r, STAR_Y);
                let life = rg(&r, STAR_LIFE);
                let size = rg(&r, STAR_SIZE);
                let delay = r.range(0.05, 0.4);
                self.ps.spawn(P::STAR, x, y, 0.0, STAR_VY, life, c[6], size, delay, 0);
            }
            self.rings.add(x0, 0.0, BURST_RING.0, BURST_RING.1 * self.rk, BURST_RING.2, &RippleOpts { n: 2.0, gap: 3.0, k: 1.1, hot: 0.12, ..RippleOpts::DEFAULT });
        }
        // the whitewater surges on, boiling up foam at its front, then calms
        if self.crashed && t < CRASH + SURGE_WINDOW && r.chance(0.45 * (1.0 - (t - CRASH) / SURGE_WINDOW)) {
            let x = crest_x(t) + rg(&r, SURGE_X);
            let y = -rg(&r, SURGE_Y);
            let vx = rg(&r, SURGE_VX);
            let vy = -rg(&r, SURGE_VY);
            let r0 = r.range(0.9, 1.8);
            let r1 = rg(&r, SURGE_R1);
            let life = rg(&r, SURGE_LIFE);
            self.puff(x, y, vx, vy, r0, r1, life, 0.0);
        }
        if self.crashed && t < CRASH + SMIST_WINDOW && r.chance(0.12) {
            let x = crest_x(t) + rg(&r, SMIST_X);
            let y = -rg(&r, SMIST_Y);
            let vx = rg(&r, SMIST_VX);
            let vy = -rg(&r, SMIST_VY);
            let r1 = rg(&r, SMIST_R1);
            let life = rg(&r, SMIST_LIFE);
            self.mist.add(x, y, vx, vy, MIST_R0, r1, life, c[6], SMIST_A, 0.0);
        }
        let mut i = self.puffs.len();
        while i > 0 {
            i -= 1;
            let f = &mut self.puffs[i];
            if f.delay > 0.0 {
                f.delay -= dt;
                continue;
            }
            f.life -= dt;
            if f.life <= 0.0 {
                self.puffs.remove(i);
                continue;
            }
            f.vx -= f.vx * PUFF_DRAG * dt;
            f.vy += (PUFF_FALL - f.vy * PUFF_DRAG) * dt;
            f.x += f.vx * dt;
            f.y = js::min(f.y + f.vy * dt, -PUFF_FLOOR);
        }
        let mut i = self.plinks.len();
        while i > 0 {
            i -= 1;
            self.plinks[i].age += dt;
            if self.plinks[i].age > 0.12 {
                self.plinks.remove(i);
            }
        }
        let rings = &mut self.rings;
        let plinks = &mut self.plinks;
        self.drops.update_with(dt, |_, d| {
            rings.add(d.x, d.z, LAND_RING.0, LAND_RING.1 + d.s * LAND_RING.2, 0.3 + d.s * 0.1, &RippleOpts { n: 1.0, k: 0.9, hot: 0.05, ..RippleOpts::DEFAULT });
            plinks.push(Plink { x: d.x, y: d.z * SY, age: 0.0 });
        });
        self.rings.update(dt);
        self.mist.update(dt);
        self.ps.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }

    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let t = self.t;
        let fade = smooth(0.0, 0.25, t) * (1.0 - smooth(DUR - 0.7, DUR - 0.1, t));
        self.sea(p, fade);
        p.glowing(self.cg, |p| self.rings.draw(p, &self.c, -1.0));
        p.on(Layer::Base);
        p.glowing(0.0, |p| self.drops.draw(p, &self.c, Some(Pass::Back)));
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, hs, cg) = (self.t, self.hs, self.cg);
        let s = self.s;
        let c = &self.c;
        let fade = smooth(0.0, 0.25, t) * (1.0 - smooth(DUR - 0.7, DUR - 0.1, t));
        p.glowing(1.0, |p| {
        self.body(p, fade);
        self.curl(p);
        p.glowing(cg, |p| self.rings.draw(p, c, 1.0));
        // lace left on the water behind the surge, thinning out
        if self.crashed {
            p.glowing(0.0, |p| {
            let k = 1.0 - smooth(CRASH + 0.4, DUR - 0.15, t);
            let x0: f64 = -20.0;
            let x1 = crest_x(t) + 10.0;
            let mut xx = x0.floor();
            while xx < x1 {
                let x = xx + 0.5;
                let n = 1.0 - noise2(x * 0.35, t * 0.8, s + 7.0).abs() * 4.0;
                if n > 1.15 - k * 1.1 {
                    p.px(xx, 0.0, if n > 1.4 - k { WHITE } else { c[6] });
                }
                if n > 1.4 - k * 0.9 {
                    p.px(xx, 1.0, c[5]);
                }
                xx += 1.0;
            }
            });
        }
        p.glowing(0.0, |p| {
        for f in &self.puffs {
            if f.delay > 0.0 {
                continue;
            }
            let g = 1.0 - f.life / f.max;
            let r = (f.r0 + (f.r1 - f.r0) * ease::out_cubic(g)) * (1.0 - smooth(0.7, 1.0, g));
            if r > 0.6 {
                billow(p, f.x, f.y, r, c, 1.0);
            }
        }
        });
        for q in &self.plinks {
            if q.age < 0.06 {
                p.glowing(cg * (1.0 - q.age / 0.12), |p| p.px(q.x, q.y, WHITE));
            }
        }
        p.glowing(cg, |p| self.drops.draw(p, c, Some(Pass::Front)));
        // the crash: a white burst where the lip lands
        let f = (t - CRASH) / 0.08;
        if (0.0..1.0).contains(&f) {
            let [x0, _, _] = lip(1.0, CRASH - 1e-3, hs);
            let c6 = c[6];
            p.glowing(cg * (1.0 - f), |p| {
                p.circle(x0, -3.0, 8.0 * (1.0 - f * 0.4), WHITE, 1.0);
                p.ellipse(x0, 0.0, 14.0, 2.6, move |d: f64, _: f64| if d < 0.6 { WHITE } else { c6 }, 1.0);
            });
        }
        });
        // spray and glints
        p.on(Layer::Front);
        self.ps.draw(p, None);
        self.mist.draw(p, c[5], self.sg);
        // the whitewater lights the water round it
        if t >= CRASH {
            p.glow(crest_x(t), WASH_LIGHT.0, WASH_LIGHT.1, c[4], WASH_LIGHT.2 * (1.0 - smooth(CRASH, DUR - 0.3, t)) * self.swg);
        }
    }
}
