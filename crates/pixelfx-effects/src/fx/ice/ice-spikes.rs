// The eruption recipe (a frost line racing ahead, each spike punching up white with a spray of shards, a puff
// and a glint, the floor frosting behind) is adapted from Sprite Fusion's open-source ice
// (https://www.spritefusion.com/pixel-art-vfx/ice), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{blade, end_by, split_poly, BladeOpts, Pane, PaneEv, Panes};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 3.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Ice spikes",
        desc: "A frost line races along the floor and clusters of jagged ice blades burst up behind it in a rising wave, glint, flash white together and shatter into toppling shards.",
        tags: &["ice", "spikes", "ground", "wave", "directional", "magic", "one-shot"],
        size: [264.0, 112.0],
        origin: [24.0, 96.0],
        duration: D,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#151a3d", "#212f6b", "#2c58aa", "#3a8bd8", "#62c8f4", "#a6ecff", "#dcfbff", "#ffffff"], "reach": 172, "height": 56, "spacing": 1, "width": 1, "lean": 1, "spray": 1, "break_shards": 1, "seed": 3 }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        controls: &[
            Control { key: "reach", label: "Wave reach", group: "Wave", help: "How far the frost line runs.", kind: ControlKind::Num { min: 40.0, max: 200.0, step: 1.0 } },
            Control { key: "height", label: "Spike height", group: "Spikes", help: "How tall the tallest spikes grow.", kind: ControlKind::Num { min: 20.0, max: 84.0, step: 1.0 } },
            Control { key: "width", label: "Spike width", group: "Spikes", help: "How thick the ice blades are.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "spacing", label: "Spike spacing", group: "Spikes", help: "How far apart the clusters of spikes stand.", kind: ControlKind::Num { min: 0.6, max: 1.6, step: 0.05 } },
            Control { key: "lean", label: "Spike lean", group: "Spikes", help: "How far the blades lean (0 is upright).", kind: ControlKind::Num { min: 0.0, max: 1.6, step: 0.05 } },
            Control { key: "spray", label: "Eruption spray", group: "Debris", help: "How many shards spray out as each cluster bursts up.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "break_shards", label: "Shatter shards", group: "Debris", help: "How many shards fly when the blades shatter.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const START: f64 = 0.04;
const RUN: f64 = 0.44;
const SHIMMER: f64 = 0.74;
const TREMBLE: f64 = 1.2;
const FLASH: f64 = 1.36;
const SHATTER: f64 = 1.42;
const MELT: f64 = 1.75;

struct BladeDef {
    dx: f64,
    h: f64,
    w: f64,
    lean: f64,
    back: bool,
    delay: f64,
    jag: f64,
    main: bool,
}
struct Cluster {
    x: f64,
    q: f64,
    h: f64,
    blades: Vec<BladeDef>,
    t0: f64,
    up: bool,
}
impl Cluster {
    fn main(&self) -> &BladeDef {
        &self.blades[1]
    }
}
struct BladePose {
    g: f64,
    x: f64,
    tx: f64,
    ty: f64,
    white: bool,
}

fn splinter(bits: &mut Bits, r: &Rng, c: &[u32], x: f64, y: f64, vx: f64, n: usize) {
    for _ in 0..n {
        bits.add(Bit {
            kind: B::SHARD,
            x: x + r.range(-2.0, 2.0),
            y: y - 1.0,
            vx: vx * 0.5 + r.range(-45.0, 45.0),
            vy: -r.range(30.0, 100.0),
            g: 0.8,
            drag: 0.6,
            bounce: 0.35,
            life: r.range(0.4, 0.75),
            a: r.range(0.0, TAU),
            va: r.range(-18.0, 18.0),
            s: r.range(1.2, 2.4),
            c: c[r.int(4.0, 7.0) as usize],
            ..Bit::default()
        });
    }
}

struct Spikes {
    c: Vec<u32>,
    r: Rng,
    reach: f64,
    ps: Particles,
    bits: Bits,
    lights: Lights,
    panes: Panes,
    clusters: Vec<Cluster>,
    crest: usize,
    t: f64,
    broke: bool,
    trembled: bool,
    spray: f64,
    debris: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let reach = o.num("reach");
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[7], c[6], c[5], c[4]]), haze: Some(c[5]), ..Default::default() });
    let bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    let panes = Panes::new(Some(Box::new(|_| 0.0)));
    let env = |q: f64| 0.28 + 0.72 * js::exp(-js::pow((q - 0.64) / 0.3, 2.0));
    let reached_at = |x: f64| START + RUN * (1.0 - js::pow(1.0 - clamp01(x / reach), 1.0 / 1.7));
    let mut clusters = Vec::new();
    let height = o.num("height");
    let (spacing, wk, lk) = (o.num("spacing"), o.num("width"), o.num("lean"));
    let mut x = 10.0;
    while x < reach - 2.0 {
        let q = x / reach;
        let hh = height * env(q) * r.range(0.88, 1.06);
        let w = clamp(hh * 0.36, 5.0, 14.0) * wk;
        let lean = hh * r.range(0.2, 0.34) * lk;
        let mut list = Vec::new();
        list.push(BladeDef {
            dx: w * r.range(0.35, 0.6),
            h: hh * r.range(0.5, 0.7),
            w: w * 0.7,
            lean: hh * r.range(0.4, 0.6) * lk,
            back: true,
            delay: r.range(0.02, 0.05),
            jag: if r.chance(0.5) { r.range(0.35, 0.6) } else { -1.0 },
            main: false,
        });
        list.push(BladeDef { dx: 0.0, h: hh, w, lean, back: false, delay: 0.0, jag: if r.chance(0.7) { r.range(0.32, 0.58) } else { -1.0 }, main: true });
        if hh > 14.0 {
            list.push(BladeDef {
                dx: -w * r.range(0.35, 0.55),
                h: hh * r.range(0.24, 0.4),
                w: w * 0.55,
                lean: -hh * r.range(0.0, 0.12) * lk,
                back: false,
                delay: r.range(0.03, 0.07),
                jag: -1.0,
                main: false,
            });
        }
        clusters.push(Cluster { x, q, h: hh, blades: list, t0: reached_at(x) + 0.012, up: false });
        x += r.range(20.0, 26.0) * spacing;
    }
    let mut crest = 0;
    for (i, cl) in clusters.iter().enumerate() {
        if cl.h > clusters[crest].h {
            crest = i;
        }
    }
    Box::new(Spikes { c, r, reach, ps, bits, lights: Lights::new(), panes, clusters, crest, t: 0.0, broke: false, trembled: false, spray: o.num("spray"), debris: o.num("break_shards") })
}

fn pose(t: f64, c: &Cluster, b: &BladeDef) -> BladePose {
    let g = ease::out_back_s(clamp01((t - c.t0 - b.delay) / 0.09), 2.2);
    let x = c.x + b.dx;
    BladePose { g, x, tx: x + b.lean * g, ty: -b.h * g, white: t - c.t0 - b.delay < 0.03 || (FLASH..SHATTER).contains(&t) }
}

impl Spikes {
    fn front(&self, t: f64) -> f64 {
        self.reach * (1.0 - js::pow(1.0 - seg(t, START, START + RUN), 1.7))
    }
    fn reached_at(&self, x: f64) -> f64 {
        START + RUN * (1.0 - js::pow(1.0 - clamp01(x / self.reach), 1.0 / 1.7))
    }
    fn draw_clusters(&self, p: &mut Painter) {
        let (t, c) = (self.t, &self.c);
        if t >= SHATTER {
            return;
        }
        for pass in 0..3 {
            for cl in &self.clusters {
                if t < cl.t0 {
                    continue;
                }
                let jx = if (TREMBLE..FLASH).contains(&t) { if ((t * 40.0).floor() + js::round(cl.x)) % 2.0 != 0.0 { 1.0 } else { 0.0 } } else { 0.0 };
                for b in &cl.blades {
                    if (pass == 0) != b.back || (pass == 1) != b.main {
                        continue;
                    }
                    let s = pose(t, cl, b);
                    if s.g <= 0.0 {
                        continue;
                    }
                    let gl = (t - SHIMMER - cl.q * 0.34) / 0.2;
                    blade(p, s.x + jx, 0.0, s.tx + jx, s.ty, b.w, c, &BladeOpts { white: s.white, jag: b.jag, dim: if b.back { 1.0 } else { 0.0 }, glint: if (0.0..=1.0).contains(&gl) { gl } else { -1.0 }, ..BladeOpts::default() });
                }
                if pass == 2 {
                    let pop = clamp01(1.0 - (t - cl.t0) / 0.15);
                    let wh = t >= FLASH;
                    p.glow(cl.x + cl.main().lean * 0.4, -cl.h * 0.45, cl.h * 0.9 + 10.0, c[4], (0.16 + 0.42 * pop + if wh { 0.4 } else { 0.0 }) * (0.85 + 0.15 * js::sin(t * 3.0 + cl.x)));
                    if pop > 0.0 {
                        p.glow(cl.x, -2.0, 14.0, WHITE, 0.55 * pop);
                    }
                }
            }
        }
    }
    fn draw_frost(&self, p: &mut Painter) {
        let (t, c, reach) = (self.t, &self.c, self.reach);
        let fr = self.front(t);
        let mut x = -3.0;
        while x <= js::min(fr, reach + 6.0) {
            let q = clamp01(x / reach);
            let age = t - self.reached_at(js::max(0.0, x));
            let a = 1.0 - smooth(MELT + q * 0.35, MELT + q * 0.35 + 0.6, t);
            if a <= 0.0 || age < 0.0 {
                x += 1.0;
                continue;
            }
            let h = rand!(x, 17);
            let grow = smooth(0.0, 0.3, age);
            let head = fr - x < 3.0 && fr < reach;
            p.dot(x, 0.0, if head || age < 0.06 || h < 0.3 { WHITE } else { c[6] }, a);
            let l = if h < 0.45 { js::round(grow * (1.0 + rand!(x, 5) * 2.6)) } else { 0.0 };
            let mut j = 1.0;
            while j <= l {
                p.dot(x, -j, if j == l { WHITE } else { c[5] }, a);
                j += 1.0;
            }
            if l > 1.0 && rand!(x, 9) < 0.5 {
                p.dot(x + 1.0, -l + 1.0, c[6], a);
            }
            let dd = grow * (2.0 + rand!(x, 11) * 4.0) * (1.0 - q * 0.3);
            let mut j = 1.0;
            while j <= dd {
                p.dot(x, j, if rand!(x * 31.0 + j, 7) < 0.06 { WHITE } else if j < 2.0 { c[5] } else if j < 4.0 { c[4] } else { c[3] }, a * (1.1 - j / (dd + 1.0)));
                j += 1.0;
            }
            if head {
                p.dot(x, -1.0, WHITE, 1.0);
            }
            x += 1.0;
        }
        if fr < reach && t > START {
            p.glow(fr, -2.0, 16.0, c[6], 0.6);
            p.glow(fr, -1.0, 7.0, WHITE, 0.6);
        }
    }
    fn break_blade(&mut self, ci: usize, bi: usize) {
        let t = self.t;
        let (c, r) = (&self.c, &self.r);
        let cl = &self.clusters[ci];
        let b = &cl.blades[bi];
        let s = pose(t, cl, b);
        let ax = s.tx - s.x;
        let ay = s.ty;
        let hl = js::hypot(ax, ay);
        let l = if hl != 0.0 && !hl.is_nan() { hl } else { 1.0 };
        let nx = -ay / l;
        let ny = ax / l;
        let hw = b.w / 2.0;
        let tri = vec![[s.x - nx * hw, -ny * hw], [s.tx, s.ty], [s.x + nx * hw, ny * hw]];
        let ang = js::atan2(ay, ax) + PI / 2.0;
        let mut parts = vec![tri];
        if b.h > 9.0 {
            parts = parts.iter().flat_map(|poly| split_poly(poly, s.x + ax * 0.4, ay * 0.4, ang)).collect();
        }
        if b.h > 22.0 {
            parts = parts
                .into_iter()
                .flat_map(|poly| if poly.iter().any(|&[_, y]| y < ay * 0.5) { split_poly(&poly, s.x + ax * 0.72, ay * 0.72, ang) } else { vec![poly] })
                .collect();
        }
        for part in &parts {
            let (mut mx, mut my) = (0.0, 0.0);
            for &[x, y] in part {
                mx += x;
                my += y;
            }
            mx /= part.len() as f64;
            my /= part.len() as f64;
            let up = clamp01(-my / 40.0);
            self.panes.add(Pane {
                pts: part.iter().map(|&[x, y]| [x - mx, y - my]).collect(),
                x: mx,
                y: my,
                vx: r.range(-25.0, 60.0),
                vy: -r.range(40.0, 130.0) * (0.5 + up),
                a: 0.0,
                va: r.range(-8.0, 8.0),
                f: r.range(-0.7, 0.7),
                vf: r.range(-6.0, 6.0),
                lit: if b.back { 0.45 } else { 0.75 },
                g: 0.9,
                drag: 0.6,
                bounce: 0.3,
                solid: true,
                ridge: Some(js::atan2(ay, ax)),
                brittle: if b.h > 30.0 { 2.0 } else { 1.0 },
                crumble: Some(r.range(0.12, 0.4)),
                life: r.range(1.0, 1.4),
                ..Pane::DEFAULT
            });
        }
        let n = (2.0 + b.h / 7.0) * self.debris;
        let mut i = 0.0;
        while i < n {
            let u = r.next();
            self.bits.add(Bit {
                kind: if r.chance(0.15) { B::CHUNK } else { B::SHARD },
                x: s.x + ax * u + r.range(-1.5, 1.5),
                y: ay * u,
                vx: r.range(-60.0, 90.0),
                vy: -r.range(60.0, 230.0),
                g: 0.9,
                drag: 0.6,
                bounce: 0.3,
                life: r.range(0.7, 1.3),
                a: r.range(0.0, TAU),
                va: r.range(-20.0, 20.0),
                s: r.range(1.2, 3.2),
                c: c[r.int(4.0, 7.0) as usize],
                ramp: Some(vec![c[1], c[3], c[4], c[6], c[7]]),
                ..Bit::default()
            });
            i += 1.0;
        }
    }
}

impl Sim for Spikes {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (reach, spray) = (self.reach, self.spray);
        {
            let (c, r) = (&self.c, &self.r);
            let ps = &mut self.ps;
            let bits = &mut self.bits;
            if t - dt <= START && t > START {
                for _ in 0..4 {
                    ps.spawn(P::VAPOUR, r.range(0.0, 6.0), -r.range(0.0, 3.0), r.range(10.0, 60.0), -r.range(2.0, 12.0), r.range(0.4, 0.7), c[6], r.range(2.0, 3.2), 0.0, 0);
                }
                self.lights.add(4.0, -4.0, 26.0, c[5], 0.6, 0.25);
            }
            let fr = reach * (1.0 - js::pow(1.0 - seg(t, START, START + RUN), 1.7));
            if t > START && fr < reach - 1.0 {
                if r.chance(0.5) {
                    ps.spawn(P::STREAK, fr - r.range(4.0, 12.0), -r.range(1.0, 3.0), r.range(40.0, 80.0), -r.range(0.0, 6.0), r.range(0.08, 0.14), if r.chance(0.5) { c[6] } else { WHITE }, 1.0, 0.0, 0);
                }
                if r.chance(0.3) {
                    ps.spawn(P::FLAKE, fr, -1.0, r.range(10.0, 50.0), -r.range(20.0, 70.0), r.range(0.5, 0.9), if r.chance(0.5) { WHITE } else { c[6] }, r.range(0.5, 1.2), 0.0, 0);
                }
                if r.chance(0.12) {
                    ps.spawn(P::VAPOUR, fr, -r.range(0.0, 3.0), r.range(20.0, 60.0), -r.range(2.0, 10.0), r.range(0.4, 0.7), c[6], r.range(1.6, 2.8), 0.0, 0);
                }
            }
            for (ci, cl) in self.clusters.iter_mut().enumerate() {
                if cl.up || t < cl.t0 {
                    continue;
                }
                cl.up = true;
                let big = ci == self.crest;
                let n = (3.0 + js::round(cl.h / 8.0)) * spray;
                let mut i = 0.0;
                while i < n {
                    let a = -PI / 2.0 + r.range(-1.1, 1.0);
                    let sp = r.range(60.0, 190.0) * (0.45 + cl.h / 44.0);
                    bits.add(Bit {
                        kind: B::SHARD,
                        x: cl.x + r.range(-3.0, 3.0),
                        y: -1.0,
                        vx: js::cos(a) * sp + 25.0,
                        vy: js::sin(a) * sp,
                        g: 0.8,
                        drag: 0.6,
                        bounce: 0.3,
                        life: r.range(0.6, 1.1),
                        a: r.range(0.0, TAU),
                        va: r.range(-18.0, 18.0),
                        s: r.range(1.2, 3.0),
                        c: c[r.int(5.0, 7.0) as usize],
                        ..Bit::default()
                    });
                    i += 1.0;
                }
                ps.spawn(P::VAPOUR, cl.x, -1.0, r.range(-10.0, 40.0), -r.range(2.0, 10.0), r.range(0.5, 0.9), c[6], r.range(2.2, 3.4) * (0.6 + cl.h / 60.0), 0.0, 0);
                for _ in 0..2 {
                    ps.spawn(P::FLAKE, cl.x + r.range(-4.0, 4.0), -r.range(2.0, cl.h * 0.5), r.range(-20.0, 40.0), -r.range(20.0, 60.0), r.range(0.6, 1.1), if r.chance(0.5) { WHITE } else { c[6] }, r.range(0.5, 1.3), 0.0, 0);
                }
                if cl.h > 16.0 {
                    ps.spawn(P::STAR, cl.x + cl.main().lean, -cl.h * 0.96, 0.0, -4.0, r.range(0.3, 0.5), WHITE, r.range(1.4, 2.6), 0.08, 0);
                }
                self.lights.add(cl.x, -cl.h * 0.4, 16.0 + cl.h * 0.6, c[5], 0.5, 0.18);
                if big {
                    self.lights.add(cl.x, -cl.h * 0.5, 54.0, WHITE, 0.5, 0.14);
                    for _ in 0..4 {
                        ps.spawn(P::VAPOUR, cl.x + r.range(-6.0, 6.0), -r.range(0.0, 4.0), r.range(-40.0, 60.0), -r.range(4.0, 16.0), r.range(0.6, 1.0), c[6], r.range(3.0, 4.5), 0.0, 0);
                    }
                }
            }
            if t > START + RUN && t < TREMBLE && r.chance(0.09) {
                let cl = &self.clusters[r.pick_index(self.clusters.len())];
                let b = &cl.blades[r.pick_index(cl.blades.len())];
                let s = pose(t, cl, b);
                let u = r.range(0.3, 0.95);
                ps.spawn(P::STAR, s.x + (s.tx - s.x) * u, s.ty * u, 0.0, -3.0, r.range(0.25, 0.5), if r.chance(0.6) { WHITE } else { c[6] }, r.range(0.6, 2.0), 0.0, 0);
            }
            if !self.trembled && t >= TREMBLE {
                self.trembled = true;
                for cl in &self.clusters {
                    for _ in 0..2 {
                        bits.add(Bit {
                            kind: B::SHARD,
                            x: cl.x + r.range(-4.0, 4.0),
                            y: -r.range(4.0, cl.h * 0.8),
                            vx: r.range(-20.0, 20.0),
                            vy: -r.range(0.0, 30.0),
                            g: 0.8,
                            drag: 0.5,
                            bounce: 0.3,
                            life: r.range(0.3, 0.6),
                            a: r.range(0.0, TAU),
                            va: r.range(-18.0, 18.0),
                            s: r.range(1.0, 1.8),
                            c: c[r.int(5.0, 7.0) as usize],
                            ..Bit::default()
                        });
                    }
                }
            }
        }
        if !self.broke && t >= SHATTER {
            self.broke = true;
            for ci in 0..self.clusters.len() {
                for bi in 0..self.clusters[ci].blades.len() {
                    self.break_blade(ci, bi);
                }
                let (c, r) = (&self.c, &self.r);
                let cl = &self.clusters[ci];
                let ps = &mut self.ps;
                for _ in 0..2 {
                    ps.spawn(P::VAPOUR, cl.x + r.range(-6.0, 6.0), -r.range(1.0, 8.0), r.range(-30.0, 50.0), -r.range(4.0, 18.0), r.range(0.6, 1.1), c[6], r.range(2.4, 4.0) * (0.7 + cl.h / 60.0), 0.0, 0);
                }
                if r.chance(0.7) {
                    ps.spawn(P::STAR, cl.x + r.range(-6.0, 6.0), -r.range(4.0, cl.h), r.range(-10.0, 10.0), -r.range(6.0, 20.0), r.range(0.4, 0.8), if r.chance(0.5) { WHITE } else { c[6] }, r.range(1.0, 2.2), 0.0, 0);
                }
                for _ in 0..2 {
                    ps.spawn(P::FLAKE, cl.x + r.range(-6.0, 6.0), -r.range(4.0, cl.h), r.range(-30.0, 60.0), -r.range(30.0, 90.0), r.range(0.9, 1.5), if r.chance(0.6) { WHITE } else { c[6] }, r.range(0.5, 1.5), 0.0, 0);
                }
                self.lights.add(cl.x, -cl.h * 0.5, 22.0 + cl.h, WHITE, 0.45, 0.12);
            }
            for i in 0..5 {
                self.lights.add((reach * (i as f64 + 0.5)) / 5.0, -18.0, 40.0, self.c[4], 0.4, 0.5);
            }
        }
        let (c, r) = (&self.c, &self.r);
        let ps = &mut self.ps;
        let bits = &mut self.bits;
        if self.broke && t < SHATTER + 0.8 && r.chance(0.1) && !bits.list.is_empty() {
            let b = &bits.list[r.pick_index(bits.list.len())];
            let (bx, by) = (b.x, b.y);
            ps.spawn(P::STAR, bx, by - 1.0, 0.0, -3.0, r.range(0.2, 0.4), if r.chance(0.5) { WHITE } else { c[6] }, r.range(0.6, 1.5), 0.0, 0);
        }
        ps.update(dt);
        bits.update(dt);
        self.panes.update(dt, |q, ev| match ev {
            PaneEv::Crumble => {
                splinter(bits, r, c, q.x, 0.0, 0.0, 3);
                ps.spawn(P::VAPOUR, q.x, -1.0, r.range(-12.0, 12.0), -r.range(2.0, 8.0), r.range(0.4, 0.7), c[6], r.range(1.4, 2.2), 0.0, 0);
            }
            PaneEv::Land { x, y, v } => {
                if v < 110.0 {
                    return;
                }
                ps.spawn(P::VAPOUR, x, y - 1.0, r.range(-20.0, 20.0), -r.range(2.0, 8.0), r.range(0.4, 0.7), c[6], r.range(1.4, 2.4), 0.0, 0);
                splinter(bits, r, c, x, y, q.vx, 3);
                if r.chance(0.3) {
                    ps.spawn(P::STAR, x, y - 2.0, 0.0, -5.0, r.range(0.2, 0.4), WHITE, r.range(0.8, 1.6), 0.0, 0);
                }
            }
            PaneEv::Skid { .. } => {}
        });
        self.lights.update(dt);
        end_by(t, D, &mut [ps, bits, &mut self.panes]);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        self.draw_frost(p);
        p.on(Layer::Base);
        self.ps.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c) = (self.t, &self.c);
        self.draw_clusters(p);
        let k = (1.0 - smooth(MELT, MELT + 0.9, t)) * smooth(START, START + 0.3, t);
        let fr = self.front(t);
        for i in 0..6 {
            p.glow((fr * (i as f64 + 0.5)) / 6.0, -3.0, 26.0, c[4], 0.15 * k);
        }
        if (FLASH..SHATTER + 0.1).contains(&t) {
            for cl in &self.clusters {
                sparkle(p, cl.x + cl.main().lean, -cl.h, 6.0 * (1.0 - clamp01((t - FLASH) / 0.16)), c[6], c[4], 0.4);
            }
        }
        self.panes.draw(p, c);
        self.bits.draw(p);
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
