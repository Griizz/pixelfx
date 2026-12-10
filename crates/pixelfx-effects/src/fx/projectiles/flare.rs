// The spark, star and light recipes are adapted from Sprite Fusion's open-source explosion and sparkle
// (https://www.spritefusion.com/pixel-art-vfx/explosion), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{cloud, CloudOpts, Smoke, SmokeAdd};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Signal flare",
        desc: "A signal flare streaks up off the ground trailing sparks and smoke, bursts, and hangs as a pulsing red star that drips sparks under its own red-lit smoke, then gutters out.",
        tags: &["projectile", "flare", "signal", "fire", "smoke", "light", "one-shot"],
        size: [152.0, 232.0],
        origin: [76.0, 226.0],
        duration: 5.0,
        loop_: false,
        fps: 30.0,
        bg: "sky",
        options: r##"{
            "palette": ["#2a0610", "#5c0d1c", "#9a1428", "#d8243a", "#ff4d5e", "#ff8a94", "#ffd0d4", "#ffffff"],
            "smoke": ["#1e1a26", "#2e2938", "#433d4d", "#5b5466", "#77707f", "#958e9c", "#b3acb9"],
            "height": 150,
            "burn": 3.1,
            "burst_sparks": 30,
            "burst_smoke": 10,
            "drip": 26,
            "plume": 18,
            "star_size": 1,
            "trail_gap": 1.5,
            "glow": 1,
            "seed": 2
        }"##,
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        steps: &[("burn", Step::Num(0.1)), ("star_size", Step::Num(0.1)), ("trail_gap", Step::Num(0.1)), ("glow", Step::Num(0.1))],
        controls: &[
            Control { key: "height", label: "Burst height", group: "Flight", help: "How high the flare climbs before it bursts.", kind: ControlKind::Num { min: 40.0, max: 200.0, step: 5.0 } },
            Control { key: "trail_gap", label: "Trail puff spacing", group: "Flight", help: "Pixels of climb between puffs of trail smoke; smaller is denser.", kind: ControlKind::Num { min: 0.8, max: 4.0, step: 0.1 } },
            Control { key: "burst_sparks", label: "Burst sparks", group: "Burst", help: "Sparks thrown out when the flare bursts.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "burst_smoke", label: "Burst smoke", group: "Burst", help: "Puffs of smoke thrown out by the burst.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "burn", label: "Burn time", group: "Star", help: "Seconds the star hangs burning before it gutters out.", kind: ControlKind::Num { min: 1.0, max: 4.0, step: 0.1 } },
            Control { key: "star_size", label: "Star size", group: "Star", help: "Size of the burning star and its cross of light.", kind: ControlKind::Num { min: 0.5, max: 2.0, step: 0.1 } },
            Control { key: "drip", label: "Dripping sparks", group: "Star", help: "Sparks per second dripping off the star.", kind: ControlKind::Num { min: 0.0, max: 60.0, step: 1.0 } },
            Control { key: "glow", label: "Glow", group: "Star", help: "Strength of the red light.", kind: ControlKind::Num { min: 0.0, max: 1.5, step: 0.1 } },
            Control { key: "plume", label: "Smoke plume", group: "Smoke", help: "Puffs per second boiling up off the burning star.", kind: ControlKind::Num { min: 0.0, max: 40.0, step: 1.0 } },
            Control { key: "smoke", label: "Smoke colours", group: "Smoke", help: "Ramp of the smoke.", kind: ControlKind::Palette },
            Control { key: "palette", label: "Flare colours", group: "Colour", help: "Ramp of the flare, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const RISE: f64 = 0.85;

struct Flare {
    c: Vec<u32>,
    sm: Vec<u32>,
    wr: Vec<u32>,
    h: f64,
    burn: f64,
    burst_sparks: usize,
    burst_smoke: usize,
    drip_rate: f64,
    plume: f64,
    star_size: f64,
    trail_gap: f64,
    glow: f64,
    r: Rng,
    ps: Particles,
    smoke: Smoke,
    lights: Lights,
    t: f64,
    burst: bool,
    emit: f64,
    drip: f64,
}

impl Flare {
    // the rise: fast off the ground, slowing to the top; then the star hangs, sways and sinks slowly
    fn rise(&self, t: f64) -> [f64; 2] {
        [js::sin(t * 3.0) * 2.0 * (t / RISE), -self.h * ease::out_cubic(clamp01(t / RISE))]
    }
    fn star(&self, t: f64) -> [f64; 2] {
        let u = t - RISE;
        [js::sin(u * 1.6) * 3.0 + self.rise(RISE)[0], -self.h + u * 9.0 + js::sin(u * 2.3) * 1.5]
    }
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let sm = fit(&o.ramp("smoke"), 7);
    let h = o.num("height");
    let (burn, burst_sparks, burst_smoke) = (o.num("burn"), o.num("burst_sparks") as usize, o.num("burst_smoke") as usize);
    let (drip_rate, plume, star_size, trail_gap, glow) = (o.num("drip"), o.num("plume"), o.num("star_size"), o.num("trail_gap"), o.num("glow"));
    let r = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![WHITE, c[6], c[4], c[2]]), ..Default::default() });
    let mut smoke = Smoke::new(r.clone());
    let mut lights = Lights::new();
    let wr = vec![c[0], c[1], mix(c[2], sm[2], 0.45), mix(c[3], sm[3], 0.35), c[4], c[5], c[6]];
    lights.add(0.0, -3.0, 26.0, c[4], 0.8, 0.25);
    for _ in 0..5 {
        smoke.add(SmokeAdd {
            x: r.range(-3.0, 3.0),
            y: -2.0,
            vx: r.range(-25.0, 25.0),
            vy: -r.range(5.0, 20.0),
            r0: 2.0,
            r1: r.range(4.0, 6.0),
            life: r.range(1.0, 1.6),
            a: 0.5,
            warm: 0.8,
            rise: 6.0,
            ..SmokeAdd::DEFAULT
        });
    }
    Box::new(Flare { c, sm, wr, h, burn, burst_sparks, burst_smoke, drip_rate, plume, star_size, trail_gap, glow, r, ps, smoke, lights, t: 0.0, burst: false, emit: 0.0, drip: 0.0 })
}

impl Sim for Flare {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let c = &self.c;
        let r = self.r.clone();
        if t < RISE {
            let [x, y] = self.rise(t);
            let [px, py] = self.rise(js::max(0.0, t - dt));
            self.emit += js::hypot(x - px, y - py) / self.trail_gap;
            while self.emit > 1.0 {
                self.smoke.add(SmokeAdd {
                    x: x + r.range(-0.6, 0.6),
                    y: y + 4.0,
                    vx: r.range(-6.0, 6.0),
                    vy: r.range(0.0, 8.0),
                    r0: 1.3,
                    r1: r.range(3.0, 4.8),
                    life: r.range(1.4, 2.1),
                    a: 0.5,
                    b: 0.95,
                    warm: 0.9,
                    rise: 3.0,
                    drag: 2.0,
                    grow: 1.4,
                    ..SmokeAdd::DEFAULT
                });
                self.emit -= 1.0;
            }
            if r.chance(0.5) {
                let vx = r.range(-40.0, 40.0);
                let vy = r.range(20.0, 90.0);
                let life = r.range(0.2, 0.45);
                self.ps.spawn(P::SPARK, x, y + 3.0, vx, vy, life, WHITE, 1.0, 0.0, 0);
            }
        } else if !self.burst {
            self.burst = true;
            let [x, y] = self.star(t);
            self.lights.add(x, y, 64.0, c[4], 0.9, 0.5);
            self.lights.add(x, y, 24.0, WHITE, 0.8, 0.12);
            for _ in 0..self.burst_sparks {
                let a = r.range(0.0, TAU);
                let sp = r.range(70.0, 190.0);
                let life = r.range(0.25, 0.7);
                self.ps.spawn(P::SPARK, x, y, js::cos(a) * sp, js::sin(a) * sp - 30.0, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..self.burst_smoke {
                self.smoke.add(SmokeAdd {
                    x: x + r.range(-3.0, 3.0),
                    y: y + r.range(-3.0, 3.0),
                    vx: r.range(-40.0, 40.0),
                    vy: r.range(-40.0, 10.0),
                    r0: 2.5,
                    r1: r.range(6.0, 9.0),
                    life: r.range(1.6, 2.4),
                    a: 0.55,
                    warm: 1.0,
                    rise: 10.0,
                    drag: 2.5,
                    ..SmokeAdd::DEFAULT
                });
            }
        } else if t < RISE + self.burn {
            // the star burns: sparks drip off it, smoke boils up off it into a plume it lights from below
            let [x, y] = self.star(t);
            let k = (t - RISE) / self.burn;
            let power = 1.0 - smooth(0.75, 1.0, k);
            self.drip += dt * self.drip_rate * power;
            while self.drip > 1.0 {
                let px = x + r.range(-1.5, 1.5);
                let vx = r.range(-30.0, 30.0);
                let vy = r.range(10.0, 60.0);
                let life = r.range(0.35, 0.8);
                self.ps.spawn(P::SPARK, px, y + 2.0, vx, vy, life, WHITE, 1.0, 0.0, 0);
                self.drip -= 1.0;
            }
            if r.chance(dt * self.plume * power) {
                self.smoke.add(SmokeAdd {
                    x: x + r.range(-1.5, 1.5),
                    y: y - 2.0,
                    vx: r.range(-8.0, 8.0),
                    vy: -r.range(15.0, 30.0),
                    r0: 2.0,
                    r1: r.range(6.0, 10.0),
                    life: r.range(1.6, 2.4) * (1.0 - 0.4 * k),
                    a: 0.5,
                    b: 0.85,
                    warm: 1.0,
                    rise: 14.0,
                    drag: 1.6,
                    grow: 1.2,
                    ..SmokeAdd::DEFAULT
                });
            }
        }
        self.ps.update(dt);
        self.smoke.update(dt);
        self.lights.update(dt);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t, burn, gl) = (&self.c, self.t, self.burn, self.glow);
        // the smoke lit red by the star, more the closer and the brighter it burns
        let mut list = self.smoke.puffs();
        let lit = if t > RISE && t < RISE + burn { 1.0 - smooth(0.75, 1.0, (t - RISE) / burn) } else { 0.0 };
        if lit > 0.0 {
            let [sx, sy] = self.star(t);
            for q in list.iter_mut() {
                q.w = js::max(q.w, lit * js::exp(-js::hypot(q.x - sx, q.y - sy) / 26.0));
            }
        }
        cloud(p, &list, &self.sm, &self.wr, CloudOpts { dens: 1.4, max: 0.8, lit: 1.3, ..Default::default() });
        self.ps.draw(p, None);
        if t < RISE {
            // the rising flare: a white-hot head, a short red flame under it
            let [x, y] = self.rise(t);
            p.line(x, y + 1.0, x, y + 5.0, |u: f64| if u < 0.3 { c[6] } else if u < 0.7 { c[4] } else { c[3] }, 1.0);
            p.px(x, y, WHITE);
            p.px(x, y - 1.0, c[6]);
            p.glow(x, y, 14.0, c[4], 0.6 * gl);
            p.glow(x, y, 4.0, WHITE, 0.4 * gl);
        } else if t < RISE + burn {
            let [x, y] = self.star(t);
            let u = t - RISE;
            let k = u / burn;
            let fr = (t * 30.0).floor();
            let fl = 0.8 + 0.2 * rand!(fr, 3) + 0.08 * js::sin(u * 19.0);
            let die = 1.0 - smooth(0.78, 1.0, k);
            // the burst: a flash of white and rays for a moment
            if u < 0.25 {
                let e = u / 0.25;
                flare(p, x, y, 22.0 * (1.0 - e) + 3.0, 1.0 - e, c);
                if e < 0.25 {
                    p.circle(x, y, 5.0 * (1.0 - e * 3.0) + 1.0, WHITE, 1.0);
                }
            }
            // the star: a hot ball with a long cross of light that pulses, guttering at the end
            let r = (2.0 + 0.6 * fl) * (0.4 + 0.6 * die) * self.star_size;
            p.circle(x, y, r + 1.2, c[3], 1.0);
            p.circle(x, y, r, if die > 0.4 { c[5] } else { c[4] }, 1.0);
            if die > 0.25 {
                p.circle(x - 0.3, y - 0.3, r * 0.55, if die > 0.6 { WHITE } else { c[6] }, 1.0);
            }
            if die > 0.15 && rand!(fr, 9) > 0.15 {
                sparkle(p, x, y, js::round((5.0 + 3.0 * fl) * die), c[6], c[4], 0.5 * die);
            }
            p.glow(x, y, 70.0 * (0.6 + 0.4 * die), c[3], 0.55 * fl * die * gl);
            p.glow(x, y, 22.0, c[4], 0.5 * fl * die * gl);
            p.glow(x, y, 6.0, WHITE, 0.35 * die * gl);
        }
        self.lights.draw(p);
    }
}
