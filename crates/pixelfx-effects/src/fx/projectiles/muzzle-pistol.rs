// The flash lobes, spark, smoke and casing recipes are adapted from Sprite Fusion's open-source
// muzzle-flash (https://www.spritefusion.com/pixel-art-vfx/muzzle-flash), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{casing, cloud, draw_casing, flash, flash_shape, CloudOpts, FlashShapeOpts, Smoke, SmokeAdd};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Pistol shot",
        desc: "One pistol shot from a muzzle `height` px above the floor (the origin): a spiky white-cored flash, sparks, a curl of smoke hooking up and back, a casing that bounces and settles.",
        tags: &["projectile", "muzzle", "gun", "pistol", "flash", "smoke", "casing", "directional", "one-shot"],
        size: [96.0, 72.0],
        origin: [44.0, 66.0],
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
            "glow": 1,
            "seed": 3
        }"##,
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        steps: &[("flash_size", Step::Num(0.05)), ("smoke_size", Step::Num(0.1)), ("glow", Step::Num(0.1))],
        controls: &[
            Control { key: "height", label: "Muzzle height", group: "Gun", help: "How high the muzzle sits above the floor.", kind: ControlKind::Num { min: 10.0, max: 55.0, step: 1.0 } },
            Control { key: "flash_size", label: "Flash size", group: "Flash", help: "Scale of the spiky muzzle flash.", kind: ControlKind::Num { min: 0.6, max: 1.8, step: 0.05 } },
            Control { key: "glow", label: "Glow", group: "Flash", help: "Strength of the light the shot casts.", kind: ControlKind::Num { min: 0.0, max: 1.5, step: 0.1 } },
            Control { key: "sparks", label: "Sparks", group: "Sparks", help: "Sparks spat forward with the shot.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "embers", label: "Embers", group: "Sparks", help: "Grains of unburnt powder that drop.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "smoke_wisps", label: "Smoke wisps", group: "Smoke", help: "Wisps in the curl of smoke hooking up and back.", kind: ControlKind::Count { min: 1, max: 18 } },
            Control { key: "smoke_size", label: "Smoke size", group: "Smoke", help: "How big each wisp swells.", kind: ControlKind::Num { min: 0.5, max: 1.6, step: 0.1 } },
            Control { key: "smoke", label: "Smoke colours", group: "Smoke", help: "Ramp of the smoke.", kind: ControlKind::Palette },
            Control { key: "casing", label: "Eject casing", group: "Casing", help: "Whether a brass casing flies out and bounces.", kind: ControlKind::Flag },
            Control { key: "brass", label: "Brass colours", group: "Casing", help: "Ramp of the casing.", kind: ControlKind::Palette },
            Control { key: "palette", label: "Fire colours", group: "Colour", help: "Ramp of the flash and sparks, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const DURATION: f64 = 1.8;
const F1: f64 = 1.0 / 30.0;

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
    glow: f64,
    shell: Shell,
    t: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let f = fit(&o.ramp("palette"), 9);
    let b = fit(&o.ramp("brass"), 4);
    let sm = fit(&o.ramp("smoke"), 7);
    let my = -o.num("height");
    let (flash_size, casing, glow) = (o.num("flash_size"), o.flag("casing"), o.num("glow"));
    let r = Rng::new(o.num("seed"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![f[7], f[6], f[4], f[3]]), ..Default::default() });
    let mut smoke = Smoke::new(r.clone());
    // the flash's shape, fixed for this shot
    let shape_seed = r.int(0.0, 1e6);
    let tilt = r.range(-0.05, 0.05);
    // sparks spat forward, a few grains of unburnt powder that drop
    for _ in 0..o.num("sparks") as usize {
        let a = r.range(-0.3, 0.3);
        let sp = r.range(180.0, 400.0);
        let life = r.range(0.06, 0.16);
        ps.spawn(P::SPARK, 3.0, my, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
    }
    for _ in 0..o.num("embers") as usize {
        let a = r.range(-0.35, 0.25);
        let sp = r.range(60.0, 160.0);
        let life = r.range(0.25, 0.5);
        ps.spawn(P::EMBER, 3.0, my, js::cos(a) * sp, js::sin(a) * sp, life, f[5], 1.0, 0.0, 0);
    }
    // a puff of gas forward, then a chain of wisps that push out, slow and curl up and back over the muzzle
    for i in 0..3 {
        smoke.add(SmokeAdd {
            x: 3.0,
            y: my,
            vx: r.range(70.0, 120.0),
            vy: r.range(-12.0, 6.0),
            r0: 1.6,
            r1: r.range(4.5, 6.0),
            life: r.range(0.8, 1.05),
            a: 0.55,
            drag: 3.5,
            rise: 10.0,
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
            x: 2.0,
            y: my,
            vx: 115.0 - 75.0 * k + r.range(-12.0, 12.0),
            vy: -6.0 - 10.0 * k + r.range(-5.0, 5.0),
            r0: 1.4,
            r1: (3.6 + k * 2.6) * r.range(0.75, 1.25) * smoke_size,
            life: 1.15 + k * 0.3,
            a: 0.62,
            b: r.range(0.85, 1.0),
            drag: 2.2,
            rise: 6.0,
            curl: -4.4 + k * 1.8 + r.range(-0.5, 0.5),
            grow: 1.6,
            warm: 0.7,
            delay: 0.02 + i as f64 * 0.022,
        });
    }
    smoke.add(SmokeAdd { x: -7.0, y: my - 2.0, vx: -6.0, vy: -18.0, r0: 1.2, r1: 4.0, life: 1.05, a: 0.4, rise: 8.0, delay: 0.03, ..SmokeAdd::DEFAULT });
    let shell = Shell { vx: -r.range(25.0, 45.0), vy: -r.range(95.0, 130.0), va: r.sign() * r.range(22.0, 32.0), a0: r.range(0.0, 6.28) };
    Box::new(MuzzlePistol { f, b, sm, my, seed: o.num("seed"), ps, smoke, shape_seed, tilt, flash_size, casing, glow, shell, t: 0.0 })
}

impl Sim for MuzzlePistol {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        self.ps.update(dt);
        self.smoke.update(dt);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (f, sm, my, t) = (&self.f, &self.sm, self.my, self.t);
        let pop = js::exp(-(t + 0.008) / 0.035);
        let mut list = self.smoke.puffs();
        for q in list.iter_mut() {
            q.w *= 0.4 + pop;
        }
        let wr = [sm[0], mix(f[1], sm[1], 0.5), mix(f[2], sm[2], 0.4), f[3], f[4], f[5], f[7]];
        cloud(p, &list, sm, &wr, CloudOpts { dens: 1.5, max: 0.8, lit: 1.4, ..Default::default() });
        // the casing: out of the port, up and back, tumbling, a bounce or two, then it lies there and fades
        if t < DURATION && self.casing {
            let s = &self.shell;
            draw_casing(p, &casing(-7.0, my - 1.0, s.vx, s.vy, s.va, t, 850.0, -0.5, 0.42, s.a0), &self.b, js::min(1.0, (DURATION - 0.05 - t) / 0.3));
        }
        // the flash: the hero frame with a white core, then one cooler, smaller frame
        if t < 2.0 * F1 {
            let fr = if t < F1 { 1.0 } else { 2.0 };
            let l = flash_shape(
                &rng!(self.shape_seed),
                fr,
                FlashShapeOpts { size: self.flash_size, spike: [15.0, 22.0], diag: [7.0, 12.0], cross: [4.5, 8.0], back: [3.0, 5.5], ..Default::default() },
            );
            let c = if fr == 1.0 { [WHITE, f[7], f[6], f[3]] } else { [f[7], f[6], f[4], f[2]] };
            flash(p, 0.0, my, self.tilt, &l, &c, fr + self.seed);
        }
        self.ps.draw(p, None);
        // light: the pop, its warm pool, a touch on the floor below
        let gl = self.glow;
        p.glow(4.0, my, 30.0, f[4], 0.85 * pop * gl);
        p.glow(2.0, my, 8.0, WHITE, 0.5 * pop * gl);
        p.glow(4.0, 0.0, 16.0, f[4], 0.2 * pop * gl);
    }
}
