// The gathering streaks, the pulse rings and the release (cross flare, rings, light) are adapted from Sprite Fusion's
// open-source energy charge (https://www.spritefusion.com/pixel-art-vfx/energy), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::cull;
use pixelfx::core::js;
use pixelfx::core::*;

const SIZE: [f64; 2] = [208.0, 184.0];
const ORIGIN: [f64; 2] = [104.0, 92.0];

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Implosion",
        desc: "Everything is sucked in: streaks and grit rush inward, rings contract and a dark sphere collapses onto a crushed white point; a beat of stillness, then a sharp pop.",
        tags: &["implosion", "energy", "magic", "collapse", "pop", "one-shot"],
        size: SIZE,
        origin: ORIGIN,
        duration: 1.65,
        loop_: false,
        fps: 30.0,
        bg: "dark",
        options: r##"{ "palette": ["#0a0614", "#1c1236", "#3a2470", "#6a44c0", "#a080f0", "#d8c8ff", "#ffffff"], "grit": 70, "streaks": 1, "rings": 4, "void": 64, "sparks": 34, "pop": 1, "seed": 2 }"##,
        controls: &[
            Control { key: "void", label: "Void size", group: "Collapse", help: "Radius of the dark sphere that collapses.", kind: ControlKind::Num { min: 30.0, max: 80.0, step: 2.0 } },
            Control { key: "rings", label: "Ring count", group: "Collapse", help: "Rings pulled in after the void, one after another.", kind: ControlKind::Count { min: 0, max: 6 } },
            Control { key: "streaks", label: "Streak density", group: "Collapse", help: "How many light streaks rush in.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "grit", label: "Grit", group: "Collapse", help: "Specks spiralling toward the middle.", kind: ControlKind::Count { min: 0, max: 160 } },
            Control { key: "pop", label: "Pop size", group: "Pop", help: "Reach of the final flare and rings.", kind: ControlKind::Num { min: 0.4, max: 1.2, step: 0.05 } },
            Control { key: "sparks", label: "Pop sparks", group: "Pop", help: "Motes and stars thrown out by the pop.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "palette", label: "Colours", group: "Colour", help: "Colours from the dark void to the white point.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const SUCK: f64 = 0.8;
const STILL: f64 = 1.02;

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
    lights: Lights,
    grit: Vec<Grit>,
    rays: Vec<f64>,
    t: f64,
    popped: bool,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let r = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), sparks: Some(vec![c[6], c[5], c[4], c[3]]), ..Default::default() });
    // grit pulled in: specks that spiral toward the middle, faster and faster
    let grit = (0..o.num("grit") as i64)
        .map(|_| {
            let t0 = r.range(0.0, 0.4);
            let a = r.range(0.0, TAU);
            let d = r.range(40.0, 86.0);
            let tt = r.range(0.3, SUCK - 0.04 - t0);
            let spin = r.sign() * r.range(0.6, 1.6);
            let col = r.pick(&[c[2], c[3], c[4], hex("#4a4458"), hex("#6e6880")]);
            Grit { a, d, t0, tt, spin, c: col }
        })
        .collect();
    let rays = (0..4).map(|i| (i as f64 * TAU) / 4.0 + PI / 4.0).collect();
    Box::new(Implosion { c, void: hex("#05040a"), r, ps, lights: Lights::new(), grit, rays, t: 0.0, popped: false })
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
                let d = r.range(34.0, 82.0) * (1.0 - 0.3 * k);
                let tt = r.range(0.14, 0.24);
                let v = (d * 3.0) / (js::exp(3.0 * tt) - 1.0);
                let col = if r.chance(0.5) { c[5] } else { c[4] };
                self.ps.spawn(P::STREAK, js::cos(a) * d, js::sin(a) * d, -js::cos(a) * v, -js::sin(a) * v, tt, col, 1.0, 0.0, 0);
            }
            // vapour drawn in along the way
            if r.chance(14.0 * dt) {
                let a = r.range(0.0, TAU);
                let d = r.range(50.0, 80.0);
                let life = r.range(0.4, 0.6);
                let sz = r.range(3.0, 5.0);
                self.ps.spawn(P::VAPOUR, js::cos(a) * d, js::sin(a) * d, -js::cos(a) * 90.0, -js::sin(a) * 90.0, life, c[3], sz, 0.0, 0);
            }
        }
        if !self.popped && t >= STILL {
            self.popped = true;
            self.lights.add(0.0, 0.0, 90.0, c[4], 1.0, 0.4);
            self.lights.add(0.0, 0.0, 30.0, WHITE, 0.9, 0.08);
            for _ in 0..o.num("sparks") as i64 {
                let a = r.range(0.0, TAU);
                let sp = r.range(120.0, 330.0);
                let kind = if r.chance(0.6) { P::MOTE } else { P::STAR };
                let life = r.range(0.2, 0.45);
                let col = r.pick(&[c[6], c[5], c[4]]);
                let sz = r.range(0.8, 1.8);
                self.ps.spawn(kind, 0.0, 0.0, js::cos(a) * sp, js::sin(a) * sp, life, col, sz, 0.0, 0);
            }
        }
        self.ps.update(dt);
        cull(&mut self.ps, -ORIGIN[0] + 3.0, -ORIGIN[1] + 3.0, SIZE[0] - ORIGIN[0] - 3.0, SIZE[1] - ORIGIN[1] - 3.0);
        self.lights.update(dt);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let (vsize, nrings, pop) = (o.num("void"), o.num("rings") as i64, o.num("pop"));
        let (c, t, void) = (&self.c, self.t, self.void);
        let k = clamp01(t / SUCK);
        if t < STILL {
            // the void: a dark sphere edged with light, collapsing onto the core
            let vr = vsize * (1.0 - ease::in_cubic(k)) + 3.0;
            if k < 1.0 {
                p.disc(0.0, 0.0, vr, void, 0.35 + 0.35 * k);
                p.ring(0.0, 0.0, vr + 1.0, 1.0, if k < 0.5 { c[3] } else { c[4] }, 0.5 + 0.5 * k);
                p.glow_ring(0.0, 0.0, vr, 5.0, c[4], 0.18 + 0.3 * k);
            }
            // rings pulled in after it, one after another, brighter as they go
            for i in 0..nrings {
                let i = i as f64;
                let u = (t - i * 0.17) / 0.34;
                if u <= 0.0 || u >= 1.0 {
                    continue;
                }
                let r = (70.0 - i * 8.0) * (1.0 - ease::in_quad(u)) + 2.0;
                p.ring(0.0, 0.0, r, if u > 0.7 { 2.0 } else { 1.0 }, if u > 0.6 { c[5] } else { c[3] }, 0.4 + 0.6 * u);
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
            let cr = if still { 1.6 } else { 1.0 + 3.5 * (1.0 - k) * k * 4.0 };
            p.disc(jit, 0.0, cr + 3.5, void, 0.85);
            p.circle(jit, 0.0, cr + 1.2, c[4], 1.0);
            p.circle(jit, 0.0, cr, WHITE, 1.0);
            p.glow(0.0, 0.0, 10.0 + 26.0 * k, c[4], 0.3 + 0.5 * k);
            if still {
                p.glow(0.0, 0.0, 8.0, WHITE, 0.4 + 0.2 * js::sin(t * 60.0));
            }
        } else {
            // the pop: a white point bursting, a cross flare, a fast thin ring and a slower one
            let q = (t - STILL) / 0.5;
            let e = ease::out_cubic(clamp01(q));
            if q < 0.08 {
                p.circle(0.0, 0.0, 6.0 * (1.0 - q / 0.08) + 1.0, WHITE, 1.0);
            }
            if q < 0.35 {
                let l = (1.0 - q / 0.35) * 34.0 * pop + 3.0;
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
                p.ring(0.0, 0.0, 4.0 + 74.0 * pop * e, js::max(1.0, 2.5 * (1.0 - q)), if q < 0.2 { WHITE } else { c[5] }, 1.15 - q);
                p.ring(0.0, 0.0, 2.0 + 40.0 * pop * ease::out_cubic(clamp01(q * 1.4)), 1.0, c[4], 1.0 - q);
            }
            if q < 0.6 {
                sparkle(p, 0.0, 0.0, 5.0 * (1.0 - q / 0.6), WHITE, c[5], 0.6);
            }
        }
        self.ps.draw(p, None);
        self.lights.draw(p);
    }
}
