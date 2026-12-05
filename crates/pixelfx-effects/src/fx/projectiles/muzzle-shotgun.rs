// The flash lobes, spark, smoke and casing recipes are adapted from Sprite Fusion's open-source
// muzzle-flash (https://www.spritefusion.com/pixel-art-vfx/muzzle-flash), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{casing, cloud, flash, CloudOpts, Lobe, Smoke, SmokeAdd};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Shotgun blast",
        desc: "A shotgun blast from a muzzle `height` px above the floor (the origin): a wide ragged fan of flame, pellet streaks, a heavy rolling smoke cloud, a red shell kicked out on the pump.",
        tags: &["projectile", "muzzle", "gun", "shotgun", "flash", "smoke", "casing", "directional", "one-shot"],
        size: [SIZE_W, 88.0],
        origin: [ORIGIN_X, 82.0],
        duration: DURATION,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "smoke": ["#221e2a", "#36313f", "#4e4858", "#6a6474", "#888192", "#a8a1b1", "#c8c1cf"],
            "shell": ["#4a0f14", "#9a1e22", "#d8423a", "#8c5c1c", "#e9b54a"],
            "height": 26,
            "seed": 5
        }"##,
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const SIZE_W: f64 = 160.0;
const ORIGIN_X: f64 = 44.0;
const DURATION: f64 = 3.2;
const F1: f64 = 1.0 / 30.0;

// the fan: a fat fireball at the muzzle and a spray of ragged tongues across the cone, each its own length
fn fan(r: &[f64], f: f64) -> Vec<Lobe> {
    let k = if f == 1.0 {
        1.0
    } else if f == 2.0 {
        0.82
    } else {
        0.55
    };
    let w = if f == 1.0 { 1.0 } else { 1.25 };
    let mut l = vec![Lobe { off: 0.5, a: 0.0, len: 11.0 * k, wid: 3.6 * w, core: 0.5 }];
    for i in 0..9 {
        let u = i as f64 / 8.0 - 0.5;
        let a = u * 1.15 + r[i * 3] * 0.12;
        let len = (17.0 + 11.0 * (1.0 - u.abs() * 1.4) + r[i * 3 + 1] * 7.0) * k;
        l.push(Lobe { off: 2.0, a, len, wid: (1.7 + r[i * 3 + 2]) * w, core: if f == 1.0 { 0.32 } else { 0.0 } });
    }
    if f == 1.0 {
        for s in [-1.0, 1.0] {
            l.push(Lobe { off: 1.0, a: s * (1.6 + r[27 + usize::from(s > 0.0)] * 0.4), len: 5.0 + r[29] * 3.0, wid: 1.2, core: 0.0 });
        }
    }
    l
}

struct Pellet {
    a: f64,
    v: f64,
    d0: f64,
}

struct Shell {
    t0: f64,
    vx: f64,
    vy: f64,
    va: f64,
    a0: f64,
}

struct MuzzleShotgun {
    f: Vec<u32>,
    sm: Vec<u32>,
    sh: Vec<u32>,
    my: f64,
    ps: Particles,
    smoke: Smoke,
    right: f64,
    jit: Vec<f64>,
    pellets: Vec<Pellet>,
    shell: Shell,
    t: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let f = fit(&o.ramp("palette"), 9);
    let sm = fit(&o.ramp("smoke"), 7);
    let sh = fit(&o.ramp("shell"), 5);
    let my = -o.num("height");
    let r = Rng::new(o.num("seed"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![f[7], f[6], f[4], f[3]]), ..Default::default() });
    let mut smoke = Smoke::new(r.clone());
    let right = SIZE_W - ORIGIN_X - 2.0;
    let jit: Vec<f64> = (0..32).map(|_| r.next()).collect();
    // pellets: a tight spray, gone off the canvas in a few frames, each dragging a hot streak
    let pellets: Vec<Pellet> = (0..10).map(|_| Pellet { a: r.range(-0.13, 0.13), v: r.range(900.0, 1150.0), d0: r.range(0.0, 4.0) }).collect();
    // sparks and burning wad, flung wide
    for _ in 0..16 {
        let a = r.range(-0.55, 0.55);
        let sp = r.range(180.0, 460.0);
        let life = r.range(0.08, 0.3);
        ps.spawn(P::SPARK, 4.0, my, js::cos(a) * sp, js::sin(a) * sp - 20.0, life, WHITE, 1.0, 0.0, 0);
    }
    for _ in 0..7 {
        let a = r.range(-0.5, 0.3);
        let sp = r.range(70.0, 200.0);
        let life = r.range(0.4, 0.9);
        ps.spawn(P::EMBER, 4.0, my, js::cos(a) * sp, js::sin(a) * sp, life, f[5], 1.0, 0.0, 0);
    }
    // the smoke: a heavy shove of gas forward that slows, rolls, swells and lifts; the first of it lit by the blast
    for i in 0..26 {
        let a = r.range(-0.45, 0.35);
        let sp = r.range(60.0, 230.0) * (if i < 8 { 1.15 } else { 0.8 });
        smoke.add(SmokeAdd {
            x: 4.0 + r.range(0.0, 4.0),
            y: my + r.range(-1.5, 1.5),
            vx: js::cos(a) * sp,
            vy: js::sin(a) * sp,
            r0: r.range(2.5, 3.5),
            r1: r.range(7.0, 12.5),
            life: r.range(2.1, 2.9),
            a: r.range(0.55, 0.72),
            b: r.range(0.9, 1.0),
            drag: r.range(2.6, 3.6),
            rise: r.range(9.0, 15.0),
            grow: r.range(1.8, 2.8),
            warm: 1.0,
            delay: r.range(0.0, 0.04),
            ..SmokeAdd::DEFAULT
        });
    }
    for i in 0..6 {
        smoke.add(SmokeAdd {
            x: 2.0,
            y: my,
            vx: r.range(15.0, 50.0),
            vy: -r.range(10.0, 25.0),
            r0: 1.5,
            r1: r.range(4.0, 6.0),
            life: r.range(1.8, 2.4),
            a: 0.5,
            b: 1.0,
            drag: 2.0,
            rise: 10.0,
            curl: -r.range(1.5, 3.0),
            warm: 0.6,
            delay: 0.08 + i as f64 * 0.05,
            ..SmokeAdd::DEFAULT
        });
    }
    // the pump throws the spent shell a beat later
    let shell = Shell { t0: 0.42, vx: -r.range(30.0, 55.0), vy: -r.range(110.0, 150.0), va: r.sign() * r.range(16.0, 24.0), a0: r.range(0.0, 6.28) };
    Box::new(MuzzleShotgun { f, sm, sh, my, ps, smoke, right, jit, pellets, shell, t: 0.0 })
}

impl Sim for MuzzleShotgun {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        self.ps.update(dt);
        self.smoke.update(dt);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (f, sm, sh, my, t) = (&self.f, &self.sm, &self.sh, self.my, self.t);
        let pop = js::exp(-(t + 0.008) / 0.05);
        let mut list = self.smoke.puffs();
        for q in list.iter_mut() {
            q.w *= 0.25 + pop * 1.2;
        }
        let wr = [sm[0], mix(f[1], sm[1], 0.5), mix(f[2], sm[2], 0.4), f[3], f[4], f[5], f[7]];
        cloud(p, &list, sm, &wr, CloudOpts { dens: 1.4, max: 0.86, lit: 1.4, ..Default::default() });

        // the shell: red hull, brass head, tumbling up and back, bouncing, lying a moment
        let s = &self.shell;
        if t > s.t0 && t < DURATION - 0.05 {
            let k = casing(-9.0, my, s.vx, s.vy, s.va, t - s.t0, 850.0, -1.0, 0.35, s.a0);
            let ca = js::cos(k.a);
            let sa = js::sin(k.a);
            let fade = clamp01((DURATION - 0.05 - t) / 0.3);
            let mut d = -1.5;
            while d <= 1.5 {
                let col = if d > 0.8 {
                    if d > 1.2 {
                        sh[4]
                    } else {
                        sh[3]
                    }
                } else if d > -0.6 {
                    sh[2]
                } else {
                    sh[1]
                };
                p.dot(k.x + ca * d, k.y + sa * d - 0.5, col, fade);
                d += 0.5;
            }
            let mut d = -1.0;
            while d <= 1.0 {
                p.dot(k.x + ca * d - sa, k.y + sa * d + ca - 0.5, if d > 0.6 { sh[3] } else { sh[0] }, fade);
                d += 0.5;
            }
            if k.hit >= 0.0 && k.hit < 0.07 {
                p.glow(k.x, k.y, 5.0, sh[4], 0.5 * (1.0 - k.hit / 0.07));
            }
        }

        // the flash: a white-hot hero frame, then the fan cooling and spreading as the gas balloons
        if t < 3.0 * F1 {
            let fr = if t < F1 {
                1.0
            } else if t < 2.0 * F1 {
                2.0
            } else {
                3.0
            };
            let cols = if fr == 1.0 {
                [WHITE, f[7], f[6], f[3]]
            } else if fr == 2.0 {
                [f[7], f[6], f[4], f[2]]
            } else {
                [f[5], f[4], f[3], f[1]]
            };
            flash(p, 0.0, my, 0.0, &fan(&self.jit, fr), &cols, fr + 9.0);
        }
        // the pellets: hot heads with tails that cool to orange, clipped at the canvas edge
        if t < 0.2 {
            for q in &self.pellets {
                let head = 6.0 + q.d0 + q.v * t;
                let tail = js::max(4.0, head - 26.0);
                let ca = js::cos(q.a);
                let sa = js::sin(q.a);
                let mut d = tail;
                while d <= head {
                    let x = ca * d;
                    if x > self.right {
                        break;
                    }
                    let u = (d - tail) / js::max(1.0, head - tail);
                    p.dot(x, my + sa * d, if u > 0.85 { WHITE } else if u > 0.5 { f[6] } else { f[4] }, if u > 0.3 { 1.0 } else { u / 0.3 });
                    d += 0.5;
                }
                if ca * head < self.right {
                    p.glow(ca * head, my + sa * head, 4.0, f[6], 0.5);
                }
            }
        }
        self.ps.draw(p, None);
        // light: a big pop that floods the floor, a white heart
        p.glow(8.0, my, 46.0, f[4], 0.95 * pop);
        p.glow(4.0, my, 12.0, WHITE, 0.6 * pop);
        p.glow(10.0, 0.0, 30.0, f[4], 0.28 * pop);
    }
}
