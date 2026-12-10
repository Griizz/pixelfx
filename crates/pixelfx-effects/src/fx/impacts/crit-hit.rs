// The star, its key frames and the spark spray are adapted from Sprite Fusion's open-source impact
// (https://www.spritefusion.com/pixel-art-vfx/impact), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{broken_ring, spikes, star, RingSeg, Spike, SpikeOpts};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Critical hit",
        desc: "A critical hit: a jagged starburst slams in white and overshoots, a ring breaks into flying arcs, sparks streak off, shards tumble to the floor under a big flare.",
        tags: &["impact", "hit", "crit", "critical", "combat", "directional", "one-shot"],
        size: [216.0, 136.0],
        origin: [84.0, 106.0],
        duration: 0.9,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#2a0510", "#5c0a1c", "#a3142a", "#e0302c", "#ff7a2a", "#ffc23d", "#fff09a", "#ffffff"], "height": 26, "aim": 0.12, "spikes": 14, "arcs": 7, "sparks": 36, "shards": 10, "motes": 12, "glints": 5, "seed": 3 }"##,
        controls: &[
            Control { key: "height", label: "Impact height", group: "Starburst", help: "How high above the floor the blow lands.", kind: ControlKind::Num { min: 10.0, max: 60.0, step: 1.0 } },
            Control { key: "aim", label: "Blow angle", group: "Starburst", help: "Direction of the blow in radians; 0 flies right.", kind: ControlKind::Num { min: -0.6, max: 0.6, step: 0.02 } },
            Control { key: "spikes", label: "Star points", group: "Starburst", help: "Spikes of the starburst.", kind: ControlKind::Count { min: 6, max: 24 } },
            Control { key: "arcs", label: "Ring arcs", group: "Ring", help: "Arcs the shock ring breaks into.", kind: ControlKind::Count { min: 3, max: 12 } },
            Control { key: "sparks", label: "Sparks", group: "Sparks", help: "Sparks sprayed along the blow.", kind: ControlKind::Count { min: 1, max: 80 } },
            Control { key: "motes", label: "Light motes", group: "Sparks", help: "Embers of light drifting up and off.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "glints", label: "Glints", group: "Sparks", help: "Glints that pop round the ring after the hit.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "shards", label: "Shards", group: "Debris", help: "Bright splinters tumbling to the floor.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "palette", label: "Burst palette", group: "Colour", help: "Starburst colours, dark to bright.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

// the star's key frames: [from t, scale, thickness, alpha, colors (rim, body, inner, core) as steps of the ramp]
struct KeyF {
    t: f64,
    sc: f64,
    th: f64,
    a: f64,
    cols: [usize; 4],
}
const KEYS: [KeyF; 4] = [
    KeyF { t: 0.0, sc: 1.0, th: 1.0, a: 1.0, cols: [6, 7, 7, 7] },
    KeyF { t: 0.025, sc: 1.3, th: 1.0, a: 1.0, cols: [2, 5, 6, 7] },
    KeyF { t: 0.058, sc: 1.05, th: 0.72, a: 1.0, cols: [2, 4, 5, 6] },
    KeyF { t: 0.092, sc: 1.22, th: 0.3, a: 1.0, cols: [1, 2, 3, 4] },
];
const KEY_END: f64 = 0.125;

// a lens flare: a long level streak, thick and white at the heart, a shorter upright one, on a bed of light
fn flare(p: &mut Painter, x: f64, y: f64, l: f64, k: f64, c: &[u32]) {
    for [dx, dy, len] in [[1.0, 0.0, l], [0.0, 1.0, l * 0.45], [0.7, 0.7, l * 0.16], [0.7, -0.7, l * 0.16]] {
        for s in [-1.0, 1.0] {
            let mut d = 1.0;
            while d <= len {
                let u = d / len;
                let a = if u < 0.7 { 1.0 } else { k * (1.6 - u) };
                p.dot(x + s * dx * d, y + s * dy * d, if u < 0.35 { WHITE } else if u < 0.7 { c[6] } else { c[5] }, a);
                if dy == 0.0 && u < 0.42 {
                    for e in [-1.0, 1.0] {
                        p.dot(x + s * d, y + e, if u < 0.2 { c[6] } else { c[5] }, if u < 0.3 { 1.0 } else { k });
                    }
                }
                d += 1.0;
            }
        }
    }
    p.glow_line(x - l, y, x + l, y, 6.0, c[6], 0.5 * k);
    p.glow_line(x, y - l * 0.45, x, y + l * 0.45, 4.0, c[6], 0.3 * k);
}

struct CritHit {
    c: Vec<u32>,
    x: f64,
    y: f64,
    ps: Particles,
    bits: Bits,
    lights: Lights,
    sp: Vec<Spike>,
    segs: Vec<RingSeg>,
    t: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let (x, y, aim) = (0.0, -o.num("height"), o.num("aim"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[7], c[6], c[5], c[3]]), ..Default::default() });
    let mut bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    let mut lights = Lights::new();
    let mut sp = spikes(&r, o.num("spikes") as usize, aim, SpikeOpts { len: [11.0, 15.0], w: [1.8, 2.5], fwd: 1.4, back: 0.6, jag: 0.5, ..SpikeOpts::default() });
    let mut order: Vec<usize> = (0..sp.len()).collect();
    order.sort_by(|&a, &b| (sp[b].len - sp[a].len).partial_cmp(&0.0).unwrap());
    for &i in order.iter().take(2) {
        sp[i].len *= 1.3;
    }
    let n_arcs = o.num("arcs") as usize;
    let segs: Vec<RingSeg> = (0..n_arcs)
        .map(|i| {
            let a = aim + (i as f64 / n_arcs as f64) * TAU;
            let gap = r.range(0.55, 0.85);
            let dr = r.range(0.08, 0.4) + 0.15 * js::max(0.0, js::cos(a - aim));
            RingSeg { a, gap, dr, w: 0.7 + 0.5 * js::max(0.0, js::cos(a - aim)) }
        })
        .collect();

    lights.add(x, y, 84.0, c[5], 0.6, 0.5);
    lights.add(x, y, 30.0, WHITE, 0.7, 0.1);
    lights.add(x, -4.0, 44.0, c[4], 0.3, 0.45);
    // sparks: most sprayed on along the blow, a few kicked back
    for _ in 0..o.num("sparks") as usize {
        let back = r.chance(0.22);
        let a = (if back { aim + PI } else { aim }) + r.range(-1.0, 1.0) * (if back { 0.6 } else { 0.8 });
        let v = r.range(170.0, 430.0) * (if back { 0.6 } else { 1.0 });
        let life = r.range(0.15, 0.5);
        let delay = if r.chance(0.3) { r.range(0.0, 0.04) } else { 0.0 };
        ps.spawn(P::SPARK, x, y, js::cos(a) * v, js::sin(a) * v - 50.0, life, WHITE, 1.0, delay, 0);
    }
    // shards: bright splinters that tumble down, bounce and settle
    for _ in 0..o.num("shards") as usize {
        let a = aim + r.range(-1.0, 1.0) * 1.1 - 0.35;
        let v = r.range(110.0, 280.0);
        let life = r.range(0.55, 0.85);
        let ba = r.range(0.0, TAU);
        let va = r.range(-25.0, 25.0);
        let s = r.range(2.0, 4.5);
        let col = r.pick(&[c[7], c[6], c[6], c[5]]);
        bits.add(Bit { kind: B::SHARD, x, y, vx: js::cos(a) * v, vy: js::sin(a) * v - 40.0, g: 0.8, drag: 0.7, bounce: 0.35, life, a: ba, va, s, c: col, ..Bit::default() });
    }
    // embers of light drifting up and off, and glints that pop round the ring after the hit
    for _ in 0..o.num("motes") as usize {
        let a = aim - PI / 2.0 + r.range(-1.4, 1.4);
        let v = r.range(35.0, 110.0);
        let life = r.range(0.35, 0.7);
        let col = r.pick(&[c[6], c[5], c[5]]);
        let delay = r.range(0.0, 0.05);
        ps.spawn(P::MOTE, x + js::cos(a) * 4.0, y + js::sin(a) * 4.0, js::cos(a) * v, js::sin(a) * v - 15.0, life, col, 0.6, delay, 0);
    }
    for _ in 0..o.num("glints") as usize {
        let a = r.range(0.0, TAU);
        let d = r.range(14.0, 34.0);
        let life = r.range(0.22, 0.38);
        let col = if r.chance(0.5) { c[6] } else { WHITE };
        let size = r.range(1.6, 3.0);
        let delay = r.range(0.08, 0.32);
        ps.spawn(P::STAR, x + js::cos(a) * d, y + js::sin(a) * d * 0.8, 0.0, -4.0, life, col, size, delay, 0);
    }
    Box::new(CritHit { c, x, y, ps, bits, lights, sp, segs, t: 0.0 })
}

impl Sim for CritHit {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        self.ps.update(dt);
        self.bits.update(dt);
        self.lights.update(dt);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, x, y, t) = (&self.c, self.x, self.y, self.t);
        // the ring: it swells off the star, then breaks into arcs that fly on and cool
        let u = clamp01((t - 0.03) / 0.37);
        if t >= 0.03 && u < 1.0 {
            let r = 10.0 + 30.0 * ease::out_cubic(u);
            let brk = smooth(0.12, 0.6, u);
            let th = js::max(1.0, 3.6 * js::pow(1.0 - u, 1.2));
            let i: usize = if u < 0.12 {
                7
            } else if u < 0.3 {
                6
            } else if u < 0.5 {
                5
            } else if u < 0.75 {
                4
            } else {
                3
            };
            broken_ring(p, x, y, r, th, &self.segs, brk, c[i], c[js::max(2.0, i as f64 - 2.0) as usize], if u < 0.6 { 1.0 } else { (1.0 - u) / 0.4 }, 1.0, 0.0);
            if u < 0.6 {
                p.glow_ring(x, y, r, 6.0, c[5], 0.35 * js::pow(1.0 - u / 0.6, 2.0));
            }
        }
        self.bits.draw(p);
        self.ps.draw(p, None);
        // the flare blooms as the star collapses
        let f = (t - 0.04) / 0.28;
        if f > 0.0 && f < 1.0 {
            flare(p, x, y, 64.0 * js::pow(1.0 - f, 1.3), 1.0 - f, c);
            p.glow(x, y, 56.0, c[5], 0.4 * (1.0 - f));
        }
        // the starburst slams in: a white frame, an overshoot, a settle, then it breaks up
        for i in 0..KEYS.len() {
            let next = if i + 1 < KEYS.len() { KEYS[i + 1].t } else { KEY_END };
            if t >= KEYS[i].t && t < next {
                let k = &KEYS[i];
                let cols = [c[k.cols[0]], c[k.cols[1]], c[k.cols[2]], c[k.cols[3]]];
                star(p, x, y, &self.sp, k.sc, k.th, cols, k.a, 2.6);
            }
        }
        let pop = js::exp(-t / 0.05);
        if pop > 0.02 {
            p.glow(x, y, 44.0, c[5], 0.4 * pop);
            p.glow(x, y, 12.0, WHITE, 0.6 * pop);
        }
        self.lights.draw(p);
    }
}
