//! The arc's halo-body-core inking, its flicker and the light that strobes as it dies follow Sprite Fusion's
//! open-source lightning (https://www.spritefusion.com/pixel-art-vfx/lightning), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{crackle, stroke, zigzag, Bolt, StrokeOpts};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Zap hit",
        desc: "A contact zap: an arc snaps in from the left, the hit point overloads into a knot of tiny crackling zigzags, a fern of burn marks glows outward, sparks jink away, ozone puffs.",
        tags: &["lightning", "electric", "hit", "impact", "combat", "directional", "one-shot"],
        size: [144.0, 112.0],
        origin: [76.0, 56.0],
        duration: 0.9,
        loop_: false,
        fps: 30.0,
        bg: "dark",
        // palette: VOLT
        options: r##"{ "palette": ["#120a33", "#2a1b78", "#4630c0", "#5a62f0", "#58a6ff", "#9ed8ff", "#e4f6ff", "#ffffff"], "seed": 3 }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const SNAP: f64 = 0.05;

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
        x += js::cos(a) * 1.4;
        y += js::sin(a) * 1.4;
        d += 1.4;
        pts.push([x, y, d]);
        if depth < 2 && s > 2.0 && r.chance(0.24) {
            side = -side;
            let a2 = a + side * r.range(0.55, 1.05);
            let l2 = (len - s) * r.range(0.3, 0.55);
            grow(r, out, x, y, a2, l2, w * 0.6, d, depth + 1);
        }
        s += 1.4;
    }
    out.push(Branch { pts, w });
}

// the burn the current leaves on what it hit: a Lichtenberg fern
fn fern(r: &Rng) -> Vec<Branch> {
    let mut out = Vec::new();
    for i in 0..6 {
        let a = (i as f64 / 6.0) * TAU + r.range(-0.35, 0.35);
        let len = r.range(18.0, 32.0);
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
    let tree = fern(&r);
    let y0 = r.range(-14.0, 6.0);
    let kinked = (0..16)
        .map(|_| {
            let a = r.range(-1.2, 1.2) + if r.chance(0.7) { 0.0 } else { PI };
            let sp = r.range(130.0, 250.0);
            let life = r.range(0.2, 0.36);
            let next = r.range(0.02, 0.05);
            Kinked { x: 0.0, y: 0.0, vx: js::cos(a) * sp, vy: js::sin(a) * sp - 40.0, life, age: -SNAP, next, trail: Vec::new() }
        })
        .collect();
    Box::new(ZapHit { c, r, ps, lights, tree, y0, kinked, t: 0.0, hit: false, seed: o.num("seed") })
}

impl Sim for ZapHit {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let (c, r, t) = (&self.c, &self.r, self.t);
        if !self.hit && t >= SNAP {
            self.hit = true;
            self.lights.add(0.0, 0.0, 60.0, c[4], 0.7, 0.3);
            self.lights.add(0.0, 0.0, 14.0, WHITE, 0.5, 0.07);
            let ash = hex("#6a6680");
            for _ in 0..3 {
                let x = r.range(-3.0, 5.0);
                let y = r.range(-4.0, 2.0);
                let vx = r.range(-5.0, 8.0);
                let vy = -r.range(8.0, 16.0);
                let life = r.range(0.55, 0.75);
                let col = mix(ash, c[4], 0.3);
                let size = r.range(2.5, 3.8);
                let delay = r.range(0.08, 0.16);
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
            s.vx -= s.vx * 3.0 * dt;
            s.vy -= s.vy * 3.0 * dt - 140.0 * dt;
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
                    p.glow(x, y, 5.0, c[5], 0.35 * k * fade);
                }
            }
        }
        self.ps.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t, seed) = (&self.c, self.t, self.seed);
        let f = (t * 30.0 + 1e-4).floor();
        let odd = f % 2.0 != 0.0;
        // the arc snaps in from the left in two frames, holds and flickers, then lets go
        if t < 0.32 {
            let r = rng!(seed, 2, f);
            let b = zigzag(&r, -66.0, self.y0, 0.0, 0.0, 0.22, 0.35, 1.0, 0.0);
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
                p.glow(hx, hy, 14.0, c[5], 0.6);
            } else {
                stroke(p, &b, k, c, s, &opts);
            }
        }
        // the hit point overloads
        if (SNAP..0.45).contains(&t) {
            let a = (t - SNAP) / 0.4;
            let r = rng!(seed, 5, f);
            let r0 = 8.0 * (1.0 - a * 0.6);
            let m = js::round(11.0 * (1.0 - a * 0.5));
            let mut i = 0.0;
            while i < m {
                let ang = r.range(0.0, TAU);
                let d0 = r.range(0.5, r0 * 0.5);
                let ang2 = ang + r.range(-1.2, 1.2);
                let d1 = r.range(r0 * 0.55, r0);
                let bolt = zigzag(&r, js::cos(ang) * d0, js::sin(ang) * d0, js::cos(ang2) * d1, js::sin(ang2) * d1, 0.5, 0.0, 1.0, 0.0);
                crackle(p, &bolt, 0.75 * (1.0 - a) + 0.25, c, 0.25, 1.0);
                i += 1.0;
            }
            p.circle(0.0, 0.0, 3.0 * (1.0 - a) + 1.0, c[5], 1.0);
            p.circle(0.0, 0.0, 2.0 * (1.0 - a) + 0.5, WHITE, 1.0);
            p.glow(0.0, 0.0, 20.0, c[4], 0.55 * (1.0 - a));
            if t < SNAP + 0.07 {
                p.glow(0.0, 0.0, 9.0, WHITE, 0.4);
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
            p.glow(0.0, 0.0, 40.0 * js::max(0.0, 1.0 - t / 0.85), c[3], 0.45 * js::exp(-(t - SNAP) * 5.0) * if odd { 0.7 } else { 1.0 });
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
