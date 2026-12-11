// The release (flash, rings, flare, light) and the arcs are adapted from Sprite Fusion's open-source energy
// (https://www.spritefusion.com/pixel-art-vfx/energy), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{cull, fan, Pen, Roll};
use pixelfx::core::bounds::{self, ellipse_reach, glow_radius, glow_reach, reach, Fly};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

const SIZE: [f64; 2] = [224.0, 200.0];
const ORIGIN: [f64; 2] = [112.0, 100.0];

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Plasma explosion",
        desc: "A blue-violet energy blast with no smoke: a white flash, a ball of plasma swelling into a thinning shell, shock rings in and out of depth, lightning arcs crackling off it.",
        tags: &["explosion", "plasma", "energy", "electric", "magic", "sci-fi", "one-shot"],
        geometry,
        duration: 1.7,
        loop_: false,
        fps: 30.0,
        bg: "dark",
        options: r##"{
            "palette": ["#0a0828", "#1a1c6e", "#2c3cc0", "#4a7cf0", "#7cc0ff", "#c8ecff", "#ffffff"],
            "accent": ["#1c0a30", "#4a1a8c", "#8a3ce0", "#c48cff", "#f0d8ff"],
            "ball": 1,
            "ring": 1,
            "arcs": 4,
            "motes": 46,
            "flakes": 26,
            "seed": 7
        }"##,
        controls: &[
            Control { key: "ball", label: "Ball size", group: "Plasma ball", help: "Size of the plasma ball that swells and thins.", kind: ControlKind::Num { min: 0.5, max: 1.4, step: 0.05 } },
            Control { key: "ring", label: "Shock ring size", group: "Rings", help: "How far the shock rings race out.", kind: ControlKind::Num { min: 0.4, max: 1.15, step: 0.05 } },
            Control { key: "arcs", label: "Arc count", group: "Arcs", help: "Lightning arcs crackling off the heart.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "motes", label: "Mote count", group: "Sparks", help: "Motes thrown out by the blast.", kind: ControlKind::Count { min: 0, max: 120 } },
            Control { key: "flakes", label: "Flake count", group: "Sparks", help: "Slow flakes drifting off the blast.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "palette", label: "Plasma palette", group: "Colour", help: "Plasma colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "accent", label: "Accent palette", group: "Colour", help: "Violet rim and arc colours, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const BALL: f64 = 0.55;
const X0: f64 = -ORIGIN[0] + 3.0;
const Y0: f64 = -ORIGIN[1] + 3.0;
const X1: f64 = SIZE[0] - ORIGIN[0] - 3.0;
const Y1: f64 = SIZE[1] - ORIGIN[1] - 3.0;

// what reaches, as drawn and rolled: all about the middle; the ball (a shell with a glow), the flash and flare, the
// two shock rings and the tilted band, the arcs (and their forks, and the little ones over the shell), the lights and
// what the blast throws
const SHELL: [f64; 2] = [5.0, 30.0];
const SHELL_PAD: f64 = 3.0;
const SHELL_GLOW: [f64; 3] = [1.6, 6.0, 0.6];
const FLASH_R: f64 = 9.0;
const FLARE_L: f64 = 52.0;
const RING: [f64; 2] = [8.0, 84.0];
const RING_W: f64 = 3.0;
const RING_GLOW: f64 = 5.0;
const RING2: [f64; 2] = [6.0, 60.0];
const RING2_W: f64 = 2.0;
const BAND: [f64; 4] = [12.0, 86.0, 4.0, 0.28];
const ARC_L: [f64; 2] = [26.0, 58.0];
const ARC_JAG: [f64; 2] = [0.28, 4.0];
const ARC_GLOW: [f64; 3] = [5.0, 0.18, 0.8];
const FORK: [f64; 3] = [14.0, 0.35, 3.0];
const CRAWL: [f64; 4] = [0.6, 0.4, 3.0, 0.3];
const LIGHTS: [[f64; 2]; 3] = [[96.0, 1.0], [40.0, 0.9], [70.0, 0.5]];
const MOTE_AT: f64 = 4.0;
const MOTE_SP: [f64; 2] = [140.0, 360.0];
const MOTE_LIFE: [f64; 2] = [0.2, 0.42];
const MOTE_SIZE: [f64; 2] = [0.7, 1.1];
const FLAKE_AT: f64 = 10.0;
const FLAKE_SP: [f64; 2] = [40.0, 140.0];
const FLAKE_LIFE: [f64; 2] = [0.8, 1.5];
const STAR_V: [f64; 2] = [10.0, 40.0];
const STAR_LIFE: [f64; 2] = [0.3, 0.6];
const STAR_SIZE: [f64; 2] = [0.5, 1.8];

// how far a jagged bolt (midpoint displacement, `depth` levels of `jag`) of length `l` strays: each level moves a point
// by up to `jag` of the segment it splits, and a segment is at most `sqrt(1/4 + jag^2)` of the one it came from
fn stray(l: f64, jag: f64, depth: f64) -> f64 {
    let q = (0.25 + jag * jag).sqrt();
    let mut s = 0.0;
    let mut seg = l;
    for _ in 0..depth as i64 {
        s += jag * seg;
        seg *= q;
    }
    s
}

fn geometry(o: &Opts) -> Geometry {
    let pen = Pen::cull(X0, Y0, X1, Y1);
    let (ball, ring) = (o.num("ball"), o.num("ring"));
    let rs = SHELL[0] + SHELL[1] * ball;
    let mut e = reach(0.0, 0.0, js::max(rs + SHELL_PAD, FLASH_R)).union(glow_reach(0.0, 0.0, rs * SHELL_GLOW[0] + SHELL_GLOW[1], SHELL_GLOW[2]));
    e = e.union(reach(0.0, 0.0, FLARE_L + 1.0));
    let (big, small) = (RING[0] + RING[1] * ring, RING2[0] + RING2[1] * ring);
    e = e.union(reach(0.0, 0.0, js::max(big + RING_W, big + RING_GLOW) + 1.0)).union(reach(0.0, 0.0, small + RING2_W + 1.0));
    let band = BAND[0] + BAND[1] * ring;
    e = e.union(ellipse_reach(0.0, BAND[2], band, band * BAND[3]));
    for [r, k] in LIGHTS {
        e = e.union(glow_reach(0.0, 0.0, r, k));
    }
    // arcs strike from the middle (and fork off), and crawl over the shell; each is a line with a glow of 5
    let over = js::max(glow_radius(ARC_GLOW[0], ARC_GLOW[1] * ARC_GLOW[2]) + 0.5, 1.5);
    let main = ARC_L[1] + stray(ARC_L[1], ARC_JAG[0], ARC_JAG[1]);
    let fork = FORK[0] + stray(FORK[0], FORK[1], FORK[2]);
    e = e.union(reach(0.0, 0.0, main + fork + over));
    let chord = 2.0 * rs * js::sin(CRAWL[0] / 2.0);
    e = e.union(reach(0.0, 0.0, rs + stray(chord, CRAWL[1], CRAWL[2]) + over));
    // the blast's motes and flakes, and the shell's sparkles
    if o.num("motes") > 0.0 {
        let f = fan([0.0, 0.0], [0.0, TAU], [MOTE_AT; 2], MOTE_SP, 1.0, 0.0, MOTE_LIFE[1]);
        let over = js::max(js::min(16.0, 0.5 + MOTE_SP[1] * 0.026) * MOTE_SIZE[1], 2.5 + MOTE_SIZE[1]) + 0.5;
        e = e.union(pen.clip(bounds::mote(&f, MOTE_SIZE[1]), over));
    }
    if o.num("flakes") > 0.0 {
        let f = fan([0.0, 0.0], [0.0, TAU], [FLAKE_AT; 2], FLAKE_SP, 1.0, 0.0, FLAKE_LIFE[1]);
        e = e.union(pen.clip(bounds::flake(&f), 7.6));
    }
    let sparkle = Fly::over([-rs, rs], [-rs, rs], [-STAR_V[1], STAR_V[1]], [-STAR_V[1], STAR_V[1]], STAR_LIFE[1]);
    e = e.union(pen.clip(bounds::twinkle(&sparkle, STAR_SIZE[1]), 4.0 + 2.0 * js::round(STAR_SIZE[1]) + 0.5));
    e.slack().geometry()
}

struct Plasma {
    c: Vec<u32>,
    v: Vec<u32>,
    seed: f64,
    r: Rng,
    ps: Particles,
    lights: Lights,
    t: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let v = fit(&o.ramp("accent"), 5);
    let r = Rng::new(o.num("seed"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), sparks: Some(vec![c[6], c[5], c[4], v[3]]), ..Default::default() });
    let mut lights = Lights::new();
    lights.add(0.0, 0.0, LIGHTS[0][0], c[4], LIGHTS[0][1], 0.6);
    lights.add(0.0, 0.0, LIGHTS[1][0], WHITE, LIGHTS[1][1], 0.1);
    lights.add(0.0, 0.0, LIGHTS[2][0], v[2], LIGHTS[2][1], 1.1);
    for _ in 0..o.num("motes") as i64 {
        let a = r.range(0.0, TAU);
        let sp = r.roll(MOTE_SP);
        let life = r.roll(MOTE_LIFE);
        let col = r.pick(&[c[6], c[5], c[4], v[3]]);
        let sz = r.roll(MOTE_SIZE);
        ps.spawn(P::MOTE, js::cos(a) * MOTE_AT, js::sin(a) * MOTE_AT, js::cos(a) * sp, js::sin(a) * sp, life, col, sz, 0.0, 0);
    }
    for _ in 0..o.num("flakes") as i64 {
        let a = r.range(0.0, TAU);
        let sp = r.roll(FLAKE_SP);
        let life = r.roll(FLAKE_LIFE);
        let col = r.pick(&[c[5], v[3], v[4]]);
        let sz = r.range(0.6, 1.6);
        ps.spawn(P::FLAKE, js::cos(a) * FLAKE_AT, js::sin(a) * FLAKE_AT, js::cos(a) * sp, js::sin(a) * sp, life, col, sz, 0.0, 0);
    }
    Box::new(Plasma { c, v, seed: o.num("seed"), r, ps, lights, t: 0.0 })
}

// the ball's radius: punched out fast, then easing
fn shell(t: f64, k: f64) -> f64 {
    SHELL[0] + SHELL[1] * k * ease::out_cubic(clamp01(t / BALL))
}

// a ring on a tilted plane racing out round the blast: far half behind, near half in front
fn tilted(p: &mut Painter, t: f64, c: &[u32], v: &[u32], back: bool, ring: f64) {
    let u = (t - 0.03) / 0.5;
    if u <= 0.0 || u >= 1.0 {
        return;
    }
    band(p, 0.0, BAND[2], BAND[0] + BAND[1] * ring * ease::out_cubic(u), BAND[3], js::max(1.0, 4.0 * (1.0 - u)), 1.15 - u, &[v[1], v[2], c[4], c[5]], |g| (js::sin(g) < 0.0) == back, u < 0.15);
}

// one arc: a soft glow along it, a cyan halo line, a white core
fn arc(p: &mut Painter, path: &[[f64; 2]], c: &[u32], v: &[u32], k: f64) {
    if k <= 0.05 {
        return;
    }
    for i in 1..path.len() {
        let [ax, ay] = path[i - 1];
        let [bx, by] = path[i];
        p.glow_line(ax, ay, bx, by, ARC_GLOW[0], v[2], ARC_GLOW[1] * k);
        p.line(ax + 1.0, ay, bx + 1.0, by, c[4], k * 0.8);
        p.line(ax, ay, bx, by, if (i as f64) < path.len() as f64 * 0.6 { WHITE } else { c[5] }, js::min(1.0, k * 1.4));
    }
}

impl Sim for Plasma {
    fn update(&mut self, dt: f64, o: &Opts) {
        self.t += dt;
        let (r, c, v, t) = (&self.r, &self.c, &self.v, self.t);
        // the shell sheds sparkles and motes as it thins
        if t > 0.12 && t < 0.9 && r.chance(30.0 * dt) {
            let a = r.range(0.0, TAU);
            let rr = shell(t, o.num("ball"));
            let vx = js::cos(a) * r.roll(STAR_V);
            let vy = js::sin(a) * r.roll(STAR_V);
            let life = r.roll(STAR_LIFE);
            let col = if r.chance(0.5) { c[5] } else { v[4] };
            let sz = r.roll(STAR_SIZE);
            self.ps.spawn(P::STAR, js::cos(a) * rr, js::sin(a) * rr, vx, vy, life, col, sz, 0.0, 0);
        }
        self.ps.update(dt);
        cull(&mut self.ps, X0, Y0, X1, Y1);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        // the tilted ring's far half, behind the ball
        tilted(p, self.t, &self.c, &self.v, true, o.num("ring"));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let (ball, ring, arcs) = (o.num("ball"), o.num("ring"), o.num("arcs"));
        let (c, v, t) = (&self.c, &self.v, self.t);
        // the ball: a white heart, cyan and blue bands, a violet rim boiling at the edge; it swells, then hollows out
        if t < BALL {
            let u = t / BALL;
            let r = shell(t, ball);
            let hollow = smooth(0.35, 1.0, u);
            let boil = (t * 20.0).floor();
            p.shade(-r - SHELL_PAD, -r - SHELL_PAD, r + SHELL_PAD, r + SHELL_PAD, |x, y, out| {
                let d = js::hypot(x, y);
                let a = js::atan2(y, x);
                let edge = r * (1.0 + 0.1 * noise(a * 3.0 + boil * 0.7, 3.0));
                if d > edge {
                    return 0;
                }
                let vv = d / edge;
                if vv < hollow * 0.92 {
                    return 0;
                }
                // turbulent bands swirling round the heart, and bright filaments twisting through them
                let n = noise(a * 4.0 + d * 0.25 + boil * 0.5, 5.0);
                let w = vv + n * 0.14;
                let fil = js::sin(a * 5.0 + d * 0.32 - t * 14.0 + n * 2.5).abs() < 0.1;
                out.k = 0.25 * (1.0 - u);
                if vv > 0.9 {
                    return v[2];
                }
                if fil && vv > 0.3 {
                    return if u < 0.5 { WHITE } else { c[5] };
                }
                if w < 0.32 - u * 0.25 {
                    WHITE
                } else if w < 0.52 {
                    c[5]
                } else if w < 0.72 {
                    c[4]
                } else if w < 0.86 {
                    if u < 0.5 { c[3] } else { v[3] }
                } else {
                    v[2]
                }
            });
            p.glow(0.0, 0.0, r * SHELL_GLOW[0] + SHELL_GLOW[1], c[4], SHELL_GLOW[2] * (1.0 - u));
        }
        if t < 0.07 {
            p.circle(0.0, 0.0, FLASH_R - t * 60.0, WHITE, 1.0);
        }
        if t < 0.25 {
            flare(p, 0.0, 0.0, FLARE_L * js::pow(1.0 - t / 0.25, 1.3), 1.0 - t / 0.25, c);
        }
        // shock rings: a fast bright one, a slower violet one
        let u1 = t / 0.42;
        if u1 < 1.0 {
            p.ring(0.0, 0.0, RING[0] + RING[1] * ring * ease::out_cubic(u1), js::max(1.0, RING_W * (1.0 - u1)), if u1 < 0.25 { WHITE } else { c[5] }, 1.15 - u1);
            p.glow_ring(0.0, 0.0, RING[0] + RING[1] * ring * ease::out_cubic(u1), RING_GLOW, c[4], 0.35 * (1.0 - u1));
        }
        let u2 = (t - 0.06) / 0.6;
        if u2 > 0.0 && u2 < 1.0 {
            p.ring(0.0, 0.0, RING2[0] + RING2[1] * ring * ease::out_cubic(u2), js::max(1.0, RING2_W * (1.0 - u2)), v[3], 1.1 - u2);
        }
        // arcs: lightning crackling out of the heart, re-struck every few frames, shorter as the charge runs out
        let left = 1.0 - smooth(0.15, 0.85, t);
        let strike = (t * 18.0).floor();
        if left > 0.0 {
            let r = rng!(self.seed, strike, 17);
            let n = 2.0 + js::round(arcs * left);
            let mut i = 0.0;
            while i < n {
                let a = r.range(0.0, TAU);
                let l = r.roll(ARC_L) * (0.45 + 0.55 * left);
                let path = bolt(&r, 0.0, 0.0, js::cos(a) * l, js::sin(a) * l, ARC_JAG[0], ARC_JAG[1]);
                arc(p, &path, c, v, 0.8 * left);
                if r.chance(0.5) {
                    for f in forks(&r, &path, ForkOpts { count: 1.0, len: FORK[0], jag: FORK[1], ..ForkOpts::default() }) {
                        arc(p, &f, c, v, 0.5 * left);
                    }
                }
                i += 1.0;
            }
            // and little arcs crawling over the shell
            let rs = shell(t, ball);
            for _ in 0..3 {
                let a = r.range(0.0, TAU);
                let b = a + r.range(CRAWL[3], CRAWL[0]);
                let path = bolt(&r, js::cos(a) * rs, js::sin(a) * rs, js::cos(b) * rs, js::sin(b) * rs, CRAWL[1], CRAWL[2]);
                arc(p, &path, c, v, 0.6 * left);
            }
        }
        tilted(p, t, c, v, false, ring);
        self.ps.draw(p, None);
        self.lights.draw(p);
    }
}
