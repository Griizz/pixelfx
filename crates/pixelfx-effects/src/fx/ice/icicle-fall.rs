// The break recipe (a white frame, the ice flung apart as shards with ice dust and glints) is adapted from
// Sprite Fusion's open-source ice (https://www.spritefusion.com/pixel-art-vfx/ice), MIT License,
// Copyright (c) 2026 Hugo Duprez.
use super::lib_::{centroid, end_by, split_poly, Pane, PaneEv, Panes};
use pixelfx::core::js;
use pixelfx::core::*;

const DUR: f64 = 2.6;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Icicle fall",
        desc: "An icicle drips and trembles, snaps off its frosted root, drops, stabs the floor and bursts into skidding shards, splinters and rolling frost.",
        tags: &["ice", "icicle", "fall", "trap", "shatter", "one-shot"],
        size: [152.0, 120.0],
        origin: [76.0, 100.0],
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#151a3d", "#212f6b", "#2c58aa", "#3a8bd8", "#62c8f4", "#a6ecff", "#dcfbff", "#ffffff"], "length": 36, "width": 12, "force": 1, "shards": 52, "dust": 10, "flurry": 12, "glints": 6, "ring": 34, "seed": 4 }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        controls: &[
            Control { key: "length", label: "Icicle length", group: "Icicle", help: "How long the icicle is.", kind: ControlKind::Num { min: 20.0, max: 56.0, step: 1.0 } },
            Control { key: "width", label: "Icicle width", group: "Icicle", help: "How thick the icicle is at the root.", kind: ControlKind::Num { min: 6.0, max: 18.0, step: 0.5 } },
            Control { key: "force", label: "Burst force", group: "Impact", help: "How hard the pieces are flung when it lands.", kind: ControlKind::Num { min: 0.5, max: 1.3, step: 0.05 } },
            Control { key: "ring", label: "Frost ring reach", group: "Impact", help: "How far the ring of frost rolls out along the floor.", kind: ControlKind::Num { min: 15.0, max: 60.0, step: 1.0 } },
            Control { key: "shards", label: "Ice shards", group: "Debris", help: "Shards flung up by the impact.", kind: ControlKind::Count { min: 0, max: 100 } },
            Control { key: "dust", label: "Ice dust", group: "Debris", help: "Puffs of ice dust rolling out.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "flurry", label: "Snow flurry", group: "Debris", help: "Flakes of snow thrown up.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "glints", label: "Glints", group: "Debris", help: "Glints that wink in the burst.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const ROOT: f64 = -80.0;
const DRIP: f64 = 0.16;
const TREMBLE: f64 = 0.3;
const SNAP: f64 = 0.6;
const FREE: f64 = SNAP + 0.04;

fn impact(len: f64) -> f64 {
    FREE + ((2.0 * (-ROOT - len)) / GRAVITY).sqrt()
}

struct IcicleOpts {
    tilt: f64,
    cut: f64,
    white: bool,
    glint: f64,
}

#[allow(clippy::too_many_arguments)]
fn icicle(p: &mut Painter, c: &[u32], x: f64, top: f64, len: f64, w: f64, opts: &IcicleOpts) {
    let hw = |u: f64| (w / 2.0) * js::pow(1.0 - u, 0.75) * (1.0 + 0.14 * js::sin(u * 13.0 + 0.5)) * (if u < 0.08 { 1.15 } else { 1.0 }) + 0.3;
    let (tilt, cut) = (opts.tilt, opts.cut);
    p.shade(x - w / 2.0 - 4.0, top - 1.0, x + w / 2.0 + 4.0 + tilt.abs() * len, top + len + 1.0, |px, py, o| {
        let u = (py - top) / len;
        let cx = x + tilt * len * u + 0.7 * js::sin(u * 6.0 + 1.0);
        let s = px - cx;
        if u < cut || u > 1.0 {
            return 0;
        }
        let h = hw(u);
        if s.abs() > h + 1.0 {
            return 0;
        }
        if s.abs() > h {
            o.c = c[1];
            return 0;
        }
        if opts.white {
            return WHITE;
        }
        let q = s / h;
        let ring = js::sin(u * 13.0 + 0.5) > 0.7;
        let mut col = if u > 0.88 {
            WHITE
        } else if q < -0.72 {
            c[6]
        } else if q < -0.2 {
            if ring { c[7] } else { c[5] }
        } else if q < 0.18 {
            if u < 0.72 { c[7] } else { c[6] }
        } else if q > 0.8 {
            c[2]
        } else if (q - 0.45).abs() < 0.1 && u > 0.15 && u < 0.6 {
            c[5]
        } else if q < 0.6 {
            c[4]
        } else {
            c[3]
        };
        if opts.glint >= 0.0 && q < 0.25 && (u - opts.glint).abs() < 0.06 {
            col = WHITE;
        }
        o.c = col;
        0
    });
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

struct Rime {
    x: f64,
    h: f64,
    stub: f64,
}

struct Icicle {
    c: Vec<u32>,
    r: Rng,
    ps: Particles,
    bits: Bits,
    lights: Lights,
    panes: Panes,
    rime: Vec<Rime>,
    t: f64,
    snapped: bool,
    landed: bool,
    dripped: bool,
    len: f64,
    wd: f64,
    force: f64,
    ring: f64,
    shards: usize,
    dust: usize,
    flurry: usize,
    glints: usize,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[7], c[6], c[5], c[4]]), haze: Some(c[5]), ..Default::default() });
    let bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    let panes = Panes::new(Some(Box::new(|_| 0.0)));
    let seed = o.num("seed");
    let mut rime = Vec::new();
    for x in -18..=18 {
        let x = x as f64;
        let h = rand!(x, seed, 2);
        let d = x.abs() / 18.0;
        rime.push(Rime {
            x,
            h: 1.0 + js::round((0.6 + h * 1.8) * (1.0 - d * 0.7)),
            stub: if h < 0.3 && x.abs() > 7.0 { 2.0 + js::round(rand!(x, 5) * 5.0 * (1.0 - d * 0.5)) } else { 0.0 },
        });
    }
    Box::new(Icicle { c, r, ps, bits, lights: Lights::new(), panes, rime, t: 0.0, snapped: false, landed: false, dripped: false, len: o.num("length"), wd: o.num("width"), force: o.num("force"), ring: o.num("ring"), shards: o.num("shards") as usize, dust: o.num("dust") as usize, flurry: o.num("flurry") as usize, glints: o.num("glints") as usize })
}

impl Icicle {
    fn top(&self) -> f64 {
        let t = self.t;
        ROOT + (if t < FREE { 0.0 } else { 0.5 * GRAVITY * js::pow(t - FREE, 2.0) })
    }
}

impl Sim for Icicle {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (len, wd, force, shards, dust, flurry, glints) = (self.len, self.wd, self.force, self.shards, self.dust, self.flurry, self.glints);
        let imp = impact(len);
        let tp_now = self.top();
        let (c, r) = (&self.c, &self.r);
        let ps = &mut self.ps;
        let bits = &mut self.bits;
        if !self.dripped && t >= DRIP {
            self.dripped = true;
            bits.add(Bit { kind: B::DRIP, x: 0.5, y: ROOT + len + 1.0, vy: 20.0, g: 0.9, life: 1.2, c: c[6], ..Bit::default() });
        }
        if t > TREMBLE && t < SNAP && r.chance(0.25) {
            ps.spawn(P::FLAKE, r.range(-6.0, 6.0), ROOT + r.range(0.0, 3.0), r.range(-8.0, 8.0), r.range(5.0, 20.0), r.range(0.6, 1.1), if r.chance(0.5) { WHITE } else { c[6] }, r.range(0.5, 1.1), 0.0, 0);
        }
        if !self.snapped && t >= SNAP {
            self.snapped = true;
            self.lights.add(0.0, ROOT + 4.0, 24.0, WHITE, 0.6, 0.1);
            self.lights.add(0.0, ROOT + 4.0, 32.0, c[5], 0.4, 0.3);
            for _ in 0..7 {
                let a = r.range(0.0, TAU);
                let sp = r.range(30.0, 110.0);
                bits.add(Bit {
                    kind: B::SHARD,
                    x: r.range(-4.0, 4.0),
                    y: ROOT + 2.0,
                    vx: js::cos(a) * sp,
                    vy: js::sin(a) * sp - 20.0,
                    g: 0.8,
                    drag: 0.8,
                    bounce: 0.3,
                    life: r.range(0.5, 0.9),
                    a: r.range(0.0, TAU),
                    va: r.range(-20.0, 20.0),
                    s: r.range(1.0, 2.0),
                    c: c[r.int(5.0, 7.0) as usize],
                    ..Bit::default()
                });
            }
            for _ in 0..3 {
                ps.spawn(P::VAPOUR, r.range(-5.0, 5.0), ROOT + 2.0, r.range(-25.0, 25.0), r.range(-5.0, 5.0), r.range(0.4, 0.7), c[6], r.range(1.6, 2.6), 0.0, 0);
            }
            for _ in 0..5 {
                ps.spawn(P::FLAKE, r.range(-6.0, 6.0), ROOT + 2.0, r.range(-30.0, 30.0), r.range(-20.0, 20.0), r.range(0.6, 1.2), if r.chance(0.5) { WHITE } else { c[6] }, r.range(0.5, 1.3), 0.0, 0);
            }
        }
        if t > FREE && t < imp && r.chance(0.5) {
            let tp = tp_now;
            ps.spawn(P::MOTE, r.range(-3.0, 3.0), tp + r.range(0.0, len * 0.6), r.range(-10.0, 10.0), r.range(-40.0, -10.0), r.range(0.2, 0.35), if r.chance(0.5) { c[6] } else { c[5] }, 0.6, 0.0, 0);
        }
        if !self.landed && t >= imp {
            self.landed = true;
            let tp = -len;
            self.lights.add(0.0, -16.0, 46.0, WHITE, 0.85, 0.12);
            self.lights.add(0.0, -16.0, 58.0, c[4], 0.5, 0.5);
            let mut parts = vec![vec![[-wd / 2.0, tp], [wd / 2.0, tp], [0.5, 0.0]]];
            for v in [0.3, 0.58, 0.8] {
                parts = parts
                    .iter()
                    .flat_map(|poly| {
                        let y = tp + len * v + r.range(-2.0, 2.0);
                        let a = r.range(-0.4, 0.4);
                        split_poly(poly, 0.0, y, a)
                    })
                    .collect();
            }
            parts = parts
                .into_iter()
                .flat_map(|poly| {
                    if centroid(&poly).area > 22.0 {
                        let m = centroid(&poly);
                        split_poly(&poly, m.x, m.y, PI / 2.0 + r.range(-0.5, 0.5))
                    } else {
                        vec![poly]
                    }
                })
                .collect();
            for part in &parts {
                let m = centroid(part);
                let side = if m.x < 0.5 { -1.0 } else { 1.0 };
                let low = clamp01(-m.y / len);
                self.panes.add(Pane {
                    pts: part.iter().map(|&[x, y]| [x - m.x, y - m.y]).collect(),
                    x: m.x,
                    y: m.y,
                    vx: side * r.range(30.0, 110.0) * force + r.range(-15.0, 15.0),
                    vy: -r.range(70.0, 200.0) * (0.4 + low) * force,
                    a: 0.0,
                    va: r.range(-12.0, 12.0),
                    f: r.range(-0.7, 0.7),
                    vf: r.range(-8.0, 8.0),
                    lit: 0.75,
                    g: 0.9,
                    drag: 0.6,
                    bounce: 0.35,
                    solid: true,
                    ridge: Some(PI / 2.0),
                    brittle: 2.0,
                    crumble: Some(r.range(0.15, 0.45)),
                    life: r.range(1.0, 1.4),
                    ..Pane::DEFAULT
                });
            }
            for _ in 0..shards {
                let a = -PI / 2.0 + r.range(-1.25, 1.25);
                let sp = r.range(60.0, 230.0) * force;
                bits.add(Bit {
                    kind: if r.chance(0.15) { B::CHUNK } else { B::SHARD },
                    x: r.range(-3.0, 3.0),
                    y: -r.range(1.0, 10.0),
                    vx: js::cos(a) * sp,
                    vy: js::sin(a) * sp,
                    g: 0.85,
                    drag: 0.6,
                    bounce: 0.32,
                    life: r.range(0.6, 1.2),
                    a: r.range(0.0, TAU),
                    va: r.range(-22.0, 22.0),
                    s: r.range(1.2, 3.0),
                    c: c[r.int(4.0, 7.0) as usize],
                    ramp: Some(vec![c[1], c[3], c[4], c[6], c[7]]),
                    ..Bit::default()
                });
            }
            for _ in 0..dust {
                let s = r.sign();
                ps.spawn(P::VAPOUR, s * r.range(0.0, 8.0), -r.range(1.0, 6.0), s * r.range(25.0, 90.0), -r.range(2.0, 14.0), r.range(0.6, 1.1), c[6], r.range(2.2, 3.8), 0.0, 0);
            }
            for _ in 0..flurry {
                ps.spawn(P::FLAKE, r.range(-6.0, 6.0), -r.range(2.0, 16.0), r.range(-70.0, 70.0), -r.range(30.0, 110.0), r.range(1.0, 1.5), if r.chance(0.6) { WHITE } else { c[6] }, r.range(0.5, 1.5), 0.0, 0);
            }
            for _ in 0..glints {
                ps.spawn(P::STAR, r.range(-24.0, 24.0), -r.range(4.0, 34.0), r.range(-10.0, 10.0), -r.range(4.0, 14.0), r.range(0.4, 0.8), if r.chance(0.5) { WHITE } else { c[6] }, r.range(1.0, 2.2), 0.0, 0);
            }
        }
        if self.landed && t < imp + 0.9 && r.chance(0.08) && !bits.list.is_empty() {
            let b = &bits.list[r.pick_index(bits.list.len())];
            let (bx, by) = (b.x, b.y);
            ps.spawn(P::STAR, bx, by - 1.0, 0.0, -3.0, r.range(0.2, 0.4), if r.chance(0.5) { WHITE } else { c[6] }, r.range(0.6, 1.4), 0.0, 0);
        }
        ps.update(dt);
        bits.update(dt);
        self.panes.update(dt, |q, ev| match ev {
            PaneEv::Land { x, y, v } => {
                if v < 100.0 {
                    return;
                }
                ps.spawn(P::VAPOUR, x, y - 1.0, r.range(-15.0, 15.0), -r.range(2.0, 8.0), r.range(0.4, 0.6), c[6], r.range(1.4, 2.2), 0.0, 0);
                splinter(bits, r, c, x, y, q.vx, 2);
            }
            PaneEv::Crumble => splinter(bits, r, c, q.x, 0.0, q.vx, 3),
            PaneEv::Skid { .. } => {}
        });
        self.lights.update(dt);
        end_by(t, DUR, &mut [ps, bits, &mut self.panes]);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c) = (self.t, &self.c);
        let imp = impact(self.len);
        if t > TREMBLE && t < imp + 0.05 {
            let k = if t < FREE { seg(t, TREMBLE, FREE) * 0.35 } else { 0.35 + 0.65 * seg(t, FREE, imp) };
            let rx = 3.0 + 7.0 * k;
            let mut x = (-rx).floor();
            while x <= rx {
                let f = 1.0 - js::pow(x / rx, 2.0);
                p.blend(x + 0.5, 0.0, c[0], 0.7 * k * f);
                if x.abs() < rx * 0.7 {
                    p.blend(x + 0.5, 1.0, c[0], 0.45 * k * f);
                }
                x += 1.0;
            }
        }
        if t >= imp {
            let g = ease::out_cubic(seg(t, imp, imp + 0.25));
            let out = 1.0 - smooth(imp + 0.8, imp + 1.5, t);
            for x in -26..=26 {
                let x = x as f64;
                let d = (x + 0.5).abs() / 26.0;
                let h = rand!(x, 23);
                let a = out * clamp01((g * 1.15 - d) / 0.15);
                if a <= 0.0 {
                    continue;
                }
                p.dot(x, 0.0, if h < 0.35 || d > g - 0.12 { WHITE } else { c[6] }, a);
                if h < 0.4 {
                    let mut j = 1.0;
                    while j <= js::round((1.0 + rand!(x, 3) * 2.5) * (1.0 - d)) {
                        p.dot(x + js::sign(x) * (if j > 1.0 { 1.0 } else { 0.0 }), -j, if j > 1.0 { WHITE } else { c[5] }, a);
                        j += 1.0;
                    }
                }
                let mut j = 1.0;
                while j <= js::round((2.0 + rand!(x, 7) * 3.0) * (1.0 - d * 0.6)) {
                    p.dot(x, j, if j < 2.0 { c[5] } else { c[4] }, a * (1.1 - j / 6.0));
                    j += 1.0;
                }
            }
            let k = seg(t, imp, imp + 0.35);
            if k < 1.0 {
                band(p, 0.0, 0.5, 6.0 + self.ring * ease::out_cubic(k), 0.18, js::max(1.0, 4.0 * (1.0 - k)), 1.1 - k, &[c[3], c[4], c[5], c[6]], |a| js::sin(a) < 0.0, false);
            }
        }
        p.on(Layer::Base);
        self.ps.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c) = (self.t, &self.c);
        let imp = impact(self.len);
        let (len, wd) = (self.len, self.wd);
        let ra = 1.0 - smooth(DUR - 0.7, DUR - 0.2, t);
        for rm in &self.rime {
            let mut j = 0.0;
            while j < rm.h + 1.0 {
                p.dot(rm.x, ROOT - 1.0 - j, if j == rm.h { WHITE } else if j == rm.h - 1.0 { c[6] } else if j == 0.0 { c[3] } else { c[5] }, ra);
                j += 1.0;
            }
            let mut j = 0.0;
            while j < rm.stub {
                p.dot(rm.x, ROOT + j, if j == rm.stub - 1.0 { WHITE } else if j == 0.0 { c[5] } else { c[4] }, ra);
                j += 1.0;
            }
            if rm.stub > 4.0 {
                p.dot(rm.x + 1.0, ROOT, c[3], ra);
            }
        }
        if self.snapped {
            let mut x = -wd / 2.0 + 1.0;
            while x <= wd / 2.0 - 1.0 {
                let l = 1.0 + js::round(rand!(x, 77) * 2.5);
                let mut j = 0.0;
                while j < l {
                    p.dot(x, ROOT + j, if j == l - 1.0 { if t < SNAP + 0.15 { WHITE } else { c[6] } } else if x < 0.0 { c[5] } else { c[3] }, ra);
                    j += 1.0;
                }
                x += 1.0;
            }
        }
        p.glow(0.0, ROOT, 18.0, c[4], 0.3 * ra);
        if t >= imp {
            let k = seg(t, imp, imp + 0.35);
            if k < 1.0 {
                band(p, 0.0, 0.5, 6.0 + self.ring * ease::out_cubic(k), 0.18, js::max(1.0, 4.0 * (1.0 - k)), 1.1 - k, &[c[3], c[4], c[5], c[6]], |a| js::sin(a) >= 0.0, k < 0.15);
            }
            if t < imp + 0.22 {
                sparkle(p, 0.5, -3.0, 10.0 * ease::out_back(js::min(1.0, (t - imp) / 0.05)) * (1.0 - (t - imp) / 0.22), c[6], c[4], 0.7);
            }
        }
        if t < imp {
            let tp = self.top();
            let jx = if t > TREMBLE && t < SNAP { (if (t * 36.0).floor() % 2.0 != 0.0 { 1.0 } else { 0.0 }) * js::round(seg(t, TREMBLE, SNAP) * 1.4 + 0.4) } else { 0.0 };
            let falling = t >= FREE;
            let sp = if falling { GRAVITY * (t - FREE) } else { 0.0 };
            if falling {
                for [dx, k] in [[-3.0, 0.7], [0.5, 1.0], [4.0, 0.6]] {
                    let l = js::min(30.0, sp * 0.07) * k;
                    if l > 2.0 {
                        p.line(dx, tp - l, dx, tp + 3.0, |u: f64| if u > 0.75 { c[6] } else if u > 0.4 { c[4] } else { c[3] }, 1.0);
                    }
                }
            }
            let gl = (t - 0.04) / 0.3;
            icicle(p, c, jx + 0.5, tp, len, wd, &IcicleOpts { tilt: 0.0, cut: 0.0, white: t >= imp - 0.025 || (SNAP..SNAP + 0.03).contains(&t), glint: if (0.0..=1.0).contains(&gl) { gl } else { -1.0 } });
            if self.snapped && t < SNAP + 0.12 {
                p.line(-wd / 2.0 - 1.0, ROOT + 1.0, wd / 2.0 + 1.0, ROOT + 1.0, WHITE, 1.0);
            }
            p.glow(0.5, tp + len * 0.5, 20.0, c[4], 0.28);
            if t < DRIP {
                let s = seg(t, 0.0, DRIP);
                p.dot(0.5, ROOT + len + 1.0, c[6], s);
                if s > 0.6 {
                    p.px(0.5, ROOT + len + 2.0, WHITE);
                }
            }
        }
        self.panes.draw(p, c);
        self.bits.draw(p);
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
