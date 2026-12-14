// The flash lobes, spark, smoke and casing recipes are adapted from Sprite Fusion's open-source
// muzzle-flash (https://www.spritefusion.com/pixel-art-vfx/muzzle-flash), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{casing, casing_reach, cloud, corners, draw_casing, flash, flash_reach, flash_shape, puffs_reach, CloudOpts, FlashShapeOpts, Puffs, Smoke, SmokeAdd};
use pixelfx::core::bounds::{self, glow_reach, halo_reach, Fly};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Pistol shot",
        desc: "One pistol shot from a muzzle `height` px above the floor (the origin): a spiky white-cored flash, sparks, a curl of smoke hooking up and back, a casing that bounces and settles.",
        tags: &["projectile", "muzzle", "gun", "pistol", "flash", "smoke", "casing", "directional", "one-shot"],
        canvas: reach!(extent),
        duration: DURATION,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "brass": ["#4a2e10", "#8c5c1c", "#d9a441", "#ffe39a"],
            "smoke": ["#26222e", "#3b3644", "#544e5e", "#6f6979", "#8c8596", "#aca5b5", "#cbc4d2"],
            "height": 26,
            "flash_size": 1.15,
            "sparks": 6,
            "embers": 5,
            "smoke_wisps": 14,
            "smoke_size": 1,
            "casing": true,
            "flash_glow": 1,
            "sparks_glow": 1,
            "casing_glow": 1,
            "seed": 3
        }"##,
        steps: &[("flash_size", Step::Num(0.05)), ("smoke_size", Step::Num(0.1))],
        controls: &[
            Control { key: "height", label: "Muzzle height", group: "Gun", help: "How high the muzzle sits above the floor.", kind: ControlKind::Num { min: 10.0, max: 55.0, step: 1.0 } },
            Control { key: "flash_size", label: "Flash size", group: "Flash", help: "Scale of the spiky muzzle flash.", kind: ControlKind::Num { min: 0.6, max: 1.8, step: 0.05 } },
            Control::glow("flash_glow", "Flash"),
            Control { key: "sparks", label: "Sparks", group: "Sparks", help: "Sparks spat forward with the shot.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "embers", label: "Embers", group: "Sparks", help: "Grains of unburnt powder that drop.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control::glow("sparks_glow", "Sparks"),
            Control { key: "smoke_wisps", label: "Smoke wisps", group: "Smoke", help: "Wisps in the curl of smoke hooking up and back.", kind: ControlKind::Count { min: 1, max: 18 } },
            Control { key: "smoke_size", label: "Smoke size", group: "Smoke", help: "How big each wisp swells.", kind: ControlKind::Num { min: 0.5, max: 1.6, step: 0.1 } },
            Control { key: "smoke", label: "Smoke colours", group: "Smoke", help: "Ramp of the smoke.", kind: ControlKind::Palette },
            Control { key: "casing", label: "Eject casing", group: "Casing", help: "Whether a brass casing flies out and bounces.", kind: ControlKind::Flag },
            Control { key: "brass", label: "Brass colours", group: "Casing", help: "Ramp of the casing.", kind: ControlKind::Palette },
            Control::glow("casing_glow", "Casing"),
            Control { key: "palette", label: "Fire colours", group: "Colour", help: "Ramp of the flash and sparks, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const DURATION: f64 = 1.8;
const F1: f64 = 1.0 / 30.0;

// what reaches: the flash (its tilt, the lobes' lengths), the sparks and embers (angle, speed, life), the gas puff
// and the wisps (how fast, how big, how long they live, drag, rise; the wisps' speed, size, life and curl run from
// the first wisp to the last: base, how much it changes along them, jitter), the puff behind the muzzle, the casing
// and the lights
const MUZZLE_X: f64 = 3.0;
const TILT: [f64; 2] = [-0.05, 0.05];
const SPIKE: [f64; 2] = [15.0, 22.0];
const DIAG: [f64; 2] = [7.0, 12.0];
const CROSS: [f64; 2] = [4.5, 8.0];
const BACK: [f64; 2] = [3.0, 5.5];
const SPARK_A: [f64; 2] = [-0.3, 0.3];
const SPARK_V: [f64; 2] = [180.0, 400.0];
const SPARK_LIFE: [f64; 2] = [0.06, 0.16];
const EMBER_A: [f64; 2] = [-0.35, 0.25];
const EMBER_V: [f64; 2] = [60.0, 160.0];
const EMBER_LIFE: [f64; 2] = [0.25, 0.5];
const GAS_VX: [f64; 2] = [70.0, 120.0];
const GAS_VY: [f64; 2] = [-12.0, 6.0];
const GAS_R1: [f64; 2] = [4.5, 6.0];
const GAS_LIFE: [f64; 2] = [0.8, 1.05];
const GAS_DRAG: f64 = 3.5;
const GAS_RISE: f64 = 10.0;
const GAS_A: f64 = 0.55;
const WISP_X: f64 = 2.0;
const WISP_VX: [f64; 3] = [115.0, 75.0, 12.0];
const WISP_VY: [f64; 3] = [-6.0, -10.0, 5.0];
const WISP_R: [f64; 2] = [3.6, 2.6];
const WISP_JITTER: [f64; 2] = [0.75, 1.25];
const WISP_R0: f64 = 1.4;
const WISP_LIFE: [f64; 2] = [1.15, 0.3];
const WISP_DRAG: f64 = 2.2;
const WISP_RISE: f64 = 6.0;
const WISP_CURL: [f64; 3] = [-4.4, 1.8, 0.5];
const WISP_A: f64 = 0.62;
const WISP_BINS: usize = 8;
// (x, row off the muzzle, vx, vy, r1, life, rise)
const BACK_PUFF: [f64; 7] = [-7.0, -2.0, -6.0, -18.0, 4.0, 1.05, 8.0];
const BACK_A: f64 = 0.4;
const BACK_R0: f64 = 1.2;
const GAS_R0: f64 = 1.6;
const WISP_GROW: f64 = 1.6;
const SHELL_AT: [f64; 2] = [-7.0, -1.0];
const SHELL_VX: [f64; 2] = [25.0, 45.0];
const SHELL_VY: [f64; 2] = [95.0, 130.0];
const SHELL_G: f64 = 850.0;
const SHELL_FLOOR: f64 = -0.5;
const SHELL_BOUNCE: f64 = 0.42;
// the pop of light fades from `exp(-POP_AT / POP_TAU)`
const POP_AT: f64 = 0.008;
const POP_TAU: f64 = 0.035;
// (x, radius, strength): the floor under the muzzle, lit by the flash
const FLOOR_GLOW: [f64; 3] = [4.0, 16.0, 0.2];
// the most pixels that sit within one block of the halo's cells: the flash, a spark's line, a casing
const FLASH_PX: f64 = 200.0;
const SPARK_PX: f64 = 10.0;
const CASING_PX: f64 = 3.0;

// the flash and its sparks, the smoke, the casing and the lights (at the pop's strongest)
fn extent(o: &Opts) -> Extent {
    let my = -o.num("height");
    let (size, fg, sg, cg) = (o.num("flash_size"), o.num("flash_glow"), o.num("sparks_glow"), o.num("casing_glow"));
    let flash = flash_reach(0.0, my, TILT, &FlashShapeOpts { size, spike: SPIKE, diag: DIAG, cross: CROSS, back: BACK, ..Default::default() });
    let mut e = flash.union(halo_reach(flash, FLASH_PX, fg));
    if o.num("sparks") > 0.0 {
        let sparks = bounds::spark(&Fly::at(MUZZLE_X, my, SPARK_LIFE[1]).polar(SPARK_A, SPARK_V), 0.0);
        e = e.union(sparks).union(halo_reach(sparks, SPARK_PX, sg));
    }
    if o.num("embers") > 0.0 {
        let embers = bounds::ember(&Fly::at(MUZZLE_X, my, EMBER_LIFE[1]).polar(EMBER_A, EMBER_V), 1.0);
        e = e.union(embers).union(halo_reach(embers, 1.0, sg));
    }
    let gas = Puffs { x: [MUZZLE_X; 2], y: [my; 2], launch: corners(GAS_VX, GAS_VY), rise: [GAS_RISE; 2], drag: [GAS_DRAG; 2], curl: [0.0; 2], life: GAS_LIFE[1], a: GAS_A, r: [GAS_R0, GAS_R1[1], SmokeAdd::DEFAULT.grow] };
    e = e.union(puffs_reach(&gas));
    if o.num("smoke_wisps") > 0.0 {
        // the wisps change from the first to the last: look at them in slices of that, each with its own speed, curl and life
        let span = |f: &dyn Fn(f64) -> f64, k: [f64; 2], jitter: f64| {
            let (a, b) = (f(k[0]), f(k[1]));
            [a.min(b) - jitter, a.max(b) + jitter]
        };
        for i in 0..WISP_BINS {
            let k = [i as f64 / WISP_BINS as f64, (i + 1) as f64 / WISP_BINS as f64];
            let vx = span(&|k| WISP_VX[0] - WISP_VX[1] * k, k, WISP_VX[2]);
            let vy = span(&|k| WISP_VY[0] + WISP_VY[1] * k, k, WISP_VY[2]);
            let curl = span(&|k| WISP_CURL[0] + WISP_CURL[1] * k, k, WISP_CURL[2]);
            let r1 = (WISP_R[0] + WISP_R[1] * k[1]) * WISP_JITTER[1] * o.num("smoke_size");
            let life = WISP_LIFE[0] + WISP_LIFE[1] * k[1];
            let wisps = Puffs { x: [WISP_X; 2], y: [my; 2], launch: corners(vx, vy), rise: [WISP_RISE; 2], drag: [WISP_DRAG; 2], curl, life, a: WISP_A, r: [WISP_R0, r1.max(WISP_R0), WISP_GROW] };
            e = e.union(puffs_reach(&wisps));
        }
    }
    let back = Puffs { x: [BACK_PUFF[0]; 2], y: [my + BACK_PUFF[1]; 2], launch: vec![[BACK_PUFF[2], BACK_PUFF[3]]], rise: [BACK_PUFF[6]; 2], drag: [SmokeAdd::DEFAULT.drag; 2], curl: [0.0; 2], life: BACK_PUFF[5], a: BACK_A, r: [BACK_R0, BACK_PUFF[4], SmokeAdd::DEFAULT.grow] };
    e = e.union(puffs_reach(&back));
    if o.flag("casing") {
        let casing = casing_reach(SHELL_AT[0], my + SHELL_AT[1], [-SHELL_VX[1], -SHELL_VX[0]], [-SHELL_VY[1], -SHELL_VY[0]], SHELL_G, SHELL_FLOOR, SHELL_BOUNCE, DURATION);
        e = e.union(casing).union(halo_reach(casing, CASING_PX, cg));
    }
    e.union(glow_reach(FLOOR_GLOW[0], 0.0, FLOOR_GLOW[1], FLOOR_GLOW[2] * js::exp(-POP_AT / POP_TAU) * fg))
}

struct Shell {
    vx: f64,
    vy: f64,
    va: f64,
    a0: f64,
}

struct MuzzlePistol {
    f: Vec<u32>,
    b: Vec<u32>,
    sm: Vec<u32>,
    my: f64,
    seed: f64,
    ps: Particles,
    smoke: Smoke,
    shape_seed: f64,
    tilt: f64,
    flash_size: f64,
    casing: bool,
    flash_glow: f64,
    casing_glow: f64,
    shell: Shell,
    t: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let f = fit(&o.ramp("palette"), 9);
    let b = fit(&o.ramp("brass"), 4);
    let sm = fit(&o.ramp("smoke"), 7);
    let my = -o.num("height");
    let (flash_size, casing) = (o.num("flash_size"), o.flag("casing"));
    let r = Rng::new(o.num("seed"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![f[7], f[6], f[4], f[3]]), ..Default::default() });
    ps.glow[P::SPARK as usize] = o.num("sparks_glow");
    ps.glow[P::EMBER as usize] = o.num("sparks_glow");
    let mut smoke = Smoke::new(r.clone());
    // the flash's shape, fixed for this shot
    let shape_seed = r.int(0.0, 1e6);
    let tilt = r.range(TILT[0], TILT[1]);
    // sparks spat forward, a few grains of unburnt powder that drop
    for _ in 0..o.num("sparks") as usize {
        let a = r.range(SPARK_A[0], SPARK_A[1]);
        let sp = r.range(SPARK_V[0], SPARK_V[1]);
        let life = r.range(SPARK_LIFE[0], SPARK_LIFE[1]);
        ps.spawn(P::SPARK, MUZZLE_X, my, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
    }
    for _ in 0..o.num("embers") as usize {
        let a = r.range(EMBER_A[0], EMBER_A[1]);
        let sp = r.range(EMBER_V[0], EMBER_V[1]);
        let life = r.range(EMBER_LIFE[0], EMBER_LIFE[1]);
        ps.spawn(P::EMBER, MUZZLE_X, my, js::cos(a) * sp, js::sin(a) * sp, life, f[5], 1.0, 0.0, 0);
    }
    // a puff of gas forward, then a chain of wisps that push out, slow and curl up and back over the muzzle
    for i in 0..3 {
        smoke.add(SmokeAdd {
            x: MUZZLE_X,
            y: my,
            vx: r.range(GAS_VX[0], GAS_VX[1]),
            vy: r.range(GAS_VY[0], GAS_VY[1]),
            r0: GAS_R0,
            r1: r.range(GAS_R1[0], GAS_R1[1]),
            life: r.range(GAS_LIFE[0], GAS_LIFE[1]),
            a: GAS_A,
            drag: GAS_DRAG,
            rise: GAS_RISE,
            warm: 0.9,
            delay: i as f64 * 0.012,
            ..SmokeAdd::DEFAULT
        });
    }
    let wisps = o.num("smoke_wisps") as usize;
    let smoke_size = o.num("smoke_size");
    for i in 0..wisps {
        let k = i as f64 / (wisps - 1).max(1) as f64;
        smoke.add(SmokeAdd {
            x: WISP_X,
            y: my,
            vx: WISP_VX[0] - WISP_VX[1] * k + r.range(-WISP_VX[2], WISP_VX[2]),
            vy: WISP_VY[0] + WISP_VY[1] * k + r.range(-WISP_VY[2], WISP_VY[2]),
            r0: WISP_R0,
            r1: (WISP_R[0] + k * WISP_R[1]) * r.range(WISP_JITTER[0], WISP_JITTER[1]) * smoke_size,
            life: WISP_LIFE[0] + k * WISP_LIFE[1],
            a: WISP_A,
            b: r.range(0.85, 1.0),
            drag: WISP_DRAG,
            rise: WISP_RISE,
            curl: WISP_CURL[0] + k * WISP_CURL[1] + r.range(-WISP_CURL[2], WISP_CURL[2]),
            grow: WISP_GROW,
            warm: 0.7,
            delay: 0.02 + i as f64 * 0.022,
        });
    }
    smoke.add(SmokeAdd { x: BACK_PUFF[0], y: my + BACK_PUFF[1], vx: BACK_PUFF[2], vy: BACK_PUFF[3], r0: BACK_R0, r1: BACK_PUFF[4], life: BACK_PUFF[5], a: BACK_A, rise: BACK_PUFF[6], delay: 0.03, ..SmokeAdd::DEFAULT });
    let shell = Shell { vx: -r.range(SHELL_VX[0], SHELL_VX[1]), vy: -r.range(SHELL_VY[0], SHELL_VY[1]), va: r.sign() * r.range(22.0, 32.0), a0: r.range(0.0, 6.28) };
    Box::new(MuzzlePistol { f, b, sm, my, seed: o.num("seed"), ps, smoke, shape_seed, tilt, flash_size, casing, flash_glow: o.num("flash_glow"), casing_glow: o.num("casing_glow"), shell, t: 0.0 })
}

impl Sim for MuzzlePistol {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        self.ps.update(dt);
        self.smoke.update(dt);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (f, sm, my, t) = (&self.f, &self.sm, self.my, self.t);
        let pop = js::exp(-(t + POP_AT) / POP_TAU);
        let mut list = self.smoke.puffs();
        for q in list.iter_mut() {
            q.w *= 0.4 + pop;
        }
        let wr = [sm[0], mix(f[1], sm[1], 0.5), mix(f[2], sm[2], 0.4), f[3], f[4], f[5], f[7]];
        cloud(p, &list, sm, &wr, CloudOpts { dens: 1.5, max: 0.8, lit: 1.4, ..Default::default() });
        // the casing: out of the port, up and back, tumbling, a bounce or two, then it lies there and fades
        if t < DURATION && self.casing {
            let s = &self.shell;
            let k = casing(SHELL_AT[0], my + SHELL_AT[1], s.vx, s.vy, s.va, t, SHELL_G, SHELL_FLOOR, SHELL_BOUNCE, s.a0);
            p.glowing(self.casing_glow, |p| draw_casing(p, &k, &self.b, js::min(1.0, (DURATION - 0.05 - t) / 0.3)));
        }
        // the flash: the hero frame with a white core, then one cooler, smaller frame
        if t < 2.0 * F1 {
            let fr = if t < F1 { 1.0 } else { 2.0 };
            let l = flash_shape(
                &rng!(self.shape_seed),
                fr,
                FlashShapeOpts { size: self.flash_size, spike: SPIKE, diag: DIAG, cross: CROSS, back: BACK, ..Default::default() },
            );
            let c = if fr == 1.0 { [WHITE, f[7], f[6], f[3]] } else { [f[7], f[6], f[4], f[2]] };
            p.glowing(self.flash_glow, |p| flash(p, 0.0, my, self.tilt, &l, &c, fr + self.seed));
        }
        p.glowing(1.0, |p| self.ps.draw(p, None));
        // the floor under the muzzle has no drawn source: it stays a raw light at the flash's strength
        p.glow(FLOOR_GLOW[0], 0.0, FLOOR_GLOW[1], f[4], FLOOR_GLOW[2] * pop * self.flash_glow);
    }
}
