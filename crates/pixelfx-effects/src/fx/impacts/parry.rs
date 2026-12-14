// The star's key frames and the spark spray are adapted from Sprite Fusion's open-source impact
// (https://www.spritefusion.com/pixel-art-vfx/impact), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{broken_ring, ring_r, star, star_r, RingSeg, Spike};
use pixelfx::core::bounds::{halo_reach, mote, ray_reach, reach, spark, twinkle, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Parry",
        desc: "Two blades clash: their edges flash in an X, a white four-point star rings out, a ring breaks into arcs and a fan of gold sparks sprays up and rains down.",
        tags: &["impact", "parry", "block", "clash", "sword", "metal", "sparks", "one-shot"],
        canvas: reach!(extent),
        duration: 1.0,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#2a1a08", "#6a4410", "#b07a1a", "#e8b030", "#ffe066", "#fff6c4", "#ffffff"], "height": 30, "star": 1, "arcs": 6, "sparks": 24, "motes": 8, "glints": 3, "clash_glow": 1, "ring_glow": 1, "sparks_glow": 1, "seed": 11 }"##,
        controls: &[
            Control { key: "height", label: "Clash height", group: "Clash", help: "How high above the floor the blades meet.", kind: ControlKind::Num { min: 12.0, max: 60.0, step: 1.0 } },
            Control { key: "star", label: "Star size", group: "Clash", help: "Length of the four-point star's arms.", kind: ControlKind::Num { min: 0.5, max: 1.8, step: 0.05 } },
            Control::glow("clash_glow", "Clash"),
            Control { key: "arcs", label: "Ring arcs", group: "Ring", help: "Arcs the ring breaks into.", kind: ControlKind::Count { min: 3, max: 12 } },
            Control::glow("ring_glow", "Ring"),
            Control { key: "sparks", label: "Sparks", group: "Sparks", help: "Gold sparks fanned up that rain down.", kind: ControlKind::Count { min: 1, max: 60 } },
            Control { key: "motes", label: "Light motes", group: "Sparks", help: "Motes of light drifting off the clash.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "glints", label: "Glints", group: "Sparks", help: "Glints that pop round the star after the clash.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control::glow("sparks_glow", "Sparks"),
            Control { key: "palette", label: "Spark palette", group: "Colour", help: "Spark and flash colours, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

// the star: eight arms, length ranges (long on the axes, short between) and half-widths; it is drawn in three beats
// of (scale, thickness, heart radius)
fn arm(i: usize) -> ([f64; 2], f64) {
    if i % 2 == 1 {
        ([6.0, 8.0], 1.2)
    } else if i.is_multiple_of(4) {
        ([19.0, 22.0], 2.2)
    } else {
        ([14.0, 17.0], 2.2)
    }
}
const ARM_TILT: f64 = 0.04;
const STAR_BEATS: [(f64, f64, f64); 3] = [(1.0, 1.0, 2.6), (1.25, 0.65, 2.6), (1.4, 0.3, 2.0)];
// the ring swells from RING.0 by RING.1, its arcs spread by up to `ARC_DR`, thickest `RING_TH`
const RING: (f64, f64) = (8.0, 24.0);
const ARC_DR: [f64; 2] = [0.1, 0.35];
const RING_TH: f64 = 2.6;
// the two edges that met, as an angle and its jitter; they flash this long, then this long
const EDGES: [f64; 2] = [-0.62, PI + 0.62];
const EDGE_JIT: f64 = 0.08;
const EDGE_L: [f64; 2] = [26.0, 32.0];
// the light round the clash (radius) that outlasts the flash, and the pixels the star with its edges, the ring and a
// spark can put inside one block of the halo's cells
const LIGHT: f64 = 60.0;
const CLASH_PX: f64 = 250.0;
const RING_PX: f64 = 120.0;
const SPARK_PX: f64 = 3.0;
// sparks fan up from `x ± SPARK_X`, motes spray all round, glints pop round the star
const SPARK_FAN: [f64; 2] = [0.3, 1.3];
const SPARK_V: [f64; 2] = [130.0, 290.0];
const SPARK_X: [f64; 2] = [1.0, 3.0];
const SPARK_LIFE: [f64; 2] = [0.45, 0.85];
const MOTE_V: [f64; 2] = [40.0, 110.0];
const MOTE_LIFT: f64 = 20.0;
const MOTE_LIFE: [f64; 2] = [0.3, 0.55];
const GLINT_D: [f64; 2] = [12.0, 26.0];
const GLINT_LIFE: [f64; 2] = [0.22, 0.34];
const GLINT_SIZE: [f64; 2] = [1.6, 2.6];

// the star, ring, edges and light round the clash, and the sparks, motes and glints it throws
fn extent(o: &Opts) -> Extent {
    let (c, sz) = (-o.num("height"), o.num("star"));
    let (cg, rg, sg) = (o.num("clash_glow"), o.num("ring_glow"), o.num("sparks_glow"));
    let mut clash = Extent::ZERO;
    for &(sc, th, heart) in &STAR_BEATS {
        clash = clash.union(Extent::point(0.0, c).grow(star_r(0.0, 0.0, sc, th, heart)));
        for i in 0..8 {
            let (len, w) = arm(i);
            let a = i as f64 * PI / 4.0;
            clash = clash.union(ray_reach(0.0, c, [a - ARM_TILT, a + ARM_TILT], len[1] * sz * sc, w * th + 0.8));
        }
    }
    for a in EDGES {
        for turn in [0.0, PI] {
            clash = clash.union(ray_reach(0.0, c, [a + turn - EDGE_JIT, a + turn + EDGE_JIT], EDGE_L[1], 1.0));
        }
    }
    let ring = Extent::point(0.0, c).grow(ring_r(RING.0 + RING.1, ARC_DR[1], RING_TH, 1.0));
    let e = reach(0.0, c, LIGHT).union(clash).union(halo_reach(clash, CLASH_PX, cg)).union(ring).union(halo_reach(ring, RING_PX, rg));
    let fan = Fly::at(0.0, c, SPARK_LIFE[1]).x(-SPARK_X[1], SPARK_X[1]).polar([-PI / 2.0 - SPARK_FAN[1], -PI / 2.0 + SPARK_FAN[1]], SPARK_V);
    let motes = Fly::at(0.0, c, MOTE_LIFE[1]).polar([0.0, TAU], MOTE_V).push([0.0; 2], [-MOTE_LIFT; 2]);
    let glints = Fly::at(0.0, c, GLINT_LIFE[1]).x(-GLINT_D[1], GLINT_D[1]).y(-GLINT_D[1], GLINT_D[1]).speed([0.0; 2], [-3.0; 2]);
    let lit = spark(&fan, 0.0).union(mote(&motes, 0.6)).union(twinkle(&glints, GLINT_SIZE[1]));
    e.union(lit).union(halo_reach(lit, SPARK_PX, sg))
}

struct Parry {
    c: Vec<u32>,
    x: f64,
    y: f64,
    ps: Particles,
    lights: Lights,
    cg: f64,
    rg: f64,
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
        let a = (i as f64 * PI) / 4.0 + r.range(-ARM_TILT, ARM_TILT);
        let (len, w) = arm(i);
        let len = r.range(len[0], len[1]);
        sp.push(Spike { a, len: len * sz, w });
    }
    let n_arcs = o.num("arcs") as usize;
    let segs: Vec<RingSeg> = (0..n_arcs)
        .map(|i| {
            let a = (i as f64 / n_arcs as f64) * TAU + r.range(-0.1, 0.1);
            let gap = r.range(0.55, 0.8);
            let dr = r.range(ARC_DR[0], ARC_DR[1]);
            RingSeg { a, gap, dr, w: 1.0 }
        })
        .collect();
    // the two edges that met: lines crossing in an X
    let e0 = EDGES[0] + r.range(-EDGE_JIT, EDGE_JIT);
    let e1 = EDGES[1] + r.range(-EDGE_JIT, EDGE_JIT);

    // the light round the clash outlasts the flash that lit it
    let (cg, rg) = (o.num("clash_glow"), o.num("ring_glow"));
    lights.add(x, y, LIGHT, c[4], 0.65 * cg, 0.4);
    for k in [P::SPARK, P::MOTE, P::STAR] {
        ps.glow[k as usize] = o.num("sparks_glow");
    }
    // the fan: sparks thrown up and out to both sides, arcing over and raining down to bounce on the floor
    for i in 0..o.num("sparks") as usize {
        let s = if i % 2 == 1 { 1.0 } else { -1.0 };
        let a = -PI / 2.0 + s * r.range(SPARK_FAN[0], SPARK_FAN[1]);
        let v = r.range(SPARK_V[0], SPARK_V[1]);
        let px = x + s * r.range(SPARK_X[0], SPARK_X[1]);
        let life = r.range(SPARK_LIFE[0], SPARK_LIFE[1]);
        let delay = if i > 17 { r.range(0.02, 0.07) } else { 0.0 };
        ps.spawn(P::SPARK, px, y, js::cos(a) * v, js::sin(a) * v, life, WHITE, 1.0, delay, 0);
    }
    for _ in 0..o.num("motes") as usize {
        let a = r.range(0.0, TAU);
        let v = r.range(MOTE_V[0], MOTE_V[1]);
        let life = r.range(MOTE_LIFE[0], MOTE_LIFE[1]);
        let col = r.pick(&[c[5], c[6]]);
        let delay = r.range(0.0, 0.04);
        ps.spawn(P::MOTE, x, y, js::cos(a) * v, js::sin(a) * v - MOTE_LIFT, life, col, 0.6, delay, 0);
    }
    for _ in 0..o.num("glints") as usize {
        let a = r.range(0.0, TAU);
        let d = r.range(GLINT_D[0], GLINT_D[1]);
        let life = r.range(GLINT_LIFE[0], GLINT_LIFE[1]);
        let size = r.range(GLINT_SIZE[0], GLINT_SIZE[1]);
        let delay = r.range(0.1, 0.3);
        ps.spawn(P::STAR, x + js::cos(a) * d, y + js::sin(a) * d, 0.0, -3.0, life, WHITE, size, delay, 0);
    }
    Box::new(Parry { c, x, y, ps, lights, cg, rg, sp, segs, edges: [e0, e1], t: 0.0 })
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
            let r = RING.0 + RING.1 * ease::out_cubic(u);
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
            p.glowing(self.rg * (1.0 - u), |p| broken_ring(p, x, y, r, js::max(1.0, RING_TH * js::pow(1.0 - u, 1.2)), &self.segs, brk, c[i], c[js::max(2.0, i as f64 - 2.0) as usize], if u < 0.6 { 1.0 } else { (1.0 - u) / 0.4 }, 1.0, 0.0));
        }
        p.glowing(1.0, |p| self.ps.draw(p, None));
        // the edges flash where they met
        if t < 0.058 {
            p.glowing(self.cg, |p| {
                for &a in &self.edges {
                    let ca = js::cos(a);
                    let sa = js::sin(a);
                    let l: f64 = if t < 0.025 { EDGE_L[0] } else { EDGE_L[1] };
                    let k = if t < 0.025 { 1.0 } else { 0.6 };
                    let mut d = -l;
                    while d <= l {
                        let q = d.abs() / l;
                        p.dot(x + ca * d, y + sa * d, if q < 0.4 { WHITE } else if q < 0.75 { c[5] } else { c[4] }, if q < 0.6 { 1.0 } else { k * (1.3 - q) });
                        d += 0.5;
                    }
                }
            });
        }
        // the star: white, then bigger and gold as it thins, then just a glint
        p.glowing(self.cg, |p| {
            if t < 0.025 {
                star(p, x, y, &self.sp, STAR_BEATS[0].0, STAR_BEATS[0].1, [c[4], WHITE, WHITE, WHITE], 1.0, STAR_BEATS[0].2);
            } else if t < 0.058 {
                star(p, x, y, &self.sp, STAR_BEATS[1].0, STAR_BEATS[1].1, [c[2], c[5], c[6], WHITE], 1.0, STAR_BEATS[1].2);
            } else if t < 0.092 {
                star(p, x, y, &self.sp, STAR_BEATS[2].0, STAR_BEATS[2].1, [c[2], c[4], c[5], c[6]], 1.0, STAR_BEATS[2].2);
            }
        });
        self.lights.draw(p);
    }
}
