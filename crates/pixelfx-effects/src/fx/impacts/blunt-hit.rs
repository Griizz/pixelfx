// The clods and the dust they kick up are adapted from Sprite Fusion's open-source explosion
// (https://www.spritefusion.com/pixel-art-vfx/explosion), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bits_update, rock, rock_shape, stone, RockExtra, Stone};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Blunt hit",
        desc: "A heavy, soft thud: a white-hot lumpy blob cools to cream in a warm pool of light, inked wedges jab out and snap back, a squashed ring of dust puffs swells and drifts, clods drop.",
        tags: &["impact", "hit", "blunt", "punch", "club", "thump", "dust", "comic", "one-shot"],
        size: [128.0, 88.0],
        origin: [64.0, 72.0],
        duration: 0.9,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#1d1620", "#4a3a3c", "#7d6a66", "#b09c90", "#dccab4", "#f6ead2", "#ffffff"], "warm": "#ffc98a", "dust": "#b7a8a6", "clod": "#6e5a5a", "height": 22, "wedges": 9, "puffs": 30, "billow": 5, "clods": 5, "seed": 9 }"##,
        controls: &[
            Control { key: "height", label: "Impact height", group: "Blow", help: "How high above the floor the blow lands.", kind: ControlKind::Num { min: 8.0, max: 40.0, step: 1.0 } },
            Control { key: "wedges", label: "Wedges", group: "Blow", help: "Inked wedges that jab out and snap back.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "puffs", label: "Dust ring puffs", group: "Dust", help: "Soft puffs flung out in a squashed ring.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "billow", label: "Billowing puffs", group: "Dust", help: "Puffs that rise off the top and hang longer.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "clods", label: "Clods", group: "Debris", help: "Heavy clods knocked loose.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "palette", label: "Blob palette", group: "Colour", help: "Colours of the blob and wedges, dark to bright.", kind: ControlKind::Palette },
            Control { key: "warm", label: "Warm light", group: "Colour", help: "Colour of the pool of light.", kind: ControlKind::Color },
            Control { key: "dust", label: "Dust colour", group: "Colour", help: "Colour of the dust puffs.", kind: ControlKind::Color },
            Control { key: "clod", label: "Clod colour", group: "Colour", help: "Colour of the clods.", kind: ControlKind::Color },
        ],
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

// a lumpy outline: radius at angle a for a blob of radius r
fn lump(r: f64, a: f64, ph: f64) -> f64 {
    r * (1.0 + 0.15 * js::sin(5.0 * a + ph) + 0.08 * js::sin(9.0 * a + ph * 2.3))
}

struct Wedge {
    a: f64,
    len: f64,
    w: f64,
    r0: f64,
    t0: f64,
    out: f64,
    back: f64,
}

#[derive(Clone, Copy)]
struct Puff {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    r: f64,
    life: f64,
    max: f64,
    t0: f64,
    lift: f64,
}

struct BluntHit {
    c: Vec<u32>,
    r: Rng,
    x: f64,
    y: f64,
    ph: f64,
    warm: u32,
    dust: u32,
    st: Stone,
    lights: Lights,
    bits: Bits,
    extra: Vec<RockExtra>,
    wedges: Vec<Wedge>,
    puffs: Vec<Puff>,
    kicks: Vec<Puff>,
    t: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let r = Rng::new(o.num("seed"));
    let (x, y) = (0.0, -o.num("height"));
    let ph = r.range(0.0, TAU);
    let warm = o.color("warm");
    let dust = o.color("dust");
    let st = stone(o.color("clod"));
    let mut lights = Lights::new();
    let mut bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    // a warm pool of light, a white-hot heart, and a glow on the floor below
    lights.add(x, y, 48.0, warm, 0.6, 0.4);
    lights.add(x, y, 16.0, WHITE, 0.6, 0.07);
    lights.add(x, -2.0, 36.0, warm, 0.25, 0.4);
    // inked wedges: each jabs out at its own length and pace, then snaps back
    let (nw, np) = (o.num("wedges") as usize, o.num("puffs") as usize);
    let wedges: Vec<Wedge> = (0..nw)
        .map(|i| Wedge {
            a: (i as f64 / nw as f64) * TAU + r.range(-0.2, 0.2),
            len: r.range(6.0, 15.0),
            w: r.range(3.2, 5.0),
            r0: r.range(13.0, 16.0),
            t0: r.range(0.015, 0.04),
            out: r.range(0.04, 0.06),
            back: r.range(0.09, 0.14),
        })
        .collect();
    // the squash ring: soft puffs flung out from the blob's rim, wider than tall
    let mut puffs: Vec<Puff> = (0..np)
        .map(|i| {
            let a = (i as f64 / np as f64) * TAU + r.range(-0.12, 0.12);
            let side = js::cos(a).abs();
            let v = r.range(40.0, 140.0) * (0.6 + 0.5 * side);
            Puff {
                x: x + js::cos(a) * 9.0,
                y: y + js::sin(a) * 6.0,
                vx: js::cos(a) * v,
                vy: js::sin(a) * v * 0.5,
                r: r.range(2.4, 6.2) * (0.75 + 0.35 * side),
                life: r.range(0.35, 0.85),
                max: 0.0,
                t0: r.range(0.03, 0.1),
                lift: r.range(4.0, 16.0),
            }
        })
        .collect();
    // and a few that billow up off the top and hang longer
    for _ in 0..o.num("billow") as usize {
        puffs.push(Puff {
            x: x + r.range(-6.0, 6.0),
            y: y - r.range(3.0, 6.0),
            vx: r.range(-30.0, 30.0),
            vy: -r.range(20.0, 45.0),
            r: r.range(3.5, 5.5),
            life: r.range(0.6, 0.85),
            max: 0.0,
            t0: r.range(0.05, 0.1),
            lift: r.range(14.0, 24.0),
        });
    }
    for q in puffs.iter_mut() {
        q.max = q.life;
    }
    // heavier clods knocked loose: they arc out, drop to the floor, bounce once and settle
    let mut extra = Vec::new();
    for _ in 0..o.num("clods") as usize {
        let s = r.sign();
        let a = -PI / 2.0 + s * r.range(0.5, 1.3);
        let v = r.range(70.0, 140.0);
        let bx = x + s * r.range(4.0, 8.0);
        let by = y + r.range(-3.0, 3.0);
        let life = r.range(0.65, 0.85);
        let ba = r.range(0.0, TAU);
        let va = s * r.range(8.0, 16.0);
        let bs = if r.chance(0.4) { 2.0 } else { 1.0 };
        let pts = rock_shape(&r, 6);
        bits.add(Bit { kind: B::CHUNK, x: bx, y: by, vx: js::cos(a) * v, vy: js::sin(a) * v, g: 1.0, drag: 0.6, bounce: 0.28, life, a: ba, va, s: bs, ..Bit::default() });
        extra.push(RockExtra { pts, pvy: 0.0 });
    }
    Box::new(BluntHit { c, r, x, y, ph, warm, dust, st, lights, bits, extra, wedges, puffs, kicks: Vec::new(), t: 0.0 })
}

impl Sim for BluntHit {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        for q in self.puffs.iter_mut() {
            if t < q.t0 {
                continue;
            }
            q.life -= dt;
            q.vx -= q.vx * 4.5 * dt;
            q.vy -= q.vy * 4.5 * dt + q.lift * dt; // they slow, and lift a little as they thin
            q.x += q.vx * dt;
            q.y += q.vy * dt;
        }
        bits_update(&mut self.bits, &mut self.extra, dt);
        // a clod hitting the floor kicks a little dust
        let r = &self.r;
        for (b, e) in self.bits.list.iter().zip(self.extra.iter_mut()) {
            if e.pvy > 60.0 && b.vy <= 0.0 {
                for _ in 0..2 {
                    let vx = r.sign() * r.range(8.0, 22.0);
                    let vy = -r.range(3.0, 10.0);
                    let rr = r.range(1.2, 2.0);
                    self.kicks.push(Puff { x: b.x, y: -1.0, vx, vy, r: rr, life: 0.4, max: 0.4, t0: 0.0, lift: 6.0 });
                }
                e.pvy = 0.0;
            }
        }
        for q in self.kicks.iter_mut() {
            q.life -= dt;
            q.vx -= q.vx * 4.0 * dt;
            q.vy -= q.vy * 4.0 * dt;
            q.x += q.vx * dt;
            q.y += q.vy * dt;
        }
        self.lights.update(dt);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, x, y, t) = (&self.c, self.x, self.y, self.t);
        p.on(Layer::Front);
        // dust: each puff swells and thins, warm-lit at first, its top catching the light
        for q in self.puffs.iter().chain(self.kicks.iter()) {
            let k = q.life / q.max;
            if t < q.t0 || k <= 0.0 {
                continue;
            }
            let r = q.r * (0.7 + (1.0 - k) * 0.85);
            let a = js::pow(k, 1.25) * js::min(1.0, (t - q.t0) / 0.03);
            let col = mix(self.dust, self.warm, clamp01(1.0 - (t - 0.03) / 0.25) * 0.55);
            p.disc(q.x, q.y, r, col, |d: f64, _: f64| 0.58 * a * (1.0 - d * d * 0.75));
            p.disc(q.x - r * 0.22, q.y - r * 0.32, r * 0.58, mix(col, WHITE, 0.55), |d: f64, _: f64| 0.48 * a * (1.0 - d * d));
        }
        p.on(Layer::Base);
        for (b, e) in self.bits.list.iter().zip(self.extra.iter()) {
            rock(p, b, &e.pts, &self.st);
        }
        // the blob: white-hot and lumpy for a frame, then cream and a little bigger, then gone into the dust
        if t < 0.058 {
            let f = if t < 0.025 { 0.0 } else { 1.0 };
            let r0 = if f != 0.0 { 13.5 } else { 11.5 };
            let ph = self.ph;
            p.shade(x - r0 * 1.4, y - r0 * 1.4, x + r0 * 1.4, y + r0 * 1.4, |px, py, _| {
                let dx = px - x;
                let dy = (py - y) * (if f != 0.0 { 1.25 } else { 1.1 });
                let d = js::hypot(dx, dy);
                let ro = lump(r0, js::atan2(dy, dx), ph + f * 0.6);
                if d > ro {
                    return 0;
                }
                let q = d / ro;
                if f == 0.0 {
                    if q < 0.55 {
                        WHITE
                    } else if q < 0.86 {
                        c[5]
                    } else {
                        c[4]
                    }
                } else if q < 0.3 {
                    WHITE
                } else if q < 0.72 {
                    c[5]
                } else if q < 0.9 {
                    c[4]
                } else {
                    c[3]
                }
            });
        }
        // inked wedges jab out from the blob and snap back
        for w in &self.wedges {
            let u = t - w.t0;
            if u < 0.0 || u > w.out + w.back {
                continue;
            }
            let s = if u < w.out { ease::out_cubic(u / w.out) } else { 1.0 - ease::in_quad((u - w.out) / w.back) };
            let l = w.len * s;
            if l < 1.5 {
                continue;
            }
            let ca = js::cos(w.a);
            let sa = js::sin(w.a);
            let r0 = w.r0 + 2.0 * s;
            let hw = (w.w * (0.6 + 0.4 * s)) / 2.0;
            let tip = [x + ca * r0, y + sa * r0];
            let end = [x + ca * (r0 + l), y + sa * (r0 + l)];
            let n = [-sa * hw, ca * hw];
            let wedge = |g: f64| {
                [
                    [tip[0] - ca * g, tip[1] - sa * g],
                    [end[0] + n[0] * (1.0 + g * 0.45) + ca * g, end[1] + n[1] * (1.0 + g * 0.45) + sa * g],
                    [end[0] - n[0] * (1.0 + g * 0.45) + ca * g, end[1] - n[1] * (1.0 + g * 0.45) + sa * g],
                ]
            };
            p.poly(&wedge(1.0), c[1], 1.0);
            p.poly(&wedge(0.0), if u < w.out + 0.02 { WHITE } else { c[5] }, 1.0);
        }
        let pop = js::exp(-t / 0.06);
        if pop > 0.02 {
            p.glow(x, y, 28.0, self.warm, 0.5 * pop);
        }
        self.lights.draw(p);
    }
}
