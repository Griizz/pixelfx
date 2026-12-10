//! The flash and flare, the bolts and their flicker, the plasma spray, the scorch where bolts land and the dust
//! thrown along the floor follow Sprite Fusion's open-source lightning and explosion
//! (https://www.spritefusion.com/pixel-art-vfx/lightning), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{crackle, scorch, stroke, zigzag, StrokeOpts};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Thunderclap",
        desc: "A thunderclap round the caster: a white flash, forked bolts burst out and stab the floor, a heavy shock ring tears across the ground raising dust and grit, sparks streak away.",
        tags: &["lightning", "electric", "nova", "aoe", "spell", "shockwave", "one-shot"],
        size: [288.0, 156.0],
        origin: [144.0, 124.0],
        duration: 1.9,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        // palette: VOLT, sparks: PLASMA
        options: r##"{ "palette": ["#120a33", "#2a1b78", "#4630c0", "#5a62f0", "#58a6ff", "#9ed8ff", "#e4f6ff", "#ffffff"], "sparks": ["#ffffff", "#c8f8ff", "#7ff3ff", "#1ab8e6"], "reach": 104, "flash": 44, "bolt_reach": 1, "spray": 64, "strike_sparks": 12, "embers": 5, "smoke": 8, "dust": 1, "grit": 1, "seed": 6 }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        controls: &[
            Control { key: "flash", label: "Flash size", group: "Flash", help: "Radius of the white flash at the clap.", kind: ControlKind::Num { min: 20.0, max: 70.0, step: 1.0 } },
            Control { key: "spray", label: "Spark spray", group: "Flash", help: "Sparks sprayed out by the clap.", kind: ControlKind::Count { min: 0, max: 140 } },
            Control { key: "smoke", label: "Smoke puffs", group: "Flash", help: "Smoke rising from the clap.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "bolt_reach", label: "Bolt reach", group: "Bolts", help: "How far the bolts that tear into the air reach.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "strike_sparks", label: "Strike sparks", group: "Bolts", help: "Sparks thrown up where a bolt stabs the floor.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "embers", label: "Embers", group: "Bolts", help: "Hot embers thrown up where a bolt stabs the floor.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "reach", label: "Shockwave reach", group: "Shockwave", help: "How far the shock ring tears across the ground.", kind: ControlKind::Num { min: 50.0, max: 130.0, step: 1.0 } },
            Control { key: "dust", label: "Dust", group: "Shockwave", help: "How much dust the ring throws up.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "grit", label: "Grit", group: "Shockwave", help: "How much grit the ring throws up.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
            Control { key: "sparks", label: "Spark colours", group: "Colour", help: "Colours of the sparks, bright to dark.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let wide = pose! { turn: 1.15, crouch: 5, lean: -1, fx: -15, fy: -33, bx: 15, by: -33, ffx: -7, fbx: 8 };
    let clap = pose! { turn: 1.15, y: -2, crouch: 0, fx: -1, fy: -45, bx: 1, by: -45, ffx: -3, ffy: -5, fbx: 4, fby: -5 };
    Act {
        on_body: true,
        follow: Some(0.0),
        targets: vec![TargetDef { x: Some(104.0) }],
        poses: Some(vec![
            key(-0.46, READY.clone()),
            key(-0.18, wide.clone()),
            key(0.08, pose! { ..wide, crouch: 6 }),
            key_how(0.12, clap.clone(), "snap"),
            key(0.55, pose! { ..clap, y: 0, ffy: -4, fby: -4, crouch: 1 }),
            key(1.05, pose! { turn: 1, crouch: 3, fx: -10, fy: -28, bx: 11, by: -28, ffx: -4, fbx: 5 }),
            key(1.7, READY.clone()),
        ]),
        hits: vec![
            Hit { t: 0.12, stop: Some(0.13), shake: Some(0.3), amp: Some(3.0), target: false, ..Hit::DEFAULT },
            Hit { t: 0.42, push: Some(2.0), straw: Some(14.0), y: Some(-8.0), skin: Skin::Is("shock"), shiver: Some(0.5), ..Hit::DEFAULT },
            Hit { t: 1.2, push: Some(0.0), straw: Some(0.0), flash: Some(0.0), skin: Skin::Null, ..Hit::DEFAULT },
        ],
        ..Act::DEFAULT
    }
}

const CLAP: f64 = 0.12;
const CY: f64 = -22.0;
const BK: [f64; 6] = [1.0, 0.7, 0.95, 0.5, 0.8, 0.3];

struct BoltDef {
    down: bool,
    x1: f64,
    y1: f64,
    t0: f64,
}

struct Thunderclap {
    c: Vec<u32>,
    r: Rng,
    reach: f64,
    ps: Particles,
    hot: Particles,
    lights: Lights,
    bolts: Vec<BoltDef>,
    t: f64,
    clapped: bool,
    landed: Vec<bool>,
    seed: f64,
    n_spray: usize,
    n_smoke: usize,
    n_strike: usize,
    n_hot: usize,
    dust: f64,
    grit: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let reach = o.num("reach");
    let bolt_k = o.num("bolt_reach");
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(o.ramp("sparks")), ..Default::default() });
    let hot = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), ..Default::default() });
    let lights = Lights::new();
    // eight bolts: the lower ones stab the floor, the upper ones tear into the air
    let bolts: Vec<BoltDef> = (0..8)
        .map(|i| {
            let down = i % 2 == 0;
            let side = if i % 4 < 2 { -1.0 } else { 1.0 };
            let a = if down {
                if side > 0.0 {
                    r.range(0.35, 0.75)
                } else {
                    PI - r.range(0.35, 0.75)
                }
            } else if side > 0.0 {
                -r.range(0.15, 1.2)
            } else {
                PI + r.range(0.15, 1.2)
            };
            let l = if down { -CY / js::sin(a) } else { r.range(40.0, 62.0) * bolt_k };
            let x1 = js::cos(a) * l;
            let y1 = if down { 0.0 } else { CY + js::sin(a) * l };
            BoltDef { down, x1, y1, t0: CLAP + r.range(0.0, 0.06) }
        })
        .collect();
    let landed = vec![false; bolts.len()];
    Box::new(Thunderclap {
        c,
        r,
        reach,
        ps,
        hot,
        lights,
        bolts,
        t: 0.0,
        clapped: false,
        landed,
        seed: o.num("seed"),
        n_spray: o.num("spray") as usize,
        n_smoke: o.num("smoke") as usize,
        n_strike: o.num("strike_sparks") as usize,
        n_hot: o.num("embers") as usize,
        dust: o.num("dust"),
        grit: o.num("grit"),
    })
}

impl Thunderclap {
    fn front(&self, t: f64) -> f64 {
        if t < CLAP {
            0.0
        } else {
            8.0 + (self.reach - 8.0) * ease::out_cubic(clamp01((t - CLAP) / 0.5))
        }
    }
}

impl Sim for Thunderclap {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let fr = self.front(t);
        let (c, r) = (&self.c, &self.r);
        let (n_spray, n_smoke, n_strike, n_hot, dust_k, grit_k) = (self.n_spray, self.n_smoke, self.n_strike, self.n_hot, self.dust, self.grit);
        let ash = hex("#5b5566");
        let dust = hex("#6e6382");
        let stone = ramp(&["#655b7a", "#4a4263", "#342d45"]);
        // the breath before
        if t < CLAP && r.chance(60.0 * dt) {
            let a = r.range(0.0, TAU);
            let d = r.range(16.0, 30.0);
            let tt = r.range(0.07, 0.1);
            let v = (d * 3.0) / (js::exp(3.0 * tt) - 1.0);
            let col = if r.chance(0.5) { c[6] } else { c[5] };
            self.ps.spawn(P::STREAK, js::cos(a) * d, CY + js::sin(a) * d * 0.8, -js::cos(a) * v, -js::sin(a) * v * 0.8, tt, col, 1.0, 0.0, 0);
        }
        if t >= CLAP && !self.clapped {
            self.clapped = true;
            self.lights.add(0.0, CY - 10.0, 100.0, c[4], 0.65, 0.45);
            self.lights.add(0.0, CY, 26.0, WHITE, 0.5, 0.07);
            for _ in 0..n_spray {
                let a = r.range(0.0, TAU);
                let sp = r.range(170.0, 380.0) * if js::sin(a) > 0.4 { 0.5 } else { 1.0 };
                let life = r.range(0.2, 0.55);
                self.ps.spawn(P::SPARK, js::cos(a) * 6.0, CY + js::sin(a) * 6.0, js::cos(a) * sp, js::sin(a) * sp - 40.0, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..n_smoke {
                let x = r.range(-8.0, 8.0);
                let y = CY + r.range(-6.0, 6.0);
                let vx = r.range(-25.0, 25.0);
                let vy = -r.range(10.0, 30.0);
                let life = r.range(0.8, 1.3);
                let col = mix(ash, c[4], 0.3);
                let size = r.range(4.0, 7.0);
                let delay = r.range(0.05, 0.2);
                self.ps.spawn(P::SMOKE, x, y, vx, vy, life, col, size, delay, 0);
            }
        }
        for (i, b) in self.bolts.iter().enumerate() {
            if b.down && !self.landed[i] && t >= b.t0 {
                self.landed[i] = true;
                self.lights.add(b.x1, -4.0, 46.0, c[4], 0.7, 0.25);
                for _ in 0..n_strike {
                    let a = -PI / 2.0 + r.range(-1.2, 1.2);
                    let sp = r.range(70.0, 240.0);
                    let life = r.range(0.2, 0.5);
                    self.ps.spawn(P::SPARK, b.x1, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
                }
                for _ in 0..n_hot {
                    let x = b.x1 + r.range(-2.0, 2.0);
                    let vx = r.range(-80.0, 80.0);
                    let vy = -r.range(60.0, 180.0);
                    let life = r.range(0.4, 0.8);
                    self.hot.spawn(P::SPARK, x, -1.0, vx, vy, life, WHITE, 1.0, 0.0, 0);
                }
            }
        }
        // the ring tears the floor up as it passes
        if t > CLAP && t < CLAP + 0.5 {
            for s in [-1.0, 1.0] {
                if r.chance(70.0 * dt * dust_k) {
                    let x = s * fr + r.range(-3.0, 3.0);
                    let y = -r.range(1.0, 4.0);
                    let vx = s * r.range(10.0, 40.0);
                    let vy = -r.range(5.0, 20.0);
                    let life = r.range(0.6, 1.1);
                    let size = r.range(3.0, 6.0) * (1.0 - 0.4 * (fr / self.reach));
                    self.ps.spawn(P::SMOKE, x, y, vx, vy, life, dust, size, 0.0, PF::BIG);
                }
                if r.chance(50.0 * dt * grit_k) {
                    let vx = s * r.range(10.0, 60.0);
                    let vy = -r.range(60.0, 180.0);
                    let life = r.range(0.8, 1.3);
                    let col = r.pick(&stone);
                    let size = if r.chance(0.3) { 2.0 } else { 1.0 };
                    self.ps.spawn(P::GRIT, s * fr, -1.0, vx, vy, life, col, size, 0.0, 0);
                }
            }
        }
        self.ps.update(dt);
        self.hot.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        for b in &self.bolts {
            if b.down && t >= b.t0 {
                scorch(p, b.x1, 0.0, 9.0, js::pow(clamp01(1.0 - (t - b.t0) / 1.1), 1.3), 1.0 - smooth(1.4, 1.85, t), None);
            }
        }
        let u = (t - CLAP) / 0.5;
        if u > 0.0 && u < 1.0 {
            band(p, 0.0, 0.5, self.front(t), 0.18, js::max(2.0, 16.0 * (1.0 - u)), 1.25 - u, &[c[1], c[2], c[4], c[6]], |g| js::sin(g) < 0.0, u < 0.15);
        }
        p.on(Layer::Base);
        self.ps.draw(p, Some(Pass::Back));
        self.hot.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let (c, t, seed) = (&self.c, self.t, self.seed);
        let f = (t * 30.0 + 1e-4).floor();
        let u = (t - CLAP) / 0.5;
        let a_ = o.actor().unwrap();
        // the flash
        let a = t - CLAP;
        if (0.0..0.07).contains(&a) {
            p.mask(&a_.mask, a_.x, a_.y, if a < 0.035 { WHITE } else { c[6] }, 1.0);
        }
        if (0.0..0.2).contains(&a) {
            let q = a / 0.2;
            flare(p, 0.0, CY, o.num("flash") * js::pow(1.0 - q, 1.4), 1.0 - q, c);
            if q < 0.35 {
                p.circle(0.0, CY, 10.0 * (1.0 - q * 2.0) + 2.0, WHITE, 1.0);
            }
            p.glow(0.0, CY, 44.0, c[5], 0.32 * (1.0 - q));
        }
        // the bolts
        for (i, b) in self.bolts.iter().enumerate() {
            let ba = ((t - b.t0) * 30.0 + 1e-4).floor();
            if t < b.t0 || ba >= BK.len() as f64 {
                continue;
            }
            let r = rng!(seed, 3, i, js::i32(ba) >> 1);
            let bolt = zigzag(&r, 0.0, CY, b.x1, b.y1, 0.25, if b.down { 0.5 } else { 0.8 }, 1.0, 0.0);
            let bk = BK[ba as usize];
            stroke(p, &bolt, bk, c, if ba == 0.0 { 1.0 } else { 0.8 }, &StrokeOpts { hero: ba == 0.0, ..StrokeOpts::default() });
            if b.down {
                p.circle(b.x1, -1.0, 3.0 * bk + 1.0, c[5], 1.0);
                p.px(b.x1, -1.0, WHITE);
                p.glow(b.x1, -3.0, 20.0, c[5], 0.5 * bk);
            } else if ba < 2.0 {
                sparkle(p, b.x1, b.y1, 4.0, c[6], c[4], 0.4);
            }
        }
        // the shock
        if u > 0.0 && u < 1.0 {
            let fr = self.front(t);
            band(p, 0.0, 0.5, fr, 0.18, js::max(2.0, 16.0 * (1.0 - u)), 1.25 - u, &[c[1], c[2], c[4], c[6]], |g| js::sin(g) >= 0.0, u < 0.15);
            for s in [-1.0, 1.0] {
                p.glow(s * self.front(t), -3.0, 28.0, c[4], 0.45 * (1.0 - u));
            }
            let ua = (t - CLAP) / 0.26;
            let ra = 8.0 + 60.0 * ease::out_cubic(ua);
            if ua < 1.0 {
                p.ring(
                    0.0,
                    CY,
                    ra,
                    js::max(1.0, 2.0 * (1.0 - ua)),
                    if ua < 0.25 {
                        c[5]
                    } else if ua < 0.6 {
                        c[4]
                    } else {
                        c[3]
                    },
                    |_v: f64, g: f64| if CY + js::sin(g) * ra > -1.0 { 0.0 } else { 0.85 - 0.85 * ua },
                );
            }
        }
        // the hum after
        if a > 0.2 && a < 0.9 {
            let r = rng!(seed, 9, f);
            let k = 1.0 - (a - 0.2) / 0.7;
            if r.next() < 0.8 {
                let x0 = r.range(-14.0, 14.0);
                let y0 = r.range(-34.0, -4.0);
                let b = r.range(0.0, TAU);
                let l = r.range(6.0, 13.0);
                let bolt = zigzag(&r, x0, y0, x0 + js::cos(b) * l, y0 + js::sin(b) * l, 0.4, 0.3, 1.0, 0.0);
                crackle(p, &bolt, 0.85 * k + 0.1, c, 0.35, 1.0);
            }
        }
        self.ps.draw(p, Some(Pass::Front));
        self.hot.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
