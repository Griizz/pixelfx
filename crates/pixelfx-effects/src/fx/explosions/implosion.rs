// The gathering streaks, the pulse rings and the release (cross flare, rings, light) are adapted from Sprite Fusion's
// open-source energy charge (https://www.spritefusion.com/pixel-art-vfx/energy), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{cull, Pen, Roll};
use pixelfx::core::bounds::{self, box_reach, halo_reach, reach, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

const SIZE: [f64; 2] = [208.0, 184.0];
const ORIGIN: [f64; 2] = [104.0, 92.0];

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Implosion",
        desc: "Everything is sucked in: streaks and grit rush inward, rings contract and a dark sphere collapses onto a crushed white point; a beat of stillness, then a sharp pop.",
        tags: &["implosion", "energy", "magic", "collapse", "pop", "one-shot"],
        canvas: reach!(extent),
        duration: 1.65,
        loop_: false,
        fps: 30.0,
        bg: "dark",
        options: r##"{ "palette": ["#0a0614", "#1c1236", "#3a2470", "#6a44c0", "#a080f0", "#d8c8ff", "#ffffff"], "grit": 70, "streaks": 1, "rings": 4, "void": 64, "sparks": 34, "pop": 1, "collapse_glow": 1, "pop_glow": 1, "seed": 2 }"##,
        controls: &[
            Control { key: "void", label: "Void size", group: "Collapse", help: "Radius of the dark sphere that collapses.", kind: ControlKind::Num { min: 30.0, max: 80.0, step: 2.0 } },
            Control { key: "rings", label: "Ring count", group: "Collapse", help: "Rings pulled in after the void, one after another.", kind: ControlKind::Count { min: 0, max: 6 } },
            Control { key: "streaks", label: "Streak density", group: "Collapse", help: "How many light streaks rush in.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "grit", label: "Grit", group: "Collapse", help: "Specks spiralling toward the middle.", kind: ControlKind::Count { min: 0, max: 160 } },
            Control::glow("collapse_glow", "Collapse"),
            Control { key: "pop", label: "Pop size", group: "Pop", help: "Reach of the final flare and rings.", kind: ControlKind::Num { min: 0.4, max: 1.2, step: 0.05 } },
            Control { key: "sparks", label: "Pop sparks", group: "Pop", help: "Motes and stars thrown out by the pop.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control::glow("pop_glow", "Pop"),
            Control { key: "palette", label: "Colours", group: "Colour", help: "Colours from the dark void to the white point.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const SUCK: f64 = 0.8;
const STILL: f64 = 1.02;
const X0: f64 = -ORIGIN[0] + 3.0;
const Y0: f64 = -ORIGIN[1] + 3.0;
const X1: f64 = SIZE[0] - ORIGIN[0] - 3.0;
const Y1: f64 = SIZE[1] - ORIGIN[1] - 3.0;

// what reaches, as drawn and rolled: everything is about the middle; the void (a core, a lit edge, a glow ring), the
// rings pulled in, the grit and streaks, the crushed core, the pop (a point, a cross flare, two rings, a sparkle) and
// what it throws
const VOID_PAD: [f64; 3] = [3.0, 1.0, 5.0];
const RING_R: [f64; 2] = [70.0, 2.0];
const RING_W: f64 = 2.0;
const GRIT_D: [f64; 2] = [40.0, 86.0];
const GRIT_TAIL: f64 = 4.5;
const STREAK_D: [f64; 2] = [34.0, 82.0];
const STREAK_TAIL: f64 = 7.0;
const VAP_D: [f64; 2] = [50.0, 80.0];
const VAP_SIZE: [f64; 2] = [3.0, 5.0];
const CORE: [f64; 3] = [1.0, 3.5, 3.5];
const POP_POINT: f64 = 7.0;
const POP_FLARE: [f64; 2] = [34.0, 3.0];
const POP_RING: [f64; 2] = [4.0, 74.0];
const POP_RING2: [f64; 2] = [2.0, 40.0];
const POP_RING_W: f64 = 2.5;
const POP_SPARKLE: f64 = 5.0;
const POP_SP: [f64; 2] = [120.0, 330.0];
const POP_LIFE: [f64; 2] = [0.2, 0.45];
const POP_SIZE: [f64; 2] = [0.8, 1.8];

fn extent(o: &Opts) -> Extent {
    let pen = Pen::cull(X0, Y0, X1, Y1);
    let on = |k: &str| o.num(k) > 0.0;
    let pop = o.num("pop");
    let (cg, pg) = (o.num("collapse_glow"), o.num("pop_glow"));
    // the void, then the rings and the crushed core
    let mut e = reach(0.0, 0.0, o.num("void") + VOID_PAD[0] + VOID_PAD[1] + VOID_PAD[2]);
    if o.num("rings") >= 1.0 {
        e = e.union(reach(0.0, 0.0, RING_R[0] + RING_R[1] + RING_W));
    }
    if on("grit") {
        e = e.union(reach(0.0, 0.0, GRIT_D[1] + GRIT_TAIL));
    }
    e = e.union(reach(0.0, 0.0, CORE[0] + CORE[1] + CORE[2]));
    e = e.union(halo_reach(e, 400.0, cg));
    // the pop: its point, the cross flare, both rings and the sparkle
    e = e.union(reach(0.0, 0.0, POP_POINT.max(POP_FLARE[0] * pop + POP_FLARE[1] + 1.0)));
    e = e.union(reach(0.0, 0.0, POP_RING[0] + POP_RING[1] * pop + POP_RING_W + 1.0));
    e = e.union(reach(0.0, 0.0, POP_RING2[0] + POP_RING2[1] * pop + 1.0));
    e = e.union(reach(0.0, 0.0, POP_SPARKLE + 1.0));
    e = e.union(halo_reach(reach(0.0, 0.0, POP_FLARE[0] * pop + POP_FLARE[1] + 1.0).union(reach(0.0, 0.0, POP_POINT)), 300.0, pg));
    // streaks start up to `STREAK_D` out and rush in, tail behind; vapour is drawn in
    if o.num("streaks") > 0.0 {
        let streaks = pen.keep(box_reach(-STREAK_D[1], -STREAK_D[1], STREAK_D[1], STREAK_D[1]).grow(-0.5), STREAK_TAIL + 0.5);
        e = e.union(streaks).union(halo_reach(streaks, 20.0, cg));
    }
    e = e.union(pen.keep(box_reach(-VAP_D[1], -VAP_D[1], VAP_D[1], VAP_D[1]).grow(-0.5), 1.5 * VAP_SIZE[1] + 0.5));
    // the pop's sparks
    if on("sparks") {
        let f = Fly::at(0.0, 0.0, POP_LIFE[1]).polar([0.0, TAU], POP_SP);
        e = e.union(pen.clip(bounds::mote(&f, POP_SIZE[1]), js::max(js::min(16.0, 0.5 + POP_SP[1] * 0.026) * POP_SIZE[1], 2.5 + POP_SIZE[1]) + 0.5));
        let twinkle = pen.clip(bounds::twinkle(&f, POP_SIZE[1]), 4.0 + 2.0 * js::round(POP_SIZE[1]) + 0.5);
        e = e.union(twinkle).union(halo_reach(twinkle, 6.0, pg));
    }
    e
}

struct Grit {
    a: f64,
    d: f64,
    t0: f64,
    tt: f64,
    spin: f64,
    c: u32,
}

struct Implosion {
    c: Vec<u32>,
    void: u32,
    r: Rng,
    ps: Particles,
    collapse_glow: f64,
    pop_glow: f64,
    grit: Vec<Grit>,
    rays: Vec<f64>,
    t: f64,
    popped: bool,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let r = Rng::new(o.num("seed"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), sparks: Some(vec![c[6], c[5], c[4], c[3]]), ..Default::default() });
    let (collapse_glow, pop_glow) = (o.num("collapse_glow"), o.num("pop_glow"));
    for k in [P::MOTE, P::STAR] {
        ps.glow[k as usize] = pop_glow;
    }
    ps.glow[P::STREAK as usize] = collapse_glow;
    // grit pulled in: specks that spiral toward the middle, faster and faster
    let grit = (0..o.num("grit") as i64)
        .map(|_| {
            let t0 = r.range(0.0, 0.4);
            let a = r.range(0.0, TAU);
            let d = r.roll(GRIT_D);
            let tt = r.range(0.3, SUCK - 0.04 - t0);
            let spin = r.sign() * r.range(0.6, 1.6);
            let col = r.pick(&[c[2], c[3], c[4], hex("#4a4458"), hex("#6e6880")]);
            Grit { a, d, t0, tt, spin, c: col }
        })
        .collect();
    let rays = (0..4).map(|i| (i as f64 * TAU) / 4.0 + PI / 4.0).collect();
    Box::new(Implosion { c, void: hex("#05040a"), r, ps, collapse_glow, pop_glow, grit, rays, t: 0.0, popped: false })
}

impl Sim for Implosion {
    fn update(&mut self, dt: f64, o: &Opts) {
        let streaks = o.num("streaks");
        self.t += dt;
        let (r, c, t) = (&self.r, &self.c, self.t);
        if t < SUCK - 0.26 {
            // streaks of light rushing in from all round, accelerating, more of them as it goes
            let k = t / SUCK;
            let mut n = 0.0;
            while n < 1.0 + (k * 4.0 * streaks).floor() {
                n += 1.0;
                if !r.chance(0.9) {
                    continue;
                }
                let a = r.range(0.0, TAU);
                let d = r.roll(STREAK_D) * (1.0 - 0.3 * k);
                let tt = r.range(0.14, 0.24);
                let v = (d * 3.0) / (js::exp(3.0 * tt) - 1.0);
                let col = if r.chance(0.5) { c[5] } else { c[4] };
                self.ps.spawn(P::STREAK, js::cos(a) * d, js::sin(a) * d, -js::cos(a) * v, -js::sin(a) * v, tt, col, 1.0, 0.0, 0);
            }
            // vapour drawn in along the way
            if r.chance(14.0 * dt) {
                let a = r.range(0.0, TAU);
                let d = r.roll(VAP_D);
                let life = r.range(0.4, 0.6);
                let sz = r.roll(VAP_SIZE);
                self.ps.spawn(P::VAPOUR, js::cos(a) * d, js::sin(a) * d, -js::cos(a) * 90.0, -js::sin(a) * 90.0, life, c[3], sz, 0.0, 0);
            }
        }
        if !self.popped && t >= STILL {
            self.popped = true;
            for _ in 0..o.num("sparks") as i64 {
                let a = r.range(0.0, TAU);
                let sp = r.roll(POP_SP);
                let kind = if r.chance(0.6) { P::MOTE } else { P::STAR };
                let life = r.roll(POP_LIFE);
                let col = r.pick(&[c[6], c[5], c[4]]);
                let sz = r.roll(POP_SIZE);
                self.ps.spawn(kind, 0.0, 0.0, js::cos(a) * sp, js::sin(a) * sp, life, col, sz, 0.0, 0);
            }
        }
        self.ps.update(dt);
        cull(&mut self.ps, X0, Y0, X1, Y1);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let (vsize, nrings, pop) = (o.num("void"), o.num("rings") as i64, o.num("pop"));
        let (c, t, void) = (&self.c, self.t, self.void);
        let k = clamp01(t / SUCK);
        let gl = if t < STILL { self.collapse_glow } else { self.pop_glow };
        p.glowing(gl, |p| {
            if t < STILL {
                // the void: a dark sphere edged with light, collapsing onto the core
                let vr = vsize * (1.0 - ease::in_cubic(k)) + VOID_PAD[0];
                if k < 1.0 {
                    p.glowing(0.0, |p| p.disc(0.0, 0.0, vr, void, 0.35 + 0.35 * k));
                    p.ring(0.0, 0.0, vr + VOID_PAD[1], 1.0, if k < 0.5 { c[3] } else { c[4] }, 0.5 + 0.5 * k);
                }
                // rings pulled in after it, one after another, brighter as they go
                for i in 0..nrings {
                    let i = i as f64;
                    let u = (t - i * 0.17) / 0.34;
                    if u <= 0.0 || u >= 1.0 {
                        continue;
                    }
                    let r = (RING_R[0] - i * 8.0) * (1.0 - ease::in_quad(u)) + RING_R[1];
                    p.ring(0.0, 0.0, r, if u > 0.7 { RING_W } else { 1.0 }, if u > 0.6 { c[5] } else { c[3] }, 0.4 + 0.6 * u);
                }
                // the grit, spiralling in
                for q in &self.grit {
                    let u = (t - q.t0) / q.tt;
                    if u <= 0.0 || u >= 1.0 {
                        continue;
                    }
                    let d = q.d * (1.0 - ease::in_cubic(u));
                    let a = q.a + q.spin * ease::in_quad(u) * 2.0;
                    let x = js::cos(a) * d;
                    let y = js::sin(a) * d;
                    let x2 = js::cos(a - q.spin * 0.1) * (d + 4.0 * u * u + 0.5);
                    let y2 = js::sin(a - q.spin * 0.1) * (d + 4.0 * u * u + 0.5);
                    let qc = q.c;
                    p.line(x2, y2, x, y, |v: f64| if v < 0.5 { mix(qc, void, 0.4) } else { qc }, 1.0);
                }
                // the core: growing hotter as it's crushed, then a white point trembling in the stillness
                let still = t > SUCK;
                let jit = if still { if (t * 40.0).floor() % 2.0 != 0.0 { 0.5 } else { -0.5 } } else { 0.0 };
                let cr = if still { 1.6 } else { CORE[0] + CORE[1] * (1.0 - k) * k * 4.0 };
                p.glowing(0.0, |p| p.disc(jit, 0.0, cr + CORE[2], void, 0.85));
                p.circle(jit, 0.0, cr + 1.2, c[4], 1.0);
                p.circle(jit, 0.0, cr, WHITE, 1.0);
            } else {
                // the pop: a white point bursting, a cross flare, a fast thin ring and a slower one
                let q = (t - STILL) / 0.5;
                let e = ease::out_cubic(clamp01(q));
                if q < 0.08 {
                    p.circle(0.0, 0.0, (POP_POINT - 1.0) * (1.0 - q / 0.08) + 1.0, WHITE, 1.0);
                }
                if q < 0.35 {
                    let l = (1.0 - q / 0.35) * POP_FLARE[0] * pop + POP_FLARE[1];
                    for &a in &self.rays {
                        let mut d = 0.0;
                        while d <= l {
                            p.dot(js::cos(a) * d, js::sin(a) * d, if d < l * 0.4 { WHITE } else { c[5] }, if d < l * 0.7 { 1.0 } else { 1.0 - (d / l - 0.7) / 0.3 });
                            d += 0.5;
                        }
                    }
                    for &a in &self.rays {
                        let mut d = 0.0;
                        while d <= l * 0.45 {
                            p.dot(js::cos(a + PI / 4.0) * d, js::sin(a + PI / 4.0) * d, c[5], 1.0 - d / (l * 0.45));
                            d += 0.5;
                        }
                    }
                }
                if q < 1.0 {
                    p.ring(0.0, 0.0, POP_RING[0] + POP_RING[1] * pop * e, js::max(1.0, POP_RING_W * (1.0 - q)), if q < 0.2 { WHITE } else { c[5] }, 1.15 - q);
                    p.ring(0.0, 0.0, POP_RING2[0] + POP_RING2[1] * pop * ease::out_cubic(clamp01(q * 1.4)), 1.0, c[4], 1.0 - q);
                }
                if q < 0.6 {
                    sparkle(p, 0.0, 0.0, POP_SPARKLE * (1.0 - q / 0.6), WHITE, c[5], 0.0);
                }
            }
        });
        p.glowing(1.0, |p| self.ps.draw(p, None));
    }
}
