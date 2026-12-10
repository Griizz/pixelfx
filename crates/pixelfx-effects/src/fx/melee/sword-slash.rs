// The crescent, echo, trail, glint and spark recipe is adapted from Sprite Fusion's open-source slash
// (https://www.spritefusion.com/pixel-art-vfx/slash), MIT License, Copyright (c) 2026 Hugo Duprez.
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Sword slash",
        desc: "A tilted crescent whips round in two frames, cools from white to deep blue as it trails off, glints at the tip and throws sparks.",
        tags: &["melee", "slash", "sword", "combat", "directional", "one-shot"],
        size: [136.0, 104.0],
        origin: [44.0, 92.0],
        duration: 0.75,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#212f6b", "#2c58aa", "#3a8bd8", "#62c8f4", "#b8c9e8", "#e8f1ff", "#ffffff"],
            "sparks": ["#fff3a6", "#ffe26b", "#ff8a2a", "#f2561d"],
            "radius": 42,
            "thick": 12,
            "tilt": -0.38,
            "squash": 0.6,
            "shavings": 16,
            "cut_sparks": 10,
            "glint": 9,
            "glow": 0.5,
            "seed": 2
        }"##,
        controls: &[
            Control { key: "radius", label: "Slash radius", group: "Crescent", help: "How wide the curve of the cut is, in pixels.", kind: ControlKind::Num { min: 30.0, max: 50.0, step: 1.0 } },
            Control { key: "thick", label: "Thickness", group: "Crescent", help: "How thick the crescent is at its widest.", kind: ControlKind::Num { min: 6.0, max: 16.0, step: 0.5 } },
            Control { key: "tilt", label: "Tilt", group: "Crescent", help: "How far the cut is tipped over.", kind: ControlKind::Num { min: -0.8, max: 0.0, step: 0.02 } },
            Control { key: "squash", label: "Squash", group: "Crescent", help: "How flat the swing's circle is seen from the side.", kind: ControlKind::Num { min: 0.35, max: 0.9, step: 0.01 } },
            Control { key: "glow", label: "Edge glow", group: "Light", help: "Strength of the light riding the head of the swing.", kind: ControlKind::Num { min: 0.0, max: 0.9, step: 0.02 } },
            Control { key: "glint", label: "Tip glint", group: "Light", help: "Size of the star glint at the tip, in pixels.", kind: ControlKind::Num { min: 0.0, max: 14.0, step: 0.5 } },
            Control { key: "shavings", label: "Shavings", group: "Sparks", help: "Bright shavings flung off the arc.", kind: ControlKind::Count { min: 0, max: 32 } },
            Control { key: "cut_sparks", label: "Edge sparks", group: "Sparks", help: "Sparks thrown off the edge as it stops.", kind: ControlKind::Count { min: 1, max: 20 } },
            Control { key: "palette", label: "Slash colours", group: "Colour", help: "Ramp for the crescent, dark to light.", kind: ControlKind::Palette },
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
    let guard = pose! { ..READY, weapon: "sword", fx: 12, fy: -21, sa: -0.85 };
    // the blade goes back past his head, then lags behind the hand on the way through, so the wrist breaks and it whips
    let wind = pose! { ..guard, x: -8, crouch: 4, lean: -4, fx: -7, fy: -35, sa: -2.65, bx: 9, by: -25, armsFront: true, ffx: 9, fbx: -8 };
    let cut = pose! { ..guard, x: 0, crouch: 2, lean: 3, fx: 16, fy: -37, sa: -1.45, bx: -7, by: -24, ffx: 11, fbx: -10, ghost: 1 };
    let down = pose! { ..guard, x: 2, crouch: 5, lean: 5, fx: 20, fy: -21, sa: 0.62, bx: -9, by: -24, ffx: 13, fbx: -10, toeB: true };
    Act {
        targets: vec![TargetDef { x: Some(58.0) }],
        poses: Some(vec![
            key(-0.55, pose! { ..guard, x: -8 }),
            key(-0.3, wind.clone()),
            key(-0.08, pose! { ..wind, crouch: 5, lean: -5 }),
            key_how(0.0, cut, "snap"),
            key_how(0.06, down.clone(), "snap"),
            key(0.3, pose! { ..down, x: 3, crouch: 6 }),
            key(0.58, pose! { ..guard, x: 1, crouch: 3, fx: 15, fy: -21, sa: 0.1, bx: -5, by: -21, ffx: 9, fbx: -7 }),
            key(0.86, pose! { ..guard, x: -8 }),
        ]),
        hits: vec![Hit { t: 0.06, stop: Some(0.14), shake: Some(0.18), amp: Some(2.0), push: Some(2.8), straw: Some(18.0), ..Hit::DEFAULT }],
        dust: vec![Dust { t: 0.06, x: 16.0, n: Some(7.0), dir: Some(1.0), c: None }, Dust { t: 0.06, x: -11.0, n: Some(4.0), dir: Some(-1.0), c: None }],
        ..Act::DEFAULT
    }
}

#[derive(Clone)]
struct Arc {
    cx: f64,
    cy: f64,
    r: f64,
    sy: f64,
    rot: f64,
    a0: f64,
    a1: f64,
    w: f64,
    t0: f64,
    sweep: f64,
    hold: f64,
    trail: f64,
    ramp: Vec<u32>,
}

// a point on the slash's tilted ellipse
fn on_arc(s: &Arc, r: f64, a: f64) -> [f64; 2] {
    let lx = js::cos(a) * r;
    let ly = js::sin(a) * r * s.sy;
    let c = js::cos(s.rot);
    let n = js::sin(s.rot);
    [s.cx + lx * c - ly * n, s.cy + lx * n + ly * c]
}

// the smear: thickest just behind the leading edge, tapering to a hair at the tail
fn crescent(p: &mut Painter, s: &Arc, ta: f64, l: f64, w_: f64, age: f64) {
    if l.abs() < 0.02 || w_ < 0.3 {
        return;
    }
    let rr = &s.ramp;
    let n = rr.len();
    let nf = n as f64;
    let dir = js::sign(l);
    let span = l.abs();
    let c = js::cos(s.rot);
    let sn = js::sin(s.rot);
    let b = s.r + 2.0;
    p.shade(s.cx - b, s.cy - b, s.cx + b, s.cy + b, |x, y, out| {
        let dx = x - s.cx;
        let dy = y - s.cy;
        let lx = dx * c + dy * sn;
        let ly = (-dx * sn + dy * c) / s.sy;
        let r = js::hypot(lx, ly);
        if r > s.r + 0.5 || r < s.r - w_ - 1.0 {
            return 0;
        }
        let mut u = (dir * (js::atan2(ly, lx) - ta)) % TAU;
        if u < 0.0 {
            u += TAU;
        }
        if u > span {
            return 0;
        }
        let v = u / span;
        let w = w_ * js::pow(js::sin(PI * js::pow(v, 2.2)), 0.6);
        if w < 0.35 {
            return 0;
        }
        let q = (s.r - r) / w;
        if q < 0.0 || q > 1.0 {
            return 0;
        }
        let ci = if q < 0.22 && age < 0.5 { 0.0 } else { js::round(q * (nf - 1.0) * 0.75 + age * 2.4 - v * 0.8 + 0.4) };
        out.c = rr[n - 1 - clamp(ci, 0.0, nf - 1.0) as usize];
        out.a = js::min(1.0, v / 0.4);
        0
    });
    let mut u = 0.0;
    while u <= span {
        let [x, y] = on_arc(s, s.r - w_ * 0.4, ta + dir * u);
        p.glow(x, y, 5.0 + w_, rr[n - 3], 0.22 * (1.0 - age) * (u / span));
        u += 0.3;
    }
}

fn draw_slash(p: &mut Painter, s: &Arc, t: f64) {
    let u = t - s.t0;
    if u < 0.0 {
        return;
    }
    let span = s.a1 - s.a0;
    let head = ease::out_expo(clamp01(u / s.sweep));
    let tail = smooth(s.sweep + s.hold, s.sweep + s.hold + s.trail, u);
    let age = clamp01(u / (s.sweep + s.hold + s.trail));
    if tail < 1.0 {
        crescent(p, s, s.a0 + span * tail, span * (head - tail), s.w * (1.0 - tail * 0.55), age);
    }
    // a dotted trace of the blade's path lingers where the smear has already gone
    let th = 0.7 * (1.0 - clamp01((u - s.sweep - s.hold) / (s.trail + 0.2)));
    if tail > 0.02 && th > 0.0 {
        let mut k = 0.0;
        while k <= tail {
            let [x, y] = on_arc(s, s.r - 0.5, s.a0 + span * k);
            p.dot(x, y, s.ramp[1], th * (0.4 + 0.6 * k));
            k += 0.6 / (span.abs() * s.r);
        }
    }
}

struct Tip {
    x: f64,
    y: f64,
    dx: f64,
    dy: f64,
}

fn tip_of(s: &Arc) -> Tip {
    let [x, y] = on_arc(s, s.r - s.w * 0.3, s.a1);
    let [x2, y2] = on_arc(s, s.r - s.w * 0.3, s.a1 + js::sign(s.a1 - s.a0) * 0.05);
    let h = js::hypot(x2 - x, y2 - y);
    let l = if h == 0.0 || h.is_nan() { 1.0 } else { h };
    Tip { x, y, dx: (x2 - x) / l, dy: (y2 - y) / l }
}

#[derive(Clone, Copy)]
struct Knobs {
    shavings: usize,
    sparks: usize,
    glint: f64,
    glow: f64,
}

struct SwordSlash {
    c: Vec<u32>,
    rg: Rng,
    ps: Particles,
    a: Arc,
    e: Arc,
    tip: Tip,
    t: f64,
    landed: bool,
    k: Knobs,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let rg = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(rg.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(o.ramp("sparks")), ..Default::default() });
    let r0 = o.num("radius");
    let (a0, a1) = (-2.55, 0.95);
    // the main smear, and a thinner echo just inside it a beat behind
    let a = Arc { cx: 6.0, cy: -26.0, r: r0, sy: o.num("squash"), rot: o.num("tilt"), a0, a1, w: o.num("thick"), t0: 0.0, sweep: 0.06, hold: 0.06, trail: 0.24, ramp: c.clone() };
    let e = Arc {
        r: r0 * (33.0 / 42.0),
        w: r0 * (4.5 / 42.0),
        a0: a0 + (a1 - a0) * 0.1,
        a1: a1 - (a1 - a0) * (0.15 / 3.5),
        t0: 0.017,
        hold: 0.03,
        trail: 0.2,
        ramp: c[0..6].to_vec(),
        ..a.clone()
    };
    let tip = tip_of(&a);
    let k = Knobs { shavings: o.num("shavings") as usize, sparks: o.num("cut_sparks") as usize, glint: o.num("glint"), glow: o.num("glow") };
    Box::new(SwordSlash { c, rg, ps, a, e, tip, t: 0.0, landed: false, k })
}

impl Sim for SwordSlash {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let (rg, c, a, tip) = (&self.rg, &self.c, &self.a, &self.tip);
        if !self.landed && self.t >= a.sweep {
            self.landed = true;
            // sparks off the edge where it stops, and bright shavings flung off the arc
            for _ in 0..self.k.sparks {
                let an = js::atan2(tip.dy, tip.dx) + rg.range(-0.5, 0.5);
                let sp = rg.range(150.0, 400.0);
                let life = rg.range(0.12, 0.35);
                self.ps.spawn(P::SPARK, tip.x, tip.y, js::cos(an) * sp, js::sin(an) * sp, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..self.k.shavings {
                let an = a.a0 + (a.a1 - a.a0) * rg.range(0.3, 1.0);
                let [x, y] = on_arc(a, a.r, an);
                let ox = x - a.cx;
                let oy = y - a.cy;
                let h = js::hypot(ox, oy);
                let l = if h == 0.0 || h.is_nan() { 1.0 } else { h };
                let sp = rg.range(30.0, 100.0);
                let life = rg.range(0.25, 0.55);
                let col = c[4 + rg.int(0.0, 1.0) as usize];
                self.ps.spawn(P::MOTE, x, y, (ox / l) * sp, (oy / l) * sp - 10.0, life, col, 0.6, 0.0, 0);
            }
        }
        self.ps.update(dt);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t, a, tip) = (&self.c, self.t, &self.a, &self.tip);
        draw_slash(p, &self.e, t);
        draw_slash(p, a, t);
        // the tip glints as the edge arrives
        let g = t - a.sweep * 0.6;
        if g > 0.0 && g < 0.22 {
            sparkle(p, tip.x, tip.y, self.k.glint * ease::out_back(js::min(1.0, g / 0.05)) * (1.0 - g / 0.22), c[5], c[3], 0.6);
        }
        // light rides the head of the swing
        if t < 0.3 {
            let [x, y] = on_arc(a, a.r - 4.0, a.a0 + (a.a1 - a.a0) * ease::out_expo(clamp01(t / a.sweep)));
            p.glow(x, y, 40.0, c[3], self.k.glow * (1.0 - t / 0.3));
        }
        self.ps.draw(p, None);
    }
}
