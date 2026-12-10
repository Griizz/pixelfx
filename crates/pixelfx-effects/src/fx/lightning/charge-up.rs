//! The charge (streaks spiralling in, a core that swells with an accelerating pulse, little arcs spitting off
//! it) and the release (flash, rings, a spray of motes and stars) follow Sprite Fusion's open-source energy charge
//! (https://www.spritefusion.com/pixel-art-vfx/energy), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{crackle, stroke, zigzag, StrokeOpts};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Charge up",
        desc: "Sparks streak and arcs whip in to a crackling core at the caster's hand that swells and pulses faster, then it flashes and bursts: bolts every way, a ring, a spray of sparks.",
        tags: &["lightning", "electric", "charge", "spell", "power-up", "actor", "one-shot"],
        size: [272.0, 184.0],
        origin: [124.0, 148.0],
        duration: 2.7,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        // palette: VOLT, sparks: PLASMA
        options: r##"{ "palette": ["#120a33", "#2a1b78", "#4630c0", "#5a62f0", "#58a6ff", "#9ed8ff", "#e4f6ff", "#ffffff"], "sparks": ["#ffffff", "#c8f8ff", "#7ff3ff", "#1ab8e6"], "charge": 1.6, "core": 6.5, "intake": 1, "arc_rate": 1, "bolts": 8, "bolt_reach": 1, "ring": 80, "burst_sparks": 70, "burst_stars": 10, "smoke": 4, "seed": 4 }"##,
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        layers_fn: Some(layers),
        controls: &[
            Control { key: "charge", label: "Charge time", group: "Charge", help: "Seconds of charging before the release (the character's pose is timed for 1.6).", kind: ControlKind::Num { min: 0.6, max: 1.7, step: 0.05 } },
            Control { key: "core", label: "Core size", group: "Charge", help: "How big the core swells at full charge.", kind: ControlKind::Num { min: 3.0, max: 10.0, step: 0.25 } },
            Control { key: "intake", label: "Intake streaks", group: "Charge", help: "How many streaks of energy rush in to the core.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "arc_rate", label: "Arc rate", group: "Charge", help: "How often arcs whip in from the air.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "bolts", label: "Release bolts", group: "Release", help: "Bolts that fly out every way on release.", kind: ControlKind::Count { min: 3, max: 14 } },
            Control { key: "bolt_reach", label: "Bolt reach", group: "Release", help: "How far the release bolts reach.", kind: ControlKind::Num { min: 0.5, max: 1.3, step: 0.05 } },
            Control { key: "ring", label: "Shockwave reach", group: "Release", help: "How far the release ring bursts out.", kind: ControlKind::Num { min: 40.0, max: 100.0, step: 1.0 } },
            Control { key: "burst_sparks", label: "Release sparks", group: "Release", help: "Sparks sprayed out on release.", kind: ControlKind::Count { min: 0, max: 150 } },
            Control { key: "burst_stars", label: "Release stars", group: "Release", help: "Stars sprayed out on release.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "smoke", label: "Smoke puffs", group: "Release", help: "Smoke rising from the core after release.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
            Control { key: "sparks", label: "Spark colours", group: "Colour", help: "Colours of the sparks, bright to dark.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

// Front is the release's spray; a charge as long as the effect never releases
fn layers(o: &Opts) -> &'static [Layer] {
    if o.num("charge") < EFFECT.meta.duration {
        &[Layer::Base, Layer::Front, Layer::Light]
    } else {
        &[Layer::Base, Layer::Light]
    }
}

pub fn act() -> Act {
    let hold = pose! { ..READY, crouch: 3, lean: -2, fx: 15, fy: -21, bx: 9, by: -17, ffx: 9, fbx: -7 };
    let burst = pose! { turn: 1.15, y: -2, crouch: 0, lean: -2, fx: -13, fy: -37, bx: 14, by: -36, ffx: -2, ffy: -6, fbx: 3, fby: -6 };
    Act {
        on_body: true,
        follow: Some(0.0),
        poses: Some(vec![
            key(-0.36, READY.clone()),
            key(0.0, hold.clone()),
            key(0.8, pose! { ..hold, crouch: 4 }),
            key(1.4, pose! { ..hold, crouch: 6, lean: 0 }),
            key(1.59, pose! { ..hold, crouch: 7, lean: 0 }),
            key_how(1.6, burst.clone(), "snap"),
            key(1.95, pose! { ..burst, y: 0, crouch: 2, fy: -30, by: -30, ffy: -4, fby: -4 }),
            key(2.7, READY.clone()),
        ]),
        hits: vec![Hit { t: 1.6, stop: Some(0.14), shake: Some(0.3), amp: Some(3.0), ..Hit::DEFAULT }],
        dust: vec![Dust { t: 1.6, x: 10.0, n: Some(6.0), dir: Some(1.0), c: None }, Dust { t: 1.6, x: -10.0, n: Some(6.0), dir: Some(-1.0), c: None }],
        ..Act::DEFAULT
    }
}

const CX: f64 = 15.0;
const CY: f64 = -21.0;
const BK: [f64; 6] = [1.0, 0.7, 0.95, 0.5, 0.8, 0.35];

// the silhouette's edge pixels (JS caches it per mask)
fn edge_of(a: &Actor) -> Vec<[f64; 2]> {
    let m = &*a.mask;
    let on = |x: i64, y: i64| x >= 0 && y >= 0 && (x as usize) < m.w && (y as usize) < m.h && m.data[y as usize * m.w + x as usize] != 0;
    let mut e = Vec::new();
    for y in 0..m.h as i64 {
        for x in 0..m.w as i64 {
            if on(x, y) && (!on(x - 1, y) || !on(x + 1, y) || !on(x, y - 1) || !on(x, y + 1)) {
                e.push([a.x + x as f64, a.y + y as f64]);
            }
        }
    }
    e
}

struct BoltDef {
    x1: f64,
    y1: f64,
    t0: f64,
}
struct ArcIn {
    x: f64,
    y: f64,
    t: f64,
    seed: f64,
}

struct ChargeUp {
    c: Vec<u32>,
    r: Rng,
    rel: f64,
    ps: Particles,
    lights: Lights,
    bolts: Vec<BoltDef>,
    arcs: Vec<ArcIn>,
    t: f64,
    released: bool,
    phase: f64,
    beats: Vec<f64>,
    seed: f64,
    core: f64,
    intake: f64,
    arc_rate: f64,
    ring: f64,
    n_sparks: usize,
    n_stars: usize,
    n_smoke: usize,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let rel = o.num("charge");
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(o.ramp("sparks")), ..Default::default() });
    let lights = Lights::new();
    let nb = o.num("bolts") as usize;
    let reach_k = o.num("bolt_reach");
    let bolts = (0..nb)
        .map(|i| {
            let a = (i as f64 / nb as f64) * TAU + r.range(-0.25, 0.25);
            let l = r.range(44.0, 72.0) * reach_k;
            let x1 = CX + js::cos(a) * l;
            let y1 = js::min(0.0, CY + js::sin(a) * l);
            BoltDef { x1, y1, t0: rel + r.range(0.0, 0.05) }
        })
        .collect();
    Box::new(ChargeUp {
        c,
        r,
        rel,
        ps,
        lights,
        bolts,
        arcs: Vec::new(),
        t: 0.0,
        released: false,
        phase: 0.0,
        beats: Vec::new(),
        seed: o.num("seed"),
        core: o.num("core"),
        intake: o.num("intake"),
        arc_rate: o.num("arc_rate"),
        ring: o.num("ring"),
        n_sparks: o.num("burst_sparks") as usize,
        n_stars: o.num("burst_stars") as usize,
        n_smoke: o.num("smoke") as usize,
    })
}

impl ChargeUp {
    fn level(&self) -> f64 {
        clamp01(self.t / self.rel)
    }
}

impl Sim for ChargeUp {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let k = self.level();
        let e = k * k;
        let (c, r, t) = (&self.c, &self.r, self.t);
        let ash = hex("#5b5566");
        let (intake, arc_rate, n_sparks, n_stars, n_smoke) = (self.intake, self.arc_rate, self.n_sparks, self.n_stars, self.n_smoke);
        if t < self.rel {
            // energy rushes in
            let mut acc = (60.0 + 360.0 * e) * dt * intake;
            while acc > 0.0 {
                if acc < 1.0 && !r.chance(acc) {
                    break;
                }
                let a = r.range(0.0, TAU);
                let d = r.range(30.0, 72.0) * (1.0 - 0.35 * k);
                let life = r.range(0.16, 0.26);
                let sp = (d / life) * 0.95;
                let col = r.pick(&[c[7], c[6], c[5]]);
                self.ps.spawn(
                    P::MOTE,
                    CX + js::cos(a) * d,
                    js::min(-2.0, CY + js::sin(a) * d),
                    -js::cos(a) * sp - js::sin(a) * sp * 0.4,
                    -js::sin(a) * sp + js::cos(a) * sp * 0.4,
                    life,
                    col,
                    1.0,
                    0.0,
                    0,
                );
                acc -= 1.0;
            }
            // arcs whip in from the air
            if k > 0.2 && r.chance((2.0 + 16.0 * e) * dt * arc_rate) {
                let a = r.range(0.0, TAU);
                let d = r.range(20.0, 40.0);
                let x = CX + js::cos(a) * d;
                let y = js::min(-3.0, CY + js::sin(a) * d);
                self.arcs.push(ArcIn { x, y, t, seed: r.int(0.0, 1e6) });
            }
            // the pulse quickens
            self.phase += (1.5 + 11.0 * e) * dt;
            if self.phase >= 1.0 {
                self.phase -= 1.0;
                self.beats.push(t);
            }
            if r.chance(4.0 * e * dt) {
                let x = CX + r.range(-14.0, 14.0);
                let y = CY + r.range(-14.0, 10.0);
                let life = r.range(0.2, 0.35);
                let size = r.range(1.0, 2.0);
                self.ps.spawn(P::STAR, x, y, 0.0, -4.0, life, c[6], size, 0.0, 0);
            }
        } else if !self.released {
            self.released = true;
            self.lights.add(CX, CY, 110.0, c[4], 0.8, 0.5);
            self.lights.add(CX, CY, 28.0, WHITE, 0.6, 0.08);
            for _ in 0..n_sparks {
                let a = r.range(0.0, TAU);
                let sp = r.range(140.0, 330.0) * if js::sin(a) > 0.4 { 0.55 } else { 1.0 };
                let kind = if js::sin(a) < -0.2 && r.chance(0.35) { P::MOTE } else { P::SPARK };
                let life = r.range(0.25, 0.55);
                let col = r.pick(&[c[7], c[6], c[5]]);
                let size = r.range(0.8, 1.4);
                self.ps.spawn(kind, CX, CY, js::cos(a) * sp, js::sin(a) * sp, life, col, size, 0.0, 0);
            }
            for _ in 0..n_stars {
                let a = r.range(0.0, TAU);
                let sp = r.range(60.0, 160.0);
                let life = r.range(0.4, 0.8);
                let col = if r.chance(0.5) { c[6] } else { c[5] };
                let size = r.range(1.2, 2.4);
                self.ps.spawn(P::STAR, CX, CY, js::cos(a) * sp, js::sin(a) * sp, life, col, size, 0.0, 0);
            }
            for _ in 0..n_smoke {
                let x = CX + r.range(-5.0, 5.0);
                let y = CY + r.range(-4.0, 4.0);
                let vx = r.range(-12.0, 12.0);
                let vy = -r.range(8.0, 18.0);
                let life = r.range(0.6, 0.85);
                let col = mix(ash, c[4], 0.3);
                let size = r.range(3.0, 5.0);
                let delay = r.range(0.05, 0.15);
                self.ps.spawn(P::SMOKE, x, y, vx, vy, life, col, size, delay, 0);
            }
        }
        self.beats.retain(|&b| t - b < 0.22);
        let mut i = self.arcs.len();
        while i > 0 {
            i -= 1;
            if t - self.arcs[i].t > 0.07 {
                self.arcs.remove(i);
            }
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let k = self.level();
        if self.t < self.rel {
            p.glow(CX * 0.5, -3.0, 40.0, self.c[3], 0.3 * k * k);
        }
        p.on(Layer::Base);
        self.ps.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let k = self.level();
        let e = k * k;
        let (c, t, seed) = (&self.c, self.t, self.seed);
        let f = (t * 30.0 + 1e-4).floor();
        let a_ = o.actor().unwrap();
        if t < self.rel {
            let jit = if k > 0.85 { (if f % 2.0 != 0.0 { 1.0 } else { -1.0 }) * ((k - 0.85) / 0.15) } else { 0.0 };
            let x = CX + jit;
            let y = CY;
            let pr = 0.5 + 0.5 * js::sin(self.phase * TAU);
            // the body catches the core's light along its near edge
            for [ex, ey] in edge_of(a_) {
                let d = js::hypot(ex + 0.5 - x, ey + 0.5 - y);
                if d < 6.0 + 10.0 * k && e > 0.08 {
                    p.px(ex, ey, if d < 4.0 + 6.0 * k && e > 0.4 { c[6] } else { c[4] });
                }
            }
            // rings fall inward to the core on every beat
            for &b in &self.beats {
                let q = (t - b) / 0.22;
                p.ring(x, y, 4.0 + 20.0 * (1.0 - ease::in_quad(q)) * (0.5 + k), 1.0, if q > 0.6 { c[6] } else { c[4] }, 0.4 + 0.6 * q);
            }
            // arcs whipping in to the core
            for a in &self.arcs {
                let b = zigzag(&rng!(a.seed, f), a.x, a.y, x, y, 0.35, 0.4, 1.0, 0.0);
                crackle(p, &b, 0.85, c, 0.4, 1.0);
            }
            // the core
            let r = 1.2 + self.core * e + pr * (0.5 + 1.2 * k);
            p.circle(x, y, r + 1.3, c[2], 1.0);
            p.circle(x, y, r, c[4], 1.0);
            p.circle(x - r * 0.12, y - r * 0.12, r * 0.7, c[5], 1.0);
            p.circle(x, y, r * 0.38, WHITE, 1.0);
            if r > 3.0 {
                for s in [0.0, PI] {
                    let mut a = 0.0;
                    while a < 1.3 {
                        let ang = t * 10.0 + s + a;
                        let rr = r * (0.62 + 0.1 * js::sin(a * 3.0));
                        p.dot(x + js::cos(ang) * rr, y + js::sin(ang) * rr, if a < 0.5 { WHITE } else { c[6] }, 1.0);
                        a += 0.12;
                    }
                }
            }
            if k > 0.35 {
                let q = rng!(seed, 5, f);
                let a = q.range(0.0, TAU);
                let l = q.range(3.0, 6.0) * (0.5 + k);
                let b = zigzag(&q, x + js::cos(a) * r, y + js::sin(a) * r, x + js::cos(a) * (r + l), y + js::sin(a) * (r + l), 0.4, 0.3, 1.0, 0.0);
                crackle(p, &b, 0.7, c, 0.3, 1.0);
            }
            p.glow(x, y, 12.0 + 30.0 * k, c[4], 0.35 + 0.45 * k);
            p.glow(x, y, 6.0 + 6.0 * k, c[6], 0.25 + 0.3 * k);
        } else {
            let a = t - self.rel;
            // the release
            if a < 0.07 {
                p.mask(&a_.mask, a_.x, a_.y, if a < 0.035 { WHITE } else { c[6] }, 1.0);
            }
            if a < 0.22 {
                let q = a / 0.22;
                flare(p, CX, CY, 46.0 * js::pow(1.0 - q, 1.4), 1.0 - q, c);
                if q < 0.3 {
                    p.circle(CX, CY, 12.0 * (1.0 - q * 2.5) + 1.5, WHITE, 1.0);
                }
            }
            // bolts every way
            for (i, b) in self.bolts.iter().enumerate() {
                let ba = ((t - b.t0) * 30.0 + 1e-4).floor();
                if t < b.t0 || ba >= BK.len() as f64 {
                    continue;
                }
                let bolt = zigzag(&rng!(seed, 3, i, js::i32(ba) >> 1), CX, CY, b.x1, b.y1, 0.25, 0.75, 1.0, 0.0);
                let bk = BK[ba as usize];
                stroke(p, &bolt, bk, c, if ba == 0.0 { 0.95 } else { 0.75 }, &StrokeOpts { hero: ba == 0.0, ..StrokeOpts::default() });
                if b.y1 > -1.0 {
                    p.glow(b.x1, -3.0, 18.0, c[5], 0.5 * bk);
                }
            }
            // a ring bursting out with a fainter echo inside it
            let q = a / 0.45;
            if q < 1.0 {
                let r = 8.0 + self.ring * ease::out_cubic(q);
                p.ring(CX, CY, r, js::max(1.0, 3.0 * (1.0 - q)), if q < 0.25 { WHITE } else { c[5] }, |_v: f64, g: f64| if CY + js::sin(g) * r > -1.0 { 0.0 } else { 1.1 - q });
                let r2 = 6.0 + 56.0 * (self.ring / 80.0) * ease::out_cubic(js::min(1.0, q * 1.3));
                p.ring(CX, CY, r2, 1.0, c[4], |_v: f64, g: f64| if CY + js::sin(g) * r2 > -1.0 { 0.0 } else { 0.8 - q });
                p.glow(CX, CY - 6.0, js::min(r * 0.9, 46.0), c[3], 0.42 * (1.0 - q) * (1.0 - q));
            }
            // the charge bleeds off in a few last crackles at the hand
            if a > 0.15 && a < 0.5 {
                let qq = rng!(seed, 8, f);
                let ang = qq.range(0.0, TAU);
                let l = qq.range(5.0, 10.0);
                let b = zigzag(&qq, CX, CY, CX + js::cos(ang) * l, CY + js::sin(ang) * l, 0.45, 0.3, 1.0, 0.0);
                crackle(p, &b, 0.8 * (1.0 - (a - 0.15) / 0.35) + 0.15, c, 0.3, 1.0);
            }
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
