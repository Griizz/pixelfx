// The gathering motes, star particles and burst flare follow Sprite Fusion's open-source energy bolt
// (https://www.spritefusion.com/pixel-art-vfx/energy), MIT License, Copyright (c) 2026 Hugo Duprez.
use pixelfx::core::bounds::{self, halo_reach, reach, sweep, trace, Fly};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Magic missile",
        desc: "Motes gather into an arcane orb at a hand `height` px above the floor (the origin); it weaves to its target trailing a twisting ribbon and bursts into a star of light.",
        tags: &["projectile", "magic", "arcane", "missile", "spell", "directional", "one-shot"],
        canvas: reach!(extent),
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
            "orb_glow": 1,
            "ribbon_glow": 1,
            "burst_glow": 1,
            "seed": 6
        }"##,
        steps: &[("fly", Step::Num(0.02)), ("turns", Step::Num(0.5)), ("trail", Step::Num(0.02)), ("ribbon", Step::Num(0.2)), ("orb", Step::Num(0.5))],
        controls: &[
            Control { key: "height", label: "Hand height", group: "Orb", help: "How high above the floor the orb forms and flies.", kind: ControlKind::Num { min: 14.0, max: 60.0, step: 1.0 } },
            Control { key: "orb", label: "Orb size", group: "Orb", help: "Radius the orb grows to.", kind: ControlKind::Num { min: 1.5, max: 6.0, step: 0.5 } },
            Control::glow("orb_glow", "Orb"),
            Control { key: "reach", label: "Distance", group: "Flight", help: "How far the orb flies before it bursts.", kind: ControlKind::Num { min: 40.0, max: 150.0, step: 1.0 } },
            Control { key: "fly", label: "Flight time", group: "Flight", help: "Seconds the orb takes to reach its target.", kind: ControlKind::Num { min: 0.3, max: 1.1, step: 0.02 } },
            Control { key: "weave", label: "Weave", group: "Flight", help: "How far the orb swings up and down on its way.", kind: ControlKind::Num { min: 0.0, max: 14.0, step: 1.0 } },
            Control { key: "turns", label: "Weave turns", group: "Flight", help: "How many times it weaves on the way.", kind: ControlKind::Num { min: 0.5, max: 4.0, step: 0.5 } },
            Control { key: "trail", label: "Ribbon length", group: "Ribbon", help: "Seconds the twisting ribbon trails behind the orb.", kind: ControlKind::Num { min: 0.1, max: 0.6, step: 0.02 } },
            Control { key: "ribbon", label: "Ribbon width", group: "Ribbon", help: "Width of the ribbon where it twists open.", kind: ControlKind::Num { min: 1.0, max: 6.0, step: 0.2 } },
            Control::glow("ribbon_glow", "Ribbon"),
            Control { key: "burst_motes", label: "Burst motes", group: "Burst", help: "Motes and stars thrown out when it bursts.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "burst_sparks", label: "Burst sparks", group: "Burst", help: "Quick white sparks in the burst.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control { key: "burst_stars", label: "Lingering stars", group: "Burst", help: "Stars that hang in the air after the burst.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control::glow("burst_glow", "Burst"),
            Control { key: "palette", label: "Magic colours", group: "Colour", help: "Ramp of the magic, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const CHARGE: f64 = 0.2;
// what reaches: the orb on its path (its size at most what it overshoots to, a ring of light, its glows), the ribbon
// it trails, the motes that spiral in at the hand and the motes and stars it sheds on the way, then the burst at the
// end of the path (lights, motes, stars, sparks, lingering stars, flare, ring, sparkle)
const SWING: f64 = 6.0;
const GATHER: [f64; 2] = [12.0, 26.0];
const GATHER_TIME: f64 = 0.14;
const GATHER_SIZE: f64 = 0.8;
const SHED_V: f64 = 50.0;
const SHED_LIFE: [f64; 2] = [0.2, 0.4];
const SHED_SIZE: f64 = 0.7;
const STAR_JIT: f64 = 3.0;
const STAR_V: f64 = 10.0;
const STAR_LIFE: [f64; 2] = [0.25, 0.5];
const STAR_SIZE: [f64; 2] = [0.6, 1.6];
// the most pixels that sit within one block of the halo's cells: the orb, the ribbon, a mote, the burst
const ORB_PX: f64 = 200.0;
const RIBBON_PX: f64 = 80.0;
const MOTE_PX: f64 = 4.0;
const BURST_PX: f64 = 100.0;
const BURST_MOTE_V: [f64; 2] = [60.0, 150.0];
const BURST_MOTE_EDGE: f64 = 0.65;
const BURST_MOTE_LIFE: [f64; 2] = [0.25, 0.45];
const BURST_MOTE_SIZE: [f64; 2] = [0.8, 1.8];
const BURST_SPARK_V: [f64; 2] = [110.0, 240.0];
const BURST_SPARK_EDGE: f64 = 0.5;
const BURST_SPARK_LIFE: [f64; 2] = [0.12, 0.3];
const BURST_SPARK_LIFT: f64 = 30.0;
const LINGER_D: [f64; 2] = [4.0, 22.0];
const LINGER_FLAT: f64 = 0.8;
const LINGER_VY: [f64; 2] = [2.0, 8.0];
const LINGER_LIFE: [f64; 2] = [0.5, 1.1];
const LINGER_SIZE: [f64; 2] = [0.8, 2.6];
const RIBBON_MIN: f64 = 0.4;
const ORB_RIM: f64 = 1.4;
const ORB_RING: f64 = 3.0;
const BURST_FLARE: [f64; 2] = [26.0, 2.0];
const BURST_RING: [f64; 3] = [4.0, 20.0, 2.5];
const BURST_DISC: f64 = 6.0;
const SPARKLE: [f64; 2] = [7.0, 0.6];

// the path: out of the hand, weaving up and down twice, homing in on the target at the same height
fn path(h: f64, x1: f64, weave: f64, turns: f64, u: f64) -> [f64; 2] {
    [x1 * ease::in_out_sine(u) + js::sin(u * PI) * SWING, -h + js::sin(u * TAU * turns) * weave * js::sin(u * PI)]
}

// the velocities of what the burst throws at up to `hi`, slowed by `edge` of it on the way down (`sin a > 0`)
fn thrown(hi: f64, edge: f64) -> ([f64; 2], [f64; 2]) {
    let (mut vx, mut vy) = ([0.0_f64; 2], [0.0_f64; 2]);
    for i in 0..256 {
        let a = TAU * i as f64 / 256.0;
        let v = hi * (1.0 - edge * js::max(0.0, js::sin(a)));
        let (x, y) = (js::cos(a) * v, js::sin(a) * v);
        vx = [vx[0].min(x), vx[1].max(x)];
        vy = [vy[0].min(y), vy[1].max(y)];
    }
    (vx, vy)
}

fn extent(o: &Opts) -> Extent {
    let n = |k: &str| o.num(k);
    let (h, x1, orb, ribbon) = (n("height"), n("reach"), n("orb"), n("ribbon"));
    let (px, py) = trace(1.0, |u| path(h, x1, n("weave"), n("turns"), u));
    // `out_back` overshoots; the orb is that big at most
    let grown = (0..=64).map(|i| ease::out_back(i as f64 / 64.0)).fold(0.0, js::max);
    let r = 1.0 + orb * grown;
    let (og, rg, bg) = (n("orb_glow"), n("ribbon_glow"), n("burst_glow"));
    let orb = sweep(reach(0.0, 0.0, r + ORB_RING + 0.5).union(reach(0.0, 0.0, r + ORB_RIM)), px, py);
    let ribbon = sweep(reach(0.0, 0.0, ribbon + RIBBON_MIN + 0.5), px, py);
    // motes spiral in from within `GATHER` of the hand, never further from it than where they began
    let gather = bounds::mote(&Fly::at(0.0, -h, 0.0), GATHER_SIZE).grow(GATHER[1]);
    let shed = bounds::mote(&Fly::over(px, py, [-SHED_V, SHED_V], [-SHED_V, SHED_V], SHED_LIFE[1]), SHED_SIZE);
    let stars = Fly::over([px[0] - STAR_JIT, px[1] + STAR_JIT], [py[0] - STAR_JIT, py[1] + STAR_JIT], [-STAR_V, STAR_V], [-STAR_V, STAR_V], STAR_LIFE[1]);
    let stars = bounds::twinkle(&stars, STAR_SIZE[1]);
    let mut e = orb.union(ribbon).union(gather).union(shed).union(stars);
    e = e.union(halo_reach(orb, ORB_PX, og)).union(halo_reach(ribbon, RIBBON_PX, rg));
    e = e.union(halo_reach(gather, MOTE_PX, og)).union(halo_reach(shed, MOTE_PX, og)).union(halo_reach(stars, MOTE_PX, og));
    let y = -h;
    let mut burst = reach(x1, y, BURST_FLARE[0] + BURST_FLARE[1]);
    if n("burst_motes") > 0.0 {
        let (vx, vy) = thrown(BURST_MOTE_V[1], BURST_MOTE_EDGE);
        let f = Fly::over([x1; 2], [y; 2], vx, vy, BURST_MOTE_LIFE[1]);
        burst = burst.union(bounds::mote(&f, BURST_MOTE_SIZE[1])).union(bounds::twinkle(&f, BURST_MOTE_SIZE[1]));
    }
    if n("burst_sparks") > 0.0 {
        let (vx, vy) = thrown(BURST_SPARK_V[1], BURST_SPARK_EDGE);
        let f = Fly::over([x1; 2], [y; 2], vx, [vy[0] - BURST_SPARK_LIFT, vy[1] - BURST_SPARK_LIFT], BURST_SPARK_LIFE[1]);
        burst = burst.union(bounds::spark(&f, 0.0));
    }
    if n("burst_stars") > 0.0 {
        let d = LINGER_D[1];
        let f = Fly::over([x1 - d, x1 + d], [y - d * LINGER_FLAT, y + d * LINGER_FLAT], [0.0; 2], [-LINGER_VY[1], -LINGER_VY[0]], LINGER_LIFE[1]);
        burst = burst.union(bounds::twinkle(&f, LINGER_SIZE[1]));
    }
    burst = burst.union(reach(x1, y, BURST_RING[0] + BURST_RING[1] + BURST_RING[2] / 2.0 + 1.0));
    burst = burst.union(reach(x1, y, BURST_DISC + 1.0));
    burst = burst.union(reach(x1, y, SPARKLE[0] + 1.0));
    e.union(burst).union(halo_reach(burst, BURST_PX, bg))
}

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
    orb_glow: f64,
    ribbon_glow: f64,
    burst_glow: f64,
    n_motes: usize,
    n_sparks: usize,
    n_stars: usize,
    r: Rng,
    // the motes and stars of the orb and of the burst, each lit at its own group's strength
    ps: Particles,
    ps_burst: Particles,
    t: f64,
    burst: bool,
    trail: Vec<TrailPt>,
}

impl MagicMissile {
    // the path: out of the hand, weaving up and down twice, homing in on the target at the same height
    fn pos(&self, u: f64) -> [f64; 2] {
        path(self.h, self.x1, self.weave, self.turns, u)
    }
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let h = o.num("height");
    let x1 = o.num("reach");
    let (fly, weave, turns, trail_len, ribbon, orb) = (o.num("fly"), o.num("weave"), o.num("turns"), o.num("trail"), o.num("ribbon"), o.num("orb"));
    let (n_motes, n_sparks, n_stars) = (o.num("burst_motes") as usize, o.num("burst_sparks") as usize, o.num("burst_stars") as usize);
    let r = Rng::new(o.num("seed"));
    let particles = |glow: f64| {
        let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![WHITE, c[6], c[5], c[4]]), ..Default::default() });
        for kind in [P::MOTE, P::STAR, P::SPARK] {
            ps.glow[kind as usize] = glow;
        }
        ps
    };
    let (ps, ps_burst) = (particles(o.num("orb_glow")), particles(o.num("burst_glow")));
    Box::new(MagicMissile { c, h, x1, fly, weave, turns, trail_len, ribbon, orb, n_motes, n_sparks, n_stars, orb_glow: o.num("orb_glow"), ribbon_glow: o.num("ribbon_glow"), burst_glow: o.num("burst_glow"), r, ps, ps_burst, t: 0.0, burst: false, trail: Vec::new() })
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
                let d = r.range(GATHER[0], GATHER[1]);
                let sp = d / GATHER_TIME;
                let col = r.pick(&[c[5], c[6], WHITE]);
                self.ps.spawn(P::MOTE, js::cos(a) * d, -h + js::sin(a) * d, -js::cos(a) * sp - js::sin(a) * sp * 0.5, -js::sin(a) * sp + js::cos(a) * sp * 0.5, GATHER_TIME, col, GATHER_SIZE, 0.0, 0);
            }
        } else if t < CHARGE + self.fly {
            let u = (t - CHARGE) / self.fly;
            let [x, y] = self.pos(u);
            self.trail.push(TrailPt { x, y, t });
            if r.chance(0.6) {
                let vx = r.range(-SHED_V, SHED_V);
                let vy = r.range(-SHED_V, SHED_V);
                let life = r.range(SHED_LIFE[0], SHED_LIFE[1]);
                let col = r.pick(&[c[4], c[5], c[6]]);
                self.ps.spawn(P::MOTE, x, y, vx, vy, life, col, SHED_SIZE, 0.0, 0);
            }
            if r.chance(0.25) {
                let px = x + r.range(-STAR_JIT, STAR_JIT);
                let py = y + r.range(-STAR_JIT, STAR_JIT);
                let vx = r.range(-STAR_V, STAR_V);
                let vy = r.range(-STAR_V, STAR_V);
                let life = r.range(STAR_LIFE[0], STAR_LIFE[1]);
                let size = r.range(STAR_SIZE[0], STAR_SIZE[1]);
                self.ps.spawn(P::STAR, px, py, vx, vy, life, c[6], size, 0.0, 0);
            }
        } else if !self.burst {
            self.burst = true;
            let y = -h;
            for i in 0..self.n_motes {
                let a = r.range(0.0, TAU);
                let sp = r.range(BURST_MOTE_V[0], BURST_MOTE_V[1]) * (1.0 - BURST_MOTE_EDGE * js::max(0.0, js::sin(a)));
                let life = r.range(BURST_MOTE_LIFE[0], BURST_MOTE_LIFE[1]);
                let col = r.pick(&[c[5], c[6], WHITE]);
                let size = r.range(BURST_MOTE_SIZE[0], BURST_MOTE_SIZE[1]);
                self.ps_burst.spawn(if i % 3 != 0 { P::MOTE } else { P::STAR }, x1, y, js::cos(a) * sp, js::sin(a) * sp, life, col, size, 0.0, 0);
            }
            for _ in 0..self.n_sparks {
                let a = r.range(0.0, TAU);
                let sp = r.range(BURST_SPARK_V[0], BURST_SPARK_V[1]) * (1.0 - BURST_SPARK_EDGE * js::max(0.0, js::sin(a)));
                let life = r.range(BURST_SPARK_LIFE[0], BURST_SPARK_LIFE[1]);
                self.ps_burst.spawn(P::SPARK, x1, y, js::cos(a) * sp, js::sin(a) * sp - BURST_SPARK_LIFT, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..self.n_stars {
                let a = r.range(0.0, TAU);
                let d = r.range(LINGER_D[0], LINGER_D[1]);
                let vy = -r.range(LINGER_VY[0], LINGER_VY[1]);
                let life = r.range(LINGER_LIFE[0], LINGER_LIFE[1]);
                let col = r.pick(&[c[6], WHITE, c[5]]);
                let size = r.range(LINGER_SIZE[0], LINGER_SIZE[1]);
                let delay = r.range(0.05, 0.45);
                self.ps_burst.spawn(P::STAR, x1 + js::cos(a) * d, y + js::sin(a) * d * LINGER_FLAT, 0.0, vy, life, col, size, delay, 0);
            }
        }
        self.ps.update(dt);
        self.ps_burst.update(dt);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, h, x1, t, tl) = (&self.c, self.h, self.x1, self.t, self.trail_len);
        // the ribbon: a strip that twists as it trails the orb, its bright face and its dark back taking turns,
        // fading from the tail
        let now = t;
        let keep: Vec<TrailPt> = self.trail.iter().filter(|q| now - q.t < tl).copied().collect();
        p.glowing(self.ribbon_glow, |p| for i in 1..keep.len() {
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
                let w = self.ribbon * k * tw.abs() + RIBBON_MIN;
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
        });
        p.glowing(1.0, |p| {
            self.ps.draw(p, None);
            self.ps_burst.draw(p, None);
        });
        // the orb: gathering at the hand, then flying, its heart white, a ring of light turning round it
        if t < CHARGE + self.fly {
            let k = if t < CHARGE { t / CHARGE } else { 1.0 };
            let [x, y] = if t < CHARGE { [0.0, -h] } else { self.pos((t - CHARGE) / self.fly) };
            let r = 1.0 + self.orb * ease::out_back(k);
            p.glowing(self.orb_glow * k, |p| {
                p.circle(x, y, r + ORB_RIM, c[3], 1.0);
                p.circle(x, y, r + 0.4, c[5], 1.0);
                p.circle(x - 0.4, y - 0.4, r * 0.55, WHITE, 1.0);
                for i in 0..3 {
                    let a = t * 14.0 + (i as f64 * TAU) / 3.0;
                    p.px(x + js::cos(a) * (r + ORB_RING), y + js::sin(a) * (r + ORB_RING) * 0.6, if i != 0 { c[6] } else { WHITE });
                }
            });
        }
        // the burst: a star flare and a ring that open out and fade
        let q = t - CHARGE - self.fly;
        if (0.0..0.5).contains(&q) {
            let e = q / 0.5;
            p.glowing(self.burst_glow * (1.0 - e), |p| {
                if e < 0.5 {
                    flare(p, x1, -h, (BURST_FLARE[0]) * js::pow(1.0 - e * 2.0, 1.2) + BURST_FLARE[1], 1.0 - e * 2.0, c);
                }
                if e < 0.12 {
                    p.circle(x1, -h, BURST_DISC * (1.0 - e / 0.12) + 1.0, WHITE, 1.0);
                }
                p.ring(x1, -h, BURST_RING[0] + BURST_RING[1] * ease::out_cubic(e), js::max(1.0, BURST_RING[2] * (1.0 - e)), if e < 0.3 { c[6] } else { c[5] }, js::min(1.0, (1.0 - e) * 1.5));
                if e < 0.4 {
                    sparkle(p, x1, -h, SPARKLE[0] * (1.0 - e / 0.4), c[6], c[4], 0.0);
                }
            });
        }
    }
}

