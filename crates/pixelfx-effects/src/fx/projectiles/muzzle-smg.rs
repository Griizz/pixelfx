// The flash lobes, spark, smoke wisp and casing recipes are adapted from Sprite Fusion's open-source
// muzzle-flash (https://www.spritefusion.com/pixel-art-vfx/muzzle-flash), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{casing, casing_reach, cloud, draw_casing, flash, flash_reach, flash_shape, spark, spark_r, visible, CloudOpts, CloudPuff, FlashShapeOpts};
use pixelfx::core::bounds::{flight, glow_reach, halo_reach, Fly};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "SMG burst",
        desc: "Sustained fire at twelve rounds a second: each shot a different spiky flash with a white core, sparks, smoke wisps piling up and drifting, brass casings bouncing on the floor.",
        tags: &["projectile", "muzzle", "gun", "automatic", "flash", "smoke", "casing", "directional", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "brass": ["#4a2e10", "#8c5c1c", "#d9a441", "#ffe39a"],
            "smoke": ["#26222e", "#3b3644", "#544e5e", "#6f6979", "#8c8596", "#aca5b5", "#cbc4d2"],
            "height": 26,
            "shots": 12,
            "flash_size": 1,
            "sparks": 3,
            "grains": 2,
            "smoke_density": 1,
            "casing": true,
            "flash_glow": 1,
            "sparks_glow": 1,
            "casings_glow": 1,
            "seed": 6
        }"##,
        steps: &[("flash_size", Step::Num(0.05)), ("smoke_density", Step::Num(0.1))],
        controls: &[
            Control { key: "height", label: "Muzzle height", group: "Gun", help: "How high the muzzle sits above the floor.", kind: ControlKind::Num { min: 10.0, max: 55.0, step: 1.0 } },
            Control { key: "shots", label: "Rounds per second", group: "Gun", help: "How fast the gun fires.", kind: ControlKind::Count { min: 3, max: 24 } },
            Control { key: "flash_size", label: "Flash size", group: "Flash", help: "Scale of every muzzle flash.", kind: ControlKind::Num { min: 0.6, max: 1.6, step: 0.05 } },
            Control::glow("flash_glow", "Flash"),
            Control { key: "sparks", label: "Sparks per shot", group: "Sparks", help: "Sparks spat forward with each shot.", kind: ControlKind::Count { min: 0, max: 3 } },
            Control { key: "grains", label: "Grains per shot", group: "Sparks", help: "Grains of unburnt powder that drop.", kind: ControlKind::Count { min: 0, max: 2 } },
            Control::glow("sparks_glow", "Sparks"),
            Control { key: "smoke_density", label: "Smoke density", group: "Smoke", help: "How thick the haze of wisps piles up.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "smoke", label: "Smoke colours", group: "Smoke", help: "Ramp of the smoke.", kind: ControlKind::Palette },
            Control { key: "casing", label: "Eject casings", group: "Casings", help: "Whether brass casings fly out and bounce.", kind: ControlKind::Flag },
            Control { key: "brass", label: "Brass colours", group: "Casings", help: "Ramp of the casings.", kind: ControlKind::Palette },
            Control::glow("casings_glow", "Casings"),
            Control { key: "palette", label: "Fire colours", group: "Colour", help: "Ramp of the flash and sparks, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const D: f64 = 1.0;
const ORIGIN_Y: f64 = 66.0;
const F1: f64 = 1.0 / 30.0;

// every live copy of every shot: f(s, age) for shot s of n fired at s * D / n, while age < life
fn shots(t: f64, d: f64, n: usize, life: f64, mut f: impl FnMut(usize, f64)) {
    for s in 0..n {
        let mut age = wrap(t - (s as f64 * d) / n as f64 + 1e-7, d);
        while age < life {
            f(s, age);
            age += d;
        }
    }
}

// what reaches: the haze each shot leaves (the wisps' speed, drag, drift, lift and size; the one out of the port
// starts behind), the flash (its tilt and size, the lobes' lengths), the sparks and grains (angle, speed, life; the
// grains are slower and live longer), the casing and the lights (their pop fades from `exp(-LIGHT_AT / LIGHT_TAU)`)
const HAZE_LIFE: [f64; 2] = [1.5, 2.2];
const HAZE_VX: [f64; 2] = [45.0, 100.0];
const PORT_VX: [f64; 2] = [-12.0, 6.0];
const HAZE_VY: [f64; 2] = [4.0, 16.0];
const PORT_VY: [f64; 2] = [14.0, 26.0];
const HAZE_DRAG: [f64; 2] = [3.2, 2.4];
const HAZE_DRIFT: [f64; 2] = [3.0, 7.0];
const HAZE_SWAY: f64 = 2.5;
const HAZE_LIFT: [f64; 2] = [9.0, 16.0];
const HAZE_R: [f64; 2] = [2.0, 4.5];
const HAZE_R0: [f64; 2] = [1.2, 1.0];
// how dense a wisp gets (the others', then the port's) and the power it fades out with
const HAZE_A: [f64; 2] = [0.34, 0.24];
const HAZE_FADE: f64 = 1.6;
const HAZE_AT: [f64; 3] = [3.0, -7.0, -2.0];
const TILT: [f64; 2] = [-0.06, 0.06];
const FLASH_SIZE: [f64; 2] = [0.95, 1.2];
const SPIKE: [f64; 2] = [12.0, 21.0];
const DIAG: [f64; 2] = [6.0, 11.0];
const CROSS: [f64; 2] = [4.0, 7.5];
const BACK: [f64; 2] = [2.5, 5.0];
const SPARK_AT: f64 = 2.0;
const SPARK_LIFE: [f64; 2] = [0.05, 0.16];
const SPARK_A: [f64; 2] = [-0.3, 0.3];
const SPARK_V: [f64; 2] = [170.0, 380.0];
const GRAIN_LIFE: f64 = 1.8;
const GRAIN_V: f64 = 0.5;
const SPARK_G: f64 = 420.0;
const SPARK_DRAG: f64 = 2.2;
const SPARK_LEN: f64 = 9.0;
const SHELL_AT: [f64; 2] = [-7.0, -1.0];
const SHELL_VX: [f64; 2] = [18.0, 48.0];
const SHELL_VY: [f64; 2] = [85.0, 135.0];
const SHELL_G: f64 = 850.0;
const SHELL_FLOOR: f64 = -0.5;
const SHELL_BOUNCE: f64 = 0.42;
const LIGHT_AT: f64 = 0.008;
const LIGHT_TAU: f64 = 0.03;
// (x, radius, strength): the floor under the muzzle, lit by every flash
const FLOOR_GLOW: [f64; 3] = [2.0, 12.0, 0.16];
// the most pixels that sit within one block of the halo's cells: a flash, a spark's line, a casing
const FLASH_PX: f64 = 160.0;
const SPARK_PX: f64 = 10.0;
const CASING_PX: f64 = 3.0;

// where a wisp is `a` seconds after it left: pushed forward by its launch, which the drag eats, pulled back by
// `drift`, swayed by `sway` (a sine, -1 to 1) and lifted by `lift`
#[allow(clippy::too_many_arguments)]
fn wisp_at(my: f64, port: bool, a: f64, vx: f64, vy: f64, drift: f64, sway: f64, lift: f64) -> [f64; 2] {
    let x = (if port { HAZE_AT[1] } else { 0.0 + HAZE_AT[0] }) + (vx * (1.0 - js::exp(-HAZE_DRAG[0] * a))) / HAZE_DRAG[0] - drift * a * a + sway * a * HAZE_SWAY;
    let y = (if port { my + HAZE_AT[2] } else { my }) + (vy * (1.0 - js::exp(-HAZE_DRAG[1] * a))) / HAZE_DRAG[1] - 0.5 * lift * a * a;
    [x, y]
}

// the haze (the wisps' ends, scanned over their life, held to the old canvas's top), the flash, the sparks, the
// casing and the lights
fn extent(o: &Opts) -> Extent {
    let my = -o.num("height");
    let top = -ORIGIN_Y + 1.0;
    let mut m = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for (port, vx, vy) in [(false, HAZE_VX, [HAZE_VY[0], HAZE_VY[1]]), (true, PORT_VX, PORT_VY)] {
        // a wisp is only drawn while it is dense enough
        let seen = visible(HAZE_LIFE[1], HAZE_A[usize::from(port)] * o.num("smoke_density"), HAZE_FADE);
        for vx in [vx[0] * if port { 1.0 } else { 0.6 }, vx[1]] {
            for vy in [-vy[0], -vy[1]] {
                for drift in HAZE_DRIFT {
                    for lift in HAZE_LIFT {
                        for sway in [-1.0, 1.0] {
                            for i in 0..=256 {
                                let [x, y] = wisp_at(my, port, seen * i as f64 / 256.0, vx, vy, drift, sway, lift);
                                m = [m[0].min(x), m[1].min(y), m[2].max(x), m[3].max(y)];
                            }
                        }
                    }
                }
            }
        }
    }
    // a puff whose top edge is past the old canvas's is not drawn
    let mut e = Extent::new(-m[0], -m[1], m[2], m[3]).intersect(Extent::new(f64::INFINITY, -(top + 1.0 + HAZE_R0[1]), f64::INFINITY, f64::INFINITY)).grow(HAZE_R0[0] + HAZE_R[1] + 1.0);
    let size = FLASH_SIZE[1] * o.num("flash_size");
    let flash = flash_reach(0.0, my, TILT, &FlashShapeOpts { size, spike: SPIKE, diag: DIAG, cross: CROSS, back: BACK, ..Default::default() });
    let (fg, sg, cg) = (o.num("flash_glow"), o.num("sparks_glow"), o.num("casings_glow"));
    e = e.union(flash).union(halo_reach(flash, FLASH_PX, fg));
    let spat = |life: f64, v: f64| Fly::at(SPARK_AT, my, life).polar(SPARK_A, [SPARK_V[0] * v, SPARK_V[1] * v]);
    if o.num("sparks") > 0.0 {
        let sparks = flight(&spat(SPARK_LIFE[1], 1.0), SPARK_G, SPARK_DRAG).grow(spark_r(SPARK_LEN));
        e = e.union(sparks).union(halo_reach(sparks, SPARK_PX, sg));
    }
    if o.num("grains") > 0.0 {
        e = e.union(flight(&spat(SPARK_LIFE[1] * GRAIN_LIFE, GRAIN_V), SPARK_G, SPARK_DRAG).grow(1.0));
    }
    if o.flag("casing") {
        let casing = casing_reach(SHELL_AT[0], my + SHELL_AT[1], [-SHELL_VX[1], -SHELL_VX[0]], [-SHELL_VY[1], -SHELL_VY[0]], SHELL_G, SHELL_FLOOR, SHELL_BOUNCE, D);
        e = e.union(casing).union(halo_reach(casing, CASING_PX, cg));
    }
    e.union(glow_reach(FLOOR_GLOW[0], 0.0, FLOOR_GLOW[1], FLOOR_GLOW[2] * js::exp(-LIGHT_AT / LIGHT_TAU) * fg))
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let f = fit(&o.ramp("palette"), 9);
    let b = fit(&o.ramp("brass"), 4);
    let sm = fit(&o.ramp("smoke"), 7);
    let s_ = o.num("seed");
    let h = o.num("height");
    let n = o.num("shots") as usize;
    let (flash_size, sparks, grains, haze) = (o.num("flash_size"), o.num("sparks") as usize, o.num("grains") as usize, o.num("smoke_density"));
    let (fg, sg, cg) = (o.num("flash_glow"), o.num("sparks_glow"), o.num("casings_glow"));
    let casings = o.flag("casing");
    let (mx, my) = (0.0, -h);
    let sp_cols = [f[7], f[6], f[4], f[3]];
    let top = -ORIGIN_Y + 1.0;
    // the latest shot's pop of light, for the smoke it lights up
    let mut pop: f64 = 0.0;
    shots(t, D, n, 0.2, |_, age| pop = js::max(pop, js::exp(-(age + 0.008) / 0.035)));

    // smoke: every shot leaves a few wisps that push forward, slow, swell and rise, piling up into a drifting haze
    let mut puffs = Vec::new();
    shots(t, D, n, 2.2, |s, age| {
        for j in 0..3 {
            let r = rng!(s_, s, j, 3);
            let life = r.range(HAZE_LIFE[0], HAZE_LIFE[1]);
            let dl = j as f64 * 0.03;
            if age < dl || age - dl >= life {
                continue;
            }
            let a = age - dl;
            let k = a / life;
            let port = j == 2;
            // a push forward that dies fast, then the warm gas lifts it and the air drifts it back over the gun
            let vx = if port { r.range(PORT_VX[0], PORT_VX[1]) } else { r.range(HAZE_VX[0], HAZE_VX[1]) * (1.0 - j as f64 * 0.4) };
            let vy = if port { -r.range(PORT_VY[0], PORT_VY[1]) } else { -r.range(HAZE_VY[0], HAZE_VY[1]) };
            let drift = r.range(HAZE_DRIFT[0], HAZE_DRIFT[1]);
            let phase = r.range(0.0, TAU);
            let lift = r.range(HAZE_LIFT[0], HAZE_LIFT[1]);
            let [x, y] = wisp_at(my, port, a, vx, vy, drift, js::sin(a * 2.1 + phase), lift);
            let rad = (if port { HAZE_R0[1] } else { HAZE_R0[0] }) + r.range(HAZE_R[0], HAZE_R[1]) * (1.0 - js::exp(-1.4 * a));
            if y - rad < top + 1.0 {
                continue;
            }
            let edge = js::min(1.0, (y - rad - top) / 12.0);
            puffs.push(CloudPuff {
                x,
                y,
                r: rad,
                a: js::min(1.0, a * 10.0) * js::pow(1.0 - k, HAZE_FADE) * (if port { HAZE_A[1] } else { HAZE_A[0] }) * edge * haze,
                b: clamp01(0.92 - k * 0.6),
                w: pop * js::exp(-js::hypot(x - mx, y - my) / 9.0),
            });
        }
    });
    let wr = [sm[0], mix(f[1], sm[1], 0.5), mix(f[2], sm[2], 0.4), f[3], f[4], f[5], f[7]];
    cloud(p, &puffs, &sm, &wr, CloudOpts { dens: 1.4, max: 0.7, lit: 1.3, ..Default::default() });

    // casings: thrown up and back out of the ejection port, tumbling, bouncing on the floor, then lying a moment
    shots(t, D, n, D, |s, age| {
        if !casings {
            return;
        }
        let r = rng!(s_, s, 7);
        let vx = -r.range(SHELL_VX[0], SHELL_VX[1]);
        let vy = -r.range(SHELL_VY[0], SHELL_VY[1]);
        let va = r.sign() * r.range(20.0, 32.0);
        let a0 = r.range(0.0, TAU);
        let k = casing(SHELL_AT[0], my + SHELL_AT[1], vx, vy, va, age, SHELL_G, SHELL_FLOOR, SHELL_BOUNCE, a0);
        p.glowing(cg, |p| draw_casing(p, &k, &b, clamp01((D - age) / 0.25)));
    });

    // the flash: a hero frame with a white core, then a cooler, smaller one; every shot its own shape
    shots(t, D, n, 2.0 * F1, |s, age| {
        let r = rng!(s_, s);
        let fr = if age < F1 { 1.0 } else { 2.0 };
        let tilt = r.range(TILT[0], TILT[1]);
        let opts = FlashShapeOpts { size: r.range(FLASH_SIZE[0], FLASH_SIZE[1]) * flash_size, spike: SPIKE, diag: DIAG, cross: CROSS, back: BACK, ..Default::default() };
        let l = flash_shape(&r, fr, opts);
        let c = if fr == 1.0 { [WHITE, f[7], f[6], f[3]] } else { [f[7], f[6], f[4], f[2]] };
        p.glowing(fg, |p| flash(p, mx, my, tilt, &l, &c, s as f64 * 7.0 + fr));
    });

    // sparks and unburnt grains spat forward with each shot, dropping as they slow
    shots(t, D, n, 0.3, |s, age| {
        for j in 0..5 {
            if (j < 3 && j >= sparks) || (j >= 3 && j - 3 >= grains) {
                continue;
            }
            let r = rng!(s_, s, j, 11);
            let life = r.range(SPARK_LIFE[0], SPARK_LIFE[1]) * (if j > 2 { GRAIN_LIFE } else { 1.0 });
            if age >= life {
                continue;
            }
            let a = r.range(SPARK_A[0], SPARK_A[1]);
            let sp = r.range(SPARK_V[0], SPARK_V[1]) * (if j > 2 { GRAIN_V } else { 1.0 });
            let [x, y] = fly(mx + SPARK_AT, my, js::cos(a) * sp, js::sin(a) * sp, age, SPARK_G, SPARK_DRAG);
            let [vx, vy] = fly_v(js::cos(a) * sp, js::sin(a) * sp, age, SPARK_G, SPARK_DRAG);
            if j > 2 {
                p.px(x, y, if age / life < 0.5 { f[6] } else { f[4] });
            } else {
                p.glowing(sg, |p| spark(p, x, y, vx, vy, 1.0 - age / life, &sp_cols, 0.011, SPARK_LEN));
            }
        }
    });

    // the floor under the muzzle has no drawn source: it stays a raw light at the flash's strength
    shots(t, D, n, 0.15, |_, age| {
        let k = js::exp(-(age + LIGHT_AT) / LIGHT_TAU);
        p.glow(mx + FLOOR_GLOW[0], 0.0, FLOOR_GLOW[1], f[4], FLOOR_GLOW[2] * k * fg);
    });
}
