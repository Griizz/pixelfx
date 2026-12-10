// The droplet recipe (shaded beads with tails that fly, land and throw up a little crown of their own) is
// adapted from Sprite Fusion's open-source blood (https://www.spritefusion.com/pixel-art-vfx/blood),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bead, lace, pebble, rock, Drop, Drops, Mist, RippleOpts, Ripples};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;
use std::collections::HashMap;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Splash",
        desc: "A stone drops into still water: a white hit, a crown that tears into droplets arcing out to plink down with rings, a jet that bounces back, foam and drifting mist.",
        tags: &["water", "splash", "impact", "drop", "liquid", "one-shot"],
        size: [176.0, 100.0],
        origin: [88.0, 78.0],
        duration: 2.5,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        // palette: WATER
        options: r##"{
            "palette": ["#0a1630", "#123063", "#1b5596", "#2a7fc4", "#45a9e3", "#86d3f5", "#cdf1ff", "#ffffff"],
            "stone": true,
            "crown": 1,
            "fingers": 12,
            "jet": 1,
            "rings": 1,
            "spray": 20,
            "flakes": 20,
            "mist": 9,
            "seed": 3
        }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        steps: &[("crown", Step::Num(0.05)), ("jet", Step::Num(0.05)), ("rings", Step::Num(0.05))],
        controls: &[
            Control { key: "stone", label: "Falling stone", group: "Impact", help: "Show the stone dropping in.", kind: ControlKind::Flag },
            Control { key: "crown", label: "Crown height", group: "Crown", help: "How high the crown of water leaps.", kind: ControlKind::Num { min: 0.5, max: 1.6, step: 0.05 } },
            Control { key: "fingers", label: "Crown fingers", group: "Crown", help: "Fingers of water tearing into droplets.", kind: ControlKind::Count { min: 4, max: 24 } },
            Control { key: "jet", label: "Rebound jet", group: "Crown", help: "How high the jet bounces back up the middle.", kind: ControlKind::Num { min: 0.0, max: 1.8, step: 0.05 } },
            Control { key: "rings", label: "Ring reach", group: "Rings", help: "How far the rings spread across the water.", kind: ControlKind::Num { min: 0.4, max: 1.3, step: 0.05 } },
            Control { key: "spray", label: "Spray drops", group: "Spray", help: "The first sheet of drops thrown up by the hit.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "flakes", label: "Spray flecks", group: "Spray", help: "Fine flecks of spray hanging in the air.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "mist", label: "Mist", group: "Spray", help: "Mist rolling out low along the water.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "palette", label: "Water colours", group: "Impact", help: "Ramp of the water, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const SY: f64 = 0.22;
const HIT: f64 = 0.16;
const G: f64 = 820.0;
const JET: f64 = 0.3;
const TEAR: f64 = 0.11;

// the crown over time u after the hit: it leaps up in a few frames, flares out, then falls back
fn height(u: f64, ch: f64) -> f64 {
    19.0 * ch * ease::out_cubic(clamp01(u / 0.09)) * (1.0 - ease::in_quad(clamp01((u - 0.12) / 0.3)))
}
fn foot(u: f64) -> f64 {
    3.0 + 7.5 * ease::out_cubic(clamp01(u / 0.45))
}
fn lip(u: f64, ch: f64) -> f64 {
    foot(u) + height(u, ch) * 0.42 + 3.0 * ease::out_cubic(clamp01(u / 0.25))
}
// the jet that bounces back up the middle once the crown has fallen
fn jet_h(u: f64, k: f64) -> f64 {
    26.0 * k * (ease::out_cubic(clamp01(u / 0.12)) - ease::in_quad(clamp01((u - 0.15) / 0.28)))
}

struct Spike {
    a: f64,
    l: f64,
}
struct Plink {
    x: f64,
    y: f64,
    s: f64,
    age: f64,
}
struct Bubble {
    x: f64,
    z: f64,
    t0: f64,
    r: f64,
    popped: bool,
}
#[derive(Clone, Copy)]
struct Cell {
    x: f64,
    y: f64,
    c: u32,
    a: f64,
    r: u8,
}

struct Splash {
    c: Vec<u32>,
    r: Rng,
    st: Vec<u32>,
    phi: f64,
    seed: f64,
    stone: bool,
    ps: Particles,
    mist: Mist,
    lights: Lights,
    rings: Ripples,
    plinks: Vec<Plink>,
    bubbles: Vec<Bubble>,
    spikes: Vec<Spike>,
    drops: Drops,
    t: f64,
    done: [bool; 9],
    ch: f64,
    jk: f64,
    rk: f64,
    n_spray: usize,
    n_flake: usize,
    n_mist: usize,
}
const K_HIT: usize = 0;
const K_SPRAY: usize = 1;
const K_TEAR: usize = 2;
const K_FALL: usize = 3;
const K_BEAD: usize = 4;
const K_SLUMP: usize = 5;
const K_GLUG: usize = 6;

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let st = rock();
    let phi = r.range(0.0, TAU);
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ..Default::default() });
    let fingers = o.num("fingers") as usize;
    let spikes = (0..fingers).map(|k| Spike { a: ((k as f64 * TAU) / fingers as f64 + phi) % TAU, l: r.range(0.2, 0.36) }).collect();
    Box::new(Splash {
        c,
        r,
        st,
        phi,
        seed: o.num("seed"),
        stone: o.flag("stone"),
        ps,
        mist: Mist::new(),
        lights: Lights::new(),
        rings: Ripples::new(SY),
        plinks: Vec::new(),
        bubbles: Vec::new(),
        spikes,
        drops: Drops::new(SY, G, 0.35),
        t: 0.0,
        done: [false; 9],
        ch: o.num("crown"),
        jk: o.num("jet"),
        rk: o.num("rings"),
        n_spray: o.num("spray") as usize,
        n_flake: o.num("flakes") as usize,
        n_mist: o.num("mist") as usize,
    })
}

impl Splash {
    fn once(&mut self, key: usize, at: f64) -> bool {
        if !self.done[key] && self.t >= at {
            self.done[key] = true;
            true
        } else {
            false
        }
    }
    // the lip isn't level: it rises and dips round the crown
    fn scallop(&self, a: f64, h: f64) -> f64 {
        h * (0.86 + 0.14 * noise(js::cos(a) * 2.2 + js::sin(a) * 1.3 + self.phi * 3.0, self.seed))
    }

    // the crown: a thin sheet from its foot to a rolled lip
    fn crown(&self, p: &mut Painter, back: bool) {
        let t = self.t;
        let c = &self.c;
        let u = t - HIT;
        let h = height(u, self.ch);
        if u < 0.0 || h < 0.7 {
            return;
        }
        let r0 = foot(u);
        let rt = lip(u, self.ch);
        let white = u < 0.045;
        let mut cells: Vec<Cell> = Vec::new();
        let mut index: HashMap<i64, usize> = HashMap::new();
        let mut put = |x: f64, y: f64, col: u32, a: f64, rank: u8| {
            let xf = x.floor();
            let yf = y.floor();
            let key = ((yf + 4096.0) * 8192.0 + xf + 4096.0) as i64;
            match index.get(&key) {
                Some(&i) => {
                    if rank > cells[i].r {
                        cells[i] = Cell { x: xf, y: yf, c: col, a, r: rank };
                    }
                }
                None => {
                    index.insert(key, cells.len());
                    cells.push(Cell { x: xf, y: yf, c: col, a, r: rank });
                }
            }
        };
        let n = (rt * TAU * 1.6).ceil();
        let mut i = 0.0;
        while i < n {
            let a = (i / n) * TAU;
            i += 1.0;
            let s = js::sin(a);
            let cs = js::cos(a);
            if (s < 0.0) != back {
                continue;
            }
            let lane = (((a + self.phi) * rt) / 2.2).floor();
            let streak = rand!(lane, 31) < 0.3;
            let hh = self.scallop(a, h);
            // as it falls, each lane of the sheet gives way from the top at its own moment
            let keep = 1.0 - clamp01((u - 0.13 - 0.14 * rand!(lane, 7)) / 0.1);
            let steps = (hh * 1.4).ceil() + 2.0;
            let mut k = 0.0;
            while k <= steps * keep {
                let v = k / steps;
                let r = r0 + (rt - r0) * js::pow(v, 2.2);
                let x = cs * r;
                let y = s * r * SY - hh * v;
                if white {
                    put(x, y, WHITE, 1.0, 3);
                } else if back {
                    put(
                        x,
                        y,
                        if v > 0.72 {
                            if streak {
                                c[5]
                            } else {
                                c[4]
                            }
                        } else if streak {
                            c[3]
                        } else {
                            c[2]
                        },
                        1.0,
                        1,
                    );
                } else if cs.abs() > 0.9 {
                    put(
                        x,
                        y,
                        if cs < 0.0 {
                            if cs.abs() > 0.97 {
                                WHITE
                            } else {
                                c[6]
                            }
                        } else {
                            c[4]
                        },
                        1.0,
                        2,
                    );
                } else if v < 0.1 {
                    put(x, y, if v < 0.05 { WHITE } else { c[6] }, 1.0, 2);
                } else if streak {
                    put(x, y, if cs < -0.2 { c[6] } else { c[5] }, 1.0, 1);
                } else {
                    put(x, y, if cs < 0.0 { c[5] } else { c[4] }, 0.22, 0);
                }
                k += 1.0;
            }
            // the rolled lip: a hard white line on the near side, softer on the far, gone where the lane broke
            if !white && keep >= 1.0 {
                let x = cs * rt;
                let y = s * rt * SY - hh;
                put(
                    x,
                    y,
                    if back {
                        c[5]
                    } else if cs < 0.45 {
                        WHITE
                    } else {
                        c[6]
                    },
                    1.0,
                    3,
                );
                if !back && cs < 0.2 {
                    put(x, y + 1.0, c[6], 1.0, 2);
                }
            }
        }
        for q in &cells {
            if q.r == 0 {
                p.blend(q.x, q.y, q.c, q.a);
            } else {
                p.px(q.x, q.y, q.c);
            }
        }
        // fingers: spikes running on up and out from the lip, a bead on each until it tears off
        let reach = 1.0 - smooth(TEAR, TEAR + 0.1, u);
        for f in &self.spikes {
            if (js::sin(f.a) < 0.0) != back || reach <= 0.0 {
                continue;
            }
            let hh = self.scallop(f.a, h);
            let l = h * f.l * reach;
            let x0 = js::cos(f.a) * rt;
            let y0 = js::sin(f.a) * rt * SY - hh;
            let x1 = x0 + js::cos(f.a) * l * 0.45;
            let y1 = y0 - l;
            if l >= 1.0 {
                p.line(
                    x0,
                    y0,
                    x1,
                    y1,
                    if white {
                        WHITE
                    } else if back {
                        c[4]
                    } else {
                        c[6]
                    },
                    1.0,
                );
            }
            if u > 0.04 && u < TEAR {
                bead(p, x1 - (if back { 0.0 } else { 0.5 }), y1 - 1.0, 0.0, -1.0, if back { 1.0 } else { 2.0 }, c, 1.0);
            }
            if !back && js::sin(f.a) > 0.3 {
                p.glow(x0, y0, 6.0, c[5], 0.22 * reach);
            }
        }
    }

    fn jet(&self, p: &mut Painter) {
        let c = &self.c;
        let u = self.t - HIT - JET;
        let h = jet_h(u, self.jk);
        if u < 0.0 || h < 0.8 {
            return;
        }
        let top = -h;
        // a mound of water heaves up under it
        let (c5, c6) = (c[5], c[6]);
        p.ellipse(
            0.0,
            0.0,
            5.0,
            2.4,
            move |d: f64, a: f64| {
                if js::sin(a) > 0.0 {
                    0
                } else if d < 0.5 {
                    WHITE
                } else if js::cos(a) < 0.0 {
                    c6
                } else {
                    c5
                }
            },
            1.0,
        );
        p.shade(-3.0, top - 2.0, 3.0, 0.0, |x, y, out| {
            let v = clamp01((y - top) / h);
            let w = 1.15 + 1.5 * v * v * v;
            let q = x / w;
            if q.abs() > 1.0 {
                return 0;
            }
            out.c = if q < -0.5 {
                c[6]
            } else if q < 0.3 {
                WHITE
            } else if q < 0.72 {
                c[5]
            } else {
                c[4]
            };
            0
        });
        if u < 0.12 {
            // the bulb at its tip, about to pinch off
            p.circle(0.0, top - 1.0, 1.7, c[5], 1.0);
            p.circle(-0.3, top - 1.3, 1.1, c[6], 1.0);
            p.px(-1.0, top - 2.0, WHITE);
        }
        p.glow_line(0.0, -1.0, 0.0, top, 7.0, c[5], 0.3);
    }
}

impl Sim for Splash {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let r = self.r.clone();
        let c = self.c.clone();
        if self.once(K_HIT, HIT) {
            self.lights.add(0.0, -6.0, 52.0, c[5], 0.6, 0.45);
            self.lights.add(0.0, -4.0, 16.0, WHITE, 0.5, 0.08);
            self.rings.add(0.0, 0.0, 8.0, 56.0 * self.rk, 2.0, &RippleOpts { n: 2.0, gap: 3.4, k: 1.35, hot: 0.16, glint: 1.0, ..RippleOpts::DEFAULT });
            self.rings.add(0.0, 0.0, 5.0, 38.0 * self.rk, 1.7, &RippleOpts { n: 1.0, k: 0.9, delay: 0.14, ..RippleOpts::DEFAULT });
            // the first sheet of spray, thrown up fast and fine
            for _ in 0..self.n_spray {
                let a = r.range(0.0, TAU);
                let v = r.range(50.0, 125.0);
                let h = r.range(1.0, 6.0);
                let vh = r.range(160.0, 270.0);
                let sz = if r.chance(0.25) { 2.0 } else { 1.0 };
                let delay = r.range(0.0, 0.04);
                self.drops.add(Drop { x: js::cos(a) * 3.0, z: js::sin(a) * 3.0, h, vx: js::cos(a) * v, vz: js::sin(a) * v, vh, s: sz, delay, ..Drop::DEFAULT });
            }
            // mist rolls out low along the water
            for i in 0..self.n_mist {
                let s = if i % 2 != 0 { 1.0 } else { -1.0 };
                let x = s * r.range(4.0, 12.0);
                let y = -r.range(1.0, 7.0);
                let vx = s * r.range(25.0, 70.0);
                let vy = -r.range(4.0, 16.0);
                let r0 = r.range(2.5, 4.0);
                let r1 = r.range(7.0, 11.0);
                let life = r.range(0.9, 1.5);
                let col = if r.chance(0.5) { c[6] } else { c[5] };
                let a = r.range(0.3, 0.42);
                let delay = r.range(0.0, 0.1);
                self.mist.add(x, y, vx, vy, r0, r1, life, col, a, delay);
            }
        }
        if self.once(K_SPRAY, HIT + 0.04) {
            for _ in 0..self.n_flake {
                let a = r.range(0.0, TAU);
                let y = js::sin(a) * 9.0 * SY - r.range(6.0, 15.0);
                let vx = js::cos(a) * r.range(25.0, 90.0);
                let vy = -r.range(30.0, 100.0);
                let life = r.range(0.7, 1.3);
                let col = if r.chance(0.5) { WHITE } else { c[6] };
                let size = r.range(0.6, 1.5);
                self.ps.spawn(P::FLAKE, js::cos(a) * 9.0, y, vx, vy, life, col, size, 0.0, 0);
            }
            for _ in 0..5 {
                let x = r.range(-13.0, 13.0);
                let y = -r.range(6.0, 20.0);
                let life = r.range(0.25, 0.55);
                let size = r.range(1.0, 2.4);
                let delay = r.range(0.0, 0.15);
                self.ps.spawn(P::STAR, x, y, 0.0, -4.0, life, c[6], size, delay, 0);
            }
        }
        if self.once(K_TEAR, HIT + TEAR) {
            // the beads on the finger tips tear off and arc away
            let h = height(TEAR, self.ch);
            let rt = lip(TEAR, self.ch);
            for f in &self.spikes {
                let a = f.a + r.range(-0.08, 0.08);
                let v = r.range(32.0, 88.0);
                let l = h * f.l;
                let vh = r.range(90.0, 190.0);
                let sz = if r.chance(0.3) { 3.0 } else { 2.0 };
                self.drops.add(Drop { x: js::cos(f.a) * (rt + l * 0.45), z: js::sin(f.a) * rt, h: h + l + 1.0, vx: js::cos(a) * v, vz: js::sin(a) * v, vh, s: sz, ..Drop::DEFAULT });
            }
        }
        // as the crown gives way its lip comes apart into drops
        let u = t - HIT;
        if u > 0.13 && u < 0.3 && r.chance(0.3) {
            let a = r.range(0.0, TAU);
            let rt = lip(u, self.ch);
            let v = r.range(15.0, 45.0);
            let h = self.scallop(a, height(u, self.ch)) * r.range(0.6, 1.0);
            let vh = r.range(-10.0, 45.0);
            let sz = if r.chance(0.3) { 2.0 } else { 1.0 };
            self.drops.add(Drop { x: js::cos(a) * rt, z: js::sin(a) * rt, h, vx: js::cos(a) * v, vz: js::sin(a) * v, vh, s: sz, ..Drop::DEFAULT });
        }
        if self.once(K_FALL, HIT + 0.3) {
            // the crown falls back, shedding a few heavy drops close in
            for _ in 0..8 {
                let a = r.range(0.0, TAU);
                let rl = lip(0.3, self.ch);
                let v = r.range(15.0, 40.0);
                let h = r.range(3.0, 7.0);
                let vh = r.range(30.0, 80.0);
                let sz = if r.chance(0.4) { 2.0 } else { 1.0 };
                self.drops.add(Drop { x: js::cos(a) * rl, z: js::sin(a) * rl, h, vx: js::cos(a) * v, vz: js::sin(a) * v, vh, s: sz, ..Drop::DEFAULT });
            }
        }
        if self.once(K_BEAD, HIT + JET + 0.12) {
            // the jet's tip pinches off into a bead that hangs, then drops back
            let vx = r.range(-6.0, 6.0);
            self.drops.add(Drop { x: 0.0, z: 0.2, h: jet_h(0.12, self.jk) + 1.0, vx, vz: 0.0, vh: 55.0, s: 3.0, ..Drop::DEFAULT });
            for _ in 0..3 {
                let x = r.range(-3.0, 3.0);
                let y = -jet_h(0.12, self.jk) + r.range(2.0, 8.0);
                let vx = r.range(-14.0, 14.0);
                let vy = -r.range(4.0, 12.0);
                let r1 = r.range(4.0, 6.0);
                let life = r.range(0.6, 1.0);
                self.mist.add(x, y, vx, vy, 2.0, r1, life, c[6], 0.3, 0.0);
            }
        }
        if self.once(K_SLUMP, HIT + JET + 0.38) {
            self.rings.add(0.0, 0.0, 3.0, 30.0, 1.5, &RippleOpts { n: 2.0, gap: 2.6, k: 0.9, ..RippleOpts::DEFAULT });
            for _ in 0..4 {
                let x = r.range(-6.0, 6.0);
                let y = -r.range(1.0, 4.0);
                let vx = r.range(-30.0, 30.0);
                let vy = -r.range(3.0, 10.0);
                let r1 = r.range(6.0, 9.0);
                let life = r.range(0.8, 1.2);
                self.mist.add(x, y, vx, vy, 2.5, r1, life, c[5], 0.28, 0.0);
            }
        }
        // the stone sinks and lets go of its air: a few bubbles come up and pop
        for (i, at) in [(0, 0.95), (1, 1.2), (2, 1.5)] {
            if self.once(K_GLUG + i, HIT + at) {
                let x = r.range(-5.0, 5.0);
                let z = r.range(-6.0, 6.0);
                let br = r.range(1.3, 2.3);
                self.bubbles.push(Bubble { x, z, t0: t, r: br, popped: false });
            }
        }
        for b in &mut self.bubbles {
            if !b.popped && t - b.t0 > 0.2 {
                b.popped = true;
                self.rings.add(b.x, b.z, 1.0, 7.0, 0.6, &RippleOpts { n: 1.0, k: 0.9, ..RippleOpts::DEFAULT });
                self.plinks.push(Plink { x: b.x, y: b.z * SY, s: 1.0, age: 0.0 });
                for _ in 0..2 {
                    let vx = r.range(-20.0, 20.0);
                    let vz = r.range(-10.0, 10.0);
                    let vh = r.range(50.0, 90.0);
                    self.drops.add(Drop { x: b.x, z: b.z, h: 1.0, vx, vz, vh, s: 1.0, small: true, life: 1.0, ..Drop::DEFAULT });
                }
            }
        }
        let mut i = self.plinks.len();
        while i > 0 {
            i -= 1;
            self.plinks[i].age += dt;
            if self.plinks[i].age > 0.14 {
                self.plinks.remove(i);
            }
        }
        let rings = &mut self.rings;
        let plinks = &mut self.plinks;
        self.drops.update_with(dt, |drops, d| {
            // every drop that comes down plinks: a white fleck, a ring, and the bigger ones throw up a tiny crown
            rings.add(d.x, d.z, 0.6, 2.0 + d.s * 1.8, 0.34 + d.s * 0.1, &RippleOpts { n: 1.0, k: 0.95, hot: 0.06, ..RippleOpts::DEFAULT });
            plinks.push(Plink { x: d.x, y: d.z * SY, s: d.s, age: 0.0 });
            if d.s > 1.0 && !d.small {
                let mut i = 0.0;
                while i < d.s {
                    let a = r.range(0.0, TAU);
                    let v = r.range(10.0, 34.0);
                    let vh = r.range(55.0, 110.0);
                    drops.add(Drop { x: d.x, z: d.z, h: 0.5, vx: js::cos(a) * v, vz: js::sin(a) * v, vh, s: 1.0, small: true, life: 1.0, ..Drop::DEFAULT });
                    i += 1.0;
                }
            }
        });
        self.rings.update(dt);
        self.mist.update(dt);
        self.ps.update(dt);
        self.lights.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }

    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let c = &self.c;
        let u = self.t - HIT;
        // the cavity the stone punches, dark inside the foot of the crown
        if u > 0.0 && u < 0.26 {
            let r = foot(u) * 0.85 * (1.0 - smooth(0.12, 0.26, u));
            let (c1, c2) = (c[1], c[2]);
            p.ellipse(0.0, 0.0, r, r * SY + 0.6, move |_: f64, a: f64| if js::sin(a) < 0.0 { c1 } else { c2 }, 1.0);
        }
        self.rings.draw(p, c, -1.0);
        p.on(Layer::Base);
        self.crown(p, true);
        self.drops.draw(p, c, Some(Pass::Back));
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let t = self.t;
        let c = &self.c;
        let u = t - HIT;
        self.rings.draw(p, c, 1.0);
        if u > 0.2 {
            let rx = 4.0 + 11.0 * ease::out_cubic(clamp01((u - 0.2) / 0.7));
            let k = smooth(0.2, 0.32, u) * (1.0 - smooth(0.5, 2.0, u)) * 0.9;
            lace(p, 0.0, 0.0, rx, rx * SY + 0.5, k, c, t, self.seed);
        }
        self.crown(p, false);
        self.jet(p);
        for b in &self.bubbles {
            let g = (t - b.t0) / 0.2;
            if g > 1.0 {
                continue;
            }
            let r = b.r * ease::out_back(g);
            let x = b.x;
            let y = b.z * SY;
            let mut a = PI;
            while a <= TAU + 0.01 {
                p.dot(x + js::cos(a) * r, y + js::sin(a) * r, c[6], 1.0);
                a += 0.5 / js::max(1.0, r);
            }
            p.px(x - r * 0.4, y - r * 0.6, WHITE);
            p.glow(x, y - 1.0, 4.0, c[5], 0.25);
        }
        for q in &self.plinks {
            let k = q.age / 0.14;
            if k < 0.5 {
                p.px(q.x, q.y, WHITE);
            }
            if q.s > 1.0 {
                p.line(q.x, q.y - 1.0, q.x, q.y - 1.0 - 3.0 * (1.0 - k), if k < 0.4 { WHITE } else { c[6] }, 1.0);
            }
            p.glow(q.x, q.y, 4.0, c[5], 0.3 * (1.0 - k));
        }
        self.drops.draw(p, c, Some(Pass::Front));
        // the hit: a flat white flash on the surface for two frames
        if (0.0..0.07).contains(&u) {
            let c6 = c[6];
            p.ellipse(0.0, 0.0, 10.0, 2.4, move |d: f64, _: f64| if d < 0.6 { WHITE } else { c6 }, 1.0);
            sparkle(p, 0.0, -3.0, 5.0 * (1.0 - u / 0.07), c[6], c[5], 0.5);
        }
        // the stone, falling fast with a streak of air off it
        if self.stone && t < HIT {
            let v = t / HIT;
            let y = -70.0 + 70.0 * (0.4 * v + 0.6 * v * v);
            p.line(0.0, y - 12.0, 0.0, y - 3.0, self.st[4], |w: f64| w * 0.8);
            pebble(p, 0.0, y, 2.6, &self.st);
        }
        self.mist.draw(p, c[5]);
        // spray and glints
        p.on(Layer::Front);
        self.ps.draw(p, None);
        self.lights.draw(p);
        // the disturbed water keeps a cool light on it while it settles
        if u > 0.0 {
            p.glow(0.0, -2.0, 34.0, c[4], 0.2 * (1.0 - smooth(0.0, 1.6, u)));
            p.glow(0.0, 2.0, 64.0, c[3], 0.16 * (1.0 - smooth(0.1, 2.1, u)));
        }
    }
}
