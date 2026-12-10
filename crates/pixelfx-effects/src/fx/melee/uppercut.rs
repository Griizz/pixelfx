// The crescent recipe is adapted from Sprite Fusion's open-source slash, and the star from his impact
// (https://www.spritefusion.com/pixel-art-vfx), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{on_swing, slash, slash_end, star, Spike, Swing};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Uppercut",
        desc: "A crescent rises from the floor past the face, and at the top a comic impact star bursts: bold outline, hot core, burst lines, twinkles and sparks.",
        tags: &["melee", "uppercut", "punch", "rising", "launcher", "comic", "combat", "directional", "one-shot"],
        size: [132.0, 128.0],
        origin: [48.0, 110.0],
        duration: 0.85,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#3a1408", "#7a2a10", "#c4501a", "#f08a2a", "#ffc94a", "#fff2a8", "#ffffff"],
            "outline": "#2a0a08",
            "sparks": ["#fff3a6", "#ffe26b", "#ff8a2a", "#f2561d"],
            "radius": 27,
            "width": 13,
            "star": 1,
            "spikes": 10,
            "bursts": 8,
            "ring": 17,
            "glow": 0.45,
            "burst_sparks": 16,
            "twinkles": 6,
            "seed": 11
        }"##,
        controls: &[
            Control { key: "radius", label: "Swing radius", group: "Crescent", help: "How wide the rising curve is, in pixels.", kind: ControlKind::Num { min: 18.0, max: 34.0, step: 1.0 } },
            Control { key: "width", label: "Crescent width", group: "Crescent", help: "How thick the crescent is.", kind: ControlKind::Num { min: 7.0, max: 18.0, step: 0.5 } },
            Control { key: "star", label: "Star size", group: "Impact star", help: "How large the comic star bursts.", kind: ControlKind::Num { min: 0.6, max: 1.4, step: 0.05 } },
            Control { key: "spikes", label: "Star points", group: "Impact star", help: "Points on the impact star.", kind: ControlKind::Count { min: 4, max: 16 } },
            Control { key: "bursts", label: "Burst lines", group: "Impact star", help: "Short lines bursting round the star.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "ring", label: "Ring reach", group: "Impact star", help: "How far the ring round the star spreads, in pixels.", kind: ControlKind::Num { min: 8.0, max: 28.0, step: 1.0 } },
            Control { key: "glow", label: "Glow", group: "Light", help: "Strength of the light on the crescent and star.", kind: ControlKind::Num { min: 0.0, max: 0.9, step: 0.01 } },
            Control { key: "burst_sparks", label: "Sparks", group: "Sparks", help: "Sparks thrown up from the impact.", kind: ControlKind::Count { min: 1, max: 32 } },
            Control { key: "twinkles", label: "Twinkles", group: "Sparks", help: "Twinkles left round the star.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "palette", label: "Punch colours", group: "Colour", help: "Ramp for the crescent and star, dark to light.", kind: ControlKind::Palette },
            Control { key: "outline", label: "Star outline", group: "Colour", help: "Colour of the star's bold outline.", kind: ControlKind::Color },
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
    let fists = pose! { ..READY, fx: 12, fy: -25, bx: 9, by: -27, crouch: 3, lean: 1 };
    let coil = pose! { ..fists, crouch: 7, lean: 3, fx: 8, fy: -11, bx: 8, by: -27, ffx: 10, fbx: -9 };
    let top = pose! { ..fists, x: 1, y: -11, crouch: -1, lean: 2, fx: 12, fy: -42, bx: -6, by: -21, ffx: 8, ffy: -8, fbx: -3, fby: -2, toeB: true, ghost: 1 };
    Act {
        targets: vec![TargetDef { x: Some(44.0) }],
        poses: Some(vec![
            key(-0.42, fists.clone()),
            key(-0.16, coil.clone()),
            key(0.0, pose! { ..coil, crouch: 8 }),
            key_how(0.03, pose! { ..fists, y: -4, crouch: 1, lean: 4, fx: 18, fy: -27, bx: -5, by: -23, ffx: 9, fbx: -7, toeB: true, ghost: 1 }, "snap"),
            key_how(0.076, top.clone(), "snap"),
            key(0.3, pose! { ..top, y: -13, ghost: PV::Undef }),
            key_how(0.56, pose! { ..top, y: 0, crouch: 2, fx: 13, fy: -31, ffx: 7, ffy: -6, fbx: -5, fby: -5, ghost: PV::Undef }, "in"),
            key_how(0.6, pose! { ..fists, y: 0, crouch: 7, lean: 3, fx: 12, fy: -14, bx: -6, by: -16, ffx: 10, fbx: -9 }, "snap"),
            key(0.98, fists),
        ]),
        hits: vec![Hit { t: 0.076, stop: Some(0.13), shake: Some(0.18), amp: Some(2.0), push: Some(-2.6), straw: Some(18.0), y: Some(-34.0), ..Hit::DEFAULT }],
        dust: vec![Dust { t: 0.03, x: 8.0, n: Some(6.0), dir: None, c: None }, Dust { t: 0.6, x: 0.0, n: Some(6.0), dir: None, c: None }],
        ..Act::DEFAULT
    }
}

struct Burst {
    a: f64,
    r0: f64,
    l: f64,
}

#[derive(Clone, Copy)]
struct Knobs {
    sparks: usize,
    twinkles: usize,
    star: f64,
    ring: f64,
    glow: f64,
}

struct Uppercut {
    c: Vec<u32>,
    ink: u32,
    rg: Rng,
    ps: Particles,
    lights: Lights,
    a: Swing,
    sx: f64,
    sy: f64,
    hit_t: f64,
    spikes: Vec<Spike>,
    bursts: Vec<Burst>,
    t: f64,
    hit: bool,
    kicked: bool,
    k: Knobs,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let ink = o.color("outline");
    let rg = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(rg.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(o.ramp("sparks")), ..Default::default() });
    // up from the floor in front, bowing forward past the face, to the top
    let a = Swing { cx: 8.0, cy: -25.0, r: o.num("radius"), sy: 1.0, rot: 0.0, a0: 1.08, dir: -1.0, span: 2.5, w: o.num("width"), t0: 0.02, sweep: 0.07, hold: 0.05, trail: 0.22, ramp: c.clone(), ..Swing::DEFAULT };
    let top = slash_end(&a);
    let (sx, sy, hit_t) = (top.x + 3.0, top.y - 5.0, a.t0 + a.sweep * 0.8);
    let (ns, nb) = (o.num("spikes") as usize, o.num("bursts") as usize);
    let spikes = (0..ns)
        .map(|i| {
            let an = (i as f64 / ns as f64) * TAU + rg.range(-0.12, 0.12) - PI / 2.0;
            let len = (if i % 2 != 0 { 7.0 } else { 13.0 }) + rg.range(0.0, 4.0);
            Spike { a: an, len, w: if i % 2 != 0 { 2.2 } else { 3.0 } }
        })
        .collect();
    let bursts = (0..nb)
        .map(|i| {
            let an = (i as f64 / nb as f64) * TAU + 0.2 + rg.range(-0.15, 0.15);
            let r0 = rg.range(15.0, 18.0);
            let l = rg.range(5.0, 9.0);
            Burst { a: an, r0, l }
        })
        .collect();
    let k = Knobs { sparks: o.num("burst_sparks") as usize, twinkles: o.num("twinkles") as usize, star: o.num("star"), ring: o.num("ring"), glow: o.num("glow") };
    Box::new(Uppercut { c, ink, rg, ps, lights: Lights::new(), a, sx, sy, hit_t, spikes, bursts, t: 0.0, hit: false, kicked: false, k })
}

impl Sim for Uppercut {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let (rg, c, t, sx, sy) = (&self.rg, &self.c, self.t, self.sx, self.sy);
        if !self.kicked {
            self.kicked = true;
            // the fist comes up off the floor
            for _ in 0..4 {
                let x = 18.0 + rg.range(-4.0, 4.0);
                let vx = rg.range(-30.0, 30.0);
                let vy = -rg.range(5.0, 20.0);
                let life = rg.range(0.3, 0.55);
                let size = rg.range(1.5, 2.6);
                self.ps.spawn(P::DUST, x, -1.0, vx, vy, life, hex("#6a6080"), size, 0.0, 0);
            }
        }
        if !self.hit && t >= self.hit_t {
            self.hit = true;
            self.lights.add(sx, sy, 56.0, c[4], 0.6, 0.4);
            self.lights.add(sx, sy, 18.0, WHITE, 0.7, 0.08);
            for _ in 0..self.k.sparks {
                let a = -PI / 2.0 + rg.range(-1.6, 1.6);
                let sp = rg.range(120.0, 320.0);
                let life = rg.range(0.15, 0.45);
                self.ps.spawn(P::SPARK, sx, sy, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..self.k.twinkles {
                let a = rg.range(0.0, TAU);
                let d = rg.range(14.0, 24.0);
                let life = rg.range(0.25, 0.5);
                let col = if rg.chance(0.5) { c[5] } else { WHITE };
                let size = rg.range(1.4, 2.6);
                let delay = rg.range(0.04, 0.18);
                self.ps.spawn(P::STAR, sx + js::cos(a) * d, sy + js::sin(a) * d, js::cos(a) * 20.0, js::sin(a) * 20.0 - 10.0, life, col, size, delay, 0);
            }
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t, a, sx, sy, ink) = (&self.c, self.t, &self.a, self.sx, self.sy, self.ink);
        slash(p, a, t, 0.0);
        // speed lines rising beside the crescent while it goes up
        let u = t - a.t0;
        if u > 0.0 && u < 0.16 {
            for [dx, y0, l] in [[a.cx + a.r + 7.0, -16.0, 18.0], [a.cx + a.r + 11.0, -30.0, 12.0], [a.cx - 4.0, -40.0, 10.0]] {
                let k = u / 0.16;
                let y = y0 - 30.0 * k;
                let mut d = 0.0;
                while d < l {
                    p.dot(dx, y + d, if d < 3.0 { WHITE } else if d < l * 0.5 { c[5] } else { c[3] }, (1.0 - d / l) * (1.0 - k));
                    d += 1.0;
                }
            }
        }
        if u > 0.0 && u < a.sweep + 0.06 {
            let [x, y] = on_swing(a, a.r - 5.0, a.span * ease::out_expo(clamp01(u / a.sweep)));
            p.glow(x, y, 34.0, c[3], self.k.glow * (1.0 - u / (a.sweep + 0.06)));
        }
        // the comic star: pops past full size, holds, then shrinks away turning, with burst lines round it
        let q = t - self.hit_t;
        if (0.0..0.36).contains(&q) {
            let pop = ease::out_back_s(clamp01(q / 0.05), 2.6);
            let out = 1.0 - smooth(0.16, 0.36, q);
            let sc = pop * self.k.star * (0.35 + 0.65 * out);
            let turn = q * 1.2;
            let sp: Vec<Spike> = self.spikes.iter().map(|s| Spike { a: s.a + turn, ..*s }).collect();
            if sc > 0.08 {
                star(p, sx, sy, &sp, sc * 1.12, 1.0, ink, ink, ink, ink);
                star(p, sx, sy, &sp, sc, 1.0, if q < 0.05 { WHITE } else { c[6] }, c[4], c[3], c[2]);
            }
            p.glow(sx, sy, 30.0, c[4], self.k.glow * out);
        }
        if (0.02..0.24).contains(&q) {
            // a ring bursts out round the star, white to orange, breaking into dots
            let k = (q - 0.02) / 0.22;
            let r = 7.0 + self.k.ring * ease::out_cubic(k);
            let th = js::max(1.0, 2.2 * (1.0 - k));
            let col = if k < 0.25 {
                WHITE
            } else if k < 0.5 {
                c[5]
            } else if k < 0.75 {
                c[4]
            } else {
                c[3]
            };
            let mut an = 0.0;
            while an < TAU {
                let mut o = 0.0;
                while o < th {
                    p.dot(sx + js::cos(an) * (r - o), sy + js::sin(an) * (r - o), col, 1.15 - k);
                    o += 0.5;
                }
                an += 0.6 / r;
            }
        }
        if (0.02..0.2).contains(&q) {
            let k = (q - 0.02) / 0.18;
            for b in &self.bursts {
                let r0 = b.r0 + 10.0 * ease::out_cubic(k);
                let ca = js::cos(b.a);
                let sa = js::sin(b.a);
                p.line(sx + ca * r0, sy + sa * r0, sx + ca * (r0 + b.l * (1.0 - k)), sy + sa * (r0 + b.l * (1.0 - k)), if k < 0.4 { WHITE } else { c[5] }, 1.1 - k);
            }
        }
        self.ps.draw(p, None);
        self.lights.draw(p);
    }
}
