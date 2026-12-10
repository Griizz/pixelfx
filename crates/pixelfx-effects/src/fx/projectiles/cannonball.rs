// The flash, spark and smoke recipes are adapted from Sprite Fusion's open-source muzzle-flash and explosion
// (https://www.spritefusion.com/pixel-art-vfx/muzzle-flash), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{cloud, flash, CloudOpts, Lobe, Smoke, SmokeAdd};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Cannon shot",
        desc: "A cannon fires from a muzzle `height` px above the floor (the origin): a white flash, a tongue of flame, the ball arcing off trailing smoke, a big gunsmoke cloud rolling out.",
        tags: &["projectile", "cannon", "cannonball", "smoke", "flash", "directional", "one-shot"],
        size: [SIZE_W, 116.0],
        origin: [ORIGIN_X, ORIGIN_Y],
        duration: 3.8,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "smoke": ["#3a3542", "#55505e", "#736d7c", "#938d9b", "#b3adba", "#d2cdd6", "#ece8ee"],
            "iron": ["#141218", "#2c2a34", "#4c4a58", "#8a8898"],
            "height": 12,
            "elevation": 0.32,
            "ball_speed": 330,
            "flash_size": 1.3,
            "sparks": 22,
            "embers": 8,
            "smoke_puffs": 34,
            "smoke_size": 1,
            "seed": 4
        }"##,
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        steps: &[("elevation", Step::Num(0.02)), ("flash_size", Step::Num(0.1)), ("smoke_size", Step::Num(0.1))],
        controls: &[
            Control { key: "height", label: "Muzzle height", group: "Cannon", help: "How high the muzzle sits above the floor.", kind: ControlKind::Num { min: 4.0, max: 40.0, step: 1.0 } },
            Control { key: "elevation", label: "Barrel elevation", group: "Cannon", help: "Upward tilt of the barrel, in radians.", kind: ControlKind::Num { min: 0.0, max: 0.6, step: 0.02 } },
            Control { key: "flash_size", label: "Flash size", group: "Muzzle flash", help: "Scale of the white flash and tongue of flame.", kind: ControlKind::Num { min: 0.5, max: 2.0, step: 0.1 } },
            Control { key: "ball_speed", label: "Ball speed", group: "Cannonball", help: "How fast the ball leaves the muzzle.", kind: ControlKind::Num { min: 150.0, max: 500.0, step: 10.0 } },
            Control { key: "iron", label: "Iron colours", group: "Cannonball", help: "Ramp of the ball.", kind: ControlKind::Palette },
            Control { key: "sparks", label: "Sparks", group: "Sparks", help: "Burning wadding and sparks thrown out with the shot.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control { key: "embers", label: "Embers", group: "Sparks", help: "Slow embers drifting off.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "smoke_puffs", label: "Smoke puffs", group: "Gunsmoke", help: "Puffs in the cloud rolling out of the bore.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "smoke_size", label: "Smoke size", group: "Gunsmoke", help: "How far each puff swells.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.1 } },
            Control { key: "smoke", label: "Smoke colours", group: "Gunsmoke", help: "Ramp of the gunsmoke.", kind: ControlKind::Palette },
            Control { key: "palette", label: "Fire colours", group: "Colour", help: "Ramp of the flash, sparks and embers.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const SIZE_W: f64 = 208.0;
const ORIGIN_X: f64 = 48.0;
const ORIGIN_Y: f64 = 102.0;
const F1: f64 = 1.0 / 30.0;

struct Ball {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    out: bool,
}

struct Cannonball {
    f: Vec<u32>,
    sm: Vec<u32>,
    ir: Vec<u32>,
    h: f64,
    ang: f64,
    flash: f64,
    my: f64,
    r: Rng,
    ps: Particles,
    smoke: Smoke,
    lights: Lights,
    right: f64,
    top: f64,
    ball: Ball,
    jit: Vec<f64>,
    t: f64,
    wisp: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let f = fit(&o.ramp("palette"), 9);
    let sm = fit(&o.ramp("smoke"), 7);
    let ir = fit(&o.ramp("iron"), 4);
    let h = o.num("height");
    let ang = -o.num("elevation");
    let flash = o.num("flash_size");
    let my = -h;
    let r = Rng::new(o.num("seed"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![f[7], f[6], f[4], f[3]]), ..Default::default() });
    let mut smoke = Smoke::new(r.clone());
    let mut lights = Lights::new();
    let ca = js::cos(ang);
    let sa = js::sin(ang);
    let right = SIZE_W - ORIGIN_X - 3.0;
    let top = -ORIGIN_Y + 3.0;
    let ball = Ball { x: 4.0, y: my, vx: ca * o.num("ball_speed"), vy: sa * o.num("ball_speed"), out: false };
    let jit: Vec<f64> = (0..16).map(|_| r.next()).collect();
    lights.add(12.0, my - 2.0, 44.0, hex("#ffb060"), 1.0, 0.35);
    lights.add(6.0, my, 18.0, WHITE, 0.9, 0.08);
    // burning wadding and sparks thrown out with the shot
    for _ in 0..o.num("sparks") as usize {
        let a = ang + r.range(-0.45, 0.45);
        let sp = r.range(140.0, 380.0);
        let life = r.range(0.1, 0.4);
        ps.spawn(P::SPARK, 6.0, my, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
    }
    for _ in 0..10 {
        let a = ang + r.range(-0.3, 0.3);
        let sp = r.range(70.0, 170.0);
        let life = r.range(0.5, 0.9);
        ps.spawn(P::SPARK, 6.0, my, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
    }
    for _ in 0..o.num("embers") as usize {
        let a = ang + r.range(-0.5, 0.3);
        let sp = r.range(40.0, 110.0);
        let life = r.range(0.7, 1.4);
        ps.spawn(P::EMBER, 8.0, my, js::cos(a) * sp, js::sin(a) * sp, life, f[5], 2.0, 0.0, 0);
    }
    // the gunsmoke: a great white shove of it out of the bore that slows, rolls over itself, swells and lifts
    let puffs = o.num("smoke_puffs") as usize;
    let smoke_size = o.num("smoke_size");
    for i in 0..puffs {
        let a = ang + r.range(-0.4, 0.35);
        let sp = r.range(40.0, 260.0) * (if i < puffs * 12 / 34 { 1.1 } else { 0.75 });
        smoke.add(SmokeAdd {
            x: 6.0 + r.range(0.0, 6.0),
            y: my + r.range(-2.0, 2.0),
            vx: js::cos(a) * sp,
            vy: js::sin(a) * sp,
            r0: r.range(3.0, 4.5),
            r1: r.range(9.0, 16.0) * smoke_size,
            life: r.range(2.7, 3.5),
            a: r.range(0.6, 0.75),
            b: r.range(0.9, 1.0),
            drag: r.range(2.2, 3.2),
            rise: r.range(7.0, 13.0),
            grow: r.range(1.5, 2.4),
            curl: r.range(-1.2, 0.4),
            warm: 1.0,
            delay: r.range(0.0, 0.05),
        });
    }
    Box::new(Cannonball { f, sm, ir, h, ang, flash, my, r, ps, smoke, lights, right, top, ball, jit, t: 0.0, wisp: 0.0 })
}

impl Sim for Cannonball {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        if !self.ball.out {
            let b = &mut self.ball;
            let x0 = b.x;
            let y0 = b.y;
            b.vy += 260.0 * dt;
            b.x += b.vx * dt;
            b.y += b.vy * dt;
            // the ball leaves a thin wisp of smoke off its hot skin, one puff every two pixels of flight
            self.wisp += js::hypot(b.x - x0, b.y - y0) / 2.0;
            while self.wisp > 1.0 {
                let f = self.r.next();
                let x = x0 + (b.x - x0) * f;
                let y = y0 + (b.y - y0) * f;
                if x < self.right - 8.0 && x > 24.0 && t < 0.6 {
                    let r = &self.r;
                    self.smoke.add(SmokeAdd {
                        x: x - 3.0,
                        y,
                        vx: -b.vx * 0.04,
                        vy: -b.vy * 0.04,
                        r0: 1.0,
                        r1: r.range(2.5, 3.6) * (1.0 - t),
                        life: r.range(0.7, 1.1),
                        a: 0.5 * (1.0 - t),
                        b: 0.95,
                        drag: 2.0,
                        rise: 5.0,
                        grow: 2.0,
                        ..SmokeAdd::DEFAULT
                    });
                }
                self.wisp -= 1.0;
            }
            if b.x > self.right || b.y < self.top {
                b.out = true;
            }
        }
        self.ps.update(dt);
        self.smoke.update(dt);
        self.lights.update(dt);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (f, sm, ir, my, t) = (&self.f, &self.sm, &self.ir, self.my, self.t);
        let pop = js::exp(-(t + 0.008) / 0.06);
        let mut list = self.smoke.puffs();
        for q in list.iter_mut() {
            q.w *= 0.2 + pop * 1.3;
        }
        let wr = [sm[0], mix(f[1], sm[1], 0.5), mix(f[2], sm[2], 0.45), f[3], f[4], f[6], f[7]];
        cloud(p, &list, sm, &wr, CloudOpts { dens: 1.35, max: 0.86, lit: 1.3, ..Default::default() });
        self.ps.draw(p, None);
        // the ball: dark iron, a lit crescent, a hot glint where the flash still burns on it
        if !self.ball.out {
            let (x, y) = (self.ball.x, self.ball.y);
            p.circle(x, y, 3.2, ir[0], 1.0);
            p.circle(x, y, 2.6, ir[1], 1.0);
            p.circle(x - 0.7, y - 0.7, 1.8, ir[2], 1.0);
            p.px(x - 1.0, y - 1.5, ir[3]);
            p.px(x - 2.0, y - 1.0, ir[3]);
            p.px(x + 1.5, y + 1.0, if t < 0.3 { f[5] } else { ir[2] });
            p.glow(x, y, 6.0, f[4], 0.45 * clamp01(1.0 - t / 0.5));
        }
        // the flash: a white ball with a tongue of flame for a frame, then a cooler, bigger burst as the gas spills
        if t < 3.0 * F1 {
            let jit = &self.jit;
            let fr = if t < F1 {
                1.0
            } else if t < 2.0 * F1 {
                2.0
            } else {
                3.0
            };
            let k = (if fr == 1.0 {
                1.0
            } else if fr == 2.0 {
                1.15
            } else {
                0.8
            }) * self.flash;
            let mut l = vec![
                Lobe { off: 0.0, a: 0.0, len: 12.0 * k, wid: 5.0 * k, core: 0.55 },
                Lobe { off: 2.0, a: 0.0, len: (24.0 + jit[0] * 8.0) * k, wid: 2.2 * k, core: 0.4 },
            ];
            for i in 0..6 {
                let a = (if i < 3 { -1.0 } else { 1.0 }) * (0.4 + (i % 3) as f64 * 0.45 + jit[i + 1] * 0.2);
                let down = js::sin(self.ang + a);
                let mut len = (8.0 + jit[i + 7] * 7.0) * k * (if fr == 3.0 { 0.7 } else { 1.0 });
                if down > 0.1 {
                    len = js::min(len, (self.h - 3.0) / down);
                }
                l.push(Lobe { off: 2.0, a, len, wid: 1.6 * k, core: 0.25 });
            }
            let cols = if fr == 1.0 {
                [WHITE, f[7], f[6], f[3]]
            } else if fr == 2.0 {
                [f[7], f[6], f[4], f[2]]
            } else {
                [f[5], f[4], f[3], f[1]]
            };
            flash(p, 4.0, my, self.ang, &l, &cols, fr);
            if fr == 1.0 {
                p.circle(7.0, my - 1.0, 6.5, WHITE, 1.0);
                p.ring(7.0, my - 1.0, 7.5, 1.0, f[7], 1.0);
            }
        }
        self.lights.draw(p);
        p.glow(14.0, 0.0, 22.0, f[4], 0.25 * pop);
    }
}
