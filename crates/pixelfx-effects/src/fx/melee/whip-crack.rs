// The pop's star and slivers follow Sprite Fusion's open-source impact, and the sparks his slash
// (https://www.spritefusion.com/pixel-art-vfx), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{between, lit, neg, sliver, star, Span, Spike};
use pixelfx::core::bounds::{self, ellipse_reach, ray_reach, rect, Fly};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Whip crack",
        desc: "A whip rolls out to the right as a loop running down its length, faster and faster, until the tip flips over and cracks: a white pop, a ring of air, sparks and a puff of smoke.",
        tags: &["melee", "whip", "crack", "lash", "combat", "directional", "one-shot"],
        geometry,
        duration: 0.85,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#2a1a10", "#5c3a1e", "#9c6a34", "#d8a45a", "#ffd890", "#fff4d6", "#ffffff"],
            "sparks": ["#fff3a6", "#ffe26b", "#ff8a2a", "#f2561d"],
            "length": 76,
            "loop": 6.5,
            "sag": 6,
            "loop_glow": 0.4,
            "pop": 1,
            "ring": 16,
            "glow": 0.7,
            "sparks_n": 16,
            "smoke": 3,
            "twinkles": 4,
            "seed": 3
        }"##,
        controls: &[
            Control { key: "length", label: "Whip length", group: "Whip", help: "How far the whip reaches, in pixels.", kind: ControlKind::Num { min: 40.0, max: 130.0, step: 1.0 } },
            Control { key: "loop", label: "Loop size", group: "Whip", help: "How big the running loop is at the handle end, in pixels.", kind: ControlKind::Num { min: 3.0, max: 9.0, step: 0.25 } },
            Control { key: "sag", label: "Recoil sag", group: "Whip", help: "How far the whip sags as it is pulled back.", kind: ControlKind::Num { min: 0.0, max: 10.0, step: 0.5 } },
            Control { key: "loop_glow", label: "Loop glow", group: "Whip", help: "Strength of the light on the running loop.", kind: ControlKind::Num { min: 0.0, max: 0.8, step: 0.02 } },
            Control { key: "pop", label: "Pop size", group: "Crack", help: "How large the white pop at the tip is.", kind: ControlKind::Num { min: 0.5, max: 1.6, step: 0.05 } },
            Control { key: "ring", label: "Air ring reach", group: "Crack", help: "How far the ring of air spreads, in pixels.", kind: ControlKind::Num { min: 6.0, max: 30.0, step: 1.0 } },
            Control { key: "glow", label: "Pop glow", group: "Crack", help: "Strength of the flash at the tip.", kind: ControlKind::Num { min: 0.0, max: 1.2, step: 0.05 } },
            Control { key: "sparks_n", label: "Sparks", group: "Debris", help: "Sparks thrown off the tip.", kind: ControlKind::Count { min: 1, max: 32 } },
            Control { key: "smoke", label: "Smoke puffs", group: "Debris", help: "Puffs of smoke left at the tip.", kind: ControlKind::Count { min: 0, max: 8 } },
            Control { key: "twinkles", label: "Twinkles", group: "Debris", help: "Twinkles left hanging round the tip.", kind: ControlKind::Count { min: 0, max: 8 } },
            Control { key: "palette", label: "Leather colours", group: "Colour", help: "Ramp for the whip and pop, dark to light.", kind: ControlKind::Palette },
            Control { key: "sparks", label: "Spark colours", group: "Colour", help: "Colours of the flung sparks.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let stance = pose! { ..READY, weapon: "handle", x: -7, sa: -0.3, fx: 13, fy: -21, bx: 7, by: -18 };
    let cock = pose! { ..stance, crouch: 4, lean: -3, fx: -6, fy: -38, sa: -2.2, bx: 9, by: -23, armsFront: true, ffx: 9, fbx: -7 };
    let crack = pose! { ..stance, crouch: 4, lean: 5, fx: 18, fy: -21, sa: 0, bx: -8, by: -23, ffx: 12, fbx: -10, toeB: true };
    Act {
        targets: vec![TargetDef { x: Some(94.0) }],
        poses: Some(vec![
            key(-0.46, stance.clone()),
            key(-0.22, cock.clone()),
            key(0.02, pose! { ..cock, lean: -4 }),
            key_how(0.06, pose! { ..crack, fx: 15, fy: -34, sa: -0.7, lean: 2, ghost: 1 }, "snap"),
            key_how(0.12, crack.clone(), "snap"),
            key(0.21, crack.clone()),
            key_how(0.26, pose! { ..crack, fx: 15, fy: -27, sa: -0.3, lean: 2, crouch: 3 }, "snap"),
            key(0.44, pose! { ..crack, fx: 17, fy: -22, sa: 0.1, lean: 3, crouch: 3 }),
            key(0.92, stance),
        ]),
        hits: vec![Hit { t: 0.21, stop: Some(0.1), shake: Some(0.14), amp: Some(2.0), push: Some(2.4), straw: Some(14.0), y: Some(-28.0), ..Hit::DEFAULT }],
        dust: vec![Dust { t: 0.06, x: 2.0, n: Some(4.0), dir: Some(1.0), c: None }],
        ..Act::DEFAULT
    }
}

const ROLL0: f64 = 0.02; // the loop runs out; the tip cracks when it gets there
const ROLL: f64 = 0.19;
const CRACK: f64 = ROLL0 + ROLL;
const RECOIL: f64 = 0.16;
const HX: f64 = 11.0;
const HY: f64 = -21.0;

#[derive(Clone, Copy)]
struct Knobs {
    loop_r: f64,
    sag: f64,
    loop_glow: f64,
    pop: f64,
    ring: f64,
    glow: f64,
    sparks: usize,
    smoke: usize,
    twinkles: usize,
}

struct SliverDef {
    a: f64,
    r: f64,
    v: f64,
    arc: f64,
}

struct TipPt {
    p: [f64; 2],
    t: f64,
}

struct WhipCrack {
    c: Vec<u32>,
    rg: Rng,
    ps: Particles,
    lights: Lights,
    l: f64,
    tip: [f64; 2],
    spikes: Vec<Spike>,
    slivers: Vec<SliverDef>,
    t: f64,
    cracked: bool,
    tip_trail: Vec<TipPt>,
    k: Knobs,
}

// how far down the whip the loop has run: it starts a third of the way out, cocked, and accelerates
fn run(l: f64, t: f64) -> f64 {
    l * (0.34 + 0.66 * ease::in_quad(clamp01((t - ROLL0) / ROLL)))
}

// the whip of length `big_l` at time `t` as points, handle to tip: straight out to the loop, round the loop, folded back
// under it
fn pose(big_l: f64, loop_r: f64, sag: f64, t: f64) -> Vec<[f64; 2]> {
    let l = run(big_l, t);
    let r = loop_r - 3.5 * (l / big_l);
    let mut pts = Vec::new();
    let recoil = smooth(CRACK + 0.04, CRACK + 0.04 + RECOIL, t);
    let len = big_l * (1.0 - recoil * 0.85);
    let mut s = 0.0;
    while s <= len {
        let x;
        let mut y;
        if s <= l {
            x = HX + s;
            y = HY - js::sin((PI * s) / js::max(l, 1.0)) * 2.5 * (1.0 - l / big_l);
        } else if s <= l + PI * r {
            let th = (s - l) / r;
            x = HX + l + js::sin(th) * r;
            y = HY + r - js::cos(th) * r;
        } else {
            x = HX + l - (s - l - PI * r);
            y = HY + 2.0 * r;
        }
        // after the crack it sags as it's pulled back in
        if recoil > 0.0 {
            y += js::sin((PI * s) / big_l) * sag * recoil;
        }
        pts.push([x, y]);
        s += 1.0;
    }
    pts
}

impl WhipCrack {
    fn lam(&self, t: f64) -> f64 {
        run(self.l, t)
    }
    fn shape(&self, t: f64) -> Vec<[f64; 2]> {
        pose(self.l, self.k.loop_r, self.k.sag, t)
    }
}

// the pop's points (first one's length, odd and even ones, how much longer they grow, width and its growth), its angles and
// how far each turns off its place; the two sizes it pops at (scale, thickness)
const SPIKE_AT: [f64; 8] = [0.0, 0.8, 1.6, 2.4, 3.14, 3.9, 4.7, 5.5];
const SPIKE_TURN: f64 = 0.15;
const SPIKE_LEN: (f64, f64, f64) = (13.0, 6.0, 9.0);
const SPIKE_GROW: Span = [0.0, 3.0];
const SPIKE_W: (f64, f64) = (1.4, 0.5);
const POP: [(f64, f64); 2] = [(1.0, 1.0), (1.3, 0.5)];
// the slivers: their angles, how far each turns off its place, radius, speed, arc, and how long they fly
const SLIVER_AT: [f64; 4] = [-1.2, -0.3, 0.5, 1.3];
const SLIVER_TURN: f64 = 0.2;
const SLIVER_R: Span = [4.0, 6.0];
const SLIVER_V: Span = [80.0, 120.0];
const SLIVER_ARC: Span = [0.4, 0.7];
const SLIVER_FLY: f64 = 0.12;
// the ring of air (where it starts, how flat it is, how far its glow reaches past it and its strength) and the pop's glow
const RING_AT: f64 = 4.0;
const RING_SY: f64 = 0.8;
const RING_GLOW: (f64, f64) = (6.0, 0.25);
const POP_GLOW: f64 = 26.0;
const LOOP_GLOW: f64 = 12.0;
// the lights at the tip (radius, strength), the sparks (aim, speed, lift, life), the smoke (across, up, speed, rise, life,
// size), the twinkles (across, up, rise, life, size)
const TIP_LIGHT: [(f64, f64); 2] = [(46.0, 0.6), (14.0, 0.8)];
const SPARK_AIM: Span = [-1.3, 1.2];
const SPARK_V: Span = [130.0, 300.0];
const SPARK_LIFT: f64 = 40.0;
const SPARK_LIFE: Span = [0.12, 0.36];
const SMOKE_X: Span = [-2.0, 3.0];
const SMOKE_Y: Span = [-2.0, 2.0];
const SMOKE_VX: Span = [10.0, 40.0];
const SMOKE_RISE: Span = [6.0, 18.0];
const SMOKE_LIFE: Span = [0.5, 0.8];
const SMOKE_SIZE: Span = [2.5, 4.0];
const TWINKLE_X: Span = [-8.0, 10.0];
const TWINKLE_Y: Span = [-8.0, 8.0];
const TWINKLE_RISE: f64 = 3.0;
const TWINKLE_LIFE: Span = [0.2, 0.4];
const TWINKLE_SIZE: Span = [0.8, 1.8];

// where the whip's tip is
fn tip_at(o: &Opts) -> [f64; 2] {
    [HX + o.num("length"), HY - 1.0]
}

// every place the whip is drawn over its life (sampled finely), the running loop's glow, the pop with its ring, glow and
// slivers, and what flies off the tip
fn geometry(o: &Opts) -> Geometry {
    let on = |key: &str| o.num(key) > 0.0;
    let (l, loop_r, glow) = (o.num("length"), o.num("loop"), o.num("loop_glow"));
    let none = [f64::INFINITY, f64::NEG_INFINITY];
    let (mut x, mut y, mut gx, mut gy) = (none, none, none, none);
    let widen = |v: &mut [f64; 2], p: f64| *v = [v[0].min(p), v[1].max(p)];
    let end = CRACK + 0.04 + RECOIL;
    let steps = (end / 0.0005).ceil() as usize;
    for i in 0..=steps {
        let t = end * i as f64 / steps as f64;
        for [px, py] in pose(l, loop_r, o.num("sag"), t) {
            widen(&mut x, px);
            widen(&mut y, py);
        }
        if t < CRACK {
            let lam = run(l, t);
            let r = loop_r - 3.5 * (lam / l);
            widen(&mut gx, HX + lam + r);
            widen(&mut gy, HY + r);
        }
    }
    let mut e = rect(x, y).grow(1.0).plus(rect([0.0; 2], [0.0, 1.0]));
    e = e.union(lit(rect(gx, gy), LOOP_GLOW, glow));
    let tip = tip_at(o);
    let (px, py) = (Extent::point(tip[0], tip[1]), o.num("pop"));
    let len = SPIKE_LEN.0.max(SPIKE_LEN.1).max(SPIKE_LEN.2) + SPIKE_GROW[1];
    let w = SPIKE_W.0 + SPIKE_W.1;
    for (sc, th) in POP {
        e = e.union(px.grow(sc * py * len + w * th + 1.3));
    }
    let ring = RING_AT + o.num("ring");
    e = e.union(ellipse_reach(tip[0], tip[1], ring, ring * RING_SY).grow(1.0));
    e = e.union(lit(px, ring + RING_GLOW.0, RING_GLOW.1));
    for a in SLIVER_AT {
        let reach = SLIVER_R[1] + SLIVER_V[1] * SLIVER_FLY;
        let turn = SLIVER_TURN + SLIVER_ARC[1] / 2.0;
        e = e.union(ray_reach(tip[0], tip[1], [a - turn, a + turn], reach, 1.2));
    }
    e = e.union(lit(px, POP_GLOW, o.num("glow")));
    for (r, k) in TIP_LIGHT {
        e = e.union(lit(px, r, k));
    }
    if on("sparks_n") {
        e = e.union(super::lib_::spark_reach([tip[0]; 2], [tip[1]; 2], SPARK_AIM, SPARK_V, [SPARK_LIFT; 2], SPARK_LIFE[1]));
    }
    if on("smoke") {
        let f = Fly::over([tip[0] + SMOKE_X[0], tip[0] + SMOKE_X[1]], [tip[1] + SMOKE_Y[0], tip[1] + SMOKE_Y[1]], SMOKE_VX, neg(SMOKE_RISE), SMOKE_LIFE[1]);
        e = e.union(bounds::smoke(&f, SMOKE_SIZE[1], false));
    }
    if on("twinkles") {
        let f = Fly::over([tip[0] + TWINKLE_X[0], tip[0] + TWINKLE_X[1]], [tip[1] + TWINKLE_Y[0], tip[1] + TWINKLE_Y[1]], [0.0; 2], [-TWINKLE_RISE; 2], TWINKLE_LIFE[1]);
        e = e.union(bounds::twinkle(&f, TWINKLE_SIZE[1]));
    }
    e.slack().geometry()
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let rg = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(rg.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(o.ramp("sparks")), ..Default::default() });
    let l = o.num("length");
    let tip = tip_at(o);
    let spikes = SPIKE_AT
        .iter()
        .enumerate()
        .map(|(i, &a)| {
            let a = a + rg.range(-SPIKE_TURN, SPIKE_TURN);
            let len = (if i == 0 {
                SPIKE_LEN.0
            } else if i % 2 != 0 {
                SPIKE_LEN.1
            } else {
                SPIKE_LEN.2
            }) + between(&rg, SPIKE_GROW);
            let w = SPIKE_W.0 + rg.range(0.0, SPIKE_W.1);
            Spike { a, len, w }
        })
        .collect();
    let slivers = SLIVER_AT
        .iter()
        .map(|&a| {
            let a = a + rg.range(-SLIVER_TURN, SLIVER_TURN);
            let r = between(&rg, SLIVER_R);
            let v = between(&rg, SLIVER_V);
            let arc = between(&rg, SLIVER_ARC);
            SliverDef { a, r, v, arc }
        })
        .collect();
    let k = Knobs {
        loop_r: o.num("loop"),
        sag: o.num("sag"),
        loop_glow: o.num("loop_glow"),
        pop: o.num("pop"),
        ring: o.num("ring"),
        glow: o.num("glow"),
        sparks: o.num("sparks_n") as usize,
        smoke: o.num("smoke") as usize,
        twinkles: o.num("twinkles") as usize,
    };
    Box::new(WhipCrack { c, rg, ps, lights: Lights::new(), l, tip, spikes, slivers, t: 0.0, cracked: false, tip_trail: Vec::new(), k })
}

impl Sim for WhipCrack {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        if t > CRACK - 0.05 && t < CRACK + 0.01 {
            let pts = self.shape(t);
            self.tip_trail.push(TipPt { p: pts[pts.len() - 1], t });
        }
        self.tip_trail.retain(|q| t - q.t <= 0.06);
        let (rg, c, tip, k) = (&self.rg, &self.c, self.tip, self.k);
        if !self.cracked && t >= CRACK {
            self.cracked = true;
            self.lights.add(tip[0], tip[1], TIP_LIGHT[0].0, c[4], TIP_LIGHT[0].1, 0.3);
            self.lights.add(tip[0], tip[1], TIP_LIGHT[1].0, WHITE, TIP_LIGHT[1].1, 0.07);
            for _ in 0..k.sparks {
                let a = between(rg, SPARK_AIM);
                let sp = between(rg, SPARK_V);
                let life = between(rg, SPARK_LIFE);
                self.ps.spawn(P::SPARK, tip[0], tip[1], js::cos(a) * sp, js::sin(a) * sp - SPARK_LIFT, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..k.smoke {
                let x = tip[0] + between(rg, SMOKE_X);
                let y = tip[1] + between(rg, SMOKE_Y);
                let vx = between(rg, SMOKE_VX);
                let vy = -between(rg, SMOKE_RISE);
                let life = between(rg, SMOKE_LIFE);
                let size = between(rg, SMOKE_SIZE);
                let delay = rg.range(0.02, 0.06);
                self.ps.spawn(P::SMOKE, x, y, vx, vy, life, c[2], size, delay, 0);
            }
            for _ in 0..k.twinkles {
                let x = tip[0] + between(rg, TWINKLE_X);
                let y = tip[1] + between(rg, TWINKLE_Y);
                let life = between(rg, TWINKLE_LIFE);
                let col = if rg.chance(0.5) { c[5] } else { WHITE };
                let size = between(rg, TWINKLE_SIZE);
                let delay = rg.range(0.05, 0.2);
                self.ps.spawn(P::STAR, x, y, 0.0, -TWINKLE_RISE, life, col, size, delay, 0);
            }
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t, tip, big_l, kn) = (&self.c, self.t, self.tip, self.l, self.k);
        let end = CRACK + 0.04 + RECOIL;
        if t < end {
            let fade = 1.0 - smooth(end - 0.06, end, t);
            // afterimages of the whip a beat and two beats back: the loop's motion
            if t < CRACK {
                for (lag, col, a) in [(0.03, c[1], 0.5), (0.015, c[2], 0.7)] {
                    let old = self.shape(js::max(0.0, t - lag));
                    let mut i = 1;
                    while i < old.len() {
                        p.dot(old[i][0], old[i][1], col, a);
                        i += 2;
                    }
                }
            }
            // the whip: thicker and lit near the handle, a single line to the tip
            let pts = self.shape(t);
            let n = pts.len();
            let l = self.lam(t);
            let r = kn.loop_r - 3.5 * (l / big_l);
            for i in 1..n {
                let [x0, y0] = pts[i - 1];
                let [x1, y1] = pts[i];
                let u = i as f64 / n as f64;
                let s = i as f64;
                // the loop's leading half is moving fastest: it runs hot
                let in_loop = t < CRACK && s > l && s < l + PI * r;
                let lead = in_loop && (s - l - (PI * r) / 2.0).abs() < r * 0.9;
                p.line(x0, y0, x1, y1, if lead { WHITE } else if in_loop { c[5] } else if u < 0.5 { c[4] } else { c[3] }, fade);
                if u < 0.4 {
                    p.line(x0, y0 + 1.0, x1, y1 + 1.0, c[2], fade);
                }
            }
            // the running loop is the fastest part: it shines
            if t < CRACK {
                let l = self.lam(t);
                let r = kn.loop_r - 3.5 * (l / big_l);
                p.glow(HX + l + r, HY + r, LOOP_GLOW, c[4], kn.loop_glow);
            }
        }
        // the tip's path just before the crack: a white-hot streak
        for i in 1..self.tip_trail.len() {
            let k = 1.0 - (t - self.tip_trail[i].t) / 0.06;
            let (a, b) = (self.tip_trail[i - 1].p, self.tip_trail[i].p);
            p.line(a[0], a[1], b[0], b[1], if k > 0.6 { WHITE } else { c[5] }, k);
        }
        // the crack: a white pop, a ring of air, slivers
        let q = t - CRACK;
        if (0.0..0.035).contains(&q) {
            star(p, tip[0], tip[1], &self.spikes, POP[0].0 * kn.pop, POP[0].1, WHITE, c[5], c[6], c[4]);
        } else if (0.035..0.07).contains(&q) {
            star(p, tip[0], tip[1], &self.spikes, POP[1].0 * kn.pop, POP[1].1, c[6], c[5], c[5], c[3]);
        }
        if (0.02..0.2).contains(&q) {
            let k = (q - 0.02) / 0.18;
            let r = RING_AT + kn.ring * ease::out_cubic(k);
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
            let mut a = 0.0;
            while a < TAU {
                let mut o = 0.0;
                while o < th {
                    p.dot(tip[0] + js::cos(a) * (r - o), tip[1] + js::sin(a) * (r - o) * RING_SY, col, 1.15 - k);
                    o += 0.5;
                }
                a += 0.6 / r;
            }
            p.glow(tip[0], tip[1], r + RING_GLOW.0, c[4], RING_GLOW.1 * (1.0 - k));
        }
        if (0.04..0.16).contains(&q) {
            let k = (q - 0.04) / 0.12;
            for s in &self.slivers {
                sliver(p, tip[0], tip[1], s.a, s.r + s.v * (q - 0.04), s.arc * (1.0 - 0.4 * k), if k < 0.4 { c[6] } else { c[5] }, 1.0 - k);
            }
        }
        if (0.0..0.15).contains(&q) {
            p.glow(tip[0], tip[1], POP_GLOW, c[5], kn.glow * js::exp(-q / 0.04));
        }
        self.ps.draw(p, None);
        self.lights.draw(p);
    }
}
