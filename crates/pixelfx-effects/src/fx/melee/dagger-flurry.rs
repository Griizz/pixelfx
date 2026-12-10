// The crescent, trace, glint and spark recipe is adapted from Sprite Fusion's open-source slash
// (https://www.spritefusion.com/pixel-art-vfx/slash), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{shavings, slash, slash_end, sliver, Swing, Travel};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Dagger flurry",
        desc: "A flurry of small quick crescents at every angle in front of the fighter, each with a flick of sparks, finished by one big cut that glints and bursts.",
        tags: &["melee", "slash", "dagger", "combo", "flurry", "fast", "combat", "directional", "one-shot"],
        size: [148.0, 104.0],
        origin: [36.0, 86.0],
        duration: 0.95,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#1b1630", "#3a2f63", "#6150a3", "#9480d8", "#c7b8f5", "#efe9ff", "#ffffff"],
            "sparks": ["#ffffff", "#efe9ff", "#c7b8f5", "#9480d8"],
            "cut_size": 1,
            "cut_thick": 1,
            "big_r": 30,
            "big_w": 11,
            "cut_sparks": 3,
            "shavings": 4,
            "big_sparks": 12,
            "big_shavings": 14,
            "stars": 5,
            "glow": 1,
            "seed": 12
        }"##,
        controls: &[
            Control { key: "cut_size", label: "Quick-cut size", group: "Quick cuts", help: "How large the six small crescents are.", kind: ControlKind::Num { min: 0.6, max: 1.4, step: 0.05 } },
            Control { key: "cut_thick", label: "Quick-cut thickness", group: "Quick cuts", help: "How thick the small crescents are.", kind: ControlKind::Num { min: 0.6, max: 1.5, step: 0.05 } },
            Control { key: "cut_sparks", label: "Quick-cut sparks", group: "Quick cuts", help: "Sparks flicked off each small cut.", kind: ControlKind::Count { min: 1, max: 8 } },
            Control { key: "shavings", label: "Quick-cut shavings", group: "Quick cuts", help: "Shavings flung off each small cut.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "big_r", label: "Finisher radius", group: "Finisher", help: "How wide the final cut's curve is, in pixels.", kind: ControlKind::Num { min: 20.0, max: 36.0, step: 1.0 } },
            Control { key: "big_w", label: "Finisher thickness", group: "Finisher", help: "How thick the final crescent is.", kind: ControlKind::Num { min: 6.0, max: 16.0, step: 0.5 } },
            Control { key: "big_sparks", label: "Finisher sparks", group: "Finisher", help: "Sparks bursting off the final cut.", kind: ControlKind::Count { min: 1, max: 24 } },
            Control { key: "big_shavings", label: "Finisher shavings", group: "Finisher", help: "Shavings flung off the final cut.", kind: ControlKind::Count { min: 0, max: 28 } },
            Control { key: "stars", label: "Finisher stars", group: "Finisher", help: "Twinkles left hanging where the finisher lands.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "glow", label: "Edge glow", group: "Light", help: "Strength of the light riding each cut.", kind: ControlKind::Num { min: 0.0, max: 1.8, step: 0.05 } },
            Control { key: "palette", label: "Blade colours", group: "Colour", help: "Ramp for the crescents, dark to light.", kind: ControlKind::Palette },
            Control { key: "sparks", label: "Spark colours", group: "Colour", help: "Colours of the flung sparks.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let base = pose! { ..READY, weapon: "dagger", offWeapon: "dagger", sa: -0.5, sb: -0.9, crouch: 4, lean: 3, ffx: 11, fbx: -9, fx: 12, fy: -24, bx: 9, by: -24 };
    // a stab with one hand while the other comes back to the chest; the shoulders turn into each one
    let near = |fx: f64, fy: f64, sa: f64, x: f64, ghost: bool| {
        let mut p = pose! { ..base, fx: fx, fy: fy, sa: sa, bx: 4, by: -24, sb: -1, x: x };
        if ghost {
            p = pose! { ..p, ghost: 1 };
        }
        p
    };
    let far = |bx: f64, by: f64, sb: f64, x: f64| pose! { ..base, bx: bx, by: by, sb: sb, fx: 1, fy: -23, sa: -1, x: x };
    Act {
        targets: vec![TargetDef { x: Some(60.0) }],
        poses: Some(vec![
            key(-0.4, pose! { ..base, x: -4 }),
            key(-0.14, pose! { ..base, x: -6, lean: -2, crouch: 5, fx: 2, fy: -22, sa: -1.2, bx: 2, by: -26, sb: -1.5 }),
            key(-0.03, pose! { ..base, x: -6, lean: -3, crouch: 6, fx: 1, fy: -21, sa: -1.2, bx: 1, by: -25, sb: -1.5 }),
            key_how(0.0, near(20.0, -31.0, -0.5, 2.0, true), "snap"),
            key_how(0.055, far(21.0, -23.0, 0.5, 3.0), "snap"),
            key_how(0.11, near(18.0, -36.0, -1.0, 4.0, false), "snap"),
            key_how(0.165, far(22.0, -31.0, -0.6, 5.0), "snap"),
            key_how(0.22, near(20.0, -22.0, 0.2, 5.0, false), "snap"),
            key_how(0.275, far(21.0, -27.0, 0.05, 6.0), "snap"),
            key_how(0.33, pose! { ..base, x: 4, lean: -3, crouch: 5, fx: -1, fy: -33, sa: -2.5, bx: 2, by: -23, sb: -1.2 }, "snap"),
            key_how(0.37, pose! { ..base, x: 7, lean: 2, crouch: 4, fx: 16, fy: -34, sa: -1, bx: -7, by: -24, sb: -2.4, ghost: 1 }, "snap"),
            key_how(0.43, pose! { ..base, x: 9, lean: 6, crouch: 6, fx: 22, fy: -23, sa: 0.15, bx: -9, by: -24, sb: -2.6, ffx: 13, fbx: -10, toeB: true }, "snap"),
            key(0.68, pose! { ..base, x: 9, lean: 5, crouch: 5, fx: 21, fy: -22, sa: 0.2, bx: -8, by: -24, sb: -2.6 }),
            key(1.05, pose! { ..base, x: -4 }),
        ]),
        hits: vec![
            Hit { t: 0.05, stop: Some(0.015), push: Some(0.5), straw: Some(3.0), flash: Some(0.02), ..Hit::DEFAULT },
            Hit { t: 0.105, stop: Some(0.015), push: Some(-0.3), straw: Some(3.0), flash: Some(0.02), ..Hit::DEFAULT },
            Hit { t: 0.16, stop: Some(0.015), push: Some(0.5), straw: Some(3.0), flash: Some(0.02), ..Hit::DEFAULT },
            Hit { t: 0.215, stop: Some(0.015), push: Some(-0.3), straw: Some(3.0), flash: Some(0.02), ..Hit::DEFAULT },
            Hit { t: 0.27, stop: Some(0.015), push: Some(0.5), straw: Some(3.0), flash: Some(0.02), ..Hit::DEFAULT },
            Hit { t: 0.325, stop: Some(0.015), push: Some(-0.3), straw: Some(3.0), flash: Some(0.02), ..Hit::DEFAULT },
            Hit { t: 0.42, stop: Some(0.12), shake: Some(0.18), amp: Some(2.0), push: Some(2.6), straw: Some(16.0), ..Hit::DEFAULT },
        ],
        dust: vec![Dust { t: 0.43, x: 20.0, n: Some(7.0), dir: Some(1.0), c: None }, Dust { t: 0.0, x: -6.0, n: Some(3.0), dir: Some(-1.0), c: None }],
        ..Act::DEFAULT
    }
}

const EVERY: f64 = 0.055;
// small cuts: where, how they're turned, which way they go
const CUTS: [[f64; 4]; 6] = [[21.0, -27.0, -0.5, 1.0], [33.0, -16.0, 0.9, -1.0], [26.0, -38.0, 2.4, 1.0], [37.0, -30.0, -1.8, -1.0], [19.0, -17.0, 0.2, 1.0], [30.0, -24.0, 1.4, -1.0]];

struct SliverDef {
    a: f64,
    r: f64,
    v: f64,
    arc: f64,
}

#[derive(Clone, Copy)]
struct Knobs {
    cut_sparks: usize,
    shavings: usize,
    big_sparks: usize,
    big_shavings: usize,
    stars: usize,
    glow: f64,
}

struct DaggerFlurry {
    c: Vec<u32>,
    rg: Rng,
    ps: Particles,
    lights: Lights,
    all: Vec<Swing>,
    ends: Vec<Travel>,
    done: Vec<bool>,
    slivers: Vec<SliverDef>,
    t: f64,
    k: Knobs,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let rg = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(rg.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(o.ramp("sparks")), ..Default::default() });
    let (cut_size, cut_thick) = (o.num("cut_size"), o.num("cut_thick"));
    let mut all: Vec<Swing> = CUTS
        .iter()
        .enumerate()
        .map(|(i, &[x, y, rot, dir])| {
            let r = rg.range(12.0, 15.0) * cut_size;
            let sy = rg.range(0.55, 0.75);
            let a0 = rg.range(-2.8, -2.2);
            let span = rg.range(2.3, 2.8);
            let w = rg.range(5.2, 6.4) * cut_thick;
            Swing { cx: x, cy: y, r, sy, rot, a0, dir, span, w, t0: i as f64 * EVERY, sweep: 0.035, hold: 0.03, trail: 0.13, ramp: c.clone(), ..Swing::DEFAULT }
        })
        .collect();
    // the finisher: one wide flat cut right across the front, left to right
    let big_t0 = all.len() as f64 * EVERY + 0.04;
    all.push(Swing { cx: 24.0, cy: -26.0, r: o.num("big_r"), sy: 0.36, k: 0.24, rot: 0.12, a0: 3.0, dir: -1.0, span: 2.85, w: o.num("big_w"), t0: big_t0, sweep: 0.055, hold: 0.06, trail: 0.24, ramp: c.clone(), ..Swing::DEFAULT });
    let ends: Vec<Travel> = all.iter().map(slash_end).collect();
    let done = vec![false; all.len()];
    let slivers = [-2.6, -1.5, -0.4, 0.7]
        .iter()
        .map(|&a| {
            let a = a + rg.range(-0.2, 0.2);
            let r = rg.range(4.0, 7.0);
            let v = rg.range(70.0, 110.0);
            let arc = rg.range(0.4, 0.7);
            SliverDef { a, r, v, arc }
        })
        .collect();
    let k = Knobs {
        cut_sparks: o.num("cut_sparks") as usize,
        shavings: o.num("shavings") as usize,
        big_sparks: o.num("big_sparks") as usize,
        big_shavings: o.num("big_shavings") as usize,
        stars: o.num("stars") as usize,
        glow: o.num("glow"),
    };
    Box::new(DaggerFlurry { c, rg, ps, lights: Lights::new(), all, ends, done, slivers, t: 0.0, k })
}

impl Sim for DaggerFlurry {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let (rg, c, t, k) = (&self.rg, &self.c, self.t, self.k);
        let nb = self.all.len() - 1;
        for i in 0..self.all.len() {
            let s = &self.all[i];
            if self.done[i] || t < s.t0 + s.sweep {
                continue;
            }
            self.done[i] = true;
            let e = self.ends[i];
            let last = i == nb;
            self.lights.add(e.x, e.y, if last { 56.0 } else { 26.0 }, c[3], if last { 0.6 } else { 0.4 }, if last { 0.4 } else { 0.14 });
            if last {
                self.lights.add(e.x, e.y, 16.0, WHITE, 0.7, 0.08);
            }
            for _ in 0..(if last { k.big_sparks } else { k.cut_sparks }) {
                let a = js::atan2(e.dy, e.dx) + rg.range(-0.5, 0.5);
                let sp = rg.range(100.0, if last { 340.0 } else { 220.0 });
                let life = rg.range(0.1, if last { 0.35 } else { 0.22 });
                self.ps.spawn(P::SPARK, e.x, e.y, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
            shavings(&mut self.ps, rg, s, if last { k.big_shavings } else { k.shavings }, &[c[4], c[5]], 0.3);
            if last {
                for _ in 0..k.stars {
                    let x = s.cx + rg.range(-22.0, 22.0);
                    let y = s.cy + rg.range(-14.0, 14.0);
                    let life = rg.range(0.2, 0.45);
                    let col = if rg.chance(0.5) { c[5] } else { WHITE };
                    let size = rg.range(1.0, 2.2);
                    let delay = rg.range(0.05, 0.25);
                    self.ps.spawn(P::STAR, x, y, 0.0, -4.0, life, col, size, delay, 0);
                }
            }
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t, k) = (&self.c, self.t, self.k);
        let nb = self.all.len() - 1;
        for s in &self.all {
            slash(p, s, t, 0.0);
        }
        for (i, s) in self.all.iter().enumerate() {
            let e = &self.ends[i];
            let g = t - s.t0 - s.sweep * 0.6;
            let last = i == nb;
            let life = if last { 0.24 } else { 0.12 };
            if g > 0.0 && g < life {
                sparkle(p, e.x, e.y, (if last { 10.0 } else { 4.0 }) * ease::out_back(js::min(1.0, g / 0.04)) * (1.0 - g / life), c[5], c[3], if last { 0.6 } else { 0.35 });
            }
            // light rides each edge while it's moving
            let u = t - s.t0;
            if u > 0.0 && u < s.sweep + 0.1 {
                let mut sc = s.clone();
                sc.span = s.span * ease::out_expo(clamp01(u / s.sweep));
                let h = slash_end(&sc);
                p.glow(h.x, h.y, if last { 40.0 } else { 22.0 }, c[3], (if last { 0.5 } else { 0.35 }) * k.glow * (1.0 - u / (s.sweep + 0.1)));
            }
        }
        // the finisher throws slivers off its end
        let big = &self.all[nb];
        let q = t - big.t0 - big.sweep;
        if q > 0.02 && q < 0.14 {
            let k = (q - 0.02) / 0.12;
            let e = &self.ends[nb];
            for s in &self.slivers {
                sliver(p, e.x, e.y, s.a + js::atan2(e.dy, e.dx), s.r + s.v * (q - 0.02), s.arc * (1.0 - 0.4 * k), if k < 0.4 { c[6] } else if k < 0.7 { c[5] } else { c[4] }, 1.0 - k);
            }
        }
        self.ps.draw(p, None);
        self.lights.draw(p);
    }
}
