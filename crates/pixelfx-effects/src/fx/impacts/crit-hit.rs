// The star, its key frames and the spark spray are adapted from Sprite Fusion's open-source impact
// (https://www.spritefusion.com/pixel-art-vfx/impact), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{broken_ring, ring_r, spike_len, spikes, star, star_r, RingSeg, Spike, SpikeOpts};
use pixelfx::core::bounds::{halo_reach, mote, ray_reach, reach, shard, spark, twinkle, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Critical hit",
        desc: "A critical hit: a jagged starburst slams in white and overshoots, a ring breaks into flying arcs, sparks streak off, shards tumble to the floor under a big flare.",
        tags: &["impact", "hit", "crit", "critical", "combat", "directional", "one-shot"],
        canvas: reach!(extent),
        duration: 0.9,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#2a0510", "#5c0a1c", "#a3142a", "#e0302c", "#ff7a2a", "#ffc23d", "#fff09a", "#ffffff"], "height": 26, "aim": 0.12, "spikes": 14, "arcs": 7, "sparks": 36, "shards": 10, "motes": 12, "glints": 5, "starburst_glow": 1, "ring_glow": 1, "sparks_glow": 1, "seed": 3 }"##,
        controls: &[
            Control { key: "height", label: "Impact height", group: "Starburst", help: "How high above the floor the blow lands.", kind: ControlKind::Num { min: 10.0, max: 60.0, step: 1.0 } },
            Control { key: "aim", label: "Blow angle", group: "Starburst", help: "Direction of the blow in radians; 0 flies right.", kind: ControlKind::Num { min: -0.6, max: 0.6, step: 0.02 } },
            Control { key: "spikes", label: "Star points", group: "Starburst", help: "Spikes of the starburst.", kind: ControlKind::Count { min: 6, max: 24 } },
            Control::glow("starburst_glow", "Starburst"),
            Control { key: "arcs", label: "Ring arcs", group: "Ring", help: "Arcs the shock ring breaks into.", kind: ControlKind::Count { min: 3, max: 12 } },
            Control::glow("ring_glow", "Ring"),
            Control { key: "sparks", label: "Sparks", group: "Sparks", help: "Sparks sprayed along the blow.", kind: ControlKind::Count { min: 1, max: 80 } },
            Control { key: "motes", label: "Light motes", group: "Sparks", help: "Embers of light drifting up and off.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "glints", label: "Glints", group: "Sparks", help: "Glints that pop round the ring after the hit.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control::glow("sparks_glow", "Sparks"),
            Control { key: "shards", label: "Shards", group: "Debris", help: "Bright splinters tumbling to the floor.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "palette", label: "Burst palette", group: "Colour", help: "Starburst colours, dark to bright.", kind: ControlKind::Palette },
        ],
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
// the star's spikes, the two longest grown by `TOP_SCALE`, round a heart of `STAR_HEART`
const SPIKES: SpikeOpts = SpikeOpts { len: [11.0, 15.0], w: [1.8, 2.5], fwd: 1.4, back: 0.6, jag: 0.5, jit: 0.18 };
const TOP_SCALE: f64 = 1.3;
const STAR_HEART: f64 = 2.6;
// the ring swells from `RING.0` by `RING.1`, thickest `RING_TH`, its arcs spread by `ARC_DR` (and `ARC_DR_FWD` along
// the blow) and are `ARC_W.0 + ARC_W.1` wide along it
const RING: (f64, f64) = (10.0, 30.0);
const RING_TH: f64 = 3.6;
const ARC_DR: [f64; 2] = [0.08, 0.4];
const ARC_DR_FWD: f64 = 0.15;
const ARC_W: (f64, f64) = (0.7, 0.5);
// the flare: a level streak `FLARE_L` long and an upright one `FLARE_V` of that, and its width
const FLARE_L: f64 = 64.0;
const FLARE_V: f64 = 0.45;
const FLARE_W: f64 = 1.0;
// the lights that outlast the star: a warm pool and the floor's (radius)
const LIGHTS: [f64; 2] = [84.0, 44.0];
// the pixels the star with its flare, the ring and a spark, mote or glint can put inside one block of the halo's cells
const BURST_PX: f64 = 400.0;
const RING_PX: f64 = 150.0;
const SPARK_PX: f64 = 3.0;
// sparks fan along the blow (or back, `BACK_V` as fast) at `aim ± spread`, pushed up `SPARK_LIFT`
const SPARK_V: [f64; 2] = [170.0, 430.0];
const SPARK_SPREAD: f64 = 0.8;
const BACK_SPREAD: f64 = 0.6;
const BACK_V: f64 = 0.6;
const SPARK_LIFT: f64 = 50.0;
const SPARK_LIFE: [f64; 2] = [0.15, 0.5];
// shards leave at `aim ± SHARD_FAN - SHARD_TURN`, pushed up; motes at `aim - PI / 2 ± MOTE_FAN` from `MOTE_R` out; glints sit
// `GLINT_D` out round the star, squashed to `GLINT_SQUASH`
const SHARD_FAN: f64 = 1.1;
const SHARD_TURN: f64 = 0.35;
const SHARD_V: [f64; 2] = [110.0, 280.0];
const SHARD_LIFT: f64 = 40.0;
const SHARD_LIFE: [f64; 2] = [0.55, 0.85];
const SHARD_S: [f64; 2] = [2.0, 4.5];
const SHARD_G: f64 = 0.8;
const SHARD_DRAG: f64 = 0.7;
const SHARD_BOUNCE: f64 = 0.35;
const MOTE_FAN: f64 = 1.4;
const MOTE_R: f64 = 4.0;
const MOTE_V: [f64; 2] = [35.0, 110.0];
const MOTE_LIFT: f64 = 15.0;
const MOTE_LIFE: [f64; 2] = [0.35, 0.7];
const GLINT_D: [f64; 2] = [14.0, 34.0];
const GLINT_SQUASH: f64 = 0.8;
const GLINT_RISE: f64 = 4.0;
const GLINT_LIFE: [f64; 2] = [0.22, 0.38];
const GLINT_SIZE: [f64; 2] = [1.6, 3.0];

// the star with its flare, the ring, the lights, and what the blow throws: sparks, shards, motes and glints; the
// height of the blow and its angle move them
fn extent(o: &Opts) -> Extent {
    let (c, aim) = (-o.num("height"), o.num("aim"));
    let (bg, rg, sg) = (o.num("starburst_glow"), o.num("ring_glow"), o.num("sparks_glow"));
    let mut e = reach(0.0, c, LIGHTS[0]).union(reach(0.0, -4.0, LIGHTS[1]));
    let mut burst = Extent::ZERO;
    for k in &KEYS {
        burst = burst.union(Extent::point(0.0, c).grow(star_r(spike_len(&SPIKES) * TOP_SCALE, SPIKES.w[1], k.sc, k.th, STAR_HEART)));
    }
    for turn in [0.0, PI] {
        burst = burst.union(ray_reach(0.0, c, [turn; 2], FLARE_L, FLARE_W)).union(ray_reach(0.0, c, [turn + PI / 2.0; 2], FLARE_L * FLARE_V, FLARE_W));
    }
    e = e.union(burst).union(halo_reach(burst, BURST_PX, bg));
    let ring = Extent::point(0.0, c).grow(ring_r(RING.0 + RING.1, ARC_DR[1] + ARC_DR_FWD, RING_TH, ARC_W.0 + ARC_W.1));
    e = e.union(ring).union(halo_reach(ring, RING_PX, rg));
    let fwd = Fly::at(0.0, c, SPARK_LIFE[1]).polar([aim - SPARK_SPREAD, aim + SPARK_SPREAD], SPARK_V).push([0.0; 2], [-SPARK_LIFT; 2]);
    let back = Fly::at(0.0, c, SPARK_LIFE[1]).polar([aim + PI - BACK_SPREAD, aim + PI + BACK_SPREAD], [SPARK_V[0] * BACK_V, SPARK_V[1] * BACK_V]).push([0.0; 2], [-SPARK_LIFT; 2]);
    let shards = Fly::at(0.0, c, SHARD_LIFE[1]).polar([aim - SHARD_FAN - SHARD_TURN, aim + SHARD_FAN - SHARD_TURN], SHARD_V).push([0.0; 2], [-SHARD_LIFT; 2]);
    let motes = Fly::at(0.0, c, MOTE_LIFE[1]).x(-MOTE_R, MOTE_R).y(-MOTE_R, MOTE_R).polar([aim - PI / 2.0 - MOTE_FAN, aim - PI / 2.0 + MOTE_FAN], MOTE_V).push([0.0; 2], [-MOTE_LIFT; 2]);
    let glints = Fly::at(0.0, c, GLINT_LIFE[1]).x(-GLINT_D[1], GLINT_D[1]).y(-GLINT_D[1] * GLINT_SQUASH, GLINT_D[1] * GLINT_SQUASH).speed([0.0; 2], [-GLINT_RISE; 2]);
    let lit = spark(&fwd, 0.0).union(spark(&back, 0.0)).union(mote(&motes, 0.6)).union(twinkle(&glints, GLINT_SIZE[1]));
    e.union(lit).union(halo_reach(lit, SPARK_PX, sg)).union(shard(&shards, SHARD_G, SHARD_DRAG, SHARD_BOUNCE, SHARD_S[1]))
}

// a lens flare: a long level streak, thick and white at the heart, a shorter upright one, on a bed of light
fn flare(p: &mut Painter, x: f64, y: f64, l: f64, k: f64, c: &[u32]) {
    for [dx, dy, len] in [[1.0, 0.0, l], [0.0, 1.0, l * FLARE_V], [0.7, 0.7, l * 0.16], [0.7, -0.7, l * 0.16]] {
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
}

struct CritHit {
    c: Vec<u32>,
    x: f64,
    y: f64,
    ps: Particles,
    bits: Bits,
    lights: Lights,
    bg: f64,
    rg: f64,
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
    let mut sp = spikes(&r, o.num("spikes") as usize, aim, SPIKES);
    let mut order: Vec<usize> = (0..sp.len()).collect();
    order.sort_by(|&a, &b| (sp[b].len - sp[a].len).partial_cmp(&0.0).unwrap());
    for &i in order.iter().take(2) {
        sp[i].len *= TOP_SCALE;
    }
    let n_arcs = o.num("arcs") as usize;
    let segs: Vec<RingSeg> = (0..n_arcs)
        .map(|i| {
            let a = aim + (i as f64 / n_arcs as f64) * TAU;
            let gap = r.range(0.55, 0.85);
            let dr = r.range(ARC_DR[0], ARC_DR[1]) + ARC_DR_FWD * js::max(0.0, js::cos(a - aim));
            RingSeg { a, gap, dr, w: ARC_W.0 + ARC_W.1 * js::max(0.0, js::cos(a - aim)) }
        })
        .collect();

    // the warm pool and the floor's light outlast the star that lit them
    let bg = o.num("starburst_glow");
    lights.add(x, y, LIGHTS[0], c[5], 0.6 * bg, 0.5);
    lights.add(x, -4.0, LIGHTS[1], c[4], 0.3 * bg, 0.45);
    for k in [P::SPARK, P::MOTE, P::STAR] {
        ps.glow[k as usize] = o.num("sparks_glow");
    }
    // sparks: most sprayed on along the blow, a few kicked back
    for _ in 0..o.num("sparks") as usize {
        let back = r.chance(0.22);
        let a = (if back { aim + PI } else { aim }) + r.range(-1.0, 1.0) * (if back { BACK_SPREAD } else { SPARK_SPREAD });
        let v = r.range(SPARK_V[0], SPARK_V[1]) * (if back { BACK_V } else { 1.0 });
        let life = r.range(SPARK_LIFE[0], SPARK_LIFE[1]);
        let delay = if r.chance(0.3) { r.range(0.0, 0.04) } else { 0.0 };
        ps.spawn(P::SPARK, x, y, js::cos(a) * v, js::sin(a) * v - SPARK_LIFT, life, WHITE, 1.0, delay, 0);
    }
    // shards: bright splinters that tumble down, bounce and settle
    for _ in 0..o.num("shards") as usize {
        let a = aim + r.range(-1.0, 1.0) * SHARD_FAN - SHARD_TURN;
        let v = r.range(SHARD_V[0], SHARD_V[1]);
        let life = r.range(SHARD_LIFE[0], SHARD_LIFE[1]);
        let ba = r.range(0.0, TAU);
        let va = r.range(-25.0, 25.0);
        let s = r.range(SHARD_S[0], SHARD_S[1]);
        let col = r.pick(&[c[7], c[6], c[6], c[5]]);
        bits.add(Bit { kind: B::SHARD, x, y, vx: js::cos(a) * v, vy: js::sin(a) * v - SHARD_LIFT, g: SHARD_G, drag: SHARD_DRAG, bounce: SHARD_BOUNCE, life, a: ba, va, s, c: col, ..Bit::default() });
    }
    // embers of light drifting up and off, and glints that pop round the ring after the hit
    for _ in 0..o.num("motes") as usize {
        let a = aim - PI / 2.0 + r.range(-MOTE_FAN, MOTE_FAN);
        let v = r.range(MOTE_V[0], MOTE_V[1]);
        let life = r.range(MOTE_LIFE[0], MOTE_LIFE[1]);
        let col = r.pick(&[c[6], c[5], c[5]]);
        let delay = r.range(0.0, 0.05);
        ps.spawn(P::MOTE, x + js::cos(a) * MOTE_R, y + js::sin(a) * MOTE_R, js::cos(a) * v, js::sin(a) * v - MOTE_LIFT, life, col, 0.6, delay, 0);
    }
    for _ in 0..o.num("glints") as usize {
        let a = r.range(0.0, TAU);
        let d = r.range(GLINT_D[0], GLINT_D[1]);
        let life = r.range(GLINT_LIFE[0], GLINT_LIFE[1]);
        let col = if r.chance(0.5) { c[6] } else { WHITE };
        let size = r.range(GLINT_SIZE[0], GLINT_SIZE[1]);
        let delay = r.range(0.08, 0.32);
        ps.spawn(P::STAR, x + js::cos(a) * d, y + js::sin(a) * d * 0.8, 0.0, -4.0, life, col, size, delay, 0);
    }
    Box::new(CritHit { c, x, y, ps, bits, lights, bg, rg: o.num("ring_glow"), sp, segs, t: 0.0 })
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
            let r = RING.0 + RING.1 * ease::out_cubic(u);
            let brk = smooth(0.12, 0.6, u);
            let th = js::max(1.0, RING_TH * js::pow(1.0 - u, 1.2));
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
            p.glowing(self.rg * (1.0 - u), |p| broken_ring(p, x, y, r, th, &self.segs, brk, c[i], c[js::max(2.0, i as f64 - 2.0) as usize], if u < 0.6 { 1.0 } else { (1.0 - u) / 0.4 }, 1.0, 0.0));
        }
        self.bits.draw(p);
        p.glowing(1.0, |p| self.ps.draw(p, None));
        // the flare blooms as the star collapses
        let f = (t - 0.04) / 0.28;
        if f > 0.0 && f < 1.0 {
            p.glowing(self.bg * (1.0 - f), |p| flare(p, x, y, FLARE_L * js::pow(1.0 - f, 1.3), 1.0 - f, c));
        }
        // the starburst slams in: a white frame, an overshoot, a settle, then it breaks up
        for i in 0..KEYS.len() {
            let next = if i + 1 < KEYS.len() { KEYS[i + 1].t } else { KEY_END };
            if t >= KEYS[i].t && t < next {
                let k = &KEYS[i];
                let cols = [c[k.cols[0]], c[k.cols[1]], c[k.cols[2]], c[k.cols[3]]];
                p.glowing(self.bg, |p| star(p, x, y, &self.sp, k.sc, k.th, cols, k.a, STAR_HEART));
            }
        }
        self.lights.draw(p);
    }
}
