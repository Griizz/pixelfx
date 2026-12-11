//! The arc's halo-body-core inking, its flicker and the light that strobes as it dies follow Sprite Fusion's
//! open-source lightning (https://www.spritefusion.com/pixel-art-vfx/lightning), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{crackle, crackle_margin, stroke, stroke_margin, zigzag, zigzag_dev, zigzag_reach, Bolt, StrokeOpts};
use pixelfx::core::bounds::{glow_reach, reach, smoke, Fly};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Zap hit",
        desc: "A contact zap: an arc snaps in from the left, the hit point overloads into a knot of tiny crackling zigzags, a fern of burn marks glows outward, sparks jink away, ozone puffs.",
        tags: &["lightning", "electric", "hit", "impact", "combat", "directional", "one-shot"],
        geometry,
        duration: 0.9,
        loop_: false,
        fps: 30.0,
        bg: "dark",
        // palette: VOLT
        options: r##"{ "palette": ["#120a33", "#2a1b78", "#4630c0", "#5a62f0", "#58a6ff", "#9ed8ff", "#e4f6ff", "#ffffff"], "arc_len": 66, "knot": 8, "crackles": 11, "glow": 0.55, "branches": 6, "burn": 1, "sparks": 16, "spark_speed": 1, "smoke": 3, "seed": 3 }"##,
        controls: &[
            Control { key: "arc_len", label: "Arc length", group: "Arc", help: "How far the arc reaches in from the left.", kind: ControlKind::Num { min: 30.0, max: 72.0, step: 1.0 } },
            Control { key: "knot", label: "Overload size", group: "Hit point", help: "Radius of the knot of crackles at the hit point.", kind: ControlKind::Num { min: 4.0, max: 14.0, step: 0.5 } },
            Control { key: "crackles", label: "Overload crackles", group: "Hit point", help: "Tiny zigzags in the knot at the hit point.", kind: ControlKind::Count { min: 2, max: 20 } },
            Control { key: "glow", label: "Hit glow", group: "Hit point", help: "Strength of the glow at the hit point.", kind: ControlKind::Num { min: 0.0, max: 1.2, step: 0.05 } },
            Control { key: "branches", label: "Burn branches", group: "Burn marks", help: "Branches of the burn fern.", kind: ControlKind::Count { min: 2, max: 12 } },
            Control { key: "burn", label: "Burn reach", group: "Burn marks", help: "How far the burn marks creep out.", kind: ControlKind::Num { min: 0.5, max: 1.6, step: 0.05 } },
            Control { key: "sparks", label: "Sparks", group: "Sparks", help: "Jinking sparks thrown off.", kind: ControlKind::Count { min: 0, max: 32 } },
            Control { key: "spark_speed", label: "Spark speed", group: "Sparks", help: "How fast the sparks fly.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "smoke", label: "Ozone puffs", group: "Smoke", help: "Puffs of ozone after the hit.", kind: ControlKind::Count { min: 0, max: 8 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const SNAP: f64 = 0.05;
// the arc: how high it starts off the hit point, how it strays and forks; its head's glow (radius, strength)
const ARC_Y: [f64; 2] = [-14.0, 6.0];
const ARC_JAG: f64 = 0.22;
const ARC_FORKS: f64 = 0.35;
const HEAD_GLOW: [f64; 2] = [14.0, 0.6];
// the knot: where its crackles start and end (shares of the knot radius), how they stray, the glows at the hit
// point (radius, strength; the white one at the snap)
const KNOT_IN: f64 = 0.5;
const KNOT_OUT: f64 = 0.55;
const KNOT_JAG: f64 = 0.5;
const HIT_GLOW: f64 = 20.0;
const SNAP_GLOW: [f64; 2] = [9.0, 0.4];
const STROBE: [f64; 2] = [40.0, 0.45];
const LIGHTS: [[f64; 2]; 2] = [[60.0, 0.7], [14.0, 0.5]];
// the burn fern: how far its branches go, how far a step goes, the glow on a step (radius, strength)
const FERN_LEN: [f64; 2] = [18.0, 32.0];
const FERN_STEP: f64 = 1.4;
const FERN_GLOW: [f64; 2] = [5.0, 0.35];
// the sparks: speed (times the option), lift, life, drag, gravity; the smoke's start, rise, life, delay, size
const SPARK_V: [f64; 2] = [130.0, 250.0];
const SPARK_LIFT: f64 = 40.0;
const SPARK_LIFE: [f64; 2] = [0.2, 0.36];
const SPARK_DRAG: f64 = 3.0;
const SPARK_G: f64 = 140.0;
const SMOKE_X: [f64; 2] = [-3.0, 5.0];
const SMOKE_Y: [f64; 2] = [-4.0, 2.0];
const SMOKE_VX: [f64; 2] = [-5.0, 8.0];
const SMOKE_VY: [f64; 2] = [8.0, 16.0];
const SMOKE_LIFE: [f64; 2] = [0.55, 0.75];
const SMOKE_DELAY: [f64; 2] = [0.08, 0.16];
const SMOKE_SIZE: [f64; 2] = [2.5, 3.8];

// the arc in from the left, the knot at the hit point with its glows and lights, the fern (every step is within the
// branch's length of the hit point), the sparks (their kinks keep their speed, drag slows them) and the smoke
fn geometry(o: &Opts) -> Geometry {
    let (arc_len, knot, burn, speed, glow) = (o.num("arc_len"), o.num("knot"), o.num("burn"), o.num("spark_speed"), o.num("glow"));
    let mut e = Extent::ZERO;
    for y in ARC_Y {
        e = e.union(zigzag_reach(-arc_len, y, 0.0, 0.0, ARC_JAG, true, 0.0).grow(stroke_margin(0.95, 0.5, 2.5).max(HEAD_GLOW[0])));
    }
    e = e.union(reach(0.0, 0.0, knot + zigzag_dev((KNOT_IN + 1.0) * knot, KNOT_JAG) + crackle_margin(0.25)));
    e = e.union(glow_reach(0.0, 0.0, HIT_GLOW, glow)).union(glow_reach(0.0, 0.0, SNAP_GLOW[0], SNAP_GLOW[1])).union(glow_reach(0.0, 0.0, STROBE[0], STROBE[1]));
    for l in LIGHTS {
        e = e.union(glow_reach(0.0, 0.0, l[0], l[1]));
    }
    e = e.union(reach(0.0, 0.0, FERN_LEN[1] * burn + FERN_STEP + FERN_GLOW[0] + 1.0));
    if o.num("sparks") >= 1.0 {
        let v = (SPARK_V[1] * speed + SPARK_LIFT) * (1.0 - js::exp(-SPARK_DRAG * SPARK_LIFE[1])) / SPARK_DRAG * 1.1;
        e = e.union(reach(0.0, 0.0, v + 0.5 * SPARK_G * SPARK_LIFE[1] * SPARK_LIFE[1] + 6.0));
    }
    if o.num("smoke") >= 1.0 {
        let f = Fly::at(0.0, 0.0, SMOKE_LIFE[1] + SMOKE_DELAY[1]).x(SMOKE_X[0], SMOKE_X[1]).y(SMOKE_Y[0], SMOKE_Y[1]).speed(SMOKE_VX, [-SMOKE_VY[1], -SMOKE_VY[0]]);
        e = e.union(smoke(&f, SMOKE_SIZE[1], false));
    }
    e.slack().geometry()
}

struct Branch {
    pts: Vec<[f64; 3]>,
    w: f64,
}

#[allow(clippy::too_many_arguments)]
fn grow(r: &Rng, out: &mut Vec<Branch>, mut x: f64, mut y: f64, mut a: f64, len: f64, w: f64, mut d: f64, depth: u32) {
    let mut pts = vec![[x, y, d]];
    let mut side = r.sign();
    let mut s = 0.0;
    while s < len {
        a += r.range(-0.3, 0.3);
        x += js::cos(a) * FERN_STEP;
        y += js::sin(a) * FERN_STEP;
        d += FERN_STEP;
        pts.push([x, y, d]);
        if depth < 2 && s > 2.0 && r.chance(0.24) {
            side = -side;
            let a2 = a + side * r.range(0.55, 1.05);
            let l2 = (len - s) * r.range(0.3, 0.55);
            grow(r, out, x, y, a2, l2, w * 0.6, d, depth + 1);
        }
        s += FERN_STEP;
    }
    out.push(Branch { pts, w });
}

// the burn the current leaves on what it hit: a Lichtenberg fern
fn fern(r: &Rng, n: usize, reach: f64) -> Vec<Branch> {
    let mut out = Vec::new();
    for i in 0..n {
        let a = (i as f64 / n as f64) * TAU + r.range(-0.35, 0.35);
        let len = r.range(FERN_LEN[0], FERN_LEN[1]) * reach;
        grow(r, &mut out, 0.0, 0.0, a, len, 1.0, 0.0, 0);
    }
    out
}

struct Kinked {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    life: f64,
    age: f64,
    next: f64,
    trail: Vec<[f64; 2]>,
}

struct ZapHit {
    c: Vec<u32>,
    r: Rng,
    ps: Particles,
    lights: Lights,
    tree: Vec<Branch>,
    y0: f64,
    kinked: Vec<Kinked>,
    t: f64,
    hit: bool,
    seed: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ..Default::default() });
    let lights = Lights::new();
    let tree = fern(&r, o.num("branches") as usize, o.num("burn"));
    let y0 = r.range(ARC_Y[0], ARC_Y[1]);
    let speed = o.num("spark_speed");
    let kinked = (0..o.num("sparks") as usize)
        .map(|_| {
            let a = r.range(-1.2, 1.2) + if r.chance(0.7) { 0.0 } else { PI };
            let sp = r.range(SPARK_V[0], SPARK_V[1]) * speed;
            let life = r.range(SPARK_LIFE[0], SPARK_LIFE[1]);
            let next = r.range(0.02, 0.05);
            Kinked { x: 0.0, y: 0.0, vx: js::cos(a) * sp, vy: js::sin(a) * sp - SPARK_LIFT, life, age: -SNAP, next, trail: Vec::new() }
        })
        .collect();
    Box::new(ZapHit { c, r, ps, lights, tree, y0, kinked, t: 0.0, hit: false, seed: o.num("seed") })
}

impl Sim for ZapHit {
    fn update(&mut self, dt: f64, o: &Opts) {
        self.t += dt;
        let (c, r, t) = (&self.c, &self.r, self.t);
        if !self.hit && t >= SNAP {
            self.hit = true;
            self.lights.add(0.0, 0.0, LIGHTS[0][0], c[4], LIGHTS[0][1], 0.3);
            self.lights.add(0.0, 0.0, LIGHTS[1][0], WHITE, LIGHTS[1][1], 0.07);
            let ash = hex("#6a6680");
            for _ in 0..o.num("smoke") as usize {
                let x = r.range(SMOKE_X[0], SMOKE_X[1]);
                let y = r.range(SMOKE_Y[0], SMOKE_Y[1]);
                let vx = r.range(SMOKE_VX[0], SMOKE_VX[1]);
                let vy = -r.range(SMOKE_VY[0], SMOKE_VY[1]);
                let life = r.range(SMOKE_LIFE[0], SMOKE_LIFE[1]);
                let col = mix(ash, c[4], 0.3);
                let size = r.range(SMOKE_SIZE[0], SMOKE_SIZE[1]);
                let delay = r.range(SMOKE_DELAY[0], SMOKE_DELAY[1]);
                self.ps.spawn(P::SMOKE, x, y, vx, vy, life, col, size, delay, 0);
            }
        }
        for s in &mut self.kinked {
            s.age += dt;
            if s.age < 0.0 || s.age >= s.life {
                continue;
            }
            s.next -= dt;
            if s.next <= 0.0 {
                s.next = r.range(0.025, 0.055);
                let sp = js::hypot(s.vx, s.vy);
                let a = js::atan2(s.vy, s.vx) + r.sign() * r.range(0.6, 1.3);
                s.vx = js::cos(a) * sp;
                s.vy = js::sin(a) * sp;
                s.trail.push([s.x, s.y]);
                if s.trail.len() > 4 {
                    s.trail.remove(0);
                }
            }
            s.vx -= s.vx * SPARK_DRAG * dt;
            s.vy -= s.vy * SPARK_DRAG * dt - SPARK_G * dt;
            s.x += s.vx * dt;
            s.y += s.vy * dt;
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        if t < SNAP {
            return;
        }
        let cool = smooth(0.45, 0.85, t);
        let fade = 1.0 - smooth(0.78, 0.88, t);
        for br in &self.tree {
            for i in 1..br.pts.len() {
                let [x0, y0, _] = br.pts[i - 1];
                let [x, y, d] = br.pts[i];
                let age = t - SNAP - d / 260.0;
                if age < 0.0 {
                    break;
                }
                let k = js::exp(-age / 0.22) - cool * 0.3;
                let col = if k > 0.75 {
                    WHITE
                } else if k > 0.45 {
                    c[6]
                } else if k > 0.25 {
                    c[5]
                } else if k > 0.1 {
                    c[4]
                } else if k > -0.05 {
                    c[2]
                } else {
                    c[1]
                };
                p.line(x0, y0, x, y, col, fade);
                if br.w >= 1.0 && d < 9.0 {
                    p.line(x0 + 1.0, y0, x + 1.0, y, if k > 0.45 { c[5] } else { c[2] }, fade);
                }
                if (i & 3) == 0 && k > 0.0 {
                    p.glow(x, y, FERN_GLOW[0], c[5], FERN_GLOW[1] * k * fade);
                }
            }
        }
        self.ps.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let (c, t, seed) = (&self.c, self.t, self.seed);
        let f = (t * 30.0 + 1e-4).floor();
        let odd = f % 2.0 != 0.0;
        let (arc_len, knot, crackles, hit_glow) = (o.num("arc_len"), o.num("knot"), o.num("crackles"), o.num("glow"));
        // the arc snaps in from the left in two frames, holds and flickers, then lets go
        if t < 0.32 {
            let r = rng!(seed, 2, f);
            let b = zigzag(&r, -arc_len, self.y0, 0.0, 0.0, ARC_JAG, ARC_FORKS, 1.0, 0.0);
            let u = clamp01(t / SNAP);
            let k = if t < SNAP {
                1.0
            } else if t < 0.2 {
                if odd {
                    0.7
                } else {
                    1.0
                }
            } else {
                0.55 * (1.0 - (t - 0.2) / 0.12)
            };
            let opts = StrokeOpts { up_to: Some(u), hero: (SNAP..SNAP + 0.034).contains(&t), ..StrokeOpts::default() };
            let s = if t < SNAP + 0.034 { 0.95 } else { 0.7 };
            if u < 1.0 {
                stroke(p, &Bolt { paths: vec![b.paths[0].clone()] }, k, c, s, &opts);
                let tp = &b.paths[0].pts;
                let [hx, hy] = tp[(u * (tp.len() as f64 - 1.0)).floor() as usize];
                p.circle(hx, hy, 2.0, WHITE, 1.0);
                p.glow(hx, hy, HEAD_GLOW[0], c[5], HEAD_GLOW[1]);
            } else {
                stroke(p, &b, k, c, s, &opts);
            }
        }
        // the hit point overloads
        if (SNAP..0.45).contains(&t) {
            let a = (t - SNAP) / 0.4;
            let r = rng!(seed, 5, f);
            let r0 = knot * (1.0 - a * 0.6);
            let m = js::round(crackles * (1.0 - a * 0.5));
            let mut i = 0.0;
            while i < m {
                let ang = r.range(0.0, TAU);
                let d0 = r.range(0.5, r0 * KNOT_IN);
                let ang2 = ang + r.range(-1.2, 1.2);
                let d1 = r.range(r0 * KNOT_OUT, r0);
                let bolt = zigzag(&r, js::cos(ang) * d0, js::sin(ang) * d0, js::cos(ang2) * d1, js::sin(ang2) * d1, KNOT_JAG, 0.0, 1.0, 0.0);
                crackle(p, &bolt, 0.75 * (1.0 - a) + 0.25, c, 0.25, 1.0);
                i += 1.0;
            }
            p.circle(0.0, 0.0, 3.0 * (1.0 - a) + 1.0, c[5], 1.0);
            p.circle(0.0, 0.0, 2.0 * (1.0 - a) + 0.5, WHITE, 1.0);
            p.glow(0.0, 0.0, HIT_GLOW, c[4], hit_glow * (1.0 - a));
            if t < SNAP + 0.07 {
                p.glow(0.0, 0.0, SNAP_GLOW[0], WHITE, SNAP_GLOW[1]);
            }
        }
        // the sparks: a bright head, the zigzag behind it cooling
        p.on(Layer::Front);
        for s in &self.kinked {
            if s.age < 0.0 || s.age >= s.life {
                continue;
            }
            let k = 1.0 - s.age / s.life;
            let mut path = s.trail.clone();
            path.push([s.x, s.y]);
            let pl = path.len();
            for i in 0..pl - 1 {
                let col = if i == pl - 2 {
                    if k > 0.5 {
                        WHITE
                    } else {
                        c[6]
                    }
                } else if k > 0.5 {
                    c[5]
                } else {
                    c[4]
                };
                p.line(path[i][0], path[i][1], path[i + 1][0], path[i + 1][1], col, 0.6 + 0.4 * (i as f64 / pl as f64));
            }
            p.px(s.x, s.y, if k > 0.4 { WHITE } else { c[5] });
            p.glow(s.x, s.y, 4.0, c[5], 0.4 * k);
        }
        p.on(Layer::Base);
        // the light strobes as it dies
        if t >= SNAP {
            p.glow(0.0, 0.0, STROBE[0] * js::max(0.0, 1.0 - t / 0.85), c[3], STROBE[1] * js::exp(-(t - SNAP) * 5.0) * if odd { 0.7 } else { 1.0 });
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
