// The speed lines are adapted from Sprite Fusion's open-source dash and the ray star from his sparkle
// (https://www.spritefusion.com/pixel-art-vfx), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{between, lit, sparkle_reach, Span};
use pixelfx::core::bounds::{self, rect, Fly};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Thrust",
        desc: "A piercing stab: a bundle of streaks shoots out from the hand to a point, a long four-point star flares at the tip with a pierce ring, sparks and speed lines.",
        tags: &["melee", "thrust", "stab", "spear", "rapier", "pierce", "combat", "directional", "one-shot"],
        geometry,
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
    for [dx, dy, len] in [[1.0, 0.0, l], [-1.0, 0.0, l * STAR_ARMS.0], [0.0, -1.0, l * STAR_ARMS.1], [0.0, 1.0, l * STAR_ARMS.1]] {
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
    p.glow(x, y, STAR_GLOWS[0].0 + l * STAR_GLOWS[0].1, c[4], STAR_GLOWS[0].2 * k);
    p.glow(x, y, STAR_GLOWS[1].0 + l * STAR_GLOWS[1].1, WHITE, STAR_GLOWS[1].2 * k);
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
// the bundle: where its streaks start (across, how far each of the six off the middle drops back), their offsets across at
// the hand (a spread of 1) and how much of the way to the point the outer ones stop short
const STREAK_X0: (f64, f64) = (5.0, 0.6);
const STREAK_OFF: [f64; 7] = [-7.0, -4.0, -2.0, 0.0, 2.0, 4.0, 7.0];
const STREAK_SHORT: Span = [0.75, 1.0];
// the speed lines: how far along the reach they start, how far off the middle, length, speed, how long they live
const LINE_X: f64 = 0.6;
const LINE_Y: Span = [7.0, 17.0];
const LINE_LEN: Span = [18.0, 42.0];
const LINE_V: Span = [200.0, 340.0];
const LINE_LIFE: f64 = 0.24;
// the tip's lights (radius, strength), its sparks (aim, speed, lift, life), the flecks drifting round it (aim spread,
// speed, how far across and up, life) and the twinkles (how far across, up, life, size, rise)
const TIP_LIGHT: [(f64, f64); 2] = [(44.0, 0.45), (14.0, 0.6)];
const SPARK_AIM: Span = [-0.55, 0.45];
const SPARK_V: Span = [150.0, 330.0];
const SPARK_LIFT: f64 = 30.0;
const SPARK_LIFE: Span = [0.12, 0.35];
const FLECK_AIM: f64 = 0.9;
const FLECK_V: Span = [40.0, 120.0];
const FLECK_X: Span = [-6.0, 2.0];
const FLECK_Y: Span = [-2.0, 2.0];
const FLECK_LIFE: Span = [0.25, 0.5];
const TWINKLE_X: Span = [-10.0, 8.0];
const TWINKLE_Y: Span = [-9.0, 9.0];
const TWINKLE_LIFE: Span = [0.2, 0.4];
const TWINKLE_SIZE: Span = [1.0, 2.0];
const TWINKLE_RISE: f64 = 3.0;
// the long star at the tip peaks at this many times the `star` option (`out_back_s` at 2.4 overshoots by 1.1771, the
// flicker by 1.12); its back and up/down arms as shares of the front arm, and its two glows (radius, per length, strength);
// the glints at the hand (arm and strength); the pierce ring's start and drift across, and its width and height (at the
// start, then grown)
const STAR_PEAK: f64 = 1.32;
const STAR_ARMS: (f64, f64) = (0.7, 0.42);
const STAR_GLOWS: [(f64, f64, f64); 2] = [(6.0, 1.3, 0.35), (3.0, 0.4, 0.3)];
const HAND_GLINT: (f64, f64) = (6.0, 0.4);
const RING_AT: (f64, f64) = (4.0, 10.0);
const RING_RX: (f64, f64) = (2.0, 7.0);
const RING_RY: (f64, f64) = (4.0, 12.0);

// what the thrust's point is placed at and how far out the hand is
fn tip(o: &Opts) -> (f64, f64) {
    (HX + o.num("reach"), HY)
}

// the bundle from the hand to the point, its glow, the speed lines beside it, the long star and ring at the tip, and
// the sparks, flecks and twinkles thrown off it
fn geometry(o: &Opts) -> Geometry {
    let on = |key: &str| o.num(key) > 0.0;
    let (tx, ty) = tip(o);
    let spread = o.num("spread");
    let mut e = sparkle_reach(HX + 2.0, HY, HAND_GLINT.0, HAND_GLINT.1);
    let bundle = STREAK_OFF.iter().fold(0.0_f64, |m, off| m.max(off.abs())) * spread;
    e = e.union(rect([HX + 1.0, tx], [HY - bundle, HY + bundle + 1.0]).grow(1.0));
    e = e.union(lit(rect([HX, tx], [HY, ty]), 6.0, o.num("glow")));
    if on("lines") {
        let (long, far) = (LINE_LEN[1] * o.num("line_len"), LINE_V[1] * LINE_LIFE);
        e = e.union(rect([HX - long, HX + o.num("reach") * LINE_X + far], [HY - LINE_Y[1], HY + LINE_Y[1]]).grow(1.0));
    }
    for (r, k) in TIP_LIGHT {
        e = e.union(lit(Extent::point(tx, ty), r, k));
    }
    let l = o.num("star") * STAR_PEAK;
    e = e.union(Extent::point(tx, ty).plus(Extent::new(STAR_ARMS.0 * l + 1.0, STAR_ARMS.1 * l + 1.0, l + 1.0, STAR_ARMS.1 * l + 1.0)));
    for (r, per, k) in STAR_GLOWS {
        e = e.union(lit(Extent::point(tx, ty), r + l * per, k));
    }
    let (ring_x, ring_y) = ([RING_AT.0 - RING_RX.0, RING_AT.0 + RING_AT.1 + RING_RX.0 + RING_RX.1], RING_RY.0 + RING_RY.1);
    e = e.union(Extent::point(tx, ty).plus(rect(ring_x, [-ring_y, ring_y]).grow(1.0)));
    if on("tip_sparks") {
        e = e.union(super::lib_::spark_reach([tx; 2], [ty; 2], SPARK_AIM, SPARK_V, [SPARK_LIFT; 2], SPARK_LIFE[1]));
    }
    if on("flecks") {
        for a in [[-FLECK_AIM, FLECK_AIM], [PI - FLECK_AIM, PI + FLECK_AIM]] {
            let f = Fly::over([tx + FLECK_X[0], tx + FLECK_X[1]], [ty + FLECK_Y[0], ty + FLECK_Y[1]], [0.0; 2], [0.0; 2], FLECK_LIFE[1]).polar(a, FLECK_V);
            e = e.union(bounds::mote(&f, 0.6));
        }
    }
    if on("twinkles") {
        let f = Fly::over([tx + TWINKLE_X[0], tx + TWINKLE_X[1]], [ty + TWINKLE_Y[0], ty + TWINKLE_Y[1]], [0.0; 2], [-TWINKLE_RISE; 2], TWINKLE_LIFE[1]);
        e = e.union(bounds::twinkle(&f, TWINKLE_SIZE[1]));
    }
    e.slack().geometry()
}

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
    let (tx, ty) = tip(o);
    let spread = o.num("spread");
    // the bundle: streaks fanned at the hand, meeting at the point; the middle one hottest
    let streaks = STREAK_OFF
        .iter()
        .map(|&off: &f64| {
            let x0 = HX + 1.0 + rg.range(0.0, STREAK_X0.0) + off.abs() * STREAK_X0.1;
            let t0 = rg.range(0.0, 0.02) + off.abs() * 0.003;
            Streak { off: off * spread, x0, t0, w: if off == 0.0 { 2.0 } else { 1.0 }, hot: off == 0.0, len: between(&rg, STREAK_SHORT) }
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
            let x = HX + rg.range(0.0, self.reach * LINE_X);
            let y = HY + s * between(rg, LINE_Y);
            let l = between(rg, LINE_LEN) * self.k.line_len;
            let v = between(rg, LINE_V);
            self.lines.push(Line { x, y, l, v, t });
        }
        self.lines.retain(|l| t - l.t <= LINE_LIFE);
        for l in self.lines.iter_mut() {
            l.x += l.v * dt;
        }
        if !self.struck && t >= OUT {
            self.struck = true;
            self.lights.add(tx, ty, TIP_LIGHT[0].0, c[4], TIP_LIGHT[0].1, 0.3);
            self.lights.add(tx, ty, TIP_LIGHT[1].0, WHITE, TIP_LIGHT[1].1, 0.06);
            for _ in 0..self.k.sparks {
                let a = between(rg, SPARK_AIM);
                let sp = between(rg, SPARK_V);
                let life = between(rg, SPARK_LIFE);
                self.ps.spawn(P::SPARK, tx, ty, js::cos(a) * sp, js::sin(a) * sp - SPARK_LIFT, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..self.k.flecks {
                let a = rg.range(-FLECK_AIM, FLECK_AIM) + (if rg.chance(0.3) { PI } else { 0.0 });
                let sp = between(rg, FLECK_V);
                let (x, y, life) = (tx + between(rg, FLECK_X), ty + between(rg, FLECK_Y), between(rg, FLECK_LIFE));
                let col = if rg.chance(0.5) { c[5] } else { c[4] };
                self.ps.spawn(P::MOTE, x, y, js::cos(a) * sp, js::sin(a) * sp, life, col, 0.6, 0.0, 0);
            }
            for _ in 0..self.k.stars {
                let (x, y, life) = (tx + between(rg, TWINKLE_X), ty + between(rg, TWINKLE_Y), between(rg, TWINKLE_LIFE));
                let col = if rg.chance(0.5) { c[5] } else { WHITE };
                let (size, delay) = (between(rg, TWINKLE_SIZE), rg.range(0.06, 0.2));
                self.ps.spawn(P::STAR, x, y, 0.0, -TWINKLE_RISE, life, col, size, delay, 0);
            }
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t, tx, ty) = (&self.c, self.t, self.tx, self.ty);
        // the point catches the light before it goes
        if t < 0.05 {
            sparkle(p, HX + 2.0, HY, 5.0 * (1.0 - t / 0.05) + 1.0, c[5], c[3], HAND_GLINT.1);
        }
        // speed lines: dotted, white at the head, dimming back along their length
        for l in &self.lines {
            let k = (t - l.t) / LINE_LIFE;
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
            let rx = RING_RX.0 + RING_RX.1 * ease::out_cubic(k);
            let ry = RING_RY.0 + RING_RY.1 * ease::out_cubic(k);
            let mut a = 0.0;
            while a < TAU {
                p.dot(tx + RING_AT.0 + RING_AT.1 * k + js::cos(a) * rx, ty + js::sin(a) * ry, if k < 0.3 { WHITE } else { c[5] }, 1.15 - k);
                a += 0.05;
            }
        }
        self.ps.draw(p, None);
        self.lights.draw(p);
    }
}
