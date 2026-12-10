use super::lib_::{ring_fast, PuffLight, Puffs, PuffsOpts, PK};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Hex sigil",
        desc: "A burning pen traces a cursed sigil in the air, its glyphs pop in one by one, then it flares white and crumbles into falling embers.",
        tags: &["shadow", "hex", "sigil", "rune", "curse", "magic", "circle", "one-shot"],
        size: [168.0, 128.0],
        origin: [84.0, 112.0],
        duration: 4.2,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        // palette: VOID
        options: r##"{ "palette": ["#06040b", "#150c26", "#2a1150", "#461a84", "#6f2cc0", "#9d5cec", "#cfa6ff", "#f6eaff"], "size": 1, "pen_sparks": 1, "pen_embers": 1, "streaks": 1, "glyph_sparks": 4, "flare_sparks": 24, "smoke": 8, "glow": 0.3, "seed": 7 }"##,
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        controls: &[
            Control { key: "size", label: "Sigil size", group: "Sigil", help: "How large the traced sigil is.", kind: ControlKind::Num { min: 0.6, max: 1.3, step: 0.05 } },
            Control { key: "glow", label: "Glow", group: "Sigil", help: "Strength of the glow behind the sigil.", kind: ControlKind::Num { min: 0.0, max: 0.8, step: 0.02 } },
            Control { key: "pen_sparks", label: "Pen sparks", group: "Pen", help: "How many sparks the burning pen spits.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "pen_embers", label: "Pen embers", group: "Pen", help: "How many burning embers drip from the pen.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "streaks", label: "Power streaks", group: "Pen", help: "How many streaks of power race in to the sigil.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "glyph_sparks", label: "Glyph sparks", group: "Glyphs", help: "Sparks as each glyph pops in.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "flare_sparks", label: "Flare sparks", group: "Flare", help: "Sparks sprayed when the sigil flares white.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "smoke", label: "Smoke puffs", group: "Flare", help: "Smoke rising as the sigil crumbles.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const CY: f64 = -50.0;
const RO: f64 = 28.0;
const RI: f64 = 22.0;
const RC: f64 = 6.0;
const GLYPH: f64 = 1.62;
const FLARE: f64 = 2.6;
const BREAK: f64 = 2.74;

#[derive(Clone, Copy)]
struct SPt {
    x: f64,
    y: f64,
    t: f64,
}

fn circle(r: f64, a0: f64) -> Vec<[f64; 2]> {
    let n = (r * TAU).ceil();
    (0..=(n as usize))
        .map(|i| {
            let i = i as f64;
            [js::cos(a0 + (i / n) * TAU) * r, CY + js::sin(a0 + (i / n) * TAU) * r]
        })
        .collect()
}

// the strokes, in the order the pen draws them, as points with the moment the pen passes each
fn strokes(s: f64) -> (Vec<SPt>, f64) {
    let mut paths: Vec<Vec<[f64; 2]>> = Vec::new();
    paths.push(circle(RO * s, -PI / 2.0));
    // a seven-pointed star, drawn in one stroke, three points round each time
    let mut star = Vec::new();
    for i in 0..=7 {
        let a = -PI / 2.0 + ((i * 3) % 7) as f64 * (TAU / 7.0);
        star.push([js::cos(a) * RI * s, CY + js::sin(a) * RI * s]);
    }
    paths.push(star);
    paths.push(circle(RI * s, -PI / 2.0));
    paths.push(circle(RC * s, PI / 2.0));
    paths.push(vec![[0.0, CY - 3.5], [2.0, CY], [0.0, CY + 3.5], [-2.0, CY], [0.0, CY - 3.5]]);
    // sample every half pixel, timing the pen along it
    let mut pts = Vec::new();
    let speeds = [420.0, 700.0, 550.0, 380.0, 300.0];
    let mut t = 0.12;
    for (k, path) in paths.iter().enumerate() {
        for i in 1..path.len() {
            let [x0, y0] = path[i - 1];
            let [x1, y1] = path[i];
            let l = js::hypot(x1 - x0, y1 - y0);
            let mut d = 0.0;
            while d < l {
                pts.push(SPt { x: x0 + ((x1 - x0) * d) / l, y: y0 + ((y1 - y0) * d) / l, t: t + d / speeds[k] });
                d += 0.5;
            }
            t += l / speeds[k];
        }
        t += 0.04;
    }
    (pts, t)
}

struct Glyph {
    x: f64,
    y: f64,
    segs: Vec<[[f64; 2]; 2]>,
    t: f64,
    popped: bool,
}

// seven small glyphs of our own: a spine and two or three branches on a 3x3 grid of nodes
fn glyphs(seed: f64, size: f64) -> Vec<Glyph> {
    (0..7)
        .map(|i| {
            let r = rng!(seed, i, 31);
            let mut segs = vec![[[1.0, 0.0], [1.0, 2.0]]];
            let mut k = 0.0;
            loop {
                let lim = 2.0 + if r.next() < 0.5 { 1.0 } else { 0.0 };
                if !(k < lim) {
                    break;
                }
                let a = [r.int(0.0, 2.0), r.int(0.0, 2.0)];
                let b0 = js::max(0.0, js::min(2.0, a[0] + r.int(-1.0, 1.0)));
                let b1 = js::max(0.0, js::min(2.0, a[1] + r.int(-1.0, 1.0)));
                let b = [b0, b1];
                if a[0] != b[0] || a[1] != b[1] {
                    segs.push([a, b]);
                }
                k += 1.0;
            }
            let ang = -PI / 2.0 + (i as f64 * TAU) / 7.0 + PI / 7.0;
            let rr = ((RO + RI) / 2.0) * size;
            Glyph { x: js::cos(ang) * rr, y: CY + js::sin(ang) * rr, segs, t: GLYPH + i as f64 * 0.07, popped: false }
        })
        .collect()
}

struct Glow {
    x: f64,
    y: f64,
    r: f64,
    k: f64,
    life: f64,
    max: f64,
}

struct HexSigil {
    c: Vec<u32>,
    r: Rng,
    pts: Vec<SPt>,
    end: f64,
    g: Vec<Glyph>,
    ps: Particles,
    embers: Particles,
    puffs: Puffs,
    bits: Bits,
    lights: Vec<Glow>,
    t: f64,
    pi: usize,
    flared: bool,
    broke: bool,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let size = o.num("size");
    let (pts, end) = strokes(size);
    let g = glyphs(o.num("seed"), size);
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![WHITE, c[7], c[6], c[5]]), ..Default::default() });
    let embers = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[7], c[6], c[5], c[4]]), ..Default::default() });
    let puffs = Puffs::new(PuffsOpts {
        rng: r.clone(),
        flame: vec![WHITE, c[7], c[6], c[5], c[4], c[3], c[2], c[1], c[0]],
        soot: vec![mix(c[3], c[2], 0.5), mix(c[2], c[1], 0.5)],
        cap: mix(c[4], c[2], 0.5),
        rim: vec![c[6], c[5], c[4]],
        floor: Some(Box::new(|_| 0.0)),
    });
    let bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    Box::new(HexSigil { c, r, pts, end, g, ps, embers, puffs, bits, lights: Vec::new(), t: 0.0, pi: 0, flared: false, broke: false })
}

impl HexSigil {
    fn pen(&self) -> SPt {
        self.pts[std::cmp::min(self.pts.len() - 1, self.pi)]
    }
}

impl Sim for HexSigil {
    fn update(&mut self, dt: f64, o: &Opts) {
        self.t += dt;
        let t = self.t;
        let c = self.c.clone();
        let r = self.r.clone();
        let (pen_sparks, pen_embers, streaks) = (o.num("pen_sparks"), o.num("pen_embers"), o.num("streaks"));
        // the pen: it spits sparks and drips burning embers as it writes
        while self.pi < self.pts.len() - 1 && self.pts[self.pi + 1].t <= t {
            self.pi += 1;
        }
        if t > 0.12 && t < self.end {
            let q = self.pen();
            if r.chance(dt * 70.0 * pen_sparks) {
                let vx = r.range(-70.0, 70.0);
                let vy = r.range(-100.0, 20.0);
                let life = r.range(0.12, 0.35);
                self.ps.spawn(P::SPARK, q.x, q.y, vx, vy, life, WHITE, 1.0, 0.0, 0);
            }
            if r.chance(dt * 10.0 * pen_embers) {
                let vx = r.range(-12.0, 12.0);
                let vy = r.range(5.0, 25.0);
                let life = r.range(0.5, 0.9);
                self.embers.spawn(P::EMBER, q.x, q.y, vx, vy, life, WHITE, 1.0, 0.0, 0);
            }
        }
        // power drawn into the sigil while it's written and held: streaks racing in to its heart
        if t > 0.2 && t < FLARE - 0.05 && r.chance(dt * (8.0 + 14.0 * smooth(0.2, FLARE, t)) * streaks) {
            let a = r.range(0.0, TAU);
            let d0 = r.range(40.0, 60.0);
            let tt = r.range(0.22, 0.32);
            let v = (d0 * 3.0) / (js::exp(3.0 * tt) - 1.0);
            let col = if r.chance(0.5) { c[7] } else { c[6] };
            self.ps.spawn(P::STREAK, js::cos(a) * d0, CY + js::sin(a) * d0, -js::cos(a) * v, -js::sin(a) * v, tt, col, 1.0, 0.0, 0);
        }
        for g in self.g.iter_mut() {
            if !g.popped && t >= g.t {
                g.popped = true;
                self.lights.push(Glow { x: g.x, y: g.y, r: 14.0, k: 0.7, life: 0.2, max: 0.2 });
                for _ in 0..o.num("glyph_sparks") as usize {
                    let vx = r.range(-60.0, 60.0);
                    let vy = r.range(-70.0, 20.0);
                    let life = r.range(0.1, 0.25);
                    self.ps.spawn(P::SPARK, g.x, g.y, vx, vy, life, WHITE, 1.0, 0.0, 0);
                }
            }
        }
        if t >= FLARE && !self.flared {
            self.flared = true;
            self.lights.push(Glow { x: 0.0, y: CY, r: 96.0, k: 1.4, life: 0.45, max: 0.45 });
            self.lights.push(Glow { x: 0.0, y: CY, r: 44.0, k: 1.0, life: 0.14, max: 0.14 });
            for _ in 0..o.num("flare_sparks") as usize {
                let a = r.range(0.0, TAU);
                let sp = r.range(60.0, 130.0);
                let life = r.range(0.2, 0.45);
                self.ps.spawn(P::SPARK, js::cos(a) * 13.0, CY + js::sin(a) * 13.0, js::cos(a) * sp, js::sin(a) * sp - 30.0, life, WHITE, 1.0, 0.0, 0);
            }
        }
        if t >= BREAK && !self.broke {
            // it crumbles: every stroke breaks into burning fragments that tumble down and bounce
            self.broke = true;
            let mut i = 0;
            while i < self.pts.len() - 1 {
                let q = self.pts[i];
                let n = self.pts[i + 1];
                let a = js::atan2(n.y - q.y, n.x - q.x);
                self.bits.add(Bit {
                    kind: B::SHARD,
                    x: q.x,
                    y: q.y,
                    vx: r.range(-8.0, 8.0),
                    vy: r.range(-12.0, 6.0),
                    g: r.range(0.22, 0.45),
                    drag: 0.6,
                    bounce: 0.25,
                    life: r.range(0.8, 1.2),
                    a,
                    va: r.range(-3.0, 3.0),
                    s: r.range(2.5, 3.5),
                    c: r.pick(&[c[7], c[6], c[6], c[5]]),
                    ..Bit::default()
                });
                if i % 27 == 0 {
                    let vx = r.range(-10.0, 10.0);
                    let vy = -r.range(10.0, 40.0);
                    let life = r.range(0.6, 1.1);
                    self.embers.spawn(P::EMBER, q.x, q.y, vx, vy, life, WHITE, 1.0, 0.0, 0);
                }
                i += 7;
            }
            for g in &self.g {
                let vx = r.range(-6.0, 6.0);
                let vy = -r.range(8.0, 18.0);
                let life = r.range(0.7, 1.1);
                let size = r.range(3.0, 5.0);
                self.puffs.spawn(PK::SOOT, g.x, g.y, vx, vy, life, size, 0.0, false);
            }
            for _ in 0..o.num("smoke") as usize {
                let x = r.range(-20.0, 20.0);
                let y = CY + r.range(-20.0, 20.0);
                let vx = r.range(-8.0, 8.0);
                let vy = -r.range(6.0, 16.0);
                let life = r.range(0.8, 1.2);
                let size = r.range(3.0, 6.0);
                let delay = r.range(0.0, 0.15);
                self.puffs.spawn(PK::SOOT, x, y, vx, vy, life, size, delay, false);
            }
        }
        let mut i = self.lights.len();
        while i > 0 {
            i -= 1;
            self.lights[i].life -= dt;
            if self.lights[i].life <= 0.0 {
                self.lights.remove(i);
            }
        }
        self.bits.update(dt);
        self.ps.update(dt);
        self.embers.update(dt);
        self.puffs.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let (c, t) = (&self.c, self.t);
        p.on(Layer::Front);
        self.puffs.draw(p, PK::SOOT, Some(PuffLight { x: 0.0, y: CY, k: if self.broke { 0.3 } else { 0.0 }, reach: 50.0 }));
        let k = if t < BREAK { smooth(0.1, 0.6, t) } else { 1.0 - smooth(BREAK, BREAK + 0.6, t) };
        if k > 0.0 {
            p.glow(0.0, CY, 52.0, c[4], o.num("glow") * k);
        }
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let (c, t) = (&self.c, self.t);
        if !self.broke {
            // the traced lines
            let hold = if t > self.end { 0.5 + 0.5 * js::sin((t - self.end) * 9.0) } else { 0.0 };
            let white = t >= FLARE;
            for q in &self.pts {
                if q.t > t {
                    break;
                }
                let age = t - q.t;
                p.px(
                    q.x,
                    q.y,
                    if white || age < 0.05 {
                        WHITE
                    } else if age < 0.15 {
                        c[7]
                    } else if age < 0.35 || hold > 0.75 {
                        c[6]
                    } else {
                        c[5]
                    },
                );
            }
            if white {
                for q in &self.pts {
                    if js::i32(q.x * 2.0) % 3 == 0 {
                        p.light(q.x, q.y, c[6], 0.5);
                    }
                }
            }
            // glyphs: each pops in white and settles
            for g in &self.g {
                if t < g.t {
                    continue;
                }
                let age = t - g.t;
                let col = if white || age < 0.06 {
                    WHITE
                } else if age < 0.2 || hold > 0.75 {
                    c[7]
                } else {
                    c[6]
                };
                for [a, b] in &g.segs {
                    p.line(g.x - 2.0 + a[0] * 2.0, g.y - 2.0 + a[1] * 2.0, g.x - 2.0 + b[0] * 2.0, g.y - 2.0 + b[1] * 2.0, col, 1.0);
                }
                if age < 0.18 {
                    ring_fast(p, g.x, g.y, 2.0 + 4.0 * (age / 0.18), 1.0, if age < 0.09 { c[7] } else { c[5] }, 1.0);
                }
                p.glow(g.x, g.y, 6.0, c[5], 0.25);
            }
            // the pen: a white-hot point with a little cross of light
            if t > 0.12 && t < self.end + 0.05 {
                let q = self.pen();
                sparkle(p, q.x, q.y, 3.0 + js::sin(t * 60.0), c[7], c[6], 0.6);
                p.glow(q.x, q.y, 16.0, c[6], 0.55);
            }
        }
        // the flare: a burst ring as it goes white
        let fu = (t - FLARE) / 0.35;
        let bu = (t - FLARE) / 0.22;
        if bu > 0.0 && bu < 1.0 {
            sparkle(p, 0.0, CY, 18.0 * (1.0 - bu), c[7], c[5], 0.9 * (1.0 - bu));
        }
        if fu > 0.0 && fu < 1.0 {
            ring_fast(p, 0.0, CY, RO * o.num("size") + 3.0 + 12.0 * ease::out_cubic(fu), js::max(1.0, 3.0 * (1.0 - fu)), if fu < 0.4 { WHITE } else if fu < 0.7 { c[6] } else { c[4] }, 1.0);
        }
        self.bits.draw(p);
        self.puffs.draw(p, PK::FLAME, None);
        self.ps.draw(p, None);
        self.embers.draw(p, None);
        for l in &self.lights {
            let q = l.life / l.max;
            p.glow(l.x, l.y, l.r * (0.6 + 0.4 * q), if l.k > 1.0 { c[5] } else { c[6] }, l.k * q * q);
        }
    }
}
