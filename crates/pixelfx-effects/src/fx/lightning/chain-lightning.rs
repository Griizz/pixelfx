//! The hop timing, the link shapes that re-strike every other frame, the glowing nodes and the crawling arcs
//! follow Sprite Fusion's open-source lightning (https://www.spritefusion.com/pixel-art-vfx/lightning),
//! MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bowed, crackle, scorch, stroke, trace, zigzag, Bolt, StrokeOpts};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Chain lightning",
        desc: "A bolt leaps from the caster's hand through three targets in turn; each flashes, sparks and grounds itself to the floor while the arcs between them flicker, then the chain snaps.",
        tags: &["lightning", "electric", "chain", "spell", "combat", "directional", "one-shot"],
        size: [248.0, 104.0],
        origin: [40.0, 82.0],
        duration: 1.8,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        // palette: VOLT, sparks: PLASMA
        options: r##"{ "palette": ["#120a33", "#2a1b78", "#4630c0", "#5a62f0", "#58a6ff", "#9ed8ff", "#e4f6ff", "#ffffff"], "sparks": ["#ffffff", "#c8f8ff", "#7ff3ff", "#1ab8e6"], "bend": 1, "node": 2.6, "charge": 1, "hit_sparks": 18, "embers": 5, "smoke": 2, "crackle": 1, "pop_sparks": 7, "seed": 3 }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        controls: &[
            Control { key: "bend", label: "Arc bend", group: "Arcs", help: "How much the arcs between targets bow.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control { key: "node", label: "Node size", group: "Arcs", help: "Size of the glowing ball on each target.", kind: ControlKind::Num { min: 1.5, max: 4.5, step: 0.1 } },
            Control { key: "charge", label: "Charge streaks", group: "Arcs", help: "How many streaks gather at the caster's hand.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "hit_sparks", label: "Hit sparks", group: "Sparks", help: "Sparks thrown off when the chain lands on a target.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "embers", label: "Hot embers", group: "Sparks", help: "Hot embers that drop from each target.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "pop_sparks", label: "Final pop sparks", group: "Sparks", help: "Sparks when the chain gives out on a target.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "crackle", label: "Crackle rate", group: "Sparks", help: "How often loose sparks fly off the held chain.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "smoke", label: "Smoke puffs", group: "Smoke", help: "Puffs of smoke rising from each target.", kind: ControlKind::Count { min: 0, max: 6 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
            Control { key: "sparks", label: "Spark colours", group: "Colour", help: "Colours of the sparks, bright to dark.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

/// `zap(at, t, stop = 0.03)`
fn zap(at: f64, t: f64, stop: f64) -> Hit {
    Hit { t, at: Some(at), stop: Some(stop), push: Some(1.2), straw: Some(6.0), skin: Skin::Is("shock"), shiver: Some(0.7), y: Some(-22.0), ..Hit::DEFAULT }
}

pub fn act() -> Act {
    let aim = pose! { ..READY, x: -6, crouch: 4, lean: 4, fx: 16, fy: -16, bx: -6, by: -23, ffx: 11, fbx: -9 };
    let back = pose! { ..READY, x: -6, crouch: 4, lean: -3, fx: -5, fy: -32, bx: 8, by: -24, armsFront: true, ffx: 9, fbx: -7 };
    Act {
        targets: vec![TargetDef { x: Some(58.0) }, TargetDef { x: Some(104.0) }, TargetDef { x: Some(150.0) }],
        poses: Some(vec![
            key(-0.46, pose! { ..READY, x: -6 }),
            key(-0.22, back.clone()),
            key(0.0, pose! { ..back, crouch: 5 }),
            key_how(0.04, aim.clone(), "snap"),
            key(0.7, pose! { ..aim, crouch: 3 }),
            key(1.35, pose! { ..aim, crouch: 3, fy: -18 }),
            key(1.8, pose! { ..READY, x: -6 }),
        ]),
        hits: vec![
            zap(0.0, 0.05, 0.03),
            zap(1.0, 0.14, 0.03),
            Hit { shake: Some(0.14), amp: Some(1.0), ..zap(2.0, 0.23, 0.07) },
            Hit { t: 1.35, push: Some(0.0), straw: Some(0.0), flash: Some(0.0), skin: Skin::Null, ..Hit::DEFAULT },
        ],
        ..Act::DEFAULT
    }
}

const HAND: [f64; 2] = [10.0, -16.0];
const HOPS: [[f64; 2]; 3] = [[58.0, -22.0], [104.0, -30.0], [150.0, -19.0]];
const PTS: [[f64; 2]; 4] = [HAND, HOPS[0], HOPS[1], HOPS[2]];
const WIND: f64 = 0.12;
const LEAP: f64 = 0.05;
const GAP: f64 = 0.075;
const HOLD: f64 = 0.78;
const BREAK: f64 = 0.16;
// when link i lands on its target
fn on(i: f64) -> f64 {
    WIND + i * GAP + LEAP
}
// when it starts to give out
fn off(i: f64) -> f64 {
    HOLD + i * 0.05
}

// a link's strength: a hard first flash, a restless hum, then it stutters out
fn level(i: f64, t: f64) -> f64 {
    let a = t - on(i);
    if a < 0.0 {
        return 0.0;
    }
    let hum = if a < 0.1 {
        *[1.0, 0.55, 1.0].get((a * 30.0).floor() as usize).unwrap_or(&1.0)
    } else {
        0.78 + 0.22 * js::sin(t * 61.0 + i) * js::sin(t * 23.0 + i * 2.0)
    };
    let b = t - off(i);
    if b < 0.0 {
        hum
    } else if b < BREAK {
        hum * (1.0 - b / BREAK) * if (b * 60.0).floor() % 3.0 == 1.0 { 0.5 } else { 1.0 }
    } else {
        0.0
    }
}

struct Chain {
    c: Vec<u32>,
    r: Rng,
    ps: Particles,
    hot: Particles,
    lights: Lights,
    hit: [bool; 3],
    popped: [bool; 3],
    ground: Vec<f64>,
    t: f64,
    seed: f64,
    bend: f64,
    node: f64,
    charge: f64,
    n_hit: usize,
    n_hot: usize,
    n_smoke: usize,
    n_pop: usize,
    rate: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(o.ramp("sparks")), ..Default::default() });
    let hot = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), ..Default::default() });
    let lights = Lights::new();
    // where each target grounds itself
    let ground = HOPS.iter().map(|&[x, _]| x + r.range(-5.0, 5.0)).collect();
    Box::new(Chain {
        c,
        r,
        ps,
        hot,
        lights,
        hit: [false; 3],
        popped: [false; 3],
        ground,
        t: 0.0,
        seed: o.num("seed"),
        bend: o.num("bend"),
        node: o.num("node"),
        charge: o.num("charge"),
        n_hit: o.num("hit_sparks") as usize,
        n_hot: o.num("embers") as usize,
        n_smoke: o.num("smoke") as usize,
        n_pop: o.num("pop_sparks") as usize,
        rate: o.num("crackle"),
    })
}

impl Chain {
    /// JS default salt 0.
    fn shape(&self, i: usize, f: f64, salt: f64) -> Bolt {
        let r = rng!(self.seed, 31.0 + salt, i, f);
        let [x0, y0] = PTS[i];
        let [x1, y1] = PTS[i + 1];
        let l = js::hypot(x1 - x0, y1 - y0);
        let bow = -l * r.range(0.05, 0.15) * self.bend;
        bowed(&r, x0, y0, x1, y1, bow, 0.2, 0.08)
    }
}

impl Sim for Chain {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let (c, r, t) = (&self.c, &self.r, self.t);
        let ash = hex("#5b5566");
        let (n_hit, n_hot, n_smoke, n_pop, rate, charge) = (self.n_hit, self.n_hot, self.n_smoke, self.n_pop, self.rate, self.charge);
        // the charge gathers at the hand
        if t < WIND && r.chance(70.0 * dt * charge) {
            let a = r.range(0.0, TAU);
            let d = r.range(10.0, 24.0);
            let tt = r.range(0.06, 0.1);
            let v = (d * 3.0) / (js::exp(3.0 * tt) - 1.0);
            let col = if r.chance(0.5) { c[6] } else { c[5] };
            self.ps.spawn(P::STREAK, HAND[0] + js::cos(a) * d, HAND[1] + js::sin(a) * d, -js::cos(a) * v, -js::sin(a) * v, tt, col, 1.0, 0.0, 0);
        }
        for (i, &[x, y]) in HOPS.iter().enumerate() {
            let fi = i as f64;
            if !self.hit[i] && t >= on(fi) {
                self.hit[i] = true;
                let [px, py] = PTS[i];
                let dir = js::atan2(y - py, x - px);
                self.lights.add(x, y, 56.0, c[4], 0.85, 0.22);
                self.lights.add(x, y, 16.0, WHITE, 0.7, 0.08);
                if i == 0 {
                    self.lights.add(HAND[0], HAND[1], 40.0, c[4], 0.6, 0.15);
                }
                for _ in 0..n_hit {
                    let a = if r.chance(0.6) { dir + r.range(-1.1, 1.1) } else { r.range(0.0, TAU) };
                    let sp = r.range(70.0, 230.0);
                    let life = r.range(0.15, 0.4);
                    self.ps.spawn(P::SPARK, x, y, js::cos(a) * sp, js::sin(a) * sp - 40.0, life, WHITE, 1.0, 0.0, 0);
                }
                for _ in 0..n_hot {
                    let hx = x + r.range(-2.0, 2.0);
                    let vx = r.range(-50.0, 50.0);
                    let vy = r.range(-60.0, 20.0);
                    let life = r.range(0.5, 0.9);
                    self.hot.spawn(P::SPARK, hx, y + 2.0, vx, vy, life, WHITE, 1.0, 0.0, 0);
                }
                let sx = x + r.range(-4.0, 4.0);
                let sy = y - r.range(3.0, 7.0);
                let life = r.range(0.25, 0.4);
                let size = r.range(1.5, 2.5);
                self.ps.spawn(P::STAR, sx, sy, 0.0, -6.0, life, c[6], size, 0.0, 0);
                for _ in 0..n_smoke {
                    let sx = x + r.range(-4.0, 4.0);
                    let sy = y + r.range(-2.0, 3.0);
                    let vx = r.range(-6.0, 6.0);
                    let vy = -r.range(8.0, 16.0);
                    let life = r.range(0.7, 1.0);
                    let col = mix(ash, c[2], 0.35);
                    let size = r.range(2.0, 3.5);
                    let delay = r.range(0.1, 0.25);
                    self.ps.spawn(P::SMOKE, sx, sy, vx, vy, life, col, size, delay, 0);
                }
            }
            // while the chain holds
            if self.hit[i] && t < off(fi) {
                if r.chance(9.0 * dt * rate) {
                    let u = r.next();
                    let [x0, y0] = PTS[i];
                    let vx = r.range(-60.0, 60.0);
                    let vy = r.range(-90.0, 20.0);
                    let life = r.range(0.1, 0.25);
                    self.ps.spawn(P::SPARK, lerp(x0, x, u), lerp(y0, y, u) - 2.0, vx, vy, life, WHITE, 1.0, 0.0, 0);
                }
                if r.chance(7.0 * dt * rate) {
                    let vx = r.range(-70.0, 70.0);
                    let vy = -r.range(40.0, 140.0);
                    let life = r.range(0.12, 0.3);
                    self.ps.spawn(P::SPARK, self.ground[i], -1.0, vx, vy, life, WHITE, 1.0, 0.0, 0);
                }
                if r.chance(2.0 * dt * rate) {
                    let hx = x + r.range(-3.0, 3.0);
                    let vx = r.range(-30.0, 30.0);
                    let vy = r.range(-30.0, 10.0);
                    let life = r.range(0.5, 0.8);
                    self.hot.spawn(P::SPARK, hx, y + 3.0, vx, vy, life, WHITE, 1.0, 0.0, 0);
                }
            }
            // when it gives out, the target pops once more and smokes
            if !self.popped[i] && t >= off(fi) + BREAK {
                self.popped[i] = true;
                for _ in 0..n_pop {
                    let a = r.range(0.0, TAU);
                    let sp = r.range(40.0, 140.0);
                    let life = r.range(0.12, 0.3);
                    self.ps.spawn(P::SPARK, x, y, js::cos(a) * sp, js::sin(a) * sp - 30.0, life, WHITE, 1.0, 0.0, 0);
                }
                let vx = r.range(-4.0, 4.0);
                let vy = -r.range(10.0, 16.0);
                let life = r.range(0.55, 0.7);
                let col = mix(ash, c[2], 0.35);
                let size = r.range(2.5, 3.5);
                self.ps.spawn(P::SMOKE, x, y, vx, vy, life, col, size, 0.0, 0);
                self.lights.add(x, y, 30.0, c[4], 0.5, 0.12);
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
        let t = self.t;
        // the floor scorches where the targets ground themselves
        for (i, &gx) in self.ground.iter().enumerate() {
            let fi = i as f64;
            let a = t - on(fi);
            if a < 0.0 {
                continue;
            }
            let t0 = js::min(1.0, a / 0.2) * js::pow(clamp01(1.0 - (t - off(fi)) / 0.7), 1.3) * 0.9;
            scorch(p, gx, 0.0, 7.0, t0, 1.0 - smooth(1.35, 1.75, t), None);
        }
        p.on(Layer::Base);
        self.ps.draw(p, Some(Pass::Back));
        self.hot.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t, seed) = (&self.c, self.t, self.seed);
        let f = (t * 30.0 + 1e-4).floor();
        let f2 = (js::i32(f) >> 1) as f64;
        // the hand
        let kh = if t < WIND { t / WIND } else { level(0.0, t) };
        if kh > 0.02 {
            let r = (1.2 + 1.6 * kh + js::sin(t * 53.0) * 0.4) * js::min(1.0, kh * 1.5);
            p.circle(HAND[0], HAND[1], r + 1.2, c[4], 1.0);
            p.circle(HAND[0], HAND[1], r, c[6], 1.0);
            p.circle(HAND[0], HAND[1], r * 0.5, WHITE, 1.0);
            p.glow(HAND[0], HAND[1], 18.0, c[4], 0.6 * kh);
            if t > WIND * 0.5 {
                let r2 = rng!(seed, 5, f);
                let a = r2.range(0.0, TAU);
                let d = r2.range(4.0, 8.0);
                let b = zigzag(&r2, HAND[0], HAND[1], HAND[0] + js::cos(a) * d, HAND[1] + js::sin(a) * d, 0.4, 0.3, 1.0, 0.0);
                crackle(p, &b, 0.6 * kh, c, 0.3, 1.0);
            }
        }
        for (i, &[x, y]) in HOPS.iter().enumerate() {
            let fi = i as f64;
            let t0 = WIND + fi * GAP;
            // the leap
            if t >= t0 && t < on(fi) {
                let u = ease::out_quad((t - t0) / LEAP);
                let b = self.shape(i, -1.0, 0.0);
                let trunk = Bolt { paths: vec![b.paths[0].clone()] };
                stroke(p, &trunk, 1.0, c, 0.75, &StrokeOpts { up_to: Some(u), ..StrokeOpts::default() });
                let tp = &b.paths[0].pts;
                let [hx, hy] = tp[js::min(tp.len() as f64 - 1.0, (u * (tp.len() as f64 - 1.0)).floor()) as usize];
                p.circle(hx, hy, 2.0, WHITE, 1.0);
                p.glow(hx, hy, 16.0, c[5], 0.7);
            }
            let k = level(fi, t);
            if k > 0.0 {
                stroke(p, &self.shape(i, f2, 0.0), k, c, 0.75, &StrokeOpts::default());
            } else if t >= off(fi) + BREAK && t < off(fi) + BREAK + 0.35 {
                // the spent channel
                let g = 1.0 - (t - off(fi) - BREAK) / 0.35;
                let b = self.shape(i, ((off(fi) + BREAK) * 15.0).floor(), 0.0);
                let pts = &b.paths[0].pts;
                trace(p, pts, if g > 0.5 { c[4] } else { c[2] }, g * 0.9, 0.0, pts.len() as f64 - 1.0);
            }
            // the target
            let a = t - on(fi);
            if (0.0..0.09).contains(&a) {
                let q = a / 0.09;
                p.circle(x, y, 6.0 * (1.0 - q) + 1.5, c[5], 1.0);
                p.circle(x, y, 5.0 * (1.0 - q), WHITE, 1.0);
                sparkle(p, x, y, js::round(10.0 * (1.0 - q)), c[6], c[4], 0.6);
            }
            if k > 0.05 {
                let r = (self.node + js::sin(t * 47.0 + fi) * 0.7) * k;
                p.circle(x, y, r + 1.5, c[2], 1.0);
                p.circle(x, y, r + 0.7, c[5], 1.0);
                p.circle(x, y, r * 0.6, WHITE, 1.0);
                p.glow(x, y, 26.0, c[4], 0.6 * k);
                p.glow(x, y, 8.0, c[6], 0.5 * k);
                let r2 = rng!(seed, 11, i, f);
                let n = if t - on(fi) < 0.12 { 2 } else { 1 };
                for _ in 0..n {
                    let a0 = r2.range(0.0, TAU);
                    let a1 = a0 + r2.sign() * r2.range(0.5, 1.0);
                    let d0 = r2.range(4.0, 6.0);
                    let d1 = r2.range(5.0, 8.0);
                    let b = zigzag(&r2, x + js::cos(a0) * d0, y + js::sin(a0) * d0, x + js::cos(a1) * d1, y + js::sin(a1) * d1, 0.35, 0.0, 1.0, 0.0);
                    let kk = r2.range(0.45, 0.7) * k;
                    crackle(p, &b, kk, c, 0.25, 1.0);
                }
                if r2.next() < 0.3 * k {
                    let gx = self.ground[i] + r2.range(-3.0, 3.0);
                    let x0 = x + r2.range(-2.0, 2.0);
                    let b = zigzag(&r2, x0, y + 3.0, gx, -0.5, 0.3, 0.35, 1.0, 0.0);
                    crackle(p, &b, 0.75 * k, c, 0.35, 1.0);
                    p.glow(gx, -1.0, 12.0, c[5], 0.5 * k);
                    p.px(gx, -1.0, WHITE);
                }
            }
        }
        self.ps.draw(p, Some(Pass::Front));
        self.hot.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
