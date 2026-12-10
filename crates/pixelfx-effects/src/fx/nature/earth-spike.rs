// The eruption (a spike punching up with overshoot and a white frame, a burst of debris, mist and glints, then
// breaking into tumbling pieces) is adapted from Sprite Fusion's open-source ice spikes, and the grit and
// rolling dust from his explosion (https://www.spritefusion.com/pixel-art-vfx/ice), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{draw_rock, draw_spike, floor_crack, spike_crack, spike_look, stone_shape, SpikeLook, SpikeOpts};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

const DUR: f64 = 3.4;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Earth spike",
        desc: "The floor cracks with light and heaves, a faceted stone spike rams up with two side shards in a burst of chips, grit and dust; rubble rains, then it splits and crumbles.",
        tags: &["nature", "earth", "stone", "spike", "ground", "attack", "one-shot"],
        size: [272.0, 150.0],
        origin: [136.0, 132.0],
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#120c0c", "#251917", "#3b2a24", "#553d31", "#715440", "#8f6e52", "#b8966e", "#e6d0a8"],
            "glow": ["#4a1a0c", "#a8401a", "#ff8a2a", "#ffd27a", "#fff4d0"],
            "height": 62,
            "girth": 1,
            "shards": true,
            "debris": 1,
            "rain": 14,
            "seed": 5
        }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        steps: &[("girth", Step::Num(0.05)), ("debris", Step::Num(0.1))],
        controls: &[
            Control { key: "height", label: "Spike height", group: "Spike", help: "How tall the main spike rams up.", kind: ControlKind::Num { min: 30.0, max: 90.0, step: 1.0 } },
            Control { key: "girth", label: "Spike width", group: "Spike", help: "How thick the spike is at its base.", kind: ControlKind::Num { min: 0.6, max: 1.5, step: 0.05 } },
            Control { key: "shards", label: "Side shards", group: "Spike", help: "Whether two smaller shards ram up beside it.", kind: ControlKind::Flag },
            Control { key: "debris", label: "Debris amount", group: "Debris", help: "Scales the chips, grit and dust thrown up.", kind: ControlKind::Num { min: 0.2, max: 2.5, step: 0.1 } },
            Control { key: "rain", label: "Falling rubble", group: "Debris", help: "Bits of rubble raining back down.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "palette", label: "Stone colours", group: "Colour", help: "Ramp of the stone, dark to bright.", kind: ControlKind::Palette },
            Control { key: "glow", label: "Crack glow colours", group: "Colour", help: "Ramp of the glowing cracks and sparks.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const UP: f64 = 0.34;
const RISE: f64 = 0.09;
const CRACK: f64 = 1.18;
const SPLIT: f64 = 1.5;
const PART: f64 = 0.1;
const FALL: f64 = 0.42;
const SINK: f64 = 0.55;

struct Spike {
    x: f64,
    h: f64,
    w: f64,
    lean: f64,
    at: f64,
    split: f64,
    back: bool,
    main: bool,
    look: SpikeLook,
    cracks: Vec<Vec<[f64; 2]>>,
    up: bool,
    split0: bool,
    cut: f64,
    top: f64,
}

struct Slab {
    x: f64,
    pts: Vec<[f64; 2]>,
    s: f64,
    a: f64,
}

struct EarthSpike {
    s: Vec<u32>,
    g: Vec<u32>,
    r: Rng,
    hh: f64,
    debris: f64,
    rain: usize,
    dust: u32,
    dust2: u32,
    ps: Particles,
    bits: Bits,
    // JS spreads `pts` and sets `dusted` on each bit; kept alongside, dropped with them
    extra: Vec<(Vec<[f64; 2]>, bool)>,
    lights: Lights,
    spikes: Vec<Spike>,
    cracks: Vec<Vec<[f64; 2]>>,
    slabs: Vec<Slab>,
    t: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let s = fit(&o.ramp("palette"), 8);
    let g = fit(&o.ramp("glow"), 5);
    let r = Rng::new(o.num("seed"));
    let hh = o.num("height");
    let (girth, shards, debris, rain) = (o.num("girth"), o.flag("shards"), o.num("debris"), o.num("rain") as usize);
    let dust = mix(s[6], hex("#8c8494"), 0.45);
    let dust2 = mix(s[5], hex("#6c6474"), 0.4);
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![g[4], g[3], g[2], g[1]]), ..Default::default() });
    let bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    // the spike and two side shards leaning away from it, each with its own chips, strata and cracks
    let l0 = -hh * r.range(0.13, 0.18);
    let l1 = hh * r.range(0.11, 0.15);
    let l2 = r.range(-2.0, 2.0);
    let defs = [
        (-hh * 0.17, hh * 0.52, hh * 0.22 * girth, l0, UP + 0.045, SPLIT - 0.1, true, false),
        (hh * 0.18, hh * 0.4, hh * 0.2 * girth, l1, UP + 0.085, SPLIT + 0.08, false, false),
        (0.0, hh, hh * 0.36 * girth, l2, UP, SPLIT, false, true),
    ];
    let mut spikes = Vec::new();
    for (x, h, w, lean, at, split, back, main) in defs {
        if !main && !shards {
            continue;
        }
        let look = spike_look(&r);
        let (a0, b0) = (r.range(0.04, 0.16), r.range(-0.6, -0.1));
        let c0 = spike_crack(&r, a0, b0, 1.0);
        let (a1, b1) = (r.range(0.22, 0.4), r.range(0.1, 0.6));
        let c1 = spike_crack(&r, a1, b1, -1.0);
        let (a2, b2, d2) = (r.range(0.42, 0.58), r.range(-0.4, 0.4), r.sign());
        let c2 = spike_crack(&r, a2, b2, d2);
        let cut = r.range(0.24, 0.32);
        spikes.push(Spike { x, h, w, lean, at, split, back, main, look, cracks: vec![c0, c1, c2], up: false, split0: false, cut, top: 1.0 });
    }
    let mut cracks = Vec::new();
    for (side, a, b) in [(-1.0, 34.0, 44.0), (1.0, 34.0, 44.0), (-1.0, 14.0, 20.0), (1.0, 14.0, 20.0)] {
        let len = r.range(a, b);
        cracks.push(floor_crack(&r, side, len));
    }
    let slabs = [-1.0, 1.0]
        .iter()
        .map(|&sd| {
            let x = sd * r.range(13.0, 16.0);
            let ss = r.range(5.5, 7.0);
            let a = sd * r.range(0.45, 0.65);
            Slab { x, pts: vec![[-1.2, -0.32], [1.1, -0.42], [1.2, 0.36], [-1.1, 0.4]], s: ss, a }
        })
        .collect();
    Box::new(EarthSpike { s, g, r, hh, debris, rain, dust, dust2, ps, bits, extra: Vec::new(), lights: Lights::new(), spikes, cracks, slabs, t: 0.0 })
}

impl EarthSpike {
    fn rock(&mut self, b: Bit) {
        let pts = stone_shape(&self.r, None);
        self.bits.add(b);
        self.extra.push((pts, false));
    }
    fn grown(&self, s: &Spike) -> f64 {
        if self.t < s.at {
            0.0
        } else {
            ease::out_back_s(clamp01((self.t - s.at) / RISE), 2.2)
        }
    }
    fn open(&self) -> f64 {
        ease::out_cubic(clamp01((self.t - 0.02) / 0.24))
    }
    fn heat(&self) -> f64 {
        let t = self.t;
        if t < UP {
            smooth(0.0, UP, t)
        } else {
            1.0 - smooth(UP, UP + 0.9, t)
        }
    }
    // after the split the halves part, tip outwards and come down from the top as rubble
    fn gap(&self, s: &Spike) -> f64 {
        smooth(s.split, s.split + PART, self.t) * (if s.main { 3.0 } else { 2.0 })
    }
    fn tip(&self, s: &Spike) -> f64 {
        smooth(s.split, s.split + PART + FALL, self.t) * 0.12 * s.h
    }
    fn top_at(&self, s: &Spike) -> f64 {
        lerp(1.0, s.cut, ease::in_quad(clamp01((self.t - s.split - 0.04) / FALL)))
    }

    fn erupt(&mut self, si: usize) {
        let (sx, sh, sw, main) = (self.spikes[si].x, self.spikes[si].h, self.spikes[si].w, self.spikes[si].main);
        let (s, g, r) = (self.s.clone(), self.g.clone(), self.r.clone());
        let (dust, dust2) = (self.dust, self.dust2);
        let k = sh / self.hh;
        let deb = self.debris;
        self.lights.add(sx, -sh * 0.4, 30.0 * k + 14.0, WHITE, 0.5 * k + 0.1, 0.1);
        self.lights.add(sx, -10.0, 60.0 * k + 20.0, g[2], 0.34 * k, 0.5);
        let mut i = 0.0;
        while i < js::round(16.0 * k * deb) + 3.0 {
            let a = -PI / 2.0 + r.range(-1.1, 1.1);
            let sp = r.range(140.0, 360.0) * (0.6 + 0.4 * k);
            let b = Bit {
                kind: B::CHUNK,
                x: sx + r.range(-sw / 3.0, sw / 3.0),
                y: -r.range(1.0, 6.0),
                vx: js::cos(a) * sp,
                vy: js::sin(a) * sp,
                g: 1.0,
                drag: 0.35,
                bounce: 0.32,
                life: r.range(1.4, 2.4),
                a: r.range(0.0, TAU),
                va: r.range(-14.0, 14.0),
                s: r.range(1.6, 3.8) * (0.6 + 0.4 * k),
                ..Bit::default()
            };
            self.rock(b);
            i += 1.0;
        }
        let mut i = 0.0;
        while i < js::round(55.0 * k * deb) + 10.0 {
            let u = r.range(-1.0, 1.0);
            let a = -PI / 2.0 + u * 0.9;
            let sp = r.range(90.0, 330.0) * (1.0 - 0.35 * u.abs());
            let life = r.range(1.0, 2.0);
            let col = r.pick(&[s[6], s[5], s[4], s[4], s[3]]);
            let size = if r.chance(0.4) { 2.0 } else { 1.0 };
            self.ps.spawn(P::GRIT, sx + u * sw * 0.4, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, col, size, 0.0, 0);
            i += 1.0;
        }
        let mut i = 0.0;
        while i < js::round(9.0 * k) + 2.0 {
            let a = -PI / 2.0 + r.range(-1.2, 1.2);
            let sp = r.range(160.0, 380.0);
            let y = -r.range(2.0, 10.0);
            let life = r.range(0.15, 0.4);
            self.ps.spawn(P::SPARK, sx, y, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            i += 1.0;
        }
        // dust: a low skirt rolling out both ways, a few puffs hanging round the base
        let mut i = 0.0;
        while i < js::round(10.0 * k * deb) + 3.0 {
            let sd = r.sign();
            let x = sx + sd * r.range(2.0, 10.0);
            let y = -r.range(1.0, 4.0);
            let vx = sd * r.range(50.0, 170.0) * (0.5 + 0.5 * k);
            let vy = -r.range(3.0, 16.0);
            let life = r.range(0.9, 1.6);
            let col = if r.chance(0.5) { dust } else { dust2 };
            let size = r.range(3.0, 5.5) * (0.6 + 0.4 * k);
            let delay = r.range(0.0, 0.05);
            self.ps.spawn(P::SMOKE, x, y, vx, vy, life, col, size, delay, PF::BIG);
            i += 1.0;
        }
        let mut i = 0.0;
        while i < js::round(14.0 * k * deb) + 4.0 {
            let sd = r.sign();
            let x = sx + sd * r.range(0.0, 8.0);
            let y = -r.range(0.0, 3.0);
            let vx = sd * r.range(40.0, 160.0);
            let vy = -r.range(2.0, 20.0);
            let life = r.range(0.5, 1.0);
            let col = if r.chance(0.5) { dust } else { dust2 };
            let size = r.range(1.5, 3.2);
            self.ps.spawn(P::DUST, x, y, vx, vy, life, col, size, 0.0, 0);
            i += 1.0;
        }
        let mut i = 0.0;
        while i < js::round(3.0 * k) + 1.0 {
            let x = sx + r.range(-6.0, 6.0);
            let y = -r.range(2.0, 12.0);
            let vx = r.range(-20.0, 20.0);
            let vy = -r.range(15.0, 45.0);
            let life = r.range(1.0, 1.6);
            let size = r.range(4.0, 6.0) * k + 2.0;
            let delay = r.range(0.02, 0.12);
            self.ps.spawn(P::SMOKE, x, y, vx, vy, life, dust, size, delay, PF::BIG);
            i += 1.0;
        }
        if main {
            for _ in 0..3 {
                let x = sx + r.range(-5.0, 5.0);
                let y = -r.range(10.0, sh * 0.9);
                let life = r.range(0.25, 0.5);
                let size = r.range(1.0, 2.2);
                let delay = r.range(0.1, 0.4);
                self.ps.spawn(P::STAR, x, y, 0.0, -3.0, life, s[7], size, delay, 0);
            }
            // rubble that went up high comes raining back down
            for _ in 0..self.rain {
                let x = r.range(-60.0, 60.0);
                let y = -r.range(110.0, 125.0);
                let vx = r.range(-15.0, 15.0);
                let vy = r.range(10.0, 60.0);
                let life = r.range(1.2, 1.8);
                let col = r.pick(&[s[5], s[4], s[3]]);
                let size = if r.chance(0.35) { 2.0 } else { 1.0 };
                let delay = r.range(0.25, 0.9);
                self.ps.spawn(P::GRIT, x, y, vx, vy, life, col, size, delay, 0);
            }
        }
    }

    // one band of a spike, u0..u1, breaks off both halves into rubble that drops and tumbles
    fn crumble(&mut self, si: usize, u0: f64, u1: f64) {
        let t = self.t;
        let (s, r) = (self.s.clone(), self.r.clone());
        let dust = self.dust;
        let g = self.gap(&self.spikes[si]);
        let tp = self.tip(&self.spikes[si]);
        let (sx, sh, sw, lean) = (self.spikes[si].x, self.spikes[si].h, self.spikes[si].w, self.spikes[si].lean);
        for half in [-1.0, 1.0] {
            let u = (u0 + u1) / 2.0;
            let hw = (sw / 2.0) * js::pow(1.0 - u, 0.85);
            let x = sx + lean * u + half * (g / 2.0 + hw * 0.45 + tp * u);
            let y = -u * sh;
            if hw < 0.8 && half > 0.0 {
                continue;
            }
            let b = Bit {
                kind: B::CHUNK,
                x,
                y,
                vx: half * r.range(8.0, 40.0) + lean * 0.6,
                vy: -r.range(0.0, 50.0),
                g: 1.0,
                drag: 0.3,
                bounce: 0.3,
                life: js::min(r.range(1.1, 1.6), DUR - 0.15 - t),
                a: r.range(0.0, TAU),
                va: r.range(-8.0, 8.0),
                s: clamp(hw * 0.62, 1.6, 4.8),
                ..Bit::default()
            };
            self.rock(b);
            for _ in 0..3 {
                let px = x + r.range(-2.0, 2.0);
                let py = y + r.range(-2.0, 2.0);
                let vx = half * r.range(5.0, 45.0);
                let vy = -r.range(10.0, 70.0);
                let life = r.range(0.9, 1.6);
                let col = r.pick(&[s[6], s[5], s[4], s[3]]);
                let size = if r.chance(0.35) { 2.0 } else { 1.0 };
                self.ps.spawn(P::GRIT, px, py, vx, vy, life, col, size, 0.0, 0);
            }
        }
        if r.chance(0.5) {
            let x = sx + lean * u1 + r.range(-4.0, 4.0);
            let vx = r.sign() * r.range(15.0, 45.0);
            let vy = r.range(20.0, 60.0);
            let life = r.range(0.35, 0.6);
            let size = r.range(2.0, 3.5);
            self.ps.spawn(P::DUST, x, -u1 * sh, vx, vy, life, dust, size, 0.0, 0);
        }
    }

    fn draw_shard(&self, p: &mut Painter, s: &Spike) {
        let t = self.t;
        let gr = self.grown(s);
        if gr <= 0.0 {
            return;
        }
        if t < s.split {
            let white = t - s.at < 0.04 || t > s.split - 0.045;
            let crack = smooth(CRACK + (if s.main { 0.0 } else { 0.05 }), s.split - 0.03, t);
            let sw = (t - s.at) * 0.9 - 0.15;
            let glint = if sw > 0.0 && sw % 1.2 < 0.55 { (sw % 1.2) / 0.55 } else { -1.0 };
            draw_spike(
                p,
                s.x,
                0.0,
                s.h * gr,
                s.w,
                s.lean * js::min(1.0, gr),
                &s.look,
                &self.s,
                &SpikeOpts { white, glint, cracks: Some(&s.cracks), crack, heat: smooth(CRACK, s.split, t), glow_ramp: Some(&self.g), ..SpikeOpts::default() },
            );
            return;
        }
        // split: two halves part along the ridge and tip away, crumbling from the top; the stump sinks
        let top = self.top_at(s);
        let gp = self.gap(s);
        let tp = self.tip(s);
        let sink = smooth(s.split + FALL, s.split + FALL + SINK, t) * s.h * (s.cut + 0.06);
        if sink >= s.h * (s.cut + 0.05) {
            return;
        }
        for half in [-1.0, 1.0] {
            draw_spike(
                p,
                s.x + (half * gp) / 2.0,
                sink,
                s.h,
                s.w,
                s.lean + half * tp,
                &s.look,
                &self.s,
                &SpikeOpts {
                    half,
                    clip: top,
                    floor: 0.0,
                    cracks: Some(&s.cracks),
                    crack: 1.0,
                    heat: 1.0 - smooth(s.split, s.split + 0.45, t),
                    glow_ramp: Some(&self.g),
                    ..SpikeOpts::default()
                },
            );
        }
    }
}

impl Sim for EarthSpike {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (s, g, r) = (self.s.clone(), self.g.clone(), self.r.clone());
        let (dust, dust2) = (self.dust, self.dust2);
        let f = js::min(1.0, dt * 120.0);
        // the floor splits open: grit hops out of the cracks as they run, dust puffs from them
        if t < UP {
            let l = self.open();
            for c in &self.cracks {
                if r.chance(0.35 * f) {
                    let idx = js::min((c.len() - 1) as f64, (r.range(0.0, l) * c.len() as f64).floor()) as usize;
                    let q = c[idx];
                    let vx = r.range(-20.0, 20.0);
                    let vy = -r.range(30.0, 110.0);
                    let life = r.range(0.5, 1.0);
                    let col = r.pick(&[s[5], s[4]]);
                    self.ps.spawn(P::GRIT, q[0], -1.0, vx, vy, life, col, 1.0, 0.0, 0);
                    if r.chance(0.25) {
                        let vx = r.range(-15.0, 15.0);
                        let vy = -r.range(4.0, 14.0);
                        let life = r.range(0.3, 0.6);
                        let size = r.range(1.5, 3.0);
                        self.ps.spawn(P::DUST, q[0], -1.0, vx, vy, life, dust2, size, 0.0, 0);
                    }
                }
            }
            if t > 0.12 && r.chance(0.2 * f) {
                let x = r.sign() * r.range(10.0, 16.0);
                let y = -r.range(1.0, 4.0);
                let vx = r.sign() * r.range(10.0, 30.0);
                let vy = -r.range(4.0, 12.0);
                let life = r.range(0.4, 0.7);
                let size = r.range(2.0, 3.5);
                self.ps.spawn(P::DUST, x, y, vx, vy, life, dust2, size, 0.0, 0);
            }
        }
        for si in 0..self.spikes.len() {
            if !self.spikes[si].up && t >= self.spikes[si].at {
                self.spikes[si].up = true;
                self.erupt(si);
            }
            if !self.spikes[si].split0 && t >= self.spikes[si].split {
                self.spikes[si].split0 = true;
                let sp = &self.spikes[si];
                let (x, h, lean) = (sp.x, sp.h, sp.lean);
                self.lights.add(x, -h * 0.5, 30.0, WHITE, 0.3, 0.08);
                self.ps.spawn(P::STAR, x + lean * 0.5, -h * 0.55, 0.0, -2.0, 0.3, s[7], 2.5, 0.0, 0);
            }
            // crumbling from the top: each band that goes turns to rubble
            if t >= self.spikes[si].split {
                let top = self.top_at(&self.spikes[si]);
                while self.spikes[si].top - top > 0.045 || (top <= self.spikes[si].cut + 1e-6 && self.spikes[si].top > self.spikes[si].cut + 1e-6) {
                    let u1 = self.spikes[si].top;
                    let u0 = js::max(top, self.spikes[si].top - 0.11);
                    self.crumble(si, u0, u1);
                    self.spikes[si].top = u0;
                    if u0 <= self.spikes[si].cut + 1e-6 {
                        break;
                    }
                }
            }
            let sp = &self.spikes[si];
            let (sx, sh, sw, lean, at, split, up, main) = (sp.x, sp.h, sp.w, sp.lean, sp.at, sp.split, sp.up, sp.main);
            // cracking: grit and dust dribble out of the cracks
            if t < split && t > CRACK && r.chance(0.12 * f) {
                let u = r.range(0.1, 0.7);
                let x = sx + lean * u + r.range(-2.0, 2.0);
                let vx = r.range(-15.0, 15.0);
                let vy = -r.range(0.0, 20.0);
                let life = r.range(0.6, 1.1);
                let col = r.pick(&[s[5], s[4]]);
                self.ps.spawn(P::GRIT, x, -u * sh, vx, vy, life, col, 1.0, 0.0, 0);
                if r.chance(0.3) {
                    let vx = r.range(-10.0, 10.0);
                    let vy = -r.range(2.0, 8.0);
                    let life = r.range(0.4, 0.7);
                    let size = r.range(1.5, 2.5);
                    self.ps.spawn(P::DUST, sx + lean * u, -u * sh, vx, vy, life, dust, size, 0.0, 0);
                }
            }
            // while it stands, pebbles trickle off its flanks and light glints off its edges
            if up && t < split && t > at + 0.2 && r.chance(0.05 * f) {
                let u = r.range(0.2, 0.8);
                let sd = r.sign();
                let vx = sd * r.range(10.0, 30.0);
                let vy = -r.range(0.0, 15.0);
                let life = r.range(0.7, 1.2);
                let col = r.pick(&[s[6], s[5]]);
                self.ps.spawn(P::GRIT, sx + lean * u + sd * (sw / 2.0) * (1.0 - u), -u * sh, vx, vy, life, col, 1.0, 0.0, 0);
            }
            if main && up && t < split && t > at + 0.25 && r.chance(0.03 * f) {
                let x = sx + r.range(-4.0, 2.0);
                let y = -r.range(8.0, sh * 0.85);
                let life = r.range(0.25, 0.45);
                let col = if r.chance(0.5) { s[7] } else { g[3] };
                let size = r.range(0.8, 2.0);
                self.ps.spawn(P::STAR, x, y, 0.0, -2.0, life, col, size, 0.0, 0);
            }
            // the stump sinking pushes up a last puff of dust
            if t > split + FALL && t < split + FALL + SINK * 0.8 && r.chance(0.15 * f) {
                let x = sx + r.range(-sw / 2.0, sw / 2.0);
                let y = -r.range(0.0, 2.0);
                let vx = r.sign() * r.range(20.0, 60.0);
                let vy = -r.range(0.0, 5.0);
                let life = r.range(0.4, 0.7);
                let size = r.range(1.5, 3.0);
                self.ps.spawn(P::DUST, x, y, vx, vy, life, dust2, size, 0.0, 0);
            }
        }
        let mut i = self.bits.list.len();
        while i > 0 {
            i -= 1;
            if self.bits.list[i].life - dt <= 0.0 {
                self.extra.remove(i);
            }
        }
        self.bits.update(dt);
        // stones that land hard kick up a little dust
        for (i, b) in self.bits.list.iter().enumerate() {
            if b.rest && !self.extra[i].1 {
                self.extra[i].1 = true;
                for _ in 0..2 {
                    let x = b.x + r.range(-1.5, 1.5);
                    let vx = r.sign() * r.range(8.0, 35.0);
                    let vy = -r.range(2.0, 14.0);
                    let life = r.range(0.3, 0.6);
                    let size = r.range(1.3, 2.6);
                    self.ps.spawn(P::DUST, x, -0.5, vx, vy, life, dust2, size, 0.0, 0);
                }
            }
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (s, g, t) = (&self.s, &self.g, self.t);
        // the cracks in the floor: a glowing seam that cools to a dark scar, then fades
        let l = self.open();
        let hk = self.heat();
        let fade = 1.0 - smooth(DUR - 1.1, DUR - 0.3, t);
        for c in &self.cracks {
            let m = js::max(2.0, (c.len() as f64 * l).ceil()) as usize;
            for k in 1..m {
                let [x0, y0] = c[k - 1];
                let [x1, y1] = c[k];
                p.line(x0, y0 + 1.0, x1, y1 + 1.0, s[0], fade);
                p.line(x0, y0, x1, y1, if hk > 0.65 { g[4] } else if hk > 0.35 { g[3] } else if hk > 0.12 { g[2] } else if hk > 0.03 { g[1] } else { s[1] }, fade);
                if k % 2 == 0 {
                    p.glow(x1, y1, 6.0, g[2], 0.3 * hk);
                }
            }
        }
        if hk > 0.0 {
            p.glow(0.0, -3.0, 26.0, g[2], 0.35 * hk);
        }
        self.ps.draw(p, Some(Pass::Back));
        p.on(Layer::Base);
        for sp in &self.spikes {
            if sp.back {
                self.draw_shard(p, sp);
            }
        }
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (s, g, t) = (&self.s, &self.g, self.t);
        // before it breaks through, the floor heaves into a trembling mound
        if t < UP + 0.02 {
            let k = smooth(0.06, UP, t);
            let hm = 8.0 * k;
            let jx = js::sin(t * 95.0) * 0.8 * k;
            if hm > 0.6 {
                p.shade(-16.0, -hm - 1.0, 16.0, 1.0, |x, y, out| {
                    let dx = (x - jx) / 15.0;
                    let dy = y / hm;
                    let d = dx * dx + dy * dy;
                    if y > 0.5 || d > 1.18 {
                        return 0;
                    }
                    out.c = if d > 1.0 {
                        s[0]
                    } else if dy < -0.72 {
                        s[6]
                    } else if dx < -0.3 {
                        s[5]
                    } else if dx > 0.35 {
                        s[3]
                    } else {
                        s[4]
                    };
                    0
                });
            }
        }
        // slabs of floor shoved up around the base, sinking back as the spike crumbles
        if t >= UP {
            let sink = smooth(SPLIT + FALL, SPLIT + FALL + SINK, t) * 7.0;
            let a = 1.0 - smooth(SPLIT + FALL, SPLIT + FALL + SINK, t);
            for sl in &self.slabs {
                let gg = ease::out_back_s(clamp01((t - UP) / 0.1), 2.0);
                if a > 0.0 {
                    draw_rock(p, sl.x, -1.5 + sink, sl.s * js::min(1.0, gg), sl.a * gg, &sl.pts, s, a, t - UP < 0.04);
                }
            }
        }
        for sp in &self.spikes {
            if !sp.back {
                self.draw_shard(p, sp);
            }
        }
        // the main spike is always the last
        let m0 = &self.spikes[self.spikes.len() - 1];
        let leak = smooth(CRACK, SPLIT, t) * (1.0 - smooth(SPLIT, SPLIT + 0.5, t));
        if leak > 0.0 {
            p.glow_line(m0.x, -4.0, m0.x + m0.lean * 0.6, -m0.h * 0.6, 20.0, g[2], 0.22 * leak);
        }
        for (i, b) in self.bits.list.iter().enumerate() {
            draw_rock(p, b.x, b.y, b.s, b.a, &self.extra[i].0, s, js::min(1.0, b.life / 0.4), false);
        }
        self.ps.draw(p, Some(Pass::Front));
        // the hero frame: a flare where the tip breaks through, light running up the spike
        let m = m0;
        let e = t - m.at;
        if e > 0.0 && e < 0.2 {
            let gg = ease::out_back_s(clamp01(e / RISE), 2.2);
            sparkle(p, m.x + m.lean, -m.h * gg, 10.0 * (1.0 - e / 0.2), s[7], g[3], 0.5);
            p.glow_line(m.x, 0.0, m.x + m.lean, -m.h * gg, 10.0, g[3], 0.3 * (1.0 - e / 0.2));
        }
        self.lights.draw(p);
    }
}
