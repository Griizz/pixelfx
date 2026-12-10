// The shaded smear, its light and the dotted trace follow Sprite Fusion's open-source slash
// (https://www.spritefusion.com/pixel-art-vfx/slash), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{glow_along, on_swing, smear, through, trace, travel, Swing, Travel};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Claw swipe",
        desc: "Three claw marks rake down one after another, white-hot, cooling through orange to red, then close up from both ends and leave a dotted scar, with hot flecks and drips.",
        tags: &["melee", "claw", "swipe", "beast", "scratch", "combat", "directional", "one-shot"],
        size: [128.0, 96.0],
        origin: [36.0, 84.0],
        duration: 0.9,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#2a0808", "#5c0f12", "#a51d1d", "#e2401f", "#ff8a2a", "#ffd166", "#fff3c4", "#ffffff"],
            "sparks": ["#fff3c4", "#ffd166", "#ff8a2a", "#c42a1a"],
            "claws": 3,
            "length": 1,
            "width": 4.2,
            "gap": 8,
            "flecks": 7,
            "hot_bits": 5,
            "drips": 2,
            "glow": 0.42,
            "scar": 0.8,
            "seed": 8
        }"##,
        controls: &[
            Control { key: "claws", label: "Claw marks", group: "Claws", help: "How many claw marks rake down.", kind: ControlKind::Count { min: 1, max: 5 } },
            Control { key: "length", label: "Claw length", group: "Claws", help: "How long each mark is.", kind: ControlKind::Num { min: 0.5, max: 1.15, step: 0.05 } },
            Control { key: "width", label: "Claw width", group: "Claws", help: "How thick the first mark is, in pixels.", kind: ControlKind::Num { min: 2.5, max: 6.0, step: 0.1 } },
            Control { key: "gap", label: "Claw spacing", group: "Claws", help: "How far apart the marks are.", kind: ControlKind::Num { min: 4.0, max: 12.0, step: 0.5 } },
            Control { key: "glow", label: "Glow", group: "Light", help: "Strength of the heat glow along each mark.", kind: ControlKind::Num { min: 0.0, max: 0.8, step: 0.02 } },
            Control { key: "scar", label: "Scar", group: "Light", help: "How strongly the dotted scar lingers.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "flecks", label: "Hot flecks", group: "Sparks", help: "Hot sparks thrown on along each rake.", kind: ControlKind::Count { min: 1, max: 14 } },
            Control { key: "hot_bits", label: "Embers", group: "Sparks", help: "Embers drifting off each wound.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "drips", label: "Drips", group: "Sparks", help: "Drips running off each wound.", kind: ControlKind::Count { min: 0, max: 5 } },
            Control { key: "palette", label: "Claw colours", group: "Colour", help: "Ramp for the marks, dark to white-hot.", kind: ControlKind::Palette },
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
    let ready = pose! { ..READY, weapon: "claw", offWeapon: "claw", sa: -0.4, sb: -0.9, crouch: 5, lean: 3, fx: 14, fy: -21, bx: 8, by: -25, ffx: 9, fbx: -8 };
    let high = pose! { ..ready, x: -6, crouch: 4, lean: -3, fx: 3, fy: -41, sa: -1.4, bx: 7, by: -18, sb: -0.3, ffx: 10 };
    Act {
        targets: vec![TargetDef { x: Some(58.0) }],
        poses: Some(vec![
            key(-0.46, pose! { ..ready, x: -6 }),
            key(-0.2, high.clone()),
            key(-0.05, pose! { ..high, crouch: 5 }),
            key_how(0.0, pose! { ..ready, x: 0, crouch: 3, lean: 4, fx: 19, fy: -36, sa: -0.9, bx: -7, by: -24, ghost: 1 }, "snap"),
            key_how(0.05, pose! { ..ready, x: 2, crouch: 5, lean: 6, fx: 23, fy: -24, sa: 0.5, bx: -7, by: -24, ffx: 13, fbx: -10, toeB: true }, "snap"),
            key_how(0.1, pose! { ..ready, x: 3, crouch: 7, lean: 7, fx: 22, fy: -12, sa: 1.2, bx: -7, by: -24, ffx: 13, fbx: -10, toeB: true }, "snap"),
            key(0.42, pose! { ..ready, x: 3, crouch: 6, lean: 5, fx: 21, fy: -13, sa: 1.1, bx: -6, by: -22, ffx: 13, fbx: -10 }),
            key(0.9, pose! { ..ready, x: -6 }),
        ]),
        hits: vec![
            Hit { t: 0.04, stop: Some(0.03), push: Some(0.9), straw: Some(5.0), y: Some(-30.0), flash: Some(0.03), ..Hit::DEFAULT },
            Hit { t: 0.08, stop: Some(0.03), push: Some(0.9), straw: Some(5.0), y: Some(-26.0), flash: Some(0.03), ..Hit::DEFAULT },
            Hit { t: 0.12, stop: Some(0.08), shake: Some(0.14), amp: Some(2.0), push: Some(1.4), straw: Some(9.0), y: Some(-18.0), ..Hit::DEFAULT },
        ],
        dust: vec![Dust { t: 0.1, x: 12.0, n: Some(6.0), dir: Some(1.0), c: None }],
        ..Act::DEFAULT
    }
}

const RAKE: f64 = 0.05; // each mark tears open
const STAGGER: f64 = 0.04;
const CLOSE0: f64 = 0.16; // then closes up from both ends
const CLOSE: f64 = 0.3;

#[derive(Clone, Copy)]
struct Knobs {
    flecks: usize,
    hot_bits: usize,
    drips: usize,
    glow: f64,
    scar: f64,
}

struct Mark {
    s: Swing,
    t0: f64,
    w: f64,
    open: bool,
    end: Travel,
}

struct ClawSwipe {
    c: Vec<u32>,
    rg: Rng,
    ps: Particles,
    drips: Bits,
    lights: Lights,
    marks: Vec<Mark>,
    t: f64,
    k: Knobs,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let rg = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(rg.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(o.ramp("sparks")), ..Default::default() });
    let drips = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    // three marks raking down and back, each a little lower and further out than the last
    let n = o.num("claws") as usize;
    let (len, width, gap) = (o.num("length"), o.num("width"), o.num("gap"));
    let marks = (0..n)
        .map(|i| {
            let fi = i as f64;
            let s = through(31.0 + fi * gap, -23.0 + fi * 2.0, 1.84, 1.0, 40.0, (0.84 - fi * 0.05) * len, 0.5);
            let end = travel(&s, s.span);
            Mark { s, t0: fi * STAGGER, w: width - fi * 0.4, open: false, end }
        })
        .collect();
    let k = Knobs { flecks: o.num("flecks") as usize, hot_bits: o.num("hot_bits") as usize, drips: o.num("drips") as usize, glow: o.num("glow"), scar: o.num("scar") };
    Box::new(ClawSwipe { c, rg, ps, drips, lights: Lights::new(), marks, t: 0.0, k })
}

impl Sim for ClawSwipe {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let (rg, c, t) = (&self.rg, &self.c, self.t);
        for m in self.marks.iter_mut() {
            if !m.open && t >= m.t0 + RAKE * 0.7 {
                m.open = true;
                self.lights.add(m.end.x, m.end.y - 6.0, 34.0, c[4], 0.45, 0.3);
                // hot flecks thrown on along the rake, and drips running off the wound
                for _ in 0..self.k.flecks {
                    let a = js::atan2(m.end.dy, m.end.dx) + rg.range(-0.5, 0.5);
                    let sp = rg.range(110.0, 260.0);
                    let life = rg.range(0.12, 0.32);
                    self.ps.spawn(P::SPARK, m.end.x, m.end.y, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
                }
                for _ in 0..self.k.hot_bits {
                    let [x, y] = on_swing(&m.s, m.s.r, m.s.span * rg.range(0.15, 0.9));
                    let vx = rg.range(-60.0, -10.0);
                    let vy = rg.range(-30.0, 30.0);
                    let life = rg.range(0.2, 0.4);
                    let col = if rg.chance(0.5) { c[5] } else { c[4] };
                    self.ps.spawn(P::MOTE, x, y, vx, vy, life, col, 0.5, 0.0, 0);
                }
                for _ in 0..self.k.drips {
                    let [x, y] = on_swing(&m.s, m.s.r - 1.0, m.s.span * rg.range(0.35, 0.75));
                    let vx = rg.range(-8.0, 8.0);
                    let vy = rg.range(10.0, 40.0);
                    self.drips.add(Bit { kind: B::DRIP, x, y, vx, vy, g: 0.55, life: 1.2, c: c[3], ..Bit::default() });
                }
            }
        }
        self.drips.update(dt);
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        let n = c.len();
        let nf = n as f64;
        for m in &self.marks {
            let u = t - m.t0;
            if u < 0.0 {
                continue;
            }
            let s_ = m.s.span;
            let head = s_ * ease::out_expo(clamp01(u / RAKE));
            let cl = smooth(CLOSE0, CLOSE0 + CLOSE, u);
            let lo = (s_ / 2.0) * cl;
            let hi = js::min(head, s_ - (s_ / 2.0) * cl);
            let heat = clamp01(1.0 - (t - m.t0) / 0.42);
            if hi - lo > 0.02 {
                // a lens: sharp at both ends, thickest in the middle; white-hot at the core, cooling outward and with time
                smear(
                    p,
                    &m.s,
                    lo,
                    hi,
                    m.w,
                    |uu, r, out, _| {
                        let v = uu / s_;
                        let w = m.w * js::pow(js::sin(PI * v), 1.15) * (1.0 - 0.55 * cl);
                        let off = (r - (m.s.r - m.w / 2.0)).abs() / (w / 2.0 + 0.01);
                        if w < 0.5 || off > 1.0 {
                            return 0;
                        }
                        let ci = js::round((1.0 - heat) * 5.2 + off * 1.6 + (if head < s_ { (s_ - uu) / s_ } else { 0.0 }) * 0.5);
                        out.c = c[n - 1 - clamp(ci, 0.0, nf - 2.0) as usize];
                        0
                    },
                    0.0,
                    2.0,
                );
                glow_along(p, &m.s, m.s.r - m.w / 2.0, lo, hi, 11.0, c[4], self.k.glow * heat * heat, 0.0, 0.2);
            }
            // where it has closed, a dotted red scar lingers and fades
            let k = self.k.scar * (1.0 - clamp01((u - CLOSE0 - CLOSE * 0.5) / 0.4));
            if cl > 0.05 && k > 0.0 {
                trace(p, &m.s, m.s.r - m.w / 2.0, 0.04 * s_, lo, c[2], k, 0.0, 0.6);
                trace(p, &m.s, m.s.r - m.w / 2.0, s_ - lo, 0.96 * s_, c[2], k, 0.0, 0.6);
            }
            // the claw tip glints as it tears in
            let g = u - RAKE * 0.4;
            if g > 0.0 && g < 0.16 {
                sparkle(p, m.end.x, m.end.y, 5.0 * ease::out_back(js::min(1.0, g / 0.04)) * (1.0 - g / 0.16), c[6], c[4], 0.4);
            }
        }
        self.drips.draw(p);
        self.ps.draw(p, None);
        self.lights.draw(p);
    }
}
