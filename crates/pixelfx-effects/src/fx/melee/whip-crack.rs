// The pop's star and slivers follow Sprite Fusion's open-source impact, and the sparks his slash
// (https://www.spritefusion.com/pixel-art-vfx), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{sliver, star, Spike};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Whip crack",
        desc: "A whip rolls out to the right as a loop running down its length, faster and faster, until the tip flips over and cracks: a white pop, a ring of air, sparks and a puff of smoke.",
        tags: &["melee", "whip", "crack", "lash", "combat", "directional", "one-shot"],
        size: [192.0, 80.0],
        origin: [30.0, 68.0],
        duration: 0.85,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#2a1a10", "#5c3a1e", "#9c6a34", "#d8a45a", "#ffd890", "#fff4d6", "#ffffff"],
            "sparks": ["#fff3a6", "#ffe26b", "#ff8a2a", "#f2561d"],
            "length": 76,
            "seed": 3
        }"##,
        layers: &[Layer::Base, Layer::Front, Layer::Light],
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
}

impl WhipCrack {
    // how far down the whip the loop has run: it starts a third of the way out, cocked, and accelerates
    fn lam(&self, t: f64) -> f64 {
        self.l * (0.34 + 0.66 * ease::in_quad(clamp01((t - ROLL0) / ROLL)))
    }
    // the whip as points, handle to tip: straight out to the loop, round the loop, folded back under it
    fn shape(&self, t: f64) -> Vec<[f64; 2]> {
        let big_l = self.l;
        let l = self.lam(t);
        let r = 6.5 - 3.5 * (l / big_l);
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
                y += js::sin((PI * s) / big_l) * 6.0 * recoil;
            }
            pts.push([x, y]);
            s += 1.0;
        }
        pts
    }
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let rg = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(rg.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(o.ramp("sparks")), ..Default::default() });
    let l = o.num("length");
    let tip = [HX + l, HY - 1.0];
    let spikes = [0.0, 0.8, 1.6, 2.4, 3.14, 3.9, 4.7, 5.5]
        .iter()
        .enumerate()
        .map(|(i, &a)| {
            let a = a + rg.range(-0.15, 0.15);
            let len = (if i == 0 {
                13.0
            } else if i % 2 != 0 {
                6.0
            } else {
                9.0
            }) + rg.range(0.0, 3.0);
            let w = 1.4 + rg.range(0.0, 0.5);
            Spike { a, len, w }
        })
        .collect();
    let slivers = [-1.2, -0.3, 0.5, 1.3]
        .iter()
        .map(|&a| {
            let a = a + rg.range(-0.2, 0.2);
            let r = rg.range(4.0, 6.0);
            let v = rg.range(80.0, 120.0);
            let arc = rg.range(0.4, 0.7);
            SliverDef { a, r, v, arc }
        })
        .collect();
    Box::new(WhipCrack { c, rg, ps, lights: Lights::new(), l, tip, spikes, slivers, t: 0.0, cracked: false, tip_trail: Vec::new() })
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
        let (rg, c, tip) = (&self.rg, &self.c, self.tip);
        if !self.cracked && t >= CRACK {
            self.cracked = true;
            self.lights.add(tip[0], tip[1], 46.0, c[4], 0.6, 0.3);
            self.lights.add(tip[0], tip[1], 14.0, WHITE, 0.8, 0.07);
            for _ in 0..16 {
                let a = rg.range(-1.3, 1.2);
                let sp = rg.range(130.0, 300.0);
                let life = rg.range(0.12, 0.36);
                self.ps.spawn(P::SPARK, tip[0], tip[1], js::cos(a) * sp, js::sin(a) * sp - 40.0, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..3 {
                let x = tip[0] + rg.range(-2.0, 3.0);
                let y = tip[1] + rg.range(-2.0, 2.0);
                let vx = rg.range(10.0, 40.0);
                let vy = -rg.range(6.0, 18.0);
                let life = rg.range(0.5, 0.8);
                let size = rg.range(2.5, 4.0);
                let delay = rg.range(0.02, 0.06);
                self.ps.spawn(P::SMOKE, x, y, vx, vy, life, c[2], size, delay, 0);
            }
            for _ in 0..4 {
                let x = tip[0] + rg.range(-8.0, 10.0);
                let y = tip[1] + rg.range(-8.0, 8.0);
                let life = rg.range(0.2, 0.4);
                let col = if rg.chance(0.5) { c[5] } else { WHITE };
                let size = rg.range(0.8, 1.8);
                let delay = rg.range(0.05, 0.2);
                self.ps.spawn(P::STAR, x, y, 0.0, -3.0, life, col, size, delay, 0);
            }
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t, tip, big_l) = (&self.c, self.t, self.tip, self.l);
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
            let r = 6.5 - 3.5 * (l / big_l);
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
                let r = 6.5 - 3.5 * (l / big_l);
                p.glow(HX + l + r, HY + r, 12.0, c[4], 0.4);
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
            star(p, tip[0], tip[1], &self.spikes, 1.0, 1.0, WHITE, c[5], c[6], c[4]);
        } else if (0.035..0.07).contains(&q) {
            star(p, tip[0], tip[1], &self.spikes, 1.3, 0.5, c[6], c[5], c[5], c[3]);
        }
        if (0.02..0.2).contains(&q) {
            let k = (q - 0.02) / 0.18;
            let r = 4.0 + 16.0 * ease::out_cubic(k);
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
                    p.dot(tip[0] + js::cos(a) * (r - o), tip[1] + js::sin(a) * (r - o) * 0.8, col, 1.15 - k);
                    o += 0.5;
                }
                a += 0.6 / r;
            }
            p.glow(tip[0], tip[1], r + 6.0, c[4], 0.25 * (1.0 - k));
        }
        if (0.04..0.16).contains(&q) {
            let k = (q - 0.04) / 0.12;
            for s in &self.slivers {
                sliver(p, tip[0], tip[1], s.a, s.r + s.v * (q - 0.04), s.arc * (1.0 - 0.4 * k), if k < 0.4 { c[6] } else { c[5] }, 1.0 - k);
            }
        }
        if (0.0..0.15).contains(&q) {
            p.glow(tip[0], tip[1], 26.0, c[5], 0.7 * js::exp(-q / 0.04));
        }
        self.ps.draw(p, None);
        self.lights.draw(p);
    }
}
