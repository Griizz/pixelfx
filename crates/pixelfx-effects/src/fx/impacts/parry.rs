// The star's key frames and the spark spray are adapted from Sprite Fusion's open-source impact
// (https://www.spritefusion.com/pixel-art-vfx/impact), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{broken_ring, star, RingSeg, Spike};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Parry",
        desc: "Two blades clash: their edges flash in an X, a white four-point star rings out, a ring breaks into arcs and a fan of gold sparks sprays up and rains down.",
        tags: &["impact", "parry", "block", "clash", "sword", "metal", "sparks", "one-shot"],
        size: [200.0, 112.0],
        origin: [100.0, 96.0],
        duration: 1.0,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#2a1a08", "#6a4410", "#b07a1a", "#e8b030", "#ffe066", "#fff6c4", "#ffffff"], "height": 30, "star": 1, "arcs": 6, "sparks": 24, "motes": 8, "glints": 3, "seed": 11 }"##,
        controls: &[
            Control { key: "height", label: "Clash height", group: "Clash", help: "How high above the floor the blades meet.", kind: ControlKind::Num { min: 12.0, max: 60.0, step: 1.0 } },
            Control { key: "star", label: "Star size", group: "Clash", help: "Length of the four-point star's arms.", kind: ControlKind::Num { min: 0.5, max: 1.8, step: 0.05 } },
            Control { key: "arcs", label: "Ring arcs", group: "Ring", help: "Arcs the ring breaks into.", kind: ControlKind::Count { min: 3, max: 12 } },
            Control { key: "sparks", label: "Sparks", group: "Sparks", help: "Gold sparks fanned up that rain down.", kind: ControlKind::Count { min: 1, max: 60 } },
            Control { key: "motes", label: "Light motes", group: "Sparks", help: "Motes of light drifting off the clash.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "glints", label: "Glints", group: "Sparks", help: "Glints that pop round the star after the clash.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "palette", label: "Spark palette", group: "Colour", help: "Spark and flash colours, dark to bright.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

struct Parry {
    c: Vec<u32>,
    x: f64,
    y: f64,
    ps: Particles,
    lights: Lights,
    sp: Vec<Spike>,
    segs: Vec<RingSeg>,
    edges: [f64; 2],
    t: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let r = Rng::new(o.num("seed"));
    let (x, y) = (0.0, -o.num("height"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[4], c[4], c[3], c[2]]), ..Default::default() });
    let mut lights = Lights::new();
    // a hard four-point star: long arms on the axes, short ones between
    let mut sp = Vec::new();
    let sz = o.num("star");
    for i in 0..8 {
        let a = (i as f64 * PI) / 4.0 + r.range(-0.04, 0.04);
        let len = if i % 2 == 1 {
            r.range(6.0, 8.0)
        } else if i % 4 == 0 {
            r.range(19.0, 22.0)
        } else {
            r.range(14.0, 17.0)
        };
        sp.push(Spike { a, len: len * sz, w: if i % 2 == 1 { 1.2 } else { 2.2 } });
    }
    let n_arcs = o.num("arcs") as usize;
    let segs: Vec<RingSeg> = (0..n_arcs)
        .map(|i| {
            let a = (i as f64 / n_arcs as f64) * TAU + r.range(-0.1, 0.1);
            let gap = r.range(0.55, 0.8);
            let dr = r.range(0.1, 0.35);
            RingSeg { a, gap, dr, w: 1.0 }
        })
        .collect();
    // the two edges that met: lines crossing in an X
    let e0 = -0.62 + r.range(-0.08, 0.08);
    let e1 = PI + 0.62 + r.range(-0.08, 0.08);

    lights.add(x, y, 60.0, c[4], 0.65, 0.4);
    lights.add(x, y, 22.0, WHITE, 0.8, 0.08);
    // the fan: sparks thrown up and out to both sides, arcing over and raining down to bounce on the floor
    for i in 0..o.num("sparks") as usize {
        let s = if i % 2 == 1 { 1.0 } else { -1.0 };
        let a = -PI / 2.0 + s * r.range(0.3, 1.3);
        let v = r.range(130.0, 290.0);
        let px = x + s * r.range(1.0, 3.0);
        let life = r.range(0.45, 0.85);
        let delay = if i > 17 { r.range(0.02, 0.07) } else { 0.0 };
        ps.spawn(P::SPARK, px, y, js::cos(a) * v, js::sin(a) * v, life, WHITE, 1.0, delay, 0);
    }
    for _ in 0..o.num("motes") as usize {
        let a = r.range(0.0, TAU);
        let v = r.range(40.0, 110.0);
        let life = r.range(0.3, 0.55);
        let col = r.pick(&[c[5], c[6]]);
        let delay = r.range(0.0, 0.04);
        ps.spawn(P::MOTE, x, y, js::cos(a) * v, js::sin(a) * v - 20.0, life, col, 0.6, delay, 0);
    }
    for _ in 0..o.num("glints") as usize {
        let a = r.range(0.0, TAU);
        let d = r.range(12.0, 26.0);
        let life = r.range(0.22, 0.34);
        let size = r.range(1.6, 2.6);
        let delay = r.range(0.1, 0.3);
        ps.spawn(P::STAR, x + js::cos(a) * d, y + js::sin(a) * d, 0.0, -3.0, life, WHITE, size, delay, 0);
    }
    Box::new(Parry { c, x, y, ps, lights, sp, segs, edges: [e0, e1], t: 0.0 })
}

impl Sim for Parry {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, x, y, t) = (&self.c, self.x, self.y, self.t);
        // the ring: rings out off the star and breaks into arcs that fly on and cool
        let u = (t - 0.03) / 0.36;
        if (0.0..1.0).contains(&u) {
            let r = 8.0 + 24.0 * ease::out_cubic(u);
            let brk = smooth(0.15, 0.6, u);
            let i: usize = if u < 0.15 {
                6
            } else if u < 0.35 {
                5
            } else if u < 0.6 {
                4
            } else {
                3
            };
            broken_ring(p, x, y, r, js::max(1.0, 2.6 * js::pow(1.0 - u, 1.2)), &self.segs, brk, c[i], c[js::max(2.0, i as f64 - 2.0) as usize], if u < 0.6 { 1.0 } else { (1.0 - u) / 0.4 }, 1.0, 0.0);
            if u < 0.5 {
                p.glow_ring(x, y, r, 5.0, c[4], 0.3 * (1.0 - u / 0.5));
            }
        }
        self.ps.draw(p, None);
        // the edges flash where they met
        if t < 0.058 {
            for &a in &self.edges {
                let ca = js::cos(a);
                let sa = js::sin(a);
                let l: f64 = if t < 0.025 { 26.0 } else { 32.0 };
                let k = if t < 0.025 { 1.0 } else { 0.6 };
                let mut d = -l;
                while d <= l {
                    let q = d.abs() / l;
                    p.dot(x + ca * d, y + sa * d, if q < 0.4 { WHITE } else if q < 0.75 { c[5] } else { c[4] }, if q < 0.6 { 1.0 } else { k * (1.3 - q) });
                    d += 0.5;
                }
                p.glow_line(x - ca * l, y - sa * l, x + ca * l, y + sa * l, 4.0, c[5], 0.35 * k);
            }
        }
        // the star: white, then bigger and gold as it thins, then just a glint
        if t < 0.025 {
            star(p, x, y, &self.sp, 1.0, 1.0, [c[4], WHITE, WHITE, WHITE], 1.0, 2.6);
        } else if t < 0.058 {
            star(p, x, y, &self.sp, 1.25, 0.65, [c[2], c[5], c[6], WHITE], 1.0, 2.6);
        } else if t < 0.092 {
            star(p, x, y, &self.sp, 1.4, 0.3, [c[2], c[4], c[5], c[6]], 1.0, 2.0);
        }
        let pop = js::exp(-t / 0.05);
        if pop > 0.02 {
            p.glow(x, y, 30.0, c[4], 0.5 * pop);
            p.glow(x, y, 10.0, WHITE, 0.4 * pop);
        }
        self.lights.draw(p);
    }
}
