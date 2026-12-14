// The clods and the dust they kick up are adapted from Sprite Fusion's open-source explosion
// (https://www.spritefusion.com/pixel-art-vfx/explosion), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bits_update, chunk, rock, rock_shape, stone, RockExtra, Stone};
use pixelfx::core::bounds::{halo_reach, puff, reach, Fly, PUFF_SWELL};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Blunt hit",
        desc: "A heavy, soft thud: a white-hot lumpy blob cools to cream in a warm pool of light, inked wedges jab out and snap back, a squashed ring of dust puffs swells and drifts, clods drop.",
        tags: &["impact", "hit", "blunt", "punch", "club", "thump", "dust", "comic", "one-shot"],
        canvas: reach!(extent),
        duration: 0.9,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#1d1620", "#4a3a3c", "#7d6a66", "#b09c90", "#dccab4", "#f6ead2", "#ffffff"], "warm": "#ffc98a", "dust": "#b7a8a6", "clod": "#6e5a5a", "height": 22, "wedges": 9, "puffs": 30, "billow": 5, "clods": 5, "blow_glow": 1, "seed": 9 }"##,
        controls: &[
            Control { key: "height", label: "Impact height", group: "Blow", help: "How high above the floor the blow lands.", kind: ControlKind::Num { min: 8.0, max: 40.0, step: 1.0 } },
            Control { key: "wedges", label: "Wedges", group: "Blow", help: "Inked wedges that jab out and snap back.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control::glow("blow_glow", "Blow"),
            Control { key: "puffs", label: "Dust ring puffs", group: "Dust", help: "Soft puffs flung out in a squashed ring.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "billow", label: "Billowing puffs", group: "Dust", help: "Puffs that rise off the top and hang longer.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "clods", label: "Clods", group: "Debris", help: "Heavy clods knocked loose.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "palette", label: "Blob palette", group: "Colour", help: "Colours of the blob and wedges, dark to bright.", kind: ControlKind::Palette },
            Control { key: "warm", label: "Warm light", group: "Colour", help: "Colour of the pool of light.", kind: ControlKind::Color },
            Control { key: "dust", label: "Dust colour", group: "Colour", help: "Colour of the dust puffs.", kind: ControlKind::Color },
            Control { key: "clod", label: "Clod colour", group: "Colour", help: "Colour of the clods.", kind: ControlKind::Color },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

// the warm pool and the floor's light (radius) that outlast the blob, the blob (radius when it settles, and the box
// it is shaded in as a multiple) and the pixels it can put inside one block of the halo's cells
const LIGHTS: [f64; 2] = [48.0, 36.0];
const BLOB: (f64, f64) = (13.5, 1.4);
const BLOB_PX: f64 = 600.0;
// wedges start `WEDGE_R0` out (and grow `WEDGE_PUSH` more) and are `WEDGE_LEN` long and `WEDGE_W` wide
const WEDGE_LEN: [f64; 2] = [6.0, 15.0];
const WEDGE_W: [f64; 2] = [3.2, 5.0];
const WEDGE_R0: [f64; 2] = [13.0, 16.0];
const WEDGE_PUSH: f64 = 2.0;
// ring puffs start `RING_AT` out round the blob, fly at `RING_V` (faster to the sides by `RING_SIDE`), a half as fast
// up and down, slow by `PUFF_DRAG` and rise by `RING_RISE`
const RING_AT: (f64, f64) = (9.0, 6.0);
const RING_V: [f64; 2] = [40.0, 140.0];
const RING_SIDE: (f64, f64) = (0.6, 0.5);
const RING_VY: f64 = 0.5;
const RING_R: [f64; 2] = [2.4, 6.2];
const RING_R_SIDE: (f64, f64) = (0.75, 0.35);
const RING_LIFE: [f64; 2] = [0.35, 0.85];
const RING_RISE: [f64; 2] = [4.0, 16.0];
const PUFF_DRAG: f64 = 4.5;
// billows start `BILLOW_X` across and `BILLOW_Y` above the blob
const BILLOW_X: f64 = 6.0;
const BILLOW_Y: [f64; 2] = [3.0, 6.0];
const BILLOW_VX: f64 = 30.0;
const BILLOW_VY: [f64; 2] = [20.0, 45.0];
const BILLOW_R: [f64; 2] = [3.5, 5.5];
const BILLOW_LIFE: [f64; 2] = [0.6, 0.85];
const BILLOW_RISE: [f64; 2] = [14.0, 24.0];
// clods leave `CLOD_AT` out and `CLOD_DY` off the blob at `-PI / 2 ± CLOD_FAN`; their dust kicks slow by `KICK_DRAG`
const CLOD_AT: [f64; 2] = [4.0, 8.0];
const CLOD_DY: f64 = 3.0;
const CLOD_FAN: [f64; 2] = [0.5, 1.3];
const CLOD_V: [f64; 2] = [70.0, 140.0];
const CLOD_LIFE: [f64; 2] = [0.65, 0.85];
const CLOD_S: f64 = 2.0;
const CLOD_G: f64 = 1.0;
const CLOD_DRAG: f64 = 0.6;
const CLOD_BOUNCE: f64 = 0.28;
const KICK_VX: [f64; 2] = [8.0, 22.0];
const KICK_VY: [f64; 2] = [3.0, 10.0];
const KICK_R: [f64; 2] = [1.2, 2.0];
const KICK_LIFE: f64 = 0.4;
const KICK_DRAG: f64 = 4.0;

// the blob and its halo, the wedges, the lights, the dust ring and billows, the clods and the dust they kick up; the
// height of the blow moves them
fn extent(o: &Opts) -> Extent {
    let c = -o.num("height");
    let bg = o.num("blow_glow");
    let wedge = WEDGE_R0[1] + WEDGE_PUSH + WEDGE_LEN[1] + 1.0 + WEDGE_W[1] / 2.0 * 1.45 + 0.5;
    let mut e = Extent::point(0.0, c).grow(BLOB.0 * BLOB.1).union(Extent::point(0.0, c).grow(wedge));
    e = e.union(reach(0.0, c, LIGHTS[0])).union(reach(0.0, -2.0, LIGHTS[1]));
    e = e.union(halo_reach(Extent::point(0.0, c).grow(BLOB.0 * 1.25), BLOB_PX, bg));
    let side = RING_SIDE.0 + RING_SIDE.1;
    let vmax = RING_V[1] * side;
    let ring = Fly::at(0.0, c, RING_LIFE[1]).x(-RING_AT.0, RING_AT.0).y(-RING_AT.1, RING_AT.1).speed([-vmax, vmax], [-vmax * RING_VY, vmax * RING_VY]);
    let billow = Fly::at(0.0, c, BILLOW_LIFE[1]).x(-BILLOW_X, BILLOW_X).y(-BILLOW_Y[1], -BILLOW_Y[0]).speed([-BILLOW_VX, BILLOW_VX], [-BILLOW_VY[1], -BILLOW_VY[0]]);
    let clods = Fly::at(0.0, c, CLOD_LIFE[1]).x(-CLOD_AT[1], CLOD_AT[1]).y(-CLOD_DY, CLOD_DY).polar([-PI / 2.0 - CLOD_FAN[1], -PI / 2.0 + CLOD_FAN[1]], CLOD_V);
    let landed = chunk(&clods, CLOD_G, CLOD_DRAG, CLOD_BOUNCE, CLOD_S);
    let kicks = Fly::at(0.0, -1.0, KICK_LIFE).x(-landed.l, landed.r).speed([-KICK_VX[1], KICK_VX[1]], [-KICK_VY[1], -KICK_VY[0]]);
    e.union(puff(&ring, RING_RISE, PUFF_DRAG, RING_R[1] * (RING_R_SIDE.0 + RING_R_SIDE.1)))
        .union(puff(&billow, BILLOW_RISE, PUFF_DRAG, BILLOW_R[1]))
        .union(landed)
        .union(puff(&kicks, [0.0; 2], KICK_DRAG, KICK_R[1]))
}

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
    bg: f64,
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
    let bg = o.num("blow_glow");
    let mut lights = Lights::new();
    let mut bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    // a warm pool of light and a glow on the floor below, which outlast the blob that lit them
    lights.add(x, y, LIGHTS[0], warm, 0.6 * bg, 0.4);
    lights.add(x, -2.0, LIGHTS[1], warm, 0.25 * bg, 0.4);
    // inked wedges: each jabs out at its own length and pace, then snaps back
    let (nw, np) = (o.num("wedges") as usize, o.num("puffs") as usize);
    let wedges: Vec<Wedge> = (0..nw)
        .map(|i| Wedge {
            a: (i as f64 / nw as f64) * TAU + r.range(-0.2, 0.2),
            len: r.range(WEDGE_LEN[0], WEDGE_LEN[1]),
            w: r.range(WEDGE_W[0], WEDGE_W[1]),
            r0: r.range(WEDGE_R0[0], WEDGE_R0[1]),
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
            let v = r.range(RING_V[0], RING_V[1]) * (RING_SIDE.0 + RING_SIDE.1 * side);
            Puff {
                x: x + js::cos(a) * RING_AT.0,
                y: y + js::sin(a) * RING_AT.1,
                vx: js::cos(a) * v,
                vy: js::sin(a) * v * RING_VY,
                r: r.range(RING_R[0], RING_R[1]) * (RING_R_SIDE.0 + RING_R_SIDE.1 * side),
                life: r.range(RING_LIFE[0], RING_LIFE[1]),
                max: 0.0,
                t0: r.range(0.03, 0.1),
                lift: r.range(RING_RISE[0], RING_RISE[1]),
            }
        })
        .collect();
    // and a few that billow up off the top and hang longer
    for _ in 0..o.num("billow") as usize {
        puffs.push(Puff {
            x: x + r.range(-BILLOW_X, BILLOW_X),
            y: y - r.range(BILLOW_Y[0], BILLOW_Y[1]),
            vx: r.range(-BILLOW_VX, BILLOW_VX),
            vy: -r.range(BILLOW_VY[0], BILLOW_VY[1]),
            r: r.range(BILLOW_R[0], BILLOW_R[1]),
            life: r.range(BILLOW_LIFE[0], BILLOW_LIFE[1]),
            max: 0.0,
            t0: r.range(0.05, 0.1),
            lift: r.range(BILLOW_RISE[0], BILLOW_RISE[1]),
        });
    }
    for q in puffs.iter_mut() {
        q.max = q.life;
    }
    // heavier clods knocked loose: they arc out, drop to the floor, bounce once and settle
    let mut extra = Vec::new();
    for _ in 0..o.num("clods") as usize {
        let s = r.sign();
        let a = -PI / 2.0 + s * r.range(CLOD_FAN[0], CLOD_FAN[1]);
        let v = r.range(CLOD_V[0], CLOD_V[1]);
        let bx = x + s * r.range(CLOD_AT[0], CLOD_AT[1]);
        let by = y + r.range(-CLOD_DY, CLOD_DY);
        let life = r.range(CLOD_LIFE[0], CLOD_LIFE[1]);
        let ba = r.range(0.0, TAU);
        let va = s * r.range(8.0, 16.0);
        let bs = if r.chance(0.4) { CLOD_S } else { 1.0 };
        let pts = rock_shape(&r, 6);
        bits.add(Bit { kind: B::CHUNK, x: bx, y: by, vx: js::cos(a) * v, vy: js::sin(a) * v, g: CLOD_G, drag: CLOD_DRAG, bounce: CLOD_BOUNCE, life, a: ba, va, s: bs, ..Bit::default() });
        extra.push(RockExtra { pts, pvy: 0.0 });
    }
    Box::new(BluntHit { c, r, x, y, ph, warm, dust, st, bg, lights, bits, extra, wedges, puffs, kicks: Vec::new(), t: 0.0 })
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
            q.vx -= q.vx * PUFF_DRAG * dt;
            q.vy -= q.vy * PUFF_DRAG * dt + q.lift * dt; // they slow, and lift a little as they thin
            q.x += q.vx * dt;
            q.y += q.vy * dt;
        }
        bits_update(&mut self.bits, &mut self.extra, dt);
        // a clod hitting the floor kicks a little dust
        let r = &self.r;
        for (b, e) in self.bits.list.iter().zip(self.extra.iter_mut()) {
            if e.pvy > 60.0 && b.vy <= 0.0 {
                for _ in 0..2 {
                    let vx = r.sign() * r.range(KICK_VX[0], KICK_VX[1]);
                    let vy = -r.range(KICK_VY[0], KICK_VY[1]);
                    let rr = r.range(KICK_R[0], KICK_R[1]);
                    self.kicks.push(Puff { x: b.x, y: -1.0, vx, vy, r: rr, life: KICK_LIFE, max: KICK_LIFE, t0: 0.0, lift: 6.0 });
                }
                e.pvy = 0.0;
            }
        }
        for q in self.kicks.iter_mut() {
            q.life -= dt;
            q.vx -= q.vx * KICK_DRAG * dt;
            q.vy -= q.vy * KICK_DRAG * dt;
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
            let r = q.r * (PUFF_SWELL.0 + (1.0 - k) * PUFF_SWELL.1);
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
            let r0 = if f != 0.0 { BLOB.0 } else { 11.5 };
            let ph = self.ph;
            p.glowing(self.bg, |p| p.shade(x - r0 * BLOB.1, y - r0 * BLOB.1, x + r0 * BLOB.1, y + r0 * BLOB.1, |px, py, _| {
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
            }));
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
            let r0 = w.r0 + WEDGE_PUSH * s;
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
        self.lights.draw(p);
    }
}
