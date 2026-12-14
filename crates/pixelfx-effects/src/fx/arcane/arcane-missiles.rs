// The bolt and its pop (a layered head with spinning rays, a flash disc, a cross, a ring, plasma sparks and stars)
// are adapted from Sprite Fusion's open-source energy bolt (https://www.spritefusion.com/pixel-art-vfx/energy),
// MIT License, Copyright (c) 2026 Hugo Duprez.

use pixelfx::core::bounds::{glow_radius, halo_reach, mote, reach, spark, twinkle, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

const HX: f64 = 15.0;
const HY: f64 = -24.0;
const TX: f64 = 152.0;
const TY: f64 = -22.0;
// what reaches: the heading of each bolt (fan angle, jitter, speed), its homing (launch speed, gain, steer base and
// gain), the target's jitter, the head's rays, the motes at the hand and shed on the way (speed, share of the bolt's,
// life), the pop's ring and the sparks and stars it throws, the lock's brackets; the floor's pool of light under a
// pop; the pixels of each light source that can sit within one block of the halo's cells: the bolts and the impact
const FAN: [f64; 8] = [-1.05, 0.7, -0.5, 1.1, -1.4, 0.2, -0.8, 1.4];
const AIM_JIT: f64 = 0.12;
const LAUNCH_V: [f64; 2] = [130.0, 165.0];
const HOME: [f64; 4] = [150.0, 560.0, 1.4, 15.0];
const TARGET_JIT: [f64; 2] = [3.0, 6.0];
const HEAD_REACH: f64 = 8.0;
const BOLTS_PX: f64 = 250.0;
const IMPACT_PX: f64 = 300.0;
const POP_RING: f64 = 21.5;
const POOL: (f64, f64) = (22.0, 0.25);
const HAND_V: [f64; 2] = [60.0, 140.0];
const HAND_LIFE: [f64; 2] = [0.12, 0.25];
const HAND_SPREAD: f64 = 0.6;
const SHED_V: f64 = 25.0;
const SHED_BACK: f64 = 0.08;
const SHED_LIFE: [f64; 2] = [0.2, 0.4];
const SPARK_V: [f64; 2] = [80.0, 230.0];
const SPARK_LIFT: f64 = 40.0;
const SPARK_LIFE: [f64; 2] = [0.15, 0.45];
const STAR_A: [f64; 2] = [-PI, 0.3];
const STAR_V: [f64; 2] = [40.0, 140.0];
const STAR_LIFE: [f64; 2] = [0.25, 0.48];
const STAR_SIZE: [f64; 2] = [0.8, 1.6];
const LOCK_R: f64 = 22.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Arcane missiles",
        desc: "A volley of violet bolts fans out of the hand, curls round on twisting ribbons and pops on the target one after another.",
        tags: &["arcane", "missile", "projectile", "homing", "volley", "magic", "directional", "one-shot"],
        canvas: reach!(extent),
        duration: 1.75,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        // palette: PAL.arcane
        options: r##"{ "palette": ["#140a26", "#2b1252", "#481c88", "#6b2cc0", "#9a48ec", "#c684ff", "#ecc8ff", "#ffffff"], "missiles": 5, "spread": 1, "stagger": 0.1, "width": 2.6, "trail": 18, "trail_sparks": 0.6, "bolts_glow": 1, "impact_sparks": 16, "impact_stars": 7, "lock": true, "impact_glow": 1, "seed": 3 }"##,
        controls: &[
            Control { key: "missiles", label: "Missiles", group: "Volley", help: "How many bolts leave the hand (the dummy's hit reactions are timed for five).", kind: ControlKind::Count { min: 1, max: 8 } },
            Control { key: "spread", label: "Fan spread", group: "Volley", help: "How widely the bolts fan out before curling in.", kind: ControlKind::Num { min: 0.3, max: 1.3, step: 0.05 } },
            Control { key: "stagger", label: "Launch gap", group: "Volley", help: "Seconds between one bolt and the next.", kind: ControlKind::Num { min: 0.04, max: 0.12, step: 0.01 } },
            Control { key: "width", label: "Bolt width", group: "Bolts", help: "How thick the ribbon behind each bolt is.", kind: ControlKind::Num { min: 1.2, max: 4.0, step: 0.1 } },
            Control { key: "trail", label: "Trail length", group: "Bolts", help: "How many steps of ribbon trail each bolt drags.", kind: ControlKind::Count { min: 6, max: 30 } },
            Control { key: "trail_sparks", label: "Trail sparks", group: "Bolts", help: "How often a bolt sheds a mote.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control::glow("bolts_glow", "Bolts"),
            Control { key: "impact_sparks", label: "Impact sparks", group: "Impact", help: "Sparks thrown out when a bolt lands.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "impact_stars", label: "Impact stars", group: "Impact", help: "Stars and motes thrown up when a bolt lands.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "lock", label: "Target lock", group: "Impact", help: "Brackets that close on the target.", kind: ControlKind::Flag },
            Control::glow("impact_glow", "Impact"),
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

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
    // the motes of the bolts, and the sparks and stars of the impact
    ps: Particles,
    burst: Particles,
    // the glow of the bolts and of the impact
    glow: [f64; 2],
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
    let make = || {
        Particles::new(ParticlesOpts {
            rng: Some(r.clone()),
            ground: Some(Box::new(|_| 0.0)),
            sparks: Some(vec![WHITE, c[6], c[5], c[4]]),
            ..Default::default()
        })
    };
    let (mut ps, mut burst) = (make(), make());
    let glow = [o.num("bolts_glow"), o.num("impact_glow")];
    ps.glow[P::MOTE as usize] = glow[0];
    burst.glow[P::MOTE as usize] = glow[1];
    burst.glow[P::STAR as usize] = glow[1];
    burst.glow[P::SPARK as usize] = glow[1];
    // each bolt leaves the hand on its own heading, then homes in harder and faster until it lands
    let fan = FAN;
    let (spread, stagger) = (o.num("spread"), o.num("stagger"));
    let bolts = fan
        .iter()
        .take(o.num("missiles") as usize)
        .enumerate()
        .map(|(i, &a)| {
            let a = a * spread + r.range(-AIM_JIT, AIM_JIT);
            let sp = r.range(LAUNCH_V[0], LAUNCH_V[1]);
            let tx = TX + r.range(-TARGET_JIT[0], TARGET_JIT[0]);
            let ty = TY + r.range(-TARGET_JIT[1], TARGET_JIT[1]);
            let tw = r.range(0.0, TAU);
            Bolt { t0: 0.05 + i as f64 * stagger, x: HX, y: HY, vx: js::cos(a) * sp, vy: js::sin(a) * sp, trail: Vec::new(), hit: -1.0, on: false, tx, ty, tw, acc: 0.0 }
        })
        .collect();
    Box::new(Missiles {
        c,
        r,
        ps,
        burst,
        glow,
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
        p.glowing(self.glow[0], |p| for i in 0..n - 1 {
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
        });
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
    }

    fn pop(&self, p: &mut Painter, q: f64, x: f64, y: f64) {
        let c = &self.c;
        p.glowing(self.glow[1], |p| {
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
        });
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
        p.glowing(self.glow[1], |p| {
            for i in 0..4 {
                let a0 = spin + (i as f64 * TAU) / 4.0 - 0.38;
                let mut a = a0;
                while a <= a0 + 0.76 {
                    p.dot(TX + js::cos(a) * r, TY + js::sin(a) * r, if kick > 0.4 { WHITE } else { c[5] }, k);
                    a += 0.06;
                }
            }
        });
    }
}

// one step of a bolt, `s` its x, y, vx, vy: it steers harder and faster the longer it flies; the distance it was from
// its target before the step
fn home(s: &mut [f64; 4], tx: f64, ty: f64, age: f64, dt: f64) -> f64 {
    let dx = tx - s[0];
    let dy = ty - s[1];
    let d = js::hypot(dx, dy);
    let d = if d == 0.0 { 1.0 } else { d };
    let sp = HOME[0] + HOME[1] * age * age;
    let steer = js::min(1.0, (HOME[2] + HOME[3] * age) * dt);
    s[2] += ((dx / d) * sp - s[2]) * steer;
    s[3] += ((dy / d) * sp - s[3]) * steer;
    s[0] += s[2] * dt;
    s[1] += s[3] * dt;
    d
}

// the bolts' paths at the ends of what they start with and aim at (stepped as the sim does at its finest), where
// they land and how fast they go; round the paths the bolt and its head, round the landings the pop, the motes, sparks
// and stars they throw, the light they throw, and the lock round the target
fn extent(o: &Opts) -> Extent {
    const STEP: f64 = 1.0 / 120.0;
    let (n, spread) = (o.num("missiles") as usize, o.num("spread"));
    let new = || [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    let widen = |b: &mut [f64; 4], s: &[f64; 4]| *b = [b[0].min(s[0]), b[1].min(s[1]), b[2].max(s[0]), b[3].max(s[1])];
    let (mut path, mut end) = (new(), new());
    let mut sheds = Vec::new();
    let aim = FAN.iter().take(n).fold(0.0_f64, |m, a| m.max(a.abs())) * spread + AIM_JIT;
    for &a in FAN.iter().take(n) {
        for da in [-AIM_JIT, 0.0, AIM_JIT] {
            for sp in [LAUNCH_V[0], (LAUNCH_V[0] + LAUNCH_V[1]) / 2.0, LAUNCH_V[1]] {
                for (jx, jy) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
                    let a = a * spread + da;
                    let mut s = [HX, HY, js::cos(a) * sp, js::sin(a) * sp];
                    widen(&mut path, &s);
                    let mut age = 0.0;
                    loop {
                        let d = home(&mut s, TX + jx * TARGET_JIT[0], TY + jy * TARGET_JIT[1], age, STEP);
                        widen(&mut path, &s);
                        // the motes a bolt sheds fly back along its heading: kept for every few steps
                        if ((age / STEP).round() as usize).is_multiple_of(6) {
                            sheds.push(s);
                        }
                        if d < 3.0 || age > 1.3 {
                            widen(&mut end, &s);
                            break;
                        }
                        age += STEP;
                    }
                }
            }
        }
    }
    let boxed = |b: [f64; 4], r: f64| Extent::new(r + 0.5 - b[0], r + 0.5 - b[1], b[2] + r + 0.5, b[3] + r + 0.5);
    let launch = |life: f64| Fly::at(end[0], end[1], life).x(0.0, end[2] - end[0]).y(0.0, end[3] - end[1]);
    let mut bolts = boxed(path, HEAD_REACH).union(reach(HX, HY, HEAD_REACH));
    let mut impact = boxed(end, POP_RING);
    let mut e = bolts.union(impact);
    // the hand's motes leave along a bolt's heading, within 0.6 either side of it (x and y each from their own roll)
    let ang = aim + HAND_SPREAD;
    let (c, s) = (js::cos(ang), js::sin(ang).min(1.0));
    let vx = [if c < 0.0 { c * HAND_V[1] } else { c * HAND_V[0] }, HAND_V[1]];
    let vy = if ang >= PI / 2.0 { [-HAND_V[1], HAND_V[1]] } else { [-s * HAND_V[1], s * HAND_V[1]] };
    let hand = mote(&Fly::at(HX, HY, HAND_LIFE[1]).speed(vx, vy), 0.6);
    e = e.union(hand);
    bolts = bolts.union(hand);
    if o.num("trail_sparks") > 0.0 {
        for s in &sheds {
            let v = SHED_BACK;
            let f = Fly::at(s[0], s[1], SHED_LIFE[1]).speed([-v * s[2] - SHED_V, -v * s[2] + SHED_V], [-v * s[3] - SHED_V, -v * s[3] + SHED_V]);
            let shed = mote(&f, 0.55);
            e = e.union(shed);
            bolts = bolts.union(shed);
        }
    }
    if o.num("impact_sparks") > 0.0 {
        let sparks = spark(&launch(SPARK_LIFE[1]).polar([0.0, TAU], SPARK_V).push([0.0; 2], [-SPARK_LIFT; 2]), 0.0);
        e = e.union(sparks);
        impact = impact.union(sparks);
    }
    if o.num("impact_stars") > 0.0 {
        let stars = launch(STAR_LIFE[1]).polar(STAR_A, STAR_V);
        let stars = twinkle(&stars, STAR_SIZE[1]).union(mote(&stars, STAR_SIZE[1]));
        e = e.union(stars);
        impact = impact.union(stars);
    }
    if o.flag("lock") {
        let lock = reach(TX, TY, LOCK_R);
        e = e.union(lock);
        impact = impact.union(lock);
    }
    // the floor's pool under each pop has no source drawn there: it stays a glow, at the impact's strength
    e = e.union(boxed([end[0], -1.0, end[2], -1.0], glow_radius(POOL.0, POOL.1 * o.num("impact_glow"))));
    e = e.union(halo_reach(bolts, BOLTS_PX, o.num("bolts_glow")));
    e.union(halo_reach(impact, IMPACT_PX, o.num("impact_glow")))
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
                for _ in 0..4 {
                    let vx = js::cos(js::atan2(b.vy, b.vx) + r.range(-HAND_SPREAD, HAND_SPREAD)) * r.range(HAND_V[0], HAND_V[1]);
                    let vy = js::sin(js::atan2(b.vy, b.vx) + r.range(-HAND_SPREAD, HAND_SPREAD)) * r.range(HAND_V[0], HAND_V[1]);
                    let life = r.range(HAND_LIFE[0], HAND_LIFE[1]);
                    self.ps.spawn(P::MOTE, HX, HY, vx, vy, life, c[6], 0.6, 0.0, 0);
                }
            }
            let age = t - b.t0;
            let mut s = [b.x, b.y, b.vx, b.vy];
            let d = home(&mut s, b.tx, b.ty, age, dt);
            [b.x, b.y, b.vx, b.vy] = s;
            b.trail.insert(0, [b.x, b.y]);
            if b.trail.len() > trail {
                b.trail.pop();
            }
            b.acc += dt;
            if b.acc > 0.012 {
                b.acc = 0.0;
                if r.chance(shed) {
                    let vx = -b.vx * SHED_BACK + r.range(-SHED_V, SHED_V);
                    let vy = -b.vy * SHED_BACK + r.range(-SHED_V, SHED_V);
                    let life = r.range(SHED_LIFE[0], SHED_LIFE[1]);
                    let col = if r.chance(0.5) { c[6] } else { c[5] };
                    self.ps.spawn(P::MOTE, b.x, b.y, vx, vy, life, col, 0.55, 0.0, 0);
                }
            }
            if d < 3.0 || age > 1.3 {
                b.hit = t;
                self.pops.push(Pop { t, x: b.x, y: b.y });
                for _ in 0..sparks {
                    let a = r.range(0.0, TAU);
                    let v = r.range(SPARK_V[0], SPARK_V[1]);
                    let life = r.range(SPARK_LIFE[0], SPARK_LIFE[1]);
                    self.burst.spawn(P::SPARK, b.x, b.y, js::cos(a) * v, js::sin(a) * v - SPARK_LIFT, life, WHITE, 1.0, 0.0, 0);
                }
                for i in 0..stars {
                    let a = r.range(STAR_A[0], STAR_A[1]);
                    let v = r.range(STAR_V[0], STAR_V[1]);
                    let life = r.range(STAR_LIFE[0], STAR_LIFE[1]);
                    let col = r.pick(&[WHITE, c[6], c[5]]);
                    let size = r.range(STAR_SIZE[0], STAR_SIZE[1]);
                    self.burst.spawn(if i % 2 != 0 { P::STAR } else { P::MOTE }, b.x, b.y, js::cos(a) * v, js::sin(a) * v, life, col, size, 0.0, 0);
                }
            }
        }
        self.ps.update(dt);
        self.burst.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        // the floor catches the light of each pop
        for q in &self.pops {
            let k = 1.0 - clamp((self.t - q.t) / 0.5, 0.0, 1.0);
            if k > 0.0 {
                p.glow(q.x, -1.0, POOL.0, self.c[5], POOL.1 * k * k * self.glow[1]);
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
                p.glowing(self.glow[0], |p| self.head(p, b));
            }
        }
        for q in &self.pops {
            let k = (t - q.t) / 0.35;
            if k < 1.0 {
                self.pop(p, k, q.x, q.y);
            }
        }
        if t < 0.55 {
            p.glowing(self.glow[0], |p| sparkle(p, HX, HY, 3.0 + 2.0 * js::sin(t * 40.0), self.c[6], self.c[5], 0.0));
        }
        p.glowing(1.0, |p| self.ps.draw(p, None));
        p.glowing(1.0, |p| self.burst.draw(p, None));
    }
}
