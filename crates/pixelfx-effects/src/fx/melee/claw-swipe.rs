// The shaded smear, its light and the dotted trace follow Sprite Fusion's open-source slash
// (https://www.spritefusion.com/pixel-art-vfx/slash), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{between, band, glow_along, lit, on_swing, smear, sparkle_reach, through, trace, travel, Span, Swing, Travel, OUT_BACK_PEAK};
use pixelfx::core::bounds::{self, Fly};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Claw swipe",
        desc: "Three claw marks rake down one after another, white-hot, cooling through orange to red, then close up from both ends and leave a dotted scar, with hot flecks and drips.",
        tags: &["melee", "claw", "swipe", "beast", "scratch", "combat", "directional", "one-shot"],
        geometry,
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
// the first mark: where it starts, how much lower each next one is, the way it rakes, its radius, its span (and how much
// less each next one spans) and how far along its span that start sits; each next one is thinner by `THINNER`
const CLAW_AT: [f64; 2] = [31.0, -23.0];
const CLAW_DROP: f64 = 2.0;
const CLAW_TURN: f64 = 1.84;
const CLAW_R: f64 = 40.0;
const CLAW_SPAN: f64 = 0.84;
const CLAW_SHORTER: f64 = 0.05;
const CLAW_FROM: f64 = 0.5;
const THINNER: f64 = 0.4;
// the glow riding a mark (radius), the tip's glint (arm, strength, how long it lasts), the light where a mark opens
// (up, radius, strength)
const MARK_GLOW: f64 = 11.0;
const GLINT: (f64, f64, f64) = (5.0, 0.4, 0.16);
const OPEN_LIGHT: (f64, f64, f64) = (-6.0, 34.0, 0.45);
// the flecks thrown along the rake (aim spread, speed, life), the embers off the wound (where along it, sideways and
// up speed, life, size) and the drips (where along it, how far in, sideways and down speed, gravity, life)
const FLECK_AIM: f64 = 0.5;
const FLECK_V: Span = [110.0, 260.0];
const FLECK_LIFE: Span = [0.12, 0.32];
const HOT_AT: Span = [0.15, 0.9];
const HOT_VX: Span = [-60.0, -10.0];
const HOT_VY: Span = [-30.0, 30.0];
const HOT_LIFE: Span = [0.2, 0.4];
const HOT_SIZE: f64 = 0.5;
const DRIP_AT: Span = [0.35, 0.75];
const DRIP_IN: f64 = 1.0;
const DRIP_VX: Span = [-8.0, 8.0];
const DRIP_VY: Span = [10.0, 40.0];
const DRIP_G: f64 = 0.55;
const DRIP_LIFE: f64 = 1.2;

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

// three marks raking down and back, each a little lower and further out than the last
fn marks(o: &Opts) -> Vec<Mark> {
    let n = o.num("claws") as usize;
    let (len, width, gap) = (o.num("length"), o.num("width"), o.num("gap"));
    (0..n)
        .map(|i| {
            let fi = i as f64;
            let s = through(CLAW_AT[0] + fi * gap, CLAW_AT[1] + fi * CLAW_DROP, CLAW_TURN, 1.0, CLAW_R, (CLAW_SPAN - fi * CLAW_SHORTER) * len, CLAW_FROM);
            let end = travel(&s, s.span);
            Mark { s, t0: fi * STAGGER, w: width - fi * THINNER, open: false, end }
        })
        .collect()
}

// each mark's lens, its glow, its scar, the glint at its tip, and what it throws off
fn geometry(o: &Opts) -> Geometry {
    let on = |key: &str| o.num(key) > 0.0;
    let mut e = Extent::ZERO;
    for m in marks(o) {
        let (s, end) = (&m.s, &m.end);
        let span = [0.0, s.span];
        e = e.union(band(s, span, [s.r - m.w, s.r]).grow(0.5));
        let mid = band(s, span, [s.r - m.w / 2.0; 2]);
        e = e.union(lit(mid, MARK_GLOW, o.num("glow")));
        e = e.union(mid.grow(1.0));
        e = e.union(sparkle_reach(end.x, end.y, GLINT.0 * OUT_BACK_PEAK, GLINT.1));
        e = e.union(lit(Extent::point(end.x, end.y + OPEN_LIGHT.0), OPEN_LIGHT.1, OPEN_LIGHT.2));
        if on("flecks") {
            let a = js::atan2(end.dy, end.dx);
            e = e.union(super::lib_::spark_reach([end.x; 2], [end.y; 2], [a - FLECK_AIM, a + FLECK_AIM], FLECK_V, [0.0; 2], FLECK_LIFE[1]));
        }
        if on("hot_bits") {
            let at = band(s, [s.span * HOT_AT[0], s.span * HOT_AT[1]], [s.r; 2]);
            let f = Fly::over([-at.l, at.r], [-at.t, at.b], HOT_VX, HOT_VY, HOT_LIFE[1]);
            e = e.union(bounds::mote(&f, HOT_SIZE));
        }
        if on("drips") {
            let at = band(s, [s.span * DRIP_AT[0], s.span * DRIP_AT[1]], [s.r - DRIP_IN; 2]);
            let f = Fly::over([-at.l, at.r], [-at.t, at.b], DRIP_VX, DRIP_VY, DRIP_LIFE);
            e = e.union(bounds::bits(B::DRIP, &f, DRIP_G, 0.0, 0.0, 1.0, 1.5));
        }
    }
    e.slack().geometry()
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
    let marks = marks(o);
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
                self.lights.add(m.end.x, m.end.y + OPEN_LIGHT.0, OPEN_LIGHT.1, c[4], OPEN_LIGHT.2, 0.3);
                // hot flecks thrown on along the rake, and drips running off the wound
                for _ in 0..self.k.flecks {
                    let a = js::atan2(m.end.dy, m.end.dx) + rg.range(-FLECK_AIM, FLECK_AIM);
                    let sp = between(rg, FLECK_V);
                    let life = between(rg, FLECK_LIFE);
                    self.ps.spawn(P::SPARK, m.end.x, m.end.y, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
                }
                for _ in 0..self.k.hot_bits {
                    let [x, y] = on_swing(&m.s, m.s.r, m.s.span * between(rg, HOT_AT));
                    let vx = between(rg, HOT_VX);
                    let vy = between(rg, HOT_VY);
                    let life = between(rg, HOT_LIFE);
                    let col = if rg.chance(0.5) { c[5] } else { c[4] };
                    self.ps.spawn(P::MOTE, x, y, vx, vy, life, col, HOT_SIZE, 0.0, 0);
                }
                for _ in 0..self.k.drips {
                    let [x, y] = on_swing(&m.s, m.s.r - DRIP_IN, m.s.span * between(rg, DRIP_AT));
                    let vx = between(rg, DRIP_VX);
                    let vy = between(rg, DRIP_VY);
                    self.drips.add(Bit { kind: B::DRIP, x, y, vx, vy, g: DRIP_G, life: DRIP_LIFE, c: c[3], ..Bit::default() });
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
                glow_along(p, &m.s, m.s.r - m.w / 2.0, lo, hi, MARK_GLOW, c[4], self.k.glow * heat * heat, 0.0, 0.2);
            }
            // where it has closed, a dotted red scar lingers and fades
            let k = self.k.scar * (1.0 - clamp01((u - CLOSE0 - CLOSE * 0.5) / 0.4));
            if cl > 0.05 && k > 0.0 {
                trace(p, &m.s, m.s.r - m.w / 2.0, 0.04 * s_, lo, c[2], k, 0.0, 0.6);
                trace(p, &m.s, m.s.r - m.w / 2.0, s_ - lo, 0.96 * s_, c[2], k, 0.0, 0.6);
            }
            // the claw tip glints as it tears in
            let g = u - RAKE * 0.4;
            if g > 0.0 && g < GLINT.2 {
                sparkle(p, m.end.x, m.end.y, GLINT.0 * ease::out_back(js::min(1.0, g / 0.04)) * (1.0 - g / GLINT.2), c[6], c[4], GLINT.1);
            }
        }
        self.drips.draw(p);
        self.ps.draw(p, None);
        self.lights.draw(p);
    }
}
