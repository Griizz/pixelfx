// The gathering motes, star particles and burst flare follow Sprite Fusion's open-source energy bolt
// (https://www.spritefusion.com/pixel-art-vfx/energy), MIT License, Copyright (c) 2026 Hugo Duprez.
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Magic missile",
        desc: "Motes gather into an arcane orb at a hand `height` px above the floor (the origin); it weaves to its target trailing a twisting ribbon and bursts into a star of light.",
        tags: &["projectile", "magic", "arcane", "missile", "spell", "directional", "one-shot"],
        size: [208.0, 112.0],
        origin: [24.0, 104.0],
        duration: 1.9,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#140a26", "#2b1252", "#481c88", "#6b2cc0", "#9a48ec", "#c684ff", "#ecc8ff", "#ffffff"],
            "height": 26,
            "reach": 112,
            "fly": 0.62,
            "weave": 9,
            "turns": 1.5,
            "trail": 0.32,
            "ribbon": 3.2,
            "orb": 3,
            "burst_motes": 26,
            "burst_sparks": 18,
            "burst_stars": 14,
            "seed": 6
        }"##,
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        steps: &[("fly", Step::Num(0.02)), ("turns", Step::Num(0.5)), ("trail", Step::Num(0.02)), ("ribbon", Step::Num(0.2)), ("orb", Step::Num(0.5))],
        controls: &[
            Control { key: "height", label: "Hand height", group: "Orb", help: "How high above the floor the orb forms and flies.", kind: ControlKind::Num { min: 14.0, max: 60.0, step: 1.0 } },
            Control { key: "orb", label: "Orb size", group: "Orb", help: "Radius the orb grows to.", kind: ControlKind::Num { min: 1.5, max: 6.0, step: 0.5 } },
            Control { key: "reach", label: "Distance", group: "Flight", help: "How far the orb flies before it bursts.", kind: ControlKind::Num { min: 40.0, max: 150.0, step: 1.0 } },
            Control { key: "fly", label: "Flight time", group: "Flight", help: "Seconds the orb takes to reach its target.", kind: ControlKind::Num { min: 0.3, max: 1.1, step: 0.02 } },
            Control { key: "weave", label: "Weave", group: "Flight", help: "How far the orb swings up and down on its way.", kind: ControlKind::Num { min: 0.0, max: 14.0, step: 1.0 } },
            Control { key: "turns", label: "Weave turns", group: "Flight", help: "How many times it weaves on the way.", kind: ControlKind::Num { min: 0.5, max: 4.0, step: 0.5 } },
            Control { key: "trail", label: "Ribbon length", group: "Ribbon", help: "Seconds the twisting ribbon trails behind the orb.", kind: ControlKind::Num { min: 0.1, max: 0.6, step: 0.02 } },
            Control { key: "ribbon", label: "Ribbon width", group: "Ribbon", help: "Width of the ribbon where it twists open.", kind: ControlKind::Num { min: 1.0, max: 6.0, step: 0.2 } },
            Control { key: "burst_motes", label: "Burst motes", group: "Burst", help: "Motes and stars thrown out when it bursts.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "burst_sparks", label: "Burst sparks", group: "Burst", help: "Quick white sparks in the burst.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control { key: "burst_stars", label: "Lingering stars", group: "Burst", help: "Stars that hang in the air after the burst.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "palette", label: "Magic colours", group: "Colour", help: "Ramp of the magic, dark to bright.", kind: ControlKind::Palette },
        ],
        layers_fn: Some(layers),
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const CHARGE: f64 = 0.2;

#[derive(Clone, Copy)]
struct TrailPt {
    x: f64,
    y: f64,
    t: f64,
}

struct MagicMissile {
    c: Vec<u32>,
    h: f64,
    x1: f64,
    fly: f64,
    weave: f64,
    turns: f64,
    trail_len: f64,
    ribbon: f64,
    orb: f64,
    n_motes: usize,
    n_sparks: usize,
    n_stars: usize,
    r: Rng,
    ps: Particles,
    lights: Lights,
    t: f64,
    burst: bool,
    trail: Vec<TrailPt>,
}

impl MagicMissile {
    // the path: out of the hand, weaving up and down twice, homing in on the target at the same height
    fn pos(&self, u: f64) -> [f64; 2] {
        [self.x1 * ease::in_out_sine(u) + js::sin(u * PI) * 6.0, -self.h + js::sin(u * TAU * self.turns) * self.weave * js::sin(u * PI)]
    }
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let h = o.num("height");
    let x1 = o.num("reach");
    let (fly, weave, turns, trail_len, ribbon, orb) = (o.num("fly"), o.num("weave"), o.num("turns"), o.num("trail"), o.num("ribbon"), o.num("orb"));
    let (n_motes, n_sparks, n_stars) = (o.num("burst_motes") as usize, o.num("burst_sparks") as usize, o.num("burst_stars") as usize);
    let r = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![WHITE, c[6], c[5], c[4]]), ..Default::default() });
    Box::new(MagicMissile { c, h, x1, fly, weave, turns, trail_len, ribbon, orb, n_motes, n_sparks, n_stars, r, ps, lights: Lights::new(), t: 0.0, burst: false, trail: Vec::new() })
}

impl Sim for MagicMissile {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (h, x1) = (self.h, self.x1);
        let c = &self.c;
        let r = &self.r;
        if t < CHARGE {
            // motes spiral in to the hand
            if r.chance(0.8) {
                let a = r.range(0.0, TAU);
                let d = r.range(12.0, 26.0);
                let sp = d / 0.14;
                let col = r.pick(&[c[5], c[6], WHITE]);
                self.ps.spawn(P::MOTE, js::cos(a) * d, -h + js::sin(a) * d, -js::cos(a) * sp - js::sin(a) * sp * 0.5, -js::sin(a) * sp + js::cos(a) * sp * 0.5, 0.14, col, 0.8, 0.0, 0);
            }
        } else if t < CHARGE + self.fly {
            let u = (t - CHARGE) / self.fly;
            let [x, y] = self.pos(u);
            self.trail.push(TrailPt { x, y, t });
            if r.chance(0.6) {
                let vx = r.range(-50.0, 50.0);
                let vy = r.range(-50.0, 50.0);
                let life = r.range(0.2, 0.4);
                let col = r.pick(&[c[4], c[5], c[6]]);
                self.ps.spawn(P::MOTE, x, y, vx, vy, life, col, 0.7, 0.0, 0);
            }
            if r.chance(0.25) {
                let px = x + r.range(-3.0, 3.0);
                let py = y + r.range(-3.0, 3.0);
                let vx = r.range(-10.0, 10.0);
                let vy = r.range(-10.0, 10.0);
                let life = r.range(0.25, 0.5);
                let size = r.range(0.6, 1.6);
                self.ps.spawn(P::STAR, px, py, vx, vy, life, c[6], size, 0.0, 0);
            }
        } else if !self.burst {
            self.burst = true;
            let y = -h;
            self.lights.add(x1, y, 52.0, c[4], 0.95, 0.55);
            self.lights.add(x1, y, 22.0, WHITE, 0.8, 0.12);
            for i in 0..self.n_motes {
                let a = r.range(0.0, TAU);
                let sp = r.range(60.0, 150.0) * (1.0 - 0.65 * js::max(0.0, js::sin(a)));
                let life = r.range(0.25, 0.45);
                let col = r.pick(&[c[5], c[6], WHITE]);
                let size = r.range(0.8, 1.8);
                self.ps.spawn(if i % 3 != 0 { P::MOTE } else { P::STAR }, x1, y, js::cos(a) * sp, js::sin(a) * sp, life, col, size, 0.0, 0);
            }
            for _ in 0..self.n_sparks {
                let a = r.range(0.0, TAU);
                let sp = r.range(110.0, 240.0) * (1.0 - 0.5 * js::max(0.0, js::sin(a)));
                let life = r.range(0.12, 0.3);
                self.ps.spawn(P::SPARK, x1, y, js::cos(a) * sp, js::sin(a) * sp - 30.0, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..self.n_stars {
                let a = r.range(0.0, TAU);
                let d = r.range(4.0, 22.0);
                let vy = -r.range(2.0, 8.0);
                let life = r.range(0.5, 1.1);
                let col = r.pick(&[c[6], WHITE, c[5]]);
                let size = r.range(0.8, 2.6);
                let delay = r.range(0.05, 0.45);
                self.ps.spawn(P::STAR, x1 + js::cos(a) * d, y + js::sin(a) * d * 0.8, 0.0, vy, life, col, size, delay, 0);
            }
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, h, x1, t, tl) = (&self.c, self.h, self.x1, self.t, self.trail_len);
        // the ribbon: a strip that twists as it trails the orb, its bright face and its dark back taking turns,
        // fading from the tail
        let now = t;
        let keep: Vec<TrailPt> = self.trail.iter().filter(|q| now - q.t < tl).copied().collect();
        for i in 1..keep.len() {
            let a = keep[i - 1];
            let b = keep[i];
            let dx = b.x - a.x;
            let dy = b.y - a.y;
            let hl = js::hypot(dx, dy);
            let l = if hl == 0.0 || hl.is_nan() { 1.0 } else { hl };
            let nx = -dy / l;
            let ny = dx / l;
            let mut f = 0.0;
            while f < 1.0 {
                let tt = a.t + (b.t - a.t) * f;
                let k = 1.0 - (now - tt) / tl;
                let tw = js::sin(tt * 26.0);
                let w = self.ribbon * k * tw.abs() + 0.4;
                let face = tw > 0.0;
                let x = a.x + dx * f;
                let y = a.y + dy * f;
                let mut s = -w;
                while s <= w {
                    let edge = s.abs() > w - 0.8;
                    let col = if face {
                        if edge {
                            c[6]
                        } else if k > 0.6 {
                            c[5]
                        } else {
                            c[4]
                        }
                    } else if edge {
                        c[4]
                    } else {
                        c[2]
                    };
                    p.dot(x + nx * s, y + ny * s, col, if k > 0.35 { 1.0 } else { k / 0.35 });
                    s += 0.5;
                }
                f += 0.5 / l;
            }
            if i % 3 == 0 {
                p.glow(b.x, b.y, 6.0, c[4], 0.25 * (1.0 - (now - b.t) / tl));
            }
        }
        self.ps.draw(p, None);
        // the orb: gathering at the hand, then flying, its heart white, a ring of light turning round it
        if t < CHARGE + self.fly {
            let k = if t < CHARGE { t / CHARGE } else { 1.0 };
            let [x, y] = if t < CHARGE { [0.0, -h] } else { self.pos((t - CHARGE) / self.fly) };
            let r = 1.0 + self.orb * ease::out_back(k);
            p.circle(x, y, r + 1.4, c[3], 1.0);
            p.circle(x, y, r + 0.4, c[5], 1.0);
            p.circle(x - 0.4, y - 0.4, r * 0.55, WHITE, 1.0);
            for i in 0..3 {
                let a = t * 14.0 + (i as f64 * TAU) / 3.0;
                p.px(x + js::cos(a) * (r + 3.0), y + js::sin(a) * (r + 3.0) * 0.6, if i != 0 { c[6] } else { WHITE });
            }
            p.glow(x, y, 20.0, c[4], 0.65 * k);
            p.glow(x, y, 7.0, c[6], 0.5 * k);
        }
        // the burst: a star flare and a ring that open out and fade
        let q = t - CHARGE - self.fly;
        if (0.0..0.5).contains(&q) {
            let e = q / 0.5;
            if e < 0.5 {
                flare(p, x1, -h, 26.0 * js::pow(1.0 - e * 2.0, 1.2) + 2.0, 1.0 - e * 2.0, c);
            }
            if e < 0.12 {
                p.circle(x1, -h, 6.0 * (1.0 - e / 0.12) + 1.0, WHITE, 1.0);
            }
            p.ring(x1, -h, 4.0 + 20.0 * ease::out_cubic(e), js::max(1.0, 2.5 * (1.0 - e)), if e < 0.3 { c[6] } else { c[5] }, js::min(1.0, (1.0 - e) * 1.5));
            if e < 0.4 {
                sparkle(p, x1, -h, 7.0 * (1.0 - e / 0.4), c[6], c[4], 0.6 * (1.0 - e / 0.4));
            }
        }
        self.lights.draw(p);
    }
}

// the burst sparks are the only thing on Front
fn layers(o: &Opts) -> &'static [Layer] {
    if o.num("burst_sparks") >= 1.0 {
        &[Layer::Base, Layer::Front, Layer::Light]
    } else {
        &[Layer::Base, Layer::Light]
    }
}
