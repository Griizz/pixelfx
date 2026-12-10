// The crack-and-burst recipe (cracks walking out from the point of impact, a white frame, the ice flung apart
// as shards with ice dust and glints) is adapted from Sprite Fusion's open-source ice
// (https://www.spritefusion.com/pixel-art-vfx/ice), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{centroid, draw_fractures, end_by, fractures, in_poly, split_poly, DrawFracOpts, FracOpts, Pane, PaneEv, Panes};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 2.8;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Ice shatter",
        desc: "A block of ice takes a hit from the left: it jolts, cracks race over its faces, it flashes white and bursts into chunks that tumble, bounce and skid off in a roll of ice dust.",
        tags: &["ice", "shatter", "break", "destroy", "impact", "directional", "one-shot"],
        size: [224.0, 112.0],
        origin: [68.0, 90.0],
        duration: D,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#151a3d", "#212f6b", "#2c58aa", "#3a8bd8", "#62c8f4", "#a6ecff", "#dcfbff", "#ffffff"], "chunk_size": 1, "force": 1, "shards": 46, "dust": 9, "flurry": 16, "glints": 7, "hit_sparks": 12, "cracks": 4, "long_cracks": 6, "bubbles": 5, "seed": 6 }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        controls: &[
            Control { key: "chunk_size", label: "Chunk size", group: "Block", help: "How big the large chunks are when the block bursts (bigger means fewer).", kind: ControlKind::Num { min: 0.4, max: 2.0, step: 0.05 } },
            Control { key: "force", label: "Burst force", group: "Block", help: "How hard the chunks and shards are flung.", kind: ControlKind::Num { min: 0.5, max: 1.2, step: 0.05 } },
            Control { key: "cracks", label: "Impact cracks", group: "Cracks", help: "Short cracks around the point of impact.", kind: ControlKind::Count { min: 1, max: 8 } },
            Control { key: "long_cracks", label: "Long cracks", group: "Cracks", help: "Long cracks racing across the faces.", kind: ControlKind::Count { min: 1, max: 10 } },
            Control { key: "bubbles", label: "Air bubbles", group: "Cracks", help: "Bubbles trapped in the ice.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "hit_sparks", label: "Hit sparks", group: "Sparks", help: "Sparks thrown off at the moment of impact.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "shards", label: "Ice shards", group: "Debris", help: "Small shards flung out of the block.", kind: ControlKind::Count { min: 0, max: 100 } },
            Control { key: "dust", label: "Ice dust", group: "Debris", help: "Puffs of ice dust rolling out.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "flurry", label: "Snow flurry", group: "Debris", help: "Flakes of snow thrown up by the burst.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "glints", label: "Glints", group: "Debris", help: "Glints that wink in the burst.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const HIT: f64 = 0.26;
const CRACK2: f64 = 0.4;
const SHIVER: f64 = 0.54;
const FLASH: f64 = 0.62;
const BURST: f64 = 0.68;
const FRONT: [[f64; 2]; 4] = [[-16.0, 0.0], [-16.0, -28.0], [12.0, -28.0], [12.0, 0.0]];
const TOP: [[f64; 2]; 4] = [[-16.0, -28.0], [-8.0, -34.0], [20.0, -34.0], [12.0, -28.0]];
const SIDE: [[f64; 2]; 4] = [[12.0, 0.0], [12.0, -28.0], [20.0, -34.0], [20.0, -6.0]];
const SIL: [[f64; 2]; 6] = [[-16.0, 0.0], [-16.0, -28.0], [-8.0, -34.0], [20.0, -34.0], [20.0, -6.0], [12.0, 0.0]];
const HIT_AT: [f64; 2] = [-16.0, -15.0];
const PLANE: [[f64; 2]; 4] = [[-16.0, -21.0], [-5.0, -28.0], [3.0, -13.0], [-16.0, -9.0]];
const SHADE: [[f64; 2]; 3] = [[5.0, -28.0], [12.0, -28.0], [12.0, -10.0]];

fn inside(x: f64, y: f64) -> bool {
    in_poly(&SIL, x, y)
}

#[allow(clippy::too_many_arguments)]
fn splinter(bits: &mut Bits, r: &Rng, c: &[u32], x: f64, y: f64, vx: f64, n: usize) {
    for _ in 0..n {
        bits.add(Bit {
            kind: B::SHARD,
            x: x + r.range(-2.0, 2.0),
            y: y - 1.0,
            vx: vx * 0.6 + r.range(-35.0, 45.0),
            vy: -r.range(30.0, 100.0),
            g: 0.8,
            drag: 0.6,
            bounce: 0.35,
            life: r.range(0.4, 0.8),
            a: r.range(0.0, TAU),
            va: r.range(-18.0, 18.0),
            s: r.range(1.2, 2.4),
            c: c[r.int(4.0, 7.0) as usize],
            ..Bit::default()
        });
    }
}

fn chop(r: &Rng, pts: Vec<[f64; 2]>, max: f64, depth: u32) -> Vec<Vec<[f64; 2]>> {
    let c = centroid(&pts);
    if c.area < max || depth > 4 {
        return vec![pts];
    }
    let x = c.x + r.range(-1.0, 1.0);
    let y = c.y + r.range(-1.0, 1.0);
    let a = r.range(0.0, PI);
    split_poly(&pts, x, y, a).into_iter().flat_map(|q| chop(r, q, max, depth + 1)).collect()
}

struct Scuff {
    x: f64,
    t: f64,
}

struct Shatter {
    c: Vec<u32>,
    r: Rng,
    ps: Particles,
    bits: Bits,
    lights: Lights,
    panes: Panes,
    scuffs: Vec<Scuff>,
    veins: Vec<[f64; 2]>,
    bubbles: Vec<[f64; 3]>,
    cracks: Vec<Vec<[f64; 3]>>,
    cracks2: Vec<Vec<[f64; 3]>>,
    t: f64,
    struck: bool,
    burst: bool,
    wave2: bool,
    white: bool,
    chunk: f64,
    force: f64,
    shards: usize,
    dust: usize,
    flurry: usize,
    glints: usize,
    sparks: usize,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[7], c[6], c[5], c[4]]), haze: Some(c[5]), ..Default::default() });
    let bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    let panes = Panes::new(Some(Box::new(|_| 0.0)));
    let mut veins = Vec::new();
    let mut bubbles = Vec::new();
    for _ in 0..3 {
        let mut x = r.range(-12.0, 8.0);
        let mut y = r.range(-24.0, -6.0);
        let mut a = r.range(0.0, TAU);
        for _ in 0..9 {
            a += r.range(-0.6, 0.6);
            x += js::cos(a) * 1.5;
            y += js::sin(a) * 1.2;
            if !(-14.0..=10.0).contains(&x) || !(-26.0..=-2.0).contains(&y) {
                break;
            }
            veins.push([x.floor(), y.floor()]);
        }
    }
    for _ in 0..o.num("bubbles") as usize {
        let bx = r.int(-12.0, 8.0);
        let by = r.int(-23.0, -4.0);
        let big = if r.chance(0.4) { 1.0 } else { 0.0 };
        bubbles.push([bx, by, big]);
    }
    let cracks = fractures(&r, &inside, HIT_AT[0] + 1.0, HIT_AT[1], o.num("cracks") as usize, FracOpts { len: 8.0, a0: Some(-0.9), spread: 1.9, ..FracOpts::default() });
    let cracks2 = fractures(&r, &inside, HIT_AT[0] + 1.0, HIT_AT[1], o.num("long_cracks") as usize, FracOpts { len: 18.0, a0: Some(-1.3), spread: 2.7, fork: 0.16, ..FracOpts::default() });
    Box::new(Shatter { c, r, ps, bits, lights: Lights::new(), panes, scuffs: Vec::new(), veins, bubbles, cracks, cracks2, t: 0.0, struck: false, burst: false, wave2: false, white: false, chunk: o.num("chunk_size"), force: o.num("force"), shards: o.num("shards") as usize, dust: o.num("dust") as usize, flurry: o.num("flurry") as usize, glints: o.num("glints") as usize, sparks: o.num("hit_sparks") as usize })
}

impl Shatter {
    fn jolt(&self) -> f64 {
        let t = self.t;
        if (HIT..HIT + 0.05).contains(&t) {
            2.0
        } else if (HIT + 0.05..HIT + 0.12).contains(&t) {
            1.0
        } else if (SHIVER..FLASH).contains(&t) {
            if (t * 40.0).floor() % 2.0 != 0.0 { 1.0 } else { 0.0 }
        } else {
            0.0
        }
    }
    fn draw_block(&self, p: &mut Painter) {
        let (t, c) = (self.t, &self.c);
        if t >= BURST {
            return;
        }
        let jx = self.jolt();
        let wh = t >= FLASH;
        let sweep = -40.0 + 70.0 * seg(t, 0.04, 0.3);
        let sh = |pts: &[[f64; 2]]| -> Vec<[f64; 2]> { pts.iter().map(|&[x, y]| [x + jx, y]).collect() };
        p.poly(&sh(&[[-17.0, 1.0], [-17.0, -28.5], [-8.3, -35.2], [21.0, -35.2], [21.0, -5.6], [12.5, 1.0]]), c[0], 1.0);
        if wh {
            p.poly(&sh(&SIL), WHITE, 1.0);
            return;
        }
        p.poly(
            &sh(&FRONT),
            |x: f64, y: f64| {
                let lx = x - jx;
                let d = lx + y * 0.8;
                if (d - sweep).abs() < 1.3 && y < -6.0 {
                    return WHITE;
                }
                if y < -9.0 && ((d + 21.0).abs() < 1.1 || (d + 16.5).abs() < 0.6) {
                    return c[6];
                }
                if (((lx + 7.5).abs() < 0.5 && y < -6.0) || ((y + 5.5).abs() < 0.5 && lx > -8.0)) && (lx.floor() + y.floor()) % 2.0 == 0.0 {
                    return c[5];
                }
                if in_poly(&PLANE, lx, y) {
                    return if y < -25.5 { c[6] } else { c[5] };
                }
                if in_poly(&SHADE, lx, y) {
                    return c[3];
                }
                if y < -25.5 {
                    c[5]
                } else if y < -8.0 {
                    c[4]
                } else if y < -2.5 {
                    c[3]
                } else {
                    c[2]
                }
            },
            1.0,
        );
        p.poly(&sh(&TOP), |x: f64, y: f64| if y > -29.5 { c[7] } else if y < -32.5 { c[5] } else if rand!(x.floor(), y.floor(), 3) < 0.08 { c[7] } else { c[6] }, 1.0);
        p.poly(
            &sh(&SIDE),
            |x: f64, y: f64| {
                let lx = x - jx;
                if lx < 13.5 || ((lx - 16.5).abs() < 0.6 && y < -8.0) {
                    c[3]
                } else if y > (lx - 12.0) * -0.75 - 3.0 {
                    c[1]
                } else {
                    c[2]
                }
            },
            1.0,
        );
        for &[x, y] in &self.veins {
            p.px(x + jx, y, c[5]);
        }
        for &[x, y, big] in &self.bubbles {
            p.px(x + jx, y, c[6]);
            if big != 0.0 {
                p.px(x + jx + 1.0, y, c[5]);
                p.px(x + jx, y + 1.0, c[5]);
            }
        }
        let mut e = |a: [f64; 2], b: [f64; 2], col: u32| p.line(a[0] + jx, a[1], b[0] + jx, b[1], col, 1.0);
        e([-16.0, -28.0], [12.0, -28.0], WHITE);
        e([-16.0, -28.0], [-8.0, -34.0], c[6]);
        e([-8.0, -34.0], [20.0, -34.0], c[5]);
        e([12.0, -28.0], [20.0, -34.0], c[7]);
        e([-16.0, -1.0], [-16.0, -28.0], c[5]);
        e([12.0, -1.0], [12.0, -28.0], c[6]);
        e([20.0, -6.0], [20.0, -34.0], c[3]);
        e([13.0, -1.0], [20.0, -6.0], c[1]);
        if t >= HIT {
            draw_fractures(p, &self.cracks, (t - HIT) * 170.0, c, &DrawFracOpts { ox: jx, ..DrawFracOpts::default() });
        }
        if t >= CRACK2 {
            draw_fractures(p, &self.cracks2, (t - CRACK2) * 200.0, c, &DrawFracOpts { ox: jx, ..DrawFracOpts::default() });
        }
    }
    fn draw_floor(&self, p: &mut Painter) {
        let (t, c) = (self.t, &self.c);
        let out = 1.0 - smooth(BURST + 0.6, BURST + 1.5, t);
        if out > 0.0 {
            for x in -22..=26 {
                let x = x as f64;
                let d = (x - 2.0).abs() / 24.0;
                let h = rand!(x, 41);
                let a = out * clamp01((1.1 - d) / 0.25);
                if a <= 0.0 {
                    continue;
                }
                p.dot(x, 0.0, if h < 0.35 { WHITE } else { c[6] }, a);
                if h < 0.4 && (x < -16.0 || x > 20.0) {
                    p.dot(x, -1.0, c[5], a);
                }
                let mut j = 1.0;
                while j <= 1.0 + js::round(rand!(x, 7) * 3.0 * (1.0 - d)) {
                    p.dot(x, j, if j < 2.0 { c[5] } else { c[4] }, a * (1.0 - j / 5.0));
                    j += 1.0;
                }
            }
        }
        for s in &self.scuffs {
            let a = 1.0 - s.t / 0.9;
            if a > 0.0 {
                p.dot(s.x, 0.0, if s.t < 0.15 { WHITE } else { c[6] }, a);
                p.dot(s.x, 1.0, c[4], a * 0.6);
            }
        }
    }
    fn explode(&mut self) {
        let (c, r, ck, force) = (&self.c, &self.r, self.chunk, self.force);
        for (face, tone, max) in [(&FRONT, 0.6, 46.0 * ck), (&TOP, 1.0, 40.0 * ck), (&SIDE, 0.3, 46.0 * ck)] {
            for part in chop(r, face.to_vec(), max, 0) {
                let m = centroid(&part);
                let dx = m.x - HIT_AT[0];
                let dy = m.y - HIT_AT[1];
                let h = js::hypot(dx, dy);
                let d = if h != 0.0 && !h.is_nan() { h } else { 1.0 };
                let sp = r.range(50.0, 150.0) * (0.7 + 0.3 * (1.0 - d / 40.0)) * force;
                self.panes.add(Pane {
                    pts: part.iter().map(|&[x, y]| [x - m.x, y - m.y]).collect(),
                    x: m.x,
                    y: m.y,
                    vx: (dx / d) * sp * 0.9 + r.range(40.0, 110.0),
                    vy: (dy / d) * sp * 0.4 - r.range(60.0, 200.0),
                    a: 0.0,
                    va: r.range(-10.0, 10.0),
                    f: r.range(-0.9, 0.9),
                    vf: r.range(-7.0, 7.0),
                    tone: Some(tone),
                    lit: tone,
                    g: 0.9,
                    drag: 0.5,
                    bounce: 0.38,
                    solid: true,
                    brittle: 3.0,
                    crumble: Some(r.range(0.25, 0.6)),
                    life: r.range(1.5, 1.9),
                    ..Pane::DEFAULT
                });
            }
        }
        let ps = &mut self.ps;
        for _ in 0..self.shards {
            let x = r.range(-15.0, 19.0);
            let y = -r.range(1.0, 33.0);
            let dx = x - HIT_AT[0];
            let dy = y - HIT_AT[1];
            let h = js::hypot(dx, dy);
            let d = if h != 0.0 && !h.is_nan() { h } else { 1.0 };
            let sp = r.range(60.0, 200.0) * force;
            if !inside(x, y) {
                continue;
            }
            self.bits.add(Bit {
                kind: if r.chance(0.15) { B::CHUNK } else { B::SHARD },
                x,
                y,
                vx: (dx / d) * sp * 0.8 + r.range(20.0, 90.0),
                vy: (dy / d) * sp * 0.4 - r.range(60.0, 240.0),
                g: 0.85,
                drag: 0.6,
                bounce: 0.32,
                life: r.range(0.8, 1.4),
                a: r.range(0.0, TAU),
                va: r.range(-22.0, 22.0),
                s: r.range(1.2, 3.4),
                c: c[r.int(4.0, 7.0) as usize],
                ramp: Some(vec![c[1], c[3], c[4], c[6], c[7]]),
                ..Bit::default()
            });
        }
        for _ in 0..self.dust {
            ps.spawn(P::VAPOUR, r.range(-6.0, 18.0), -r.range(1.0, 6.0), r.range(10.0, 130.0), -r.range(2.0, 12.0), r.range(0.6, 1.1), c[6], r.range(2.2, 3.8), 0.0, 0);
        }
        for _ in 0..5 {
            ps.spawn(P::DUST, r.range(-6.0, 16.0), -r.range(1.0, 4.0), r.range(30.0, 110.0), -r.range(2.0, 8.0), r.range(0.5, 0.9), c[5], r.range(1.6, 2.8), 0.0, 0);
        }
        for _ in 0..4 {
            ps.spawn(P::VAPOUR, r.range(-8.0, 18.0), -r.range(8.0, 28.0), r.range(-10.0, 50.0), -r.range(8.0, 24.0), r.range(0.6, 1.0), c[6], r.range(2.6, 4.0), 0.0, 0);
        }
        for _ in 0..self.flurry {
            let a = r.range(-PI * 0.9, -0.1);
            let sp = r.range(40.0, 140.0);
            ps.spawn(P::FLAKE, r.range(-8.0, 16.0), -r.range(6.0, 28.0), js::cos(a) * sp + 20.0, js::sin(a) * sp, r.range(1.0, 1.6), if r.chance(0.6) { WHITE } else { c[6] }, r.range(0.5, 1.6), 0.0, 0);
        }
        for _ in 0..self.glints {
            ps.spawn(P::STAR, r.range(-14.0, 40.0), -r.range(4.0, 40.0), r.range(-8.0, 16.0), -r.range(4.0, 16.0), r.range(0.4, 0.8), if r.chance(0.5) { WHITE } else { c[6] }, r.range(1.0, 2.4), 0.0, 0);
        }
        self.lights.add(2.0, -17.0, 64.0, WHITE, 0.85, 0.14);
        self.lights.add(16.0, -18.0, 86.0, c[4], 0.5, 0.55);
    }
}

impl Sim for Shatter {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        if !self.struck && t >= HIT {
            self.struck = true;
            let (c, r) = (&self.c, &self.r);
            self.lights.add(HIT_AT[0], HIT_AT[1], 24.0, WHITE, 0.6, 0.08);
            self.lights.add(HIT_AT[0] + 6.0, HIT_AT[1], 40.0, c[5], 0.4, 0.3);
            for _ in 0..self.sparks {
                let a = PI + r.range(-0.9, 0.9);
                let sp = r.range(50.0, 120.0);
                self.ps.spawn(P::SPARK, HIT_AT[0] - 1.0, HIT_AT[1], js::cos(a) * sp, js::sin(a) * sp - 40.0, r.range(0.15, 0.4), WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..6 {
                let a = PI + r.range(-1.0, 0.8);
                let sp = r.range(40.0, 100.0);
                self.bits.add(Bit {
                    kind: B::SHARD,
                    x: HIT_AT[0] - 1.0,
                    y: HIT_AT[1] + r.range(-2.0, 2.0),
                    vx: js::cos(a) * sp,
                    vy: js::sin(a) * sp - 60.0,
                    g: 0.85,
                    drag: 0.6,
                    bounce: 0.3,
                    life: r.range(0.5, 0.9),
                    a: r.range(0.0, TAU),
                    va: r.range(-20.0, 20.0),
                    s: r.range(1.2, 2.4),
                    c: c[r.int(5.0, 7.0) as usize],
                    ..Bit::default()
                });
            }
        }
        if !self.wave2 && t >= CRACK2 {
            self.wave2 = true;
            let (c, r) = (&self.c, &self.r);
            self.lights.add(0.0, -16.0, 36.0, c[6], 0.35, 0.15);
            for _ in 0..3 {
                self.bits.add(Bit {
                    kind: B::SHARD,
                    x: r.range(-14.0, 18.0),
                    y: -r.range(4.0, 30.0),
                    vx: r.range(-30.0, 30.0),
                    vy: -r.range(10.0, 50.0),
                    g: 0.85,
                    drag: 0.6,
                    bounce: 0.3,
                    life: r.range(0.4, 0.7),
                    a: r.range(0.0, TAU),
                    va: r.range(-20.0, 20.0),
                    s: r.range(1.0, 2.0),
                    c: c[r.int(5.0, 7.0) as usize],
                    ..Bit::default()
                });
            }
        }
        if !self.white && t >= FLASH {
            self.white = true;
            self.lights.add(2.0, -17.0, 44.0, WHITE, 0.7, 0.08);
        }
        if !self.burst && t >= BURST {
            self.burst = true;
            self.explode();
        }
        let (c, r) = (&self.c, &self.r);
        let ps = &mut self.ps;
        let bits = &mut self.bits;
        let scuffs = &mut self.scuffs;
        if self.burst && t < BURST + 1.0 && r.chance(0.08) && !bits.list.is_empty() {
            let b = &bits.list[r.pick_index(bits.list.len())];
            let (bx, by) = (b.x, b.y);
            ps.spawn(P::STAR, bx, by - 1.0, 0.0, -3.0, r.range(0.2, 0.4), if r.chance(0.5) { WHITE } else { c[6] }, r.range(0.6, 1.5), 0.0, 0);
        }
        let mut i = scuffs.len();
        while i > 0 {
            i -= 1;
            scuffs[i].t += dt;
            if scuffs[i].t > 0.9 {
                scuffs.remove(i);
            }
        }
        ps.update(dt);
        bits.update(dt);
        self.panes.update(dt, |q, ev| match ev {
            PaneEv::Land { x, y, v } => {
                if v < 100.0 {
                    return;
                }
                ps.spawn(P::VAPOUR, x, y - 1.0, q.vx * 0.3 + r.range(-15.0, 15.0), -r.range(2.0, 10.0), r.range(0.4, 0.7), c[6], r.range(1.6, 2.8), 0.0, 0);
                splinter(bits, r, c, x, y, q.vx, 2);
                if r.chance(0.3) {
                    ps.spawn(P::STAR, x, y - 3.0, 0.0, -5.0, r.range(0.2, 0.4), WHITE, r.range(0.8, 1.6), 0.0, 0);
                }
            }
            PaneEv::Skid { x, .. } => {
                if r.chance(0.5) {
                    scuffs.push(Scuff { x: js::round(x + r.range(-1.0, 1.0)), t: 0.0 });
                }
            }
            PaneEv::Crumble => {
                splinter(bits, r, c, q.x, 0.0, q.vx, 3);
                ps.spawn(P::VAPOUR, q.x, -1.0, r.range(-10.0, 14.0), -r.range(2.0, 6.0), r.range(0.4, 0.7), c[6], r.range(1.2, 2.0), 0.0, 0);
            }
        });
        self.lights.update(dt);
        end_by(t, D, &mut [ps, bits, &mut self.panes]);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        self.draw_floor(p);
        p.on(Layer::Base);
        self.ps.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c) = (self.t, &self.c);
        self.draw_block(p);
        let h = t - HIT;
        if (0.0..0.2).contains(&h) {
            sparkle(p, HIT_AT[0] - 1.0, HIT_AT[1], 9.0 * ease::out_back(js::min(1.0, h / 0.04)) * (1.0 - h / 0.2), c[6], c[4], 0.7);
            if h < 0.08 {
                flare(p, HIT_AT[0] - 1.0, HIT_AT[1], 14.0 * (1.0 - h / 0.08), 1.0 - h / 0.08, c);
            }
        }
        let k = 1.0 - smooth(BURST, BURST + 0.4, t);
        let crk = smooth(HIT, FLASH, t);
        if k > 0.0 {
            p.glow(2.0, -17.0, 34.0, c[4], (0.16 + 0.22 * crk) * k);
            p.glow(2.0, -2.0, 30.0, c[4], 0.14 * k);
        }
        if (FLASH..BURST + 0.12).contains(&t) {
            flare(p, 2.0, -17.0, 26.0 * (1.0 - clamp01((t - FLASH) / 0.18)), 1.0 - clamp01((t - FLASH) / 0.18), c);
        }
        self.panes.draw(p, c);
        self.bits.draw(p);
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
