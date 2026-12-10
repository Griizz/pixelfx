// The lip's crescent (a thick arc, white on its outer rim, cooling to deep blue underneath, with light along it)
// follows Sprite Fusion's open-source slash (https://www.spritefusion.com/pixel-art-vfx/slash),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{billow, Drop, Drops, Mist, RippleOpts, Ripples};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;
use std::collections::HashMap;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Wave crash",
        desc: "A swell rolls in and steepens, its lip throws forward and curls over a dark barrel, then crashes into a burst of white foam and spray that surges on and fades to lace.",
        tags: &["water", "wave", "crash", "surf", "foam", "spray", "one-shot"],
        size: [224.0, 104.0],
        origin: [112.0, 86.0],
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        // palette: WATER
        options: r##"{
            "palette": ["#0a1630", "#123063", "#1b5596", "#2a7fc4", "#45a9e3", "#86d3f5", "#cdf1ff", "#ffffff"],
            "height": 1,
            "drops": 46,
            "spit": 14,
            "foam": 34,
            "fine": 34,
            "mist": 12,
            "sparkles": 10,
            "rings": 1,
            "glow": 1,
            "seed": 6
        }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        steps: &[("height", Step::Num(0.05)), ("rings", Step::Num(0.05)), ("glow", Step::Num(0.1))],
        controls: &[
            Control { key: "height", label: "Wave height", group: "Swell", help: "How tall the swell stands before it breaks.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "drops", label: "Burst drops", group: "Crash", help: "Drops flung out where the lip lands.", kind: ControlKind::Count { min: 0, max: 120 } },
            Control { key: "spit", label: "Spit plume", group: "Crash", help: "Drops shot straight up where the lip lands.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "foam", label: "Foam puffs", group: "Crash", help: "Puffs of white foam thrown from the burst.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "rings", label: "Ring reach", group: "Crash", help: "How far the rings spread from the crash.", kind: ControlKind::Num { min: 0.5, max: 2.0, step: 0.05 } },
            Control { key: "fine", label: "Fine spray", group: "Spray", help: "Fine spray hanging in the air over the burst.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "mist", label: "Mist", group: "Spray", help: "Soft mist drifting off the whitewater.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "sparkles", label: "Sparkles", group: "Spray", help: "Glints twinkling in the spray.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "glow", label: "Crest glow", group: "Light", help: "Strength of the light on the crest and whitewater.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "palette", label: "Water colours", group: "Light", help: "Ramp of the water, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const DUR: f64 = 3.2;
const SY: f64 = 0.22;
const G: f64 = 820.0;
const CRASH: f64 = 1.2;
const LIP0: f64 = 0.62;
const EDGE: f64 = 110.0;

// the swell: where its crest is, how tall, how steep its face, as it rolls in, crashes and runs on as whitewater
fn crest_x(t: f64) -> f64 {
    if t < CRASH {
        -80.0 + 72.0 * ease::in_out_sine(t / CRASH)
    } else {
        -8.0 + 30.0 * ease::out_cubic(clamp01((t - CRASH) / 1.4))
    }
}
fn crest_h(t: f64, hs: f64) -> f64 {
    let h = if t < CRASH {
        5.0 + 33.0 * ease::in_out_sine(clamp01(t / (CRASH * 0.92)))
    } else {
        38.0 * (1.0 - ease::out_cubic(clamp01((t - CRASH) / 0.45))) + 5.0 * (1.0 - smooth(CRASH, CRASH + 1.6, t))
    };
    h * hs
}
fn face_w(t: f64) -> f64 {
    if t < CRASH {
        24.0 - 16.0 * smooth(0.3, CRASH, t)
    } else {
        8.0 + 14.0 * smooth(CRASH, CRASH + 0.6, t)
    }
}
// the lip: thrown forward off the crest and falling, until its tip hits the water at CRASH
fn lip_k(t: f64) -> f64 {
    clamp01((t - LIP0) / (CRASH - LIP0))
}
fn height(x: f64, tt: f64, hs: f64) -> f64 {
    let xc = crest_x(tt);
    let a = crest_h(tt, hs);
    let dx = x - xc;
    a * js::exp(-js::pow(dx / (if dx < 0.0 { 30.0 } else { face_w(tt) }), 2.0))
}
// a point on the lip at s (0 at the crest, 1 at its tip), and its thickness there
fn lip(s: f64, tt: f64, hs: f64) -> [f64; 3] {
    let k = lip_k(tt);
    let xc = crest_x(tt);
    let a = crest_h(tt, hs);
    [xc + 1.0 + s * 30.0 * js::pow(k, 0.8), -a - 4.0 * s * (1.0 - s) * (1.0 + 4.0 * k) + s * s * a * ease::in_quad(k) * 0.98, (11.0 - 8.5 * s) * (0.5 + 0.5 * k)]
}

struct Puff {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    r0: f64,
    r1: f64,
    life: f64,
    max: f64,
    delay: f64,
}
struct Plink {
    x: f64,
    y: f64,
    age: f64,
}
#[derive(Clone, Copy)]
struct Cell {
    x: f64,
    y: f64,
    c: u32,
    q: f64,
}

struct WaveCrash {
    c: Vec<u32>,
    r: Rng,
    s: f64,
    ps: Particles,
    mist: Mist,
    lights: Lights,
    rings: Ripples,
    puffs: Vec<Puff>,
    plinks: Vec<Plink>,
    drops: Drops,
    t: f64,
    crashed: bool,
    hs: f64,
    rk: f64,
    gl: f64,
    n: [usize; 6],
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ..Default::default() });
    Box::new(WaveCrash {
        c,
        r,
        s: o.num("seed"),
        ps,
        mist: Mist::new(),
        lights: Lights::new(),
        rings: Ripples::new(SY),
        puffs: Vec::new(),
        plinks: Vec::new(),
        drops: Drops::new(SY, G, 0.35),
        t: 0.0,
        crashed: false,
        hs: o.num("height"),
        rk: o.num("rings"),
        gl: o.num("glow"),
        n: ["drops", "spit", "foam", "fine", "mist", "sparkles"].map(|k| o.num(k) as usize),
    })
}

impl WaveCrash {
    /// JS default delay = 0.
    #[allow(clippy::too_many_arguments)]
    fn puff(&mut self, x: f64, y: f64, vx: f64, vy: f64, r0: f64, r1: f64, life: f64, delay: f64) {
        self.puffs.push(Puff { x, y, vx, vy, r0, r1, life, max: life, delay });
    }

    // the swell's body, column by column
    fn body(&self, p: &mut Painter, fade: f64) {
        let (t, s, hs) = (self.t, self.s, self.hs);
        let c = &self.c;
        let xc = crest_x(t);
        let a0 = crest_h(t, hs);
        for xi in -110..110 {
            let xx = xi as f64;
            let x = xx + 0.5;
            let h = height(x, t, hs);
            let edge = 1.0 - smooth(EDGE - 24.0, EDGE, x.abs());
            if h < 0.6 || edge <= 0.0 {
                continue;
            }
            let face = x > xc;
            let near = js::exp(-js::pow((x - xc) / 9.0, 2.0));
            let a = fade * edge * 1.4;
            let mut yy = (-h).floor();
            while yy < 0.0 {
                let y = yy + 0.5;
                let u = (y + h) / h;
                let depth = y + h;
                let col = if depth < 1.0 {
                    if near > 0.5 && a0 > 14.0 && noise(x * 0.6 + t * 9.0, s) > -0.35 {
                        WHITE
                    } else if face {
                        c[5]
                    } else {
                        c[6]
                    }
                } else if depth < 2.4 && near > 0.35 && a0 > 14.0 {
                    if noise2(x * 0.5, y * 0.5 + t * 6.0, s + 1.0) > -0.1 {
                        WHITE
                    } else {
                        c[6]
                    }
                } else {
                    // face and back shade differently; blend the two across the crest so there's no seam
                    let win = near * (1.0 - u) * 1.6;
                    let up = noise2((x * 0.9 - y * 0.35) * 0.8, y * 0.12 + t * 5.0, s + 2.0);
                    let wind = noise2(x * 0.18 - t * 2.0, y * 0.9, s + 3.0);
                    let fi = if up > 0.55 && u < 0.85 {
                        6.0
                    } else if win > 0.8 {
                        5.0
                    } else if win > 0.45 || up > 0.3 {
                        4.0
                    } else if win > 0.2 || up > 0.05 {
                        3.0
                    } else if u < 0.6 {
                        2.0
                    } else {
                        1.0
                    };
                    let bi = if u < 0.14 || wind > 0.55 {
                        4.0
                    } else if wind > 0.25 || u < 0.32 {
                        3.0
                    } else if u < 0.7 {
                        2.0
                    } else {
                        1.0
                    };
                    c[js::round(bi + (fi - bi) * smooth(xc - 5.0, xc + 5.0, x)) as usize]
                };
                p.dot(xx, yy, col, a);
                yy += 1.0;
            }
        }
    }

    // the lip: a thick arc thrown off the crest, white along its outer edge, tinted through, dark underneath
    fn curl(&self, p: &mut Painter) {
        let (t, hs) = (self.t, self.hs);
        let c = &self.c;
        let k = lip_k(t);
        if k <= 0.0 || t >= CRASH {
            return;
        }
        let mut cells: Vec<Cell> = Vec::new();
        let mut index: HashMap<i64, usize> = HashMap::new();
        let mut s = 0.0;
        while s <= 1.0 {
            let [x, y, w] = lip(s, t, hs);
            let [x2, y2, _] = lip(js::min(1.0, s + 0.012), t, hs);
            let tx = x2 - x;
            let ty = y2 - y;
            let hl = js::hypot(tx, ty);
            let l = if hl != 0.0 && !hl.is_nan() { hl } else { 1.0 };
            let nx = ty / l;
            let ny = -tx / l;
            let mut q = 0.0;
            while q <= 1.0 {
                let px = x + nx * (q - 0.5) * w;
                let py = y + ny * (q - 0.5) * w;
                let key = (py.floor() * 1024.0 + px.floor()) as i64;
                // q 0 is the outer (upper) rim, 1 the underside
                let col = if q < 0.18 {
                    WHITE
                } else if q < 0.36 {
                    if s > 0.8 {
                        WHITE
                    } else {
                        c[6]
                    }
                } else if q < 0.56 {
                    c[5]
                } else if q < 0.76 {
                    c[4]
                } else {
                    c[3]
                };
                match index.get(&key) {
                    Some(&i) => {
                        if q < cells[i].q {
                            cells[i] = Cell { x: px, y: py, c: col, q };
                        }
                    }
                    None => {
                        index.insert(key, cells.len());
                        cells.push(Cell { x: px, y: py, c: col, q });
                    }
                }
                q += 0.5 / js::max(1.0, w);
            }
            s += 0.012;
        }
        for cl in &cells {
            p.px(cl.x, cl.y, cl.c);
        }
        let mut s = 0.0;
        while s <= 1.0 {
            let [x, y, w] = lip(s, t, hs);
            p.glow(x, y, 6.0 + w, c[5], 0.24 * k);
            s += 0.125;
        }
        // the tip glints as it throws
        let [tx, ty, _] = lip(1.0, t, hs);
        let g = js::sin(PI * clamp01((k - 0.55) / 0.45));
        if g > 0.05 {
            sparkle(p, tx, ty, 6.0 * g, c[6], c[5], 0.5 * g);
        }
        // light caught under the barrel
        let [bx, by, _] = lip(0.6, t, hs);
        p.glow(bx - 3.0, by + 8.0, 16.0, c[4], 0.25 * k);
    }

    // the sea it rolls on: a lit line along the surface, dark water under it, glints sliding along
    fn sea(&self, p: &mut Painter, fade: f64) {
        let c = &self.c;
        for xi in -110..110 {
            let xx = xi as f64;
            let x = xx + 0.5;
            let edge = 1.0 - smooth(EDGE - 30.0, EDGE, x.abs());
            let a = fade * edge;
            if a <= 0.02 {
                continue;
            }
            let g = noise(x * 0.3 - self.t * 3.0, self.s + 4.0);
            p.dot(xx, 0.0, if g > 0.55 { c[6] } else { c[4] }, a * 1.2);
            p.blend(x, 1.5, c[2], 0.6 * a);
            p.blend(x, 2.5, c[1], 0.45 * a);
        }
    }
}

impl Sim for WaveCrash {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let (t, hs) = (self.t, self.hs);
        let k = lip_k(t);
        let r = self.r.clone();
        let c = self.c.clone();
        // wind tears spray off the crest; the lip's tip sheds drops as it throws
        if t < CRASH && crest_h(t, hs) > 14.0 && r.chance(0.5) {
            let xc = crest_x(t);
            let a = crest_h(t, hs);
            let x = xc + r.range(-4.0, 3.0);
            let y = -a - r.range(0.0, 2.0);
            let vx = -r.range(20.0, 60.0);
            let vy = -r.range(10.0, 40.0);
            let life = r.range(0.5, 0.9);
            let col = if r.chance(0.5) { WHITE } else { c[6] };
            let size = r.range(0.6, 1.3);
            self.ps.spawn(P::FLAKE, x, y, vx, vy, life, col, size, 0.0, 0);
        }
        if k > 0.3 && t < CRASH && r.chance(0.35) {
            let [x, y, _] = lip(1.0, t, hs);
            let z = r.range(-3.0, 3.0);
            let vx = r.range(30.0, 90.0);
            let vz = r.range(-10.0, 10.0);
            let vh = r.range(-20.0, 40.0);
            let sz = if r.chance(0.3) { 2.0 } else { 1.0 };
            self.drops.add(Drop { x, z, h: -y, vx, vz, vh, s: sz, ..Drop::DEFAULT });
        }
        if !self.crashed && t >= CRASH {
            self.crashed = true;
            let [x0, _, _] = lip(1.0, CRASH - 1e-3, hs);
            self.lights.add(x0, -20.0, 56.0, c[5], 0.8, 0.55);
            self.lights.add(x0, -4.0, 22.0, WHITE, 0.6, 0.1);
            for _ in 0..self.n[0] {
                let a = r.range(-0.9, 0.6) * PI;
                let v = r.range(30.0, 120.0);
                let x = x0 + r.range(-6.0, 6.0);
                let z = r.range(-4.0, 4.0);
                let h = r.range(2.0, 8.0);
                let vh = r.range(120.0, 320.0);
                let sz = if r.chance(0.15) {
                    3.0
                } else if r.chance(0.35) {
                    2.0
                } else {
                    1.0
                };
                let delay = r.range(0.0, 0.1);
                self.drops.add(Drop { x, z, h, vx: js::cos(a) * v * 0.85 + 18.0, vz: js::sin(a) * v * 0.5, vh, s: sz, delay, ..Drop::DEFAULT });
            }
            // the spit: a plume shot straight up where the lip lands
            for _ in 0..self.n[1] {
                let x = x0 + r.range(-3.0, 3.0);
                let z = r.range(-2.0, 2.0);
                let h = r.range(2.0, 6.0);
                let vx = r.range(-15.0, 25.0);
                let vz = r.range(-8.0, 8.0);
                let vh = r.range(220.0, 300.0);
                let sz = if r.chance(0.3) { 2.0 } else { 1.0 };
                let delay = r.range(0.04, 0.16);
                self.drops.add(Drop { x, z, h, vx, vz, vh, s: sz, delay, ..Drop::DEFAULT });
            }
            for _ in 0..self.n[2] {
                let x = x0 + r.range(-12.0, 10.0);
                let y = -r.range(2.0, 12.0);
                let vx = r.range(-40.0, 130.0);
                let vy = -r.range(30.0, 150.0);
                let r0 = r.range(1.0, 2.0);
                let r1 = r.range(1.8, 4.2);
                let life = r.range(0.4, 0.95);
                let delay = r.range(0.0, 0.14);
                self.puff(x, y, vx, vy, r0, r1, life, delay);
            }
            // fine spray hangs in the air over the burst
            for _ in 0..self.n[3] {
                let a = r.range(-PI * 0.95, -PI * 0.05);
                let v = r.range(40.0, 160.0);
                let x = x0 + r.range(-8.0, 8.0);
                let y = -r.range(4.0, 14.0);
                let life = r.range(0.6, 1.3);
                let col = if r.chance(0.5) { WHITE } else { c[6] };
                let size = r.range(0.6, 1.4);
                let delay = r.range(0.0, 0.1);
                self.ps.spawn(P::FLAKE, x, y, js::cos(a) * v + 25.0, js::sin(a) * v, life, col, size, delay, 0);
            }
            for _ in 0..self.n[4] {
                let x = x0 + r.range(-10.0, 14.0);
                let y = -r.range(3.0, 16.0);
                let vx = r.range(-20.0, 70.0);
                let vy = -r.range(6.0, 24.0);
                let r1 = r.range(9.0, 15.0);
                let life = r.range(1.1, 1.7);
                let col = if r.chance(0.5) { c[6] } else { WHITE };
                let delay = r.range(0.0, 0.2);
                self.mist.add(x, y, vx, vy, 3.0, r1, life, col, 0.26, delay);
            }
            for _ in 0..self.n[5] {
                let x = x0 + r.range(-20.0, 24.0);
                let y = -r.range(6.0, 40.0);
                let life = r.range(0.3, 0.6);
                let size = r.range(1.0, 2.4);
                let delay = r.range(0.05, 0.4);
                self.ps.spawn(P::STAR, x, y, 0.0, -5.0, life, c[6], size, delay, 0);
            }
            self.rings.add(x0, 0.0, 6.0, 40.0 * self.rk, 1.2, &RippleOpts { n: 2.0, gap: 3.0, k: 1.1, hot: 0.12, ..RippleOpts::DEFAULT });
        }
        // the whitewater surges on, boiling up foam at its front, then calms
        if self.crashed && t < CRASH + 1.1 && r.chance(0.45 * (1.0 - (t - CRASH) / 1.1)) {
            let x = crest_x(t) + r.range(-6.0, 14.0);
            let y = -r.range(1.0, 4.0);
            let vx = r.range(10.0, 40.0);
            let vy = -r.range(10.0, 40.0);
            let r0 = r.range(0.9, 1.8);
            let r1 = r.range(1.8, 3.6);
            let life = r.range(0.4, 0.8);
            self.puff(x, y, vx, vy, r0, r1, life, 0.0);
        }
        if self.crashed && t < CRASH + 0.8 && r.chance(0.12) {
            let x = crest_x(t) + r.range(-8.0, 8.0);
            let y = -r.range(2.0, 6.0);
            let vx = r.range(10.0, 40.0);
            let vy = -r.range(3.0, 10.0);
            let r1 = r.range(7.0, 11.0);
            let life = r.range(0.8, 1.1);
            self.mist.add(x, y, vx, vy, 3.0, r1, life, c[6], 0.2, 0.0);
        }
        let mut i = self.puffs.len();
        while i > 0 {
            i -= 1;
            let f = &mut self.puffs[i];
            if f.delay > 0.0 {
                f.delay -= dt;
                continue;
            }
            f.life -= dt;
            if f.life <= 0.0 {
                self.puffs.remove(i);
                continue;
            }
            f.vx -= f.vx * 2.5 * dt;
            f.vy += (160.0 - f.vy * 2.5) * dt;
            f.x += f.vx * dt;
            f.y = js::min(f.y + f.vy * dt, -1.0);
        }
        let mut i = self.plinks.len();
        while i > 0 {
            i -= 1;
            self.plinks[i].age += dt;
            if self.plinks[i].age > 0.12 {
                self.plinks.remove(i);
            }
        }
        let rings = &mut self.rings;
        let plinks = &mut self.plinks;
        self.drops.update_with(dt, |_, d| {
            rings.add(d.x, d.z, 0.6, 2.0 + d.s * 1.8, 0.3 + d.s * 0.1, &RippleOpts { n: 1.0, k: 0.9, hot: 0.05, ..RippleOpts::DEFAULT });
            plinks.push(Plink { x: d.x, y: d.z * SY, age: 0.0 });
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
        let t = self.t;
        let fade = smooth(0.0, 0.25, t) * (1.0 - smooth(DUR - 0.7, DUR - 0.1, t));
        self.sea(p, fade);
        self.rings.draw(p, &self.c, -1.0);
        p.on(Layer::Base);
        self.drops.draw(p, &self.c, Some(Pass::Back));
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, hs, gl) = (self.t, self.hs, self.gl);
        let s = self.s;
        let c = &self.c;
        let fade = smooth(0.0, 0.25, t) * (1.0 - smooth(DUR - 0.7, DUR - 0.1, t));
        self.body(p, fade);
        self.curl(p);
        self.rings.draw(p, c, 1.0);
        // lace left on the water behind the surge, thinning out
        if self.crashed {
            let k = 1.0 - smooth(CRASH + 0.4, DUR - 0.15, t);
            let x0: f64 = -20.0;
            let x1 = crest_x(t) + 10.0;
            let mut xx = x0.floor();
            while xx < x1 {
                let x = xx + 0.5;
                let n = 1.0 - noise2(x * 0.35, t * 0.8, s + 7.0).abs() * 4.0;
                if n > 1.15 - k * 1.1 {
                    p.px(xx, 0.0, if n > 1.4 - k { WHITE } else { c[6] });
                }
                if n > 1.4 - k * 0.9 {
                    p.px(xx, 1.0, c[5]);
                }
                xx += 1.0;
            }
        }
        for f in &self.puffs {
            if f.delay > 0.0 {
                continue;
            }
            let g = 1.0 - f.life / f.max;
            let r = (f.r0 + (f.r1 - f.r0) * ease::out_cubic(g)) * (1.0 - smooth(0.7, 1.0, g));
            if r > 0.6 {
                billow(p, f.x, f.y, r, c, 1.0);
            }
        }
        for q in &self.plinks {
            if q.age < 0.06 {
                p.px(q.x, q.y, WHITE);
            }
            p.glow(q.x, q.y, 4.0, c[5], 0.25 * (1.0 - q.age / 0.12));
        }
        self.drops.draw(p, c, Some(Pass::Front));
        // the crash: a white burst where the lip lands
        let f = (t - CRASH) / 0.08;
        if (0.0..1.0).contains(&f) {
            let [x0, _, _] = lip(1.0, CRASH - 1e-3, hs);
            p.circle(x0, -3.0, 8.0 * (1.0 - f * 0.4), WHITE, 1.0);
            let c6 = c[6];
            p.ellipse(x0, 0.0, 14.0, 2.6, move |d: f64, _: f64| if d < 0.6 { WHITE } else { c6 }, 1.0);
        }
        // spray and glints
        p.on(Layer::Front);
        self.ps.draw(p, None);
        self.mist.draw(p, c[5]);
        self.lights.draw(p);
        // light: the crest catches it while it stands, the whitewater after
        if t < CRASH {
            p.glow(crest_x(t) + 4.0, -crest_h(t, hs) + 2.0, 26.0, c[4], 0.22 * smooth(0.2, CRASH, t) * gl);
            p.glow_line(crest_x(t) - 26.0, -crest_h(t, hs) * 0.45, crest_x(t), -crest_h(t, hs), 10.0, c[5], 0.14 * smooth(0.2, CRASH, t) * gl);
        } else {
            p.glow(crest_x(t), -10.0, 34.0, c[4], 0.26 * (1.0 - smooth(CRASH, DUR - 0.3, t)) * gl);
        }
    }
}
