// The bolt and its pop (a layered head with spinning rays, a flash disc, a cross, a ring, plasma sparks and stars)
// are adapted from Sprite Fusion's open-source energy bolt (https://www.spritefusion.com/pixel-art-vfx/energy),
// MIT License, Copyright (c) 2026 Hugo Duprez.

use pixelfx::core::js;
use pixelfx::core::*;

const HX: f64 = 15.0;
const HY: f64 = -24.0;
const TX: f64 = 152.0;
const TY: f64 = -22.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Arcane missiles",
        desc: "A volley of violet bolts fans out of the hand, curls round on twisting ribbons and pops on the target one after another.",
        tags: &["arcane", "missile", "projectile", "homing", "volley", "magic", "directional", "one-shot"],
        size: [240.0, 116.0],
        origin: [26.0, 88.0],
        duration: 1.75,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        // palette: PAL.arcane
        options: r##"{ "palette": ["#140a26", "#2b1252", "#481c88", "#6b2cc0", "#9a48ec", "#c684ff", "#ecc8ff", "#ffffff"], "missiles": 5, "spread": 1, "stagger": 0.1, "width": 2.6, "trail": 18, "trail_sparks": 0.6, "impact_sparks": 16, "impact_stars": 7, "lock": true, "seed": 3 }"##,
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        layers_fn: Some(layers),
        controls: &[
            Control { key: "missiles", label: "Missiles", group: "Volley", help: "How many bolts leave the hand (the dummy's hit reactions are timed for five).", kind: ControlKind::Count { min: 1, max: 8 } },
            Control { key: "spread", label: "Fan spread", group: "Volley", help: "How widely the bolts fan out before curling in.", kind: ControlKind::Num { min: 0.3, max: 1.3, step: 0.05 } },
            Control { key: "stagger", label: "Launch gap", group: "Volley", help: "Seconds between one bolt and the next.", kind: ControlKind::Num { min: 0.04, max: 0.12, step: 0.01 } },
            Control { key: "width", label: "Bolt width", group: "Bolts", help: "How thick the ribbon behind each bolt is.", kind: ControlKind::Num { min: 1.2, max: 4.0, step: 0.1 } },
            Control { key: "trail", label: "Trail length", group: "Bolts", help: "How many steps of ribbon trail each bolt drags.", kind: ControlKind::Count { min: 6, max: 30 } },
            Control { key: "trail_sparks", label: "Trail sparks", group: "Bolts", help: "How often a bolt sheds a mote.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "impact_sparks", label: "Impact sparks", group: "Impact", help: "Sparks thrown out when a bolt lands.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "impact_stars", label: "Impact stars", group: "Impact", help: "Stars and motes thrown up when a bolt lands.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "lock", label: "Target lock", group: "Impact", help: "Brackets that close on the target.", kind: ControlKind::Flag },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

// Front holds only the impact sparks; with none it goes unused
fn layers(o: &Opts) -> &'static [Layer] {
    if o.num("impact_sparks") > 0.0 {
        &[Layer::Base, Layer::Front, Layer::Light]
    } else {
        &[Layer::Base, Layer::Light]
    }
}

pub fn act() -> Act {
    let open = pose! { ..READY, x: -3, crouch: 4, lean: 4, fx: 18, fy: -24, bx: -6, by: -22, ffx: 11, fbx: -9 };
    let kick = pose! { ..open, fx: 15, fy: -26, lean: 2 };
    let gather = pose! { ..READY, x: -3, crouch: 4, lean: -2, fx: 6, fy: -24, bx: 8, by: -24, ffx: 9, fbx: -7 };
    let hit = |t: f64| Hit { t, stop: Some(0.02), push: Some(0.7), straw: Some(4.0), y: Some(-24.0), flash: Some(0.03), ..Hit::DEFAULT };
    Act {
        targets: vec![TargetDef { x: Some(152.0) }],
        poses: Some(vec![
            key(-0.52, pose! { ..READY, x: -3 }),
            key(-0.24, gather.clone()),
            key(0.0, pose! { ..gather, crouch: 5 }),
            key_how(0.05, kick.clone(), "snap"),
            key_how(0.1, open.clone(), "snap"),
            key_how(0.15, kick.clone(), "snap"),
            key_how(0.2, open.clone(), "snap"),
            key_how(0.25, kick.clone(), "snap"),
            key_how(0.29, open.clone(), "snap"),
            key_how(0.33, kick.clone(), "snap"),
            key_how(0.38, open.clone(), "snap"),
            key_how(0.43, kick, "snap"),
            key_how(0.48, open.clone(), "snap"),
            key(1.2, pose! { ..open, crouch: 3 }),
            key(1.7, pose! { ..READY, x: -3 }),
        ]),
        hits: vec![
            hit(0.77),
            hit(0.85),
            hit(0.95),
            hit(1.08),
            Hit { t: 1.2, stop: Some(0.07), shake: Some(0.14), amp: Some(1.0), push: Some(1.4), straw: Some(9.0), y: Some(-24.0), ..Hit::DEFAULT },
        ],
        ..Act::DEFAULT
    }
}

struct Bolt {
    t0: f64,
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    trail: Vec<[f64; 2]>,
    hit: f64,
    on: bool,
    tx: f64,
    ty: f64,
    tw: f64,
    acc: f64,
}
struct Pop {
    t: f64,
    x: f64,
    y: f64,
}

struct Missiles {
    c: Vec<u32>,
    r: Rng,
    ps: Particles,
    lights: Lights,
    bolts: Vec<Bolt>,
    pops: Vec<Pop>,
    t: f64,
    wid: f64,
    trail: usize,
    shed: f64,
    sparks: usize,
    stars: usize,
    locked: bool,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts {
        rng: Some(r.clone()),
        ground: Some(Box::new(|_| 0.0)),
        sparks: Some(vec![WHITE, c[6], c[5], c[4]]),
        ..Default::default()
    });
    // each bolt leaves the hand on its own heading, then homes in harder and faster until it lands
    let fan = [-1.05, 0.7, -0.5, 1.1, -1.4, 0.2, -0.8, 1.4];
    let (spread, stagger) = (o.num("spread"), o.num("stagger"));
    let bolts = fan
        .iter()
        .take(o.num("missiles") as usize)
        .enumerate()
        .map(|(i, &a)| {
            let a = a * spread + r.range(-0.12, 0.12);
            let sp = r.range(130.0, 165.0);
            let tx = TX + r.range(-3.0, 3.0);
            let ty = TY + r.range(-6.0, 6.0);
            let tw = r.range(0.0, TAU);
            Bolt { t0: 0.05 + i as f64 * stagger, x: HX, y: HY, vx: js::cos(a) * sp, vy: js::sin(a) * sp, trail: Vec::new(), hit: -1.0, on: false, tx, ty, tw, acc: 0.0 }
        })
        .collect();
    Box::new(Missiles {
        c,
        r,
        ps,
        lights: Lights::new(),
        bolts,
        pops: Vec::new(),
        t: 0.0,
        wid: o.num("width"),
        trail: o.num("trail") as usize,
        shed: o.num("trail_sparks"),
        sparks: o.num("impact_sparks") as usize,
        stars: o.num("impact_stars") as usize,
        locked: o.flag("lock"),
    })
}

impl Missiles {
    fn ribbon(&self, p: &mut Painter, b: &Bolt) {
        let (c, t) = (&self.c, self.t);
        let pts = &b.trail;
        let n = pts.len();
        let fade = if b.hit < 0.0 { 1.0 } else { 1.0 - clamp((t - b.hit) / 0.16, 0.0, 1.0) };
        if n < 2 || fade <= 0.0 {
            return;
        }
        let nf = n as f64;
        for i in 0..n - 1 {
            let fi = i as f64;
            let [x0, y0] = pts[i];
            let [x1, y1] = pts[i + 1];
            let l = js::hypot(x1 - x0, y1 - y0);
            let l = if l == 0.0 || l.is_nan() { 1.0 } else { l };
            let nx = -(y1 - y0) / l;
            let ny = (x1 - x0) / l;
            let mut d = 0.0;
            while d < l {
                let u = (fi + d / l) / (nf - 1.0);
                let x = x0 + ((x1 - x0) * d) / l;
                let y = y0 + ((y1 - y0) * d) / l;
                let a = (1.0 - u) * 1.7 * fade;
                // the body: a capsule that tapers down the tail, white along its middle near the head, cooling outward
                let w = self.wid * js::pow(1.0 - u, 0.8) + 0.3;
                let mut q = -w;
                while q <= w {
                    let v = q.abs() / w;
                    let col = if v < 0.35 {
                        if u < 0.25 {
                            WHITE
                        } else {
                            c[6]
                        }
                    } else if v < 0.7 {
                        if u < 0.4 {
                            c[6]
                        } else {
                            c[5]
                        }
                    } else if u < 0.5 {
                        c[5]
                    } else {
                        c[4]
                    };
                    p.dot(x + nx * q, y + ny * q, col, a * (if v < 0.7 { 1.0 } else { 0.75 }));
                    q += 0.5;
                }
                // two strands twisting round it: bright where they come round the front, dim behind
                for s in [0.0, PI] {
                    let ph = u * 10.0 - t * 26.0 + b.tw + s;
                    let off = js::sin(ph) * (w + 1.4);
                    if js::cos(ph) > -0.2 {
                        let col = if js::cos(ph) > 0.4 {
                            if u < 0.35 {
                                WHITE
                            } else {
                                c[6]
                            }
                        } else {
                            c[4]
                        };
                        p.dot(x + nx * off, y + ny * off, col, a);
                    }
                }
                d += 0.5;
            }
            if i % 3 == 0 {
                p.glow(x0, y0, 9.0 * (1.0 - fi / nf) + 3.0, c[5], 0.3 * (1.0 - fi / nf) * fade);
            }
        }
    }

    fn head(&self, p: &mut Painter, b: &Bolt) {
        let (c, t) = (&self.c, self.t);
        let (x, y) = (b.x, b.y);
        for i in 0..4 {
            let a = t * 24.0 + (i as f64 * TAU) / 4.0 + b.tw;
            let l = 5.5 + 1.5 * js::sin(t * 50.0 + i as f64);
            p.line(x + js::cos(a) * 3.2, y + js::sin(a) * 3.2, x + js::cos(a) * l, y + js::sin(a) * l, c[6], 1.0);
        }
        p.circle(x, y, 3.8, c[4], 1.0);
        p.circle(x, y, 3.0, c[5], 1.0);
        p.circle(x, y, 2.1, c[6], 1.0);
        p.circle(x, y, 1.2, WHITE, 1.0);
        p.glow(x, y, 24.0, c[5], 0.6);
        p.glow(x, y, 7.0, WHITE, 0.4);
    }

    fn pop(&self, p: &mut Painter, q: f64, x: f64, y: f64) {
        let c = &self.c;
        if q < 0.16 {
            let r = 9.0 * (1.0 - q / 0.16) + 1.5;
            p.circle(x, y, r + 1.5, c[5], 1.0);
            p.circle(x, y, r, WHITE, 1.0);
        }
        if q < 0.4 {
            let l = 15.0 * (1.0 - q / 0.4) + 3.0;
            let mut d = -l;
            while d <= l {
                let a = d.abs() / l;
                let col = if a < 0.3 {
                    WHITE
                } else if a < 0.65 {
                    c[6]
                } else {
                    c[5]
                };
                p.dot(x + d, y, col, 1.15 - a);
                p.dot(x, y + d * 0.7, col, 1.15 - a);
                d += 1.0;
            }
        }
        let rr = 3.0 + 18.0 * ease::out_cubic(q);
        p.ring(x, y, rr + 0.5, js::max(1.0, 3.0 * (1.0 - q)), if q < 0.3 { WHITE } else { c[6] }, 1.2 - q);
    }

    // the lock: four brackets close on the target and pulse as each bolt lands
    fn lock(&self, p: &mut Painter) {
        let (c, t) = (&self.c, self.t);
        let k = smooth(0.0, 0.22, t) * (1.0 - smooth(1.15, 1.45, t));
        if k <= 0.0 {
            return;
        }
        let mut kick: f64 = 0.0;
        for q in &self.pops {
            kick = js::max(kick, js::exp(-js::pow((t - q.t) / 0.06, 2.0)));
        }
        let r = 9.0 + 10.0 * (1.0 - ease::out_cubic(smooth(0.0, 0.22, t))) + 3.0 * kick;
        let spin = t * 1.5;
        for i in 0..4 {
            let a0 = spin + (i as f64 * TAU) / 4.0 - 0.38;
            let mut a = a0;
            while a <= a0 + 0.76 {
                p.dot(TX + js::cos(a) * r, TY + js::sin(a) * r, if kick > 0.4 { WHITE } else { c[5] }, k);
                a += 0.06;
            }
        }
        p.glow(TX, TY, 12.0, c[4], 0.2 * k);
    }
}

impl Sim for Missiles {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let c = &self.c;
        let r = &self.r;
        let (trail, shed, sparks, stars) = (self.trail, self.shed, self.sparks, self.stars);
        for b in self.bolts.iter_mut() {
            if t < b.t0 || b.hit >= 0.0 {
                continue;
            }
            if !b.on {
                b.on = true;
                self.lights.add(HX, HY, 28.0, c[5], 0.7, 0.14);
                for _ in 0..4 {
                    let vx = js::cos(js::atan2(b.vy, b.vx) + r.range(-0.6, 0.6)) * r.range(60.0, 140.0);
                    let vy = js::sin(js::atan2(b.vy, b.vx) + r.range(-0.6, 0.6)) * r.range(60.0, 140.0);
                    let life = r.range(0.12, 0.25);
                    self.ps.spawn(P::MOTE, HX, HY, vx, vy, life, c[6], 0.6, 0.0, 0);
                }
            }
            let age = t - b.t0;
            let dx = b.tx - b.x;
            let dy = b.ty - b.y;
            let d = js::hypot(dx, dy);
            let d = if d == 0.0 { 1.0 } else { d };
            let sp = 150.0 + 560.0 * age * age;
            let steer = js::min(1.0, (1.4 + 15.0 * age) * dt);
            b.vx += ((dx / d) * sp - b.vx) * steer;
            b.vy += ((dy / d) * sp - b.vy) * steer;
            b.x += b.vx * dt;
            b.y += b.vy * dt;
            b.trail.insert(0, [b.x, b.y]);
            if b.trail.len() > trail {
                b.trail.pop();
            }
            b.acc += dt;
            if b.acc > 0.012 {
                b.acc = 0.0;
                if r.chance(shed) {
                    let vx = -b.vx * 0.08 + r.range(-25.0, 25.0);
                    let vy = -b.vy * 0.08 + r.range(-25.0, 25.0);
                    let life = r.range(0.2, 0.4);
                    let col = if r.chance(0.5) { c[6] } else { c[5] };
                    self.ps.spawn(P::MOTE, b.x, b.y, vx, vy, life, col, 0.55, 0.0, 0);
                }
            }
            if d < 3.0 || age > 1.3 {
                b.hit = t;
                self.pops.push(Pop { t, x: b.x, y: b.y });
                self.lights.add(b.x, b.y, 70.0, c[5], 0.9, 0.3);
                self.lights.add(b.x, b.y, 24.0, WHITE, 0.85, 0.09);
                for _ in 0..sparks {
                    let a = r.range(0.0, TAU);
                    let v = r.range(80.0, 230.0);
                    let life = r.range(0.15, 0.45);
                    self.ps.spawn(P::SPARK, b.x, b.y, js::cos(a) * v, js::sin(a) * v - 40.0, life, WHITE, 1.0, 0.0, 0);
                }
                for i in 0..stars {
                    let a = r.range(-PI, 0.3);
                    let v = r.range(40.0, 140.0);
                    let life = r.range(0.25, 0.48);
                    let col = r.pick(&[WHITE, c[6], c[5]]);
                    let size = r.range(0.8, 1.6);
                    self.ps.spawn(if i % 2 != 0 { P::STAR } else { P::MOTE }, b.x, b.y, js::cos(a) * v, js::sin(a) * v, life, col, size, 0.0, 0);
                }
            }
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        // the floor catches the light of each pop
        for q in &self.pops {
            let k = 1.0 - clamp((self.t - q.t) / 0.5, 0.0, 1.0);
            if k > 0.0 {
                p.glow(q.x, -1.0, 22.0, self.c[5], 0.25 * k * k);
            }
        }
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let t = self.t;
        if self.locked {
            self.lock(p);
        }
        for b in &self.bolts {
            if b.on {
                self.ribbon(p, b);
            }
        }
        for b in &self.bolts {
            if b.on && b.hit < 0.0 {
                self.head(p, b);
            }
        }
        for q in &self.pops {
            let k = (t - q.t) / 0.35;
            if k < 1.0 {
                self.pop(p, k, q.x, q.y);
            }
        }
        if t < 0.55 {
            sparkle(p, HX, HY, 3.0 + 2.0 * js::sin(t * 40.0), self.c[6], self.c[5], 0.45 * (1.0 - t / 0.55));
        }
        self.ps.draw(p, None);
        self.lights.draw(p);
    }
}
