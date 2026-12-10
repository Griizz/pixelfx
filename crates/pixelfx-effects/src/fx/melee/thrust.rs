// The speed lines are adapted from Sprite Fusion's open-source dash and the ray star from his sparkle
// (https://www.spritefusion.com/pixel-art-vfx), MIT License, Copyright (c) 2026 Hugo Duprez.
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Thrust",
        desc: "A piercing stab: a bundle of streaks shoots out from the hand to a point, a long four-point star flares at the tip with a pierce ring, sparks and speed lines.",
        tags: &["melee", "thrust", "stab", "spear", "rapier", "pierce", "combat", "directional", "one-shot"],
        size: [196.0, 76.0],
        origin: [34.0, 62.0],
        duration: 0.75,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#2a1608", "#6b3c10", "#b8701a", "#f0b42e", "#ffe27a", "#fff6cf", "#ffffff"],
            "sparks": ["#fff3a6", "#ffe26b", "#ff8a2a", "#f2561d"],
            "reach": 66,
            "spread": 1,
            "star": 24,
            "glow": 0.22,
            "lines": 0.5,
            "line_len": 1,
            "tip_sparks": 12,
            "flecks": 10,
            "twinkles": 4,
            "seed": 4
        }"##,
        controls: &[
            Control { key: "reach", label: "Reach", group: "Stab", help: "How far out the point lands, in pixels.", kind: ControlKind::Num { min: 30.0, max: 100.0, step: 1.0 } },
            Control { key: "spread", label: "Bundle width", group: "Stab", help: "How widely the streaks fan at the hand.", kind: ControlKind::Num { min: 0.3, max: 2.0, step: 0.05 } },
            Control { key: "glow", label: "Streak glow", group: "Stab", help: "Strength of the light along the bundle.", kind: ControlKind::Num { min: 0.0, max: 0.5, step: 0.02 } },
            Control { key: "star", label: "Star size", group: "Tip", help: "Length of the star flaring at the tip, in pixels.", kind: ControlKind::Num { min: 10.0, max: 34.0, step: 1.0 } },
            Control { key: "twinkles", label: "Twinkles", group: "Tip", help: "Twinkles left hanging at the tip.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "lines", label: "Speed lines", group: "Speed lines", help: "How many speed lines race along (chance per frame).", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "line_len", label: "Line length", group: "Speed lines", help: "How long the speed lines are.", kind: ControlKind::Num { min: 0.5, max: 1.6, step: 0.05 } },
            Control { key: "tip_sparks", label: "Tip sparks", group: "Sparks", help: "Sparks thrown off the tip.", kind: ControlKind::Count { min: 1, max: 24 } },
            Control { key: "flecks", label: "Flecks", group: "Sparks", help: "Flecks of light drifting round the tip.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "palette", label: "Stab colours", group: "Colour", help: "Ramp for the streaks and star, dark to light.", kind: ControlKind::Palette },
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
    let stance = pose! { ..READY, weapon: "sword", x: -14, fx: 12, fy: -21, sa: -0.3 };
    // the hand comes back to the hip with the point forward, then the whole arm goes out along the blade
    let back = pose! { ..stance, crouch: 5, lean: -3, fx: -3, fy: -19, sa: -0.05, bx: 8, by: -30, armsFront: true, ffx: 10, fbx: -8 };
    let lunge = pose! { ..stance, crouch: 6, lean: 6, fx: 23, fy: -20, sa: 0, bx: -8, by: -24, ffx: 15, fbx: -11, toeB: true };
    Act {
        targets: vec![TargetDef { x: Some(80.0) }],
        poses: Some(vec![
            key(-0.46, stance.clone()),
            key(-0.24, back.clone()),
            key(-0.05, pose! { ..back, crouch: 6, fx: -5 }),
            key_how(0.0, pose! { ..lunge, ghost: 1 }, "snap"),
            key_how(0.07, lunge.clone(), "snap"),
            key(0.3, pose! { ..lunge, crouch: 5, lean: 5 }),
            key(0.7, stance),
        ]),
        hits: vec![Hit { t: 0.07, stop: Some(0.12), shake: Some(0.14), amp: Some(2.0), push: Some(2.8), straw: Some(16.0), y: Some(-26.0), ..Hit::DEFAULT }],
        dust: vec![Dust { t: 0.0, x: -24.0, n: Some(6.0), dir: Some(-1.0), c: None }, Dust { t: 0.07, x: 1.0, n: Some(6.0), dir: Some(1.0), c: None }],
        ..Act::DEFAULT
    }
}

const OUT: f64 = 0.07; // the point arrives
const HOLD: f64 = 0.06;
const PULL: f64 = 0.2;

// a long four-point star: the forward and back arms long, up and down shorter, thick at the heart
fn long_star(p: &mut Painter, x: f64, y: f64, l: f64, k: f64, c: &[u32]) {
    if l < 1.0 {
        return;
    }
    for [dx, dy, len] in [[1.0, 0.0, l], [-1.0, 0.0, l * 0.7], [0.0, -1.0, l * 0.42], [0.0, 1.0, l * 0.42]] {
        let mut d = 1.0;
        while d <= len {
            let u = d / len;
            let col = if u < 0.3 { WHITE } else if u < 0.65 { c[5] } else { c[4] };
            p.dot(x + dx * d, y + dy * d, col, if u < 0.7 { 1.0 } else { 1.0 - (u - 0.7) / 0.35 });
            if u < 0.25 && len > 6.0 {
                p.dot(x + dx * d - dy, y + dy * d + dx, c[5], 1.0);
                p.dot(x + dx * d + dy, y + dy * d - dx, c[5], 1.0);
            }
            d += 0.5;
        }
    }
    for [dx, dy] in [[1.0, 1.0], [1.0, -1.0], [-1.0, 1.0], [-1.0, -1.0]] {
        let mut d = 1.0;
        while d <= js::min(3.0, l * 0.14) {
            p.px(x + dx * d, y + dy * d, if d < 2.0 { c[5] } else { c[4] });
            d += 1.0;
        }
    }
    p.px(x, y, WHITE);
    p.glow(x, y, 6.0 + l * 1.3, c[4], 0.35 * k);
    p.glow(x, y, 3.0 + l * 0.4, WHITE, 0.3 * k);
}

struct Streak {
    off: f64,
    x0: f64,
    t0: f64,
    w: f64,
    hot: bool,
    len: f64,
}
struct Line {
    x: f64,
    y: f64,
    l: f64,
    v: f64,
    t: f64,
}

const HX: f64 = 9.0;
const HY: f64 = -20.0;

#[derive(Clone, Copy)]
struct Knobs {
    lines: f64,
    line_len: f64,
    sparks: usize,
    flecks: usize,
    stars: usize,
    star: f64,
    glow: f64,
}

struct Thrust {
    c: Vec<u32>,
    rg: Rng,
    ps: Particles,
    lights: Lights,
    reach: f64,
    tx: f64,
    ty: f64,
    streaks: Vec<Streak>,
    lines: Vec<Line>,
    t: f64,
    struck: bool,
    k: Knobs,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let rg = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(rg.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(o.ramp("sparks")), ..Default::default() });
    let reach = o.num("reach");
    let (tx, ty) = (HX + reach, HY);
    let spread = o.num("spread");
    // the bundle: streaks fanned at the hand, meeting at the point; the middle one hottest
    let streaks = [-7.0, -4.0, -2.0, 0.0, 2.0, 4.0, 7.0]
        .iter()
        .map(|&off: &f64| {
            let x0 = HX + 1.0 + rg.range(0.0, 5.0) + off.abs() * 0.6;
            let t0 = rg.range(0.0, 0.02) + off.abs() * 0.003;
            Streak { off: off * spread, x0, t0, w: if off == 0.0 { 2.0 } else { 1.0 }, hot: off == 0.0, len: rg.range(0.75, 1.0) }
        })
        .collect();
    let k = Knobs {
        lines: o.num("lines"),
        line_len: o.num("line_len"),
        sparks: o.num("tip_sparks") as usize,
        flecks: o.num("flecks") as usize,
        stars: o.num("twinkles") as usize,
        star: o.num("star"),
        glow: o.num("glow"),
    };
    Box::new(Thrust { c, rg, ps, lights: Lights::new(), reach, tx, ty, streaks, lines: Vec::new(), t: 0.0, struck: false, k })
}

impl Sim for Thrust {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let (rg, t, c, tx, ty) = (&self.rg, self.t, &self.c, self.tx, self.ty);
        // speed lines race forward beside the bundle while it shoots out and just after
        if t < OUT + 0.08 && rg.chance(self.k.lines) {
            let s = rg.sign();
            let x = HX + rg.range(0.0, self.reach * 0.6);
            let y = HY + s * rg.range(7.0, 17.0);
            let l = rg.range(18.0, 42.0) * self.k.line_len;
            let v = rg.range(200.0, 340.0);
            self.lines.push(Line { x, y, l, v, t });
        }
        self.lines.retain(|l| t - l.t <= 0.24);
        for l in self.lines.iter_mut() {
            l.x += l.v * dt;
        }
        if !self.struck && t >= OUT {
            self.struck = true;
            self.lights.add(tx, ty, 44.0, c[4], 0.45, 0.3);
            self.lights.add(tx, ty, 14.0, WHITE, 0.6, 0.06);
            for _ in 0..self.k.sparks {
                let a = rg.range(-0.55, 0.45);
                let sp = rg.range(150.0, 330.0);
                let life = rg.range(0.12, 0.35);
                self.ps.spawn(P::SPARK, tx, ty, js::cos(a) * sp, js::sin(a) * sp - 30.0, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..self.k.flecks {
                let a = rg.range(-0.9, 0.9) + (if rg.chance(0.3) { PI } else { 0.0 });
                let sp = rg.range(40.0, 120.0);
                let (x, y, life) = (tx + rg.range(-6.0, 2.0), ty + rg.range(-2.0, 2.0), rg.range(0.25, 0.5));
                let col = if rg.chance(0.5) { c[5] } else { c[4] };
                self.ps.spawn(P::MOTE, x, y, js::cos(a) * sp, js::sin(a) * sp, life, col, 0.6, 0.0, 0);
            }
            for _ in 0..self.k.stars {
                let (x, y, life) = (tx + rg.range(-10.0, 8.0), ty + rg.range(-9.0, 9.0), rg.range(0.2, 0.4));
                let col = if rg.chance(0.5) { c[5] } else { WHITE };
                let (size, delay) = (rg.range(1.0, 2.0), rg.range(0.06, 0.2));
                self.ps.spawn(P::STAR, x, y, 0.0, -3.0, life, col, size, delay, 0);
            }
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t, tx, ty) = (&self.c, self.t, self.tx, self.ty);
        // the point catches the light before it goes
        if t < 0.05 {
            sparkle(p, HX + 2.0, HY, 5.0 * (1.0 - t / 0.05) + 1.0, c[5], c[3], 0.4);
        }
        // speed lines: dotted, white at the head, dimming back along their length
        for l in &self.lines {
            let k = (t - l.t) / 0.24;
            let mut d = 0.0;
            while d < l.l * (1.0 - k * 0.6) {
                p.dot(l.x - d, l.y, if d < 3.0 { WHITE } else if d < l.l * 0.4 { c[5] } else { c[3] }, (1.0 - d / l.l) * (1.0 - k));
                d += 1.0;
            }
        }
        // the bundle: each streak shoots from the hand to the point, holds, then is drawn in to the point
        let pull = smooth(OUT + HOLD, OUT + HOLD + PULL, t);
        for s in &self.streaks {
            let u = clamp01((t - s.t0) / OUT);
            let head = ease::out_expo(u);
            if u <= 0.0 || pull >= 1.0 {
                continue;
            }
            // the outer streaks stop short of the point and trail a little behind, so each reads on its own
            let y0 = HY + s.off;
            let end = s.x0 + (tx - s.x0) * s.len;
            let x1 = s.x0 + (end - s.x0) * head;
            let xa = s.x0 + (end - s.x0) * js::max(pull, head * 0.35 * (1.0 - s.len) * 3.0);
            let y_at = |x: f64| y0 + (ty - y0) * clamp01((x - s.x0) / (tx - s.x0)) * 0.85;
            let mut x = xa;
            while x <= x1 {
                let v = (x - xa) / js::max(1.0, x1 - xa);
                let col = if v > 0.88 {
                    WHITE
                } else if s.hot {
                    if v > 0.35 {
                        c[6]
                    } else {
                        c[5]
                    }
                } else if v > 0.55 {
                    c[5]
                } else if v > 0.25 {
                    c[4]
                } else {
                    c[3]
                };
                p.dot(x, y_at(x), col, if v < 0.12 { v / 0.12 } else { 1.0 });
                if s.w > 1.0 && v > 0.1 {
                    p.dot(x, y_at(x) + 1.0, if v > 0.6 { c[5] } else { c[3] }, if v < 0.2 { v / 0.2 } else { 1.0 });
                }
                x += 0.5;
            }
        }
        if t < OUT + HOLD + PULL {
            p.glow_line(HX + (tx - HX) * pull, HY, HX + (tx - HX) * ease::out_expo(clamp01(t / OUT)), ty, 6.0, c[4], self.k.glow * (1.0 - pull));
        }
        // the long star at the point, and a pierce ring shed from it
        let q = t - OUT;
        if (0.0..0.4).contains(&q) {
            let g = ease::out_back_s(clamp01(q / 0.04), 2.4) * (1.0 - smooth(0.08, 0.4, q)) * (1.0 + 0.12 * js::sin(q * 70.0));
            long_star(p, tx, ty, self.k.star * g, 1.0 - q / 0.4, c);
        }
        if (0.0..0.2).contains(&q) {
            let k = q / 0.2;
            let rx = 2.0 + 7.0 * ease::out_cubic(k);
            let ry = 4.0 + 12.0 * ease::out_cubic(k);
            let mut a = 0.0;
            while a < TAU {
                p.dot(tx + 4.0 + 10.0 * k + js::cos(a) * rx, ty + js::sin(a) * ry, if k < 0.3 { WHITE } else { c[5] }, 1.15 - k);
                a += 0.05;
            }
        }
        self.ps.draw(p, None);
        self.lights.draw(p);
    }
}
