// The flash lobes, spark, smoke wisp and casing recipes are adapted from Sprite Fusion's open-source
// muzzle-flash (https://www.spritefusion.com/pixel-art-vfx/muzzle-flash), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{casing, cloud, draw_casing, flash, flash_shape, spark, CloudOpts, CloudPuff, FlashShapeOpts};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "SMG burst",
        desc: "Sustained fire at twelve rounds a second: each shot a different spiky flash with a white core, sparks, smoke wisps piling up and drifting, brass casings bouncing on the floor.",
        tags: &["projectile", "muzzle", "gun", "automatic", "flash", "smoke", "casing", "directional", "loop"],
        size: [112.0, 72.0],
        origin: [56.0, ORIGIN_Y],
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
            "glow": 1,
            "seed": 6
        }"##,
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        steps: &[("flash_size", Step::Num(0.05)), ("smoke_density", Step::Num(0.1)), ("glow", Step::Num(0.1))],
        controls: &[
            Control { key: "height", label: "Muzzle height", group: "Gun", help: "How high the muzzle sits above the floor.", kind: ControlKind::Num { min: 10.0, max: 55.0, step: 1.0 } },
            Control { key: "shots", label: "Rounds per second", group: "Gun", help: "How fast the gun fires.", kind: ControlKind::Count { min: 3, max: 24 } },
            Control { key: "flash_size", label: "Flash size", group: "Flash", help: "Scale of every muzzle flash.", kind: ControlKind::Num { min: 0.6, max: 1.6, step: 0.05 } },
            Control { key: "glow", label: "Glow", group: "Flash", help: "Strength of the light each shot casts.", kind: ControlKind::Num { min: 0.0, max: 1.5, step: 0.1 } },
            Control { key: "sparks", label: "Sparks per shot", group: "Sparks", help: "Sparks spat forward with each shot.", kind: ControlKind::Count { min: 0, max: 3 } },
            Control { key: "grains", label: "Grains per shot", group: "Sparks", help: "Grains of unburnt powder that drop.", kind: ControlKind::Count { min: 0, max: 2 } },
            Control { key: "smoke_density", label: "Smoke density", group: "Smoke", help: "How thick the haze of wisps piles up.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "smoke", label: "Smoke colours", group: "Smoke", help: "Ramp of the smoke.", kind: ControlKind::Palette },
            Control { key: "casing", label: "Eject casings", group: "Casings", help: "Whether brass casings fly out and bounce.", kind: ControlKind::Flag },
            Control { key: "brass", label: "Brass colours", group: "Casings", help: "Ramp of the casings.", kind: ControlKind::Palette },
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

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let f = fit(&o.ramp("palette"), 9);
    let b = fit(&o.ramp("brass"), 4);
    let sm = fit(&o.ramp("smoke"), 7);
    let s_ = o.num("seed");
    let h = o.num("height");
    let n = o.num("shots") as usize;
    let (flash_size, sparks, grains, haze, glow) = (o.num("flash_size"), o.num("sparks") as usize, o.num("grains") as usize, o.num("smoke_density"), o.num("glow"));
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
            let life = r.range(1.5, 2.2);
            let dl = j as f64 * 0.03;
            if age < dl || age - dl >= life {
                continue;
            }
            let a = age - dl;
            let k = a / life;
            let port = j == 2;
            // a push forward that dies fast, then the warm gas lifts it and the air drifts it back over the gun
            let vx = if port { r.range(-12.0, 6.0) } else { r.range(45.0, 100.0) * (1.0 - j as f64 * 0.4) };
            let vy = if port { -r.range(14.0, 26.0) } else { -r.range(4.0, 16.0) };
            let x = (if port { -7.0 } else { mx + 3.0 }) + (vx * (1.0 - js::exp(-3.2 * a))) / 3.2 - r.range(3.0, 7.0) * a * a + js::sin(a * 2.1 + r.range(0.0, TAU)) * a * 2.5;
            let y = (if port { my - 2.0 } else { my }) + (vy * (1.0 - js::exp(-2.4 * a))) / 2.4 - 0.5 * r.range(9.0, 16.0) * a * a;
            let rad = (if port { 1.0 } else { 1.2 }) + r.range(2.0, 4.5) * (1.0 - js::exp(-1.4 * a));
            if y - rad < top + 1.0 {
                continue;
            }
            let edge = js::min(1.0, (y - rad - top) / 12.0);
            puffs.push(CloudPuff {
                x,
                y,
                r: rad,
                a: js::min(1.0, a * 10.0) * js::pow(1.0 - k, 1.6) * (if port { 0.24 } else { 0.34 }) * edge * haze,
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
        let vx = -r.range(18.0, 48.0);
        let vy = -r.range(85.0, 135.0);
        let va = r.sign() * r.range(20.0, 32.0);
        let a0 = r.range(0.0, TAU);
        let k = casing(-7.0, my - 1.0, vx, vy, va, age, 850.0, -0.5, 0.42, a0);
        draw_casing(p, &k, &b, clamp01((D - age) / 0.25));
    });

    // the flash: a hero frame with a white core, then a cooler, smaller one; every shot its own shape
    shots(t, D, n, 2.0 * F1, |s, age| {
        let r = rng!(s_, s);
        let fr = if age < F1 { 1.0 } else { 2.0 };
        let tilt = r.range(-0.06, 0.06);
        let opts = FlashShapeOpts { size: r.range(0.95, 1.2) * flash_size, spike: [12.0, 21.0], diag: [6.0, 11.0], cross: [4.0, 7.5], back: [2.5, 5.0], ..Default::default() };
        let l = flash_shape(&r, fr, opts);
        let c = if fr == 1.0 { [WHITE, f[7], f[6], f[3]] } else { [f[7], f[6], f[4], f[2]] };
        flash(p, mx, my, tilt, &l, &c, s as f64 * 7.0 + fr);
    });

    // sparks and unburnt grains spat forward with each shot, dropping as they slow
    shots(t, D, n, 0.3, |s, age| {
        for j in 0..5 {
            if (j < 3 && j >= sparks) || (j >= 3 && j - 3 >= grains) {
                continue;
            }
            let r = rng!(s_, s, j, 11);
            let life = r.range(0.05, 0.16) * (if j > 2 { 1.8 } else { 1.0 });
            if age >= life {
                continue;
            }
            let a = r.range(-0.3, 0.3);
            let sp = r.range(170.0, 380.0) * (if j > 2 { 0.5 } else { 1.0 });
            let [x, y] = fly(mx + 2.0, my, js::cos(a) * sp, js::sin(a) * sp, age, 420.0, 2.2);
            let [vx, vy] = fly_v(js::cos(a) * sp, js::sin(a) * sp, age, 420.0, 2.2);
            if j > 2 {
                p.px(x, y, if age / life < 0.5 { f[6] } else { f[4] });
            } else {
                spark(p, x, y, vx, vy, 1.0 - age / life, &sp_cols, 0.45, 0.011, 9.0);
            }
        }
    });

    // light: a hot pop at the muzzle on every shot, the floor and smoke catching it
    shots(t, D, n, 0.15, |_, age| {
        let k = js::exp(-(age + 0.008) / 0.03);
        p.glow(mx + 4.0, my, 26.0, f[4], 0.8 * k * glow);
        p.glow(mx + 2.0, my, 7.0, WHITE, 0.45 * k * glow);
        p.glow(mx + 2.0, 0.0, 12.0, f[4], 0.16 * k * glow);
    });
}
