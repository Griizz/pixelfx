// The creeping front, the branching cracks and the burst of the body into chunks, grit and dust are
// adapted from Sprite Fusion's open-source ice freeze and shatter (https://www.spritefusion.com/pixel-art-vfx/ice),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{color_at, shape, Shape};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Petrified",
        desc: "Turned to stone: grey creeps up from the feet behind a crackling edge that spits grit, the statue holds, cracks run through it, and it bursts into tumbling chunks and dust.",
        tags: &["status", "stone", "petrify", "petrified", "debuff", "death", "one-shot"],
        size: [120.0, 74.0],
        origin: [60.0, 64.0],
        duration: 3.8,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#16141c", "#2a2733", "#433f4d", "#5f5a6a", "#7d7889", "#a29dab", "#cdc8d2", "#f0edf3"],
            "grit": 60,
            "pebbles": 1.6,
            "cracks": 7,
            "crack_len": 14,
            "chips": 12,
            "chunks": 18,
            "flakes": 16,
            "stars": 6,
            "smoke": 12,
            "dust": 6,
            "seed": 3
        }"##,
        controls: &[
            Control { key: "grit", label: "Creep grit", group: "Creeping stone", help: "Grit and dust spat per second by the creeping edge.", kind: ControlKind::Num { min: 0.0, max: 150.0, step: 5.0 } },
            Control { key: "pebbles", label: "Pebbles", group: "Creeping stone", help: "Pebbles dropping off the statue per second while it holds.", kind: ControlKind::Num { min: 0.0, max: 5.0, step: 0.2 } },
            Control { key: "cracks", label: "Cracks", group: "Cracks", help: "Cracks running out from the chest.", kind: ControlKind::Count { min: 1, max: 12 } },
            Control { key: "crack_len", label: "Crack length", group: "Cracks", help: "How far the cracks run.", kind: ControlKind::Num { min: 6.0, max: 24.0, step: 1.0 } },
            Control { key: "chips", label: "Crack chips", group: "Cracks", help: "Chips popped off the cracks per second.", kind: ControlKind::Num { min: 0.0, max: 30.0, step: 1.0 } },
            Control { key: "chunks", label: "Chunks", group: "Burst", help: "Stone chunks tumbling out of the burst.", kind: ControlKind::Count { min: 1, max: 36 } },
            Control { key: "flakes", label: "Flakes", group: "Burst", help: "Pale flakes of stone skin.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "stars", label: "Glints", group: "Burst", help: "Glints twinkling in the dust.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "smoke", label: "Dust cloud", group: "Burst", help: "Puffs of dust rolling along the floor.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "dust", label: "Rising dust", group: "Burst", help: "Larger puffs rising from the statue.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "palette", label: "Stone colours", group: "Colour", help: "Stone ramp, dark to light.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    actor_alpha: Some(actor_alpha),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let reach = pose! { lean: 3, crouch: 2, fx: 14, fy: -29, bx: -4, by: -22, ffx: 8, fbx: -7, toeB: true };
    Act {
        on_body: true,
        poses: Some(vec![
            key(-0.16, READY.clone()),
            key_how(0.08, pose! { turn: 0.9, lean: -1, crouch: 2, fx: -8, fy: -24, bx: 9, by: -24 }, "snap"),
            key(0.5, reach.clone()),
            key(0.95, reach.clone()),
            key(3.8, reach),
        ]),
        hits: vec![Hit { t: 2.2, stop: Some(0.08), shake: Some(0.24), amp: Some(2.0), ..Hit::DEFAULT }],
        ..Act::DEFAULT
    }
}

const CREEP: f64 = 0.95;
const CRACK: f64 = 1.75;
const SHATTER: f64 = 2.2;

/// The stand-in character is gone once the stone covers it (the statue is drawn in its place).
pub fn actor_alpha(t: f64, _o: &Opts) -> f64 {
    if t < CREEP {
        1.0
    } else {
        0.0
    }
}

// how far up the stone has crept (0 at the feet, past 1 over the head), stuttering as it climbs
fn level(t: f64) -> f64 {
    if t >= CREEP {
        1.2
    } else {
        1.2 * smooth(0.0, CREEP, t) + 0.025 * js::sin((t / CREEP) * TAU * 3.0)
    }
}

struct Stone {
    x: f64,
    y: f64,
    up: f64,
    c: u32,
}

#[derive(Clone, Copy)]
struct Knobs {
    grit: f64,
    pebbles: f64,
    chips: f64,
    chunks: usize,
    flakes: usize,
    stars: usize,
    smoke: usize,
    dust: usize,
}

struct Petrified {
    c: Vec<u32>,
    a: Actor,
    s: Shape,
    h: f64,
    r: Rng,
    seed: f64,
    ps: Particles,
    bits: Bits,
    lights: Lights,
    stone: Vec<Stone>,
    cracks: Vec<Vec<[f64; 2]>>,
    ox: f64,
    oy: f64,
    t: f64,
    broke: bool,
    settled: bool,
    k: Knobs,
}

// cracks: random walks through the statue from a point on its chest
#[allow(clippy::too_many_arguments)]
fn walk(r: &Rng, s: &Shape, cracks: &mut Vec<Vec<[f64; 2]>>, mut x: f64, mut y: f64, mut ang: f64, len: f64) {
    let mut pts = vec![[x, y]];
    let mut st = 0.0;
    while st < len {
        ang += r.range(-0.55, 0.55);
        x += js::cos(ang) * r.range(1.4, 2.4);
        y += js::sin(ang) * r.range(1.4, 2.4);
        if !s.on(x.floor(), y.floor()) {
            break;
        }
        pts.push([x, y]);
        if pts.len() > 3 && cracks.len() < 16 && r.chance(0.14) {
            let sg = r.sign();
            walk(r, s, cracks, x, y, ang + sg * r.range(0.6, 1.2), len / 2.0);
        }
        st += 1.0;
    }
    cracks.push(pts);
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let a = o.actor().unwrap().clone();
    let s = shape(&a);
    let h = s.h;
    let seed = o.num("seed");
    let r = Rng::new(seed);
    let ps = Particles::new(ParticlesOpts {
        rng: Some(r.clone()),
        ground: Some(Box::new(|_| 0.0)),
        sparks: Some(vec![c[7], c[6], c[5], c[4]]),
        ..Default::default()
    });
    let bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    let lights = Lights::new();
    // each pixel's stone: its own shading walked down a grey ramp, grained, lit on the top left
    let stone = s
        .body
        .iter()
        .map(|&[x, y]| {
            let tone = clamp((luma(color_at(&a, x, y)) - 0.06) / 0.78, 0.0, 1.0);
            let mottle = tile_fbm(x * 0.32, y * 0.32, 0.0, 0.0, seed + 5.0, 2.0);
            let mut i = 1.0 + js::round(tone * 4.6 + mottle * 1.1);
            if !s.on(x - 1.0, y) || !s.on(x, y - 1.0) {
                i += 1.0;
            } else if !s.on(x + 1.0, y) || !s.on(x, y + 1.0) {
                i -= 1.0;
            }
            Stone { x, y, up: 1.0 - (y + 0.5) / h, c: c[clamp(i, 1.0, 6.0) as usize] }
        })
        .collect();
    let mut cracks = Vec::new();
    let ox = js::round(s.w * 0.55);
    let oy = js::round(h * 0.42);
    let nc = o.num("cracks") as usize;
    let crack_len = o.num("crack_len");
    for i in 0..nc {
        let ang = (i as f64 / nc as f64) * TAU + r.range(-0.3, 0.3);
        walk(&r, &s, &mut cracks, ox, oy, ang, crack_len);
    }
    let k = Knobs {
        grit: o.num("grit"),
        pebbles: o.num("pebbles"),
        chips: o.num("chips"),
        chunks: o.num("chunks") as usize,
        flakes: o.num("flakes") as usize,
        stars: o.num("stars") as usize,
        smoke: o.num("smoke") as usize,
        dust: o.num("dust") as usize,
    };
    Box::new(Petrified { c, a, s, h, r, seed, ps, bits, lights, stone, cracks, ox, oy, t: 0.0, broke: false, settled: false, k })
}

impl Petrified {
    fn front(&self, mx: f64) -> f64 {
        level(self.t) + 0.06 * tile_fbm(mx * 0.4, 0.5, 0.0, 0.0, self.seed, 2.0)
    }
}

impl Sim for Petrified {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (c, a, h) = (&self.c, &self.a, self.h);
        let r = self.r.clone();
        let nb = self.s.body.len() as f64;
        // the creeping edge spits grit and dust and the odd spark
        if t < CREEP {
            let rate = self.k.grit * dt;
            let mut n = 0.0;
            while n < rate {
                n += 1.0;
                if !r.chance(0.5) {
                    continue;
                }
                let [mx, my] = self.s.body[r.int(0.0, nb - 1.0) as usize];
                if (1.0 - (my + 0.5) / h - self.front(mx)).abs() > 0.04 {
                    continue;
                }
                let x = a.x + mx + 0.5;
                let y = a.y + my;
                let side = if mx < self.s.w / 2.0 { -1.0 } else { 1.0 };
                let vx = side * r.range(15.0, 60.0);
                let vy = -r.range(30.0, 90.0);
                let life = r.range(0.6, 1.1);
                let col = r.pick(&[c[4], c[5], c[6]]);
                let size = if r.chance(0.3) { 2.0 } else { 1.0 };
                self.ps.spawn(P::GRIT, x, y, vx, vy, life, col, size, 0.0, 0);
                if r.chance(0.3) {
                    let vx = side * r.range(10.0, 30.0);
                    let vy = -r.range(4.0, 14.0);
                    let life = r.range(0.4, 0.7);
                    let size = r.range(1.5, 2.6);
                    self.ps.spawn(P::DUST, x + side * 2.0, y, vx, vy, life, c[4], size, 0.0, 0);
                }
                if r.chance(0.25) {
                    let vx = side * r.range(40.0, 90.0);
                    let vy = -r.range(20.0, 70.0);
                    let life = r.range(0.15, 0.3);
                    self.ps.spawn(P::MOTE, x, y, vx, vy, life, c[7], 0.5, 0.0, 0);
                }
            }
        }
        if !self.settled && t >= CREEP {
            self.settled = true;
            self.lights.add(0.0, a.y + h * 0.5, 34.0, c[6], 0.35, 0.3);
            for _ in 0..8 {
                let x = r.range(-8.0, 8.0);
                let y = -r.range(0.0, 2.0);
                let sg = r.sign();
                let vx = sg * r.range(20.0, 50.0);
                let vy = -r.range(2.0, 10.0);
                let life = r.range(0.6, 1.0);
                let size = r.range(2.0, 3.5);
                self.ps.spawn(P::DUST, x, y, vx, vy, life, c[3], size, 0.0, 0);
            }
        }
        // while it holds a pebble or two drops off
        if t > CREEP + 0.2 && t < SHATTER && r.chance(self.k.pebbles * dt) {
            let [mx, my] = self.s.body[r.int(0.0, nb - 1.0) as usize];
            if !self.s.on(mx, my + 1.0) {
                let vx = r.range(-8.0, 8.0);
                let life = r.range(0.8, 1.2);
                self.ps.spawn(P::GRIT, a.x + mx + 0.5, a.y + my + 1.0, vx, 0.0, life, c[3], 1.0, 0.0, 0);
            }
        }
        // the cracks pop chips off as they run
        if (CRACK..SHATTER).contains(&t) && r.chance(self.k.chips * dt) {
            let pts = &self.cracks[r.pick_index(self.cracks.len())];
            let [x, y] = pts[(r.next() * pts.len() as f64).floor() as usize];
            let vx = r.range(-40.0, 40.0);
            let vy = -r.range(30.0, 80.0);
            let life = r.range(0.5, 0.9);
            let col = r.pick(&[c[5], c[6]]);
            self.ps.spawn(P::GRIT, a.x + x, a.y + y, vx, vy, life, col, 1.0, 0.0, 0);
        }
        if !self.broke && t >= SHATTER {
            self.broke = true;
            self.lights.add(0.0, a.y + h * 0.45, 46.0, c[6], 0.7, 0.5);
            self.lights.add(0.0, a.y + h * 0.45, 30.0, WHITE, 0.7, 0.12);
            // the statue bursts: chunks tumble out, grit sprays, dust rolls along the floor
            let cx = a.x + self.ox;
            let cy = a.y + self.oy;
            let ns = self.stone.len() as f64;
            for _ in 0..self.k.chunks {
                let q = &self.stone[r.int(0.0, ns - 1.0) as usize];
                let x = a.x + q.x + 0.5;
                let y = a.y + q.y + 0.5;
                let dx = x - cx;
                let dy = y - cy;
                let d = js::hypot(dx, dy);
                let d = if d == 0.0 { 1.0 } else { d };
                let sp = r.range(35.0, 110.0);
                let vx = (dx / d) * sp;
                let vy = (dy / d) * sp * 0.6 - r.range(60.0, 160.0);
                let life = r.range(1.1, 1.5);
                let an = r.range(0.0, TAU);
                let va = r.range(-14.0, 14.0);
                let sz = r.range(1.3, 2.8);
                self.bits.add(Bit {
                    kind: B::CHUNK,
                    x,
                    y,
                    vx,
                    vy,
                    g: 1.0,
                    drag: 0.4,
                    bounce: 0.3,
                    life,
                    a: an,
                    va,
                    s: sz,
                    ramp: Some(vec![c[0], c[2], c[3], c[5], c[6]]),
                    ..Bit::default()
                });
            }
            for q in &self.stone {
                if rand!(q.x, q.y, 9) > 0.22 {
                    continue;
                }
                let x = a.x + q.x + 0.5;
                let y = a.y + q.y + 0.5;
                let dx = x - cx;
                let dy = y - cy;
                let d = js::hypot(dx, dy);
                let d = if d == 0.0 { 1.0 } else { d };
                let sp = r.range(40.0, 130.0);
                let vy = (dy / d) * sp * 0.6 - r.range(40.0, 140.0);
                let life = r.range(0.9, 1.4);
                let size = if r.chance(0.35) { 2.0 } else { 1.0 };
                self.ps.spawn(P::GRIT, x, y, (dx / d) * sp, vy, life, q.c, size, 0.0, 0);
            }
            // pale flakes of the skin of it, tumbling, and glints in the dust
            for _ in 0..self.k.flakes {
                let an = -PI / 2.0 + r.range(-1.4, 1.4);
                let sp = r.range(50.0, 120.0);
                let x = cx + r.range(-5.0, 5.0);
                let y = cy + r.range(-8.0, 8.0);
                let life = r.range(0.9, 1.4);
                let a0 = r.range(0.0, TAU);
                let va = r.range(-18.0, 18.0);
                let sz = r.range(1.5, 3.0);
                let col = r.pick(&[c[5], c[6], c[7]]);
                self.bits.add(Bit {
                    kind: B::SHARD,
                    x,
                    y,
                    vx: js::cos(an) * sp,
                    vy: js::sin(an) * sp,
                    g: 0.8,
                    drag: 0.6,
                    bounce: 0.3,
                    life,
                    a: a0,
                    va,
                    s: sz,
                    c: col,
                    ..Bit::default()
                });
            }
            for _ in 0..self.k.stars {
                let x = cx + r.range(-12.0, 12.0);
                let y = cy + r.range(-10.0, 14.0);
                let vx = r.range(-10.0, 10.0);
                let vy = -r.range(5.0, 20.0);
                let life = r.range(0.4, 0.9);
                let size = r.range(1.0, 2.2);
                let delay = r.range(0.05, 0.4);
                self.ps.spawn(P::STAR, x, y, vx, vy, life, c[6], size, delay, 0);
            }
            for _ in 0..self.k.smoke {
                let side = r.sign();
                let x = side * r.range(0.0, 8.0);
                let y = -r.range(1.0, 6.0);
                let vx = side * r.range(20.0, 60.0);
                let vy = -r.range(4.0, 16.0);
                let life = r.range(0.9, 1.4);
                let size = r.range(2.4, 4.0);
                let delay = r.range(0.0, 0.08);
                self.ps.spawn(P::SMOKE, x, y, vx, vy, life, c[4], size, delay, 0);
            }
            for _ in 0..self.k.dust {
                let x = r.range(-6.0, 6.0);
                let y = a.y + h * r.range(0.3, 0.8);
                let vx = r.range(-20.0, 20.0);
                let vy = -r.range(10.0, 30.0);
                let life = r.range(1.0, 1.5);
                let size = r.range(3.0, 4.5);
                let delay = r.range(0.0, 0.1);
                self.ps.spawn(P::SMOKE, x, y, vx, vy, life, c[3], size, delay, 0);
            }
        }
        // bits.update(dt), then chunks that hit hard kick up a little dust: in JS every resting bit is marked
        // dusted in the same update it comes to rest, so "rest && !dusted" is "came to rest in this update"
        let before: Vec<(bool, bool)> = self.bits.list.iter().map(|b| (b.life - dt > 0.0, b.rest)).collect();
        self.bits.update(dt);
        let was_rest = before.iter().filter(|b| b.0).map(|b| b.1);
        let landed: Vec<f64> = self.bits.list.iter().zip(was_rest).filter(|(b, was)| b.rest && !*was).map(|(b, _)| b.x).collect();
        for bx in landed {
            let vx = r.range(-20.0, 20.0);
            let vy = -r.range(2.0, 10.0);
            let life = r.range(0.3, 0.6);
            let size = r.range(1.2, 2.2);
            self.ps.spawn(P::DUST, bx, -0.5, vx, vy, life, c[3], size, 0.0, 0);
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        p.on(Layer::Base);
        self.ps.draw(p, Some(Pass::Back));
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let t = self.t;
        let (c, a, s, h) = (&self.c, &self.a, &self.s, self.h);
        if t < SHATTER {
            // the shudder before it breaks
            let sh = if t >= CRACK { js::round(js::sin(t * 90.0) * js::min(1.0, (t - CRACK) / (SHATTER - CRACK)) * 1.2) } else { 0.0 };
            let white = t > SHATTER - 0.035;
            for q in &self.stone {
                let f = self.front(q.x);
                let d = f - q.up;
                if d < 0.0 {
                    continue;
                }
                let x = a.x + q.x + sh;
                let y = a.y + q.y;
                // the crackling edge: bright, flickering
                if d < 0.035 && t < CREEP {
                    p.px(x, y, if rand!(q.x, q.y, (t * 24.0).floor()) < 0.5 { c[7] } else { c[6] });
                } else if d < 0.07 && t < CREEP {
                    p.px(x, y, c[5]);
                } else {
                    p.px(x, y, if white { WHITE } else { q.c });
                }
            }
            if t < CREEP {
                let mut mx = 0.0;
                while mx < s.w {
                    let my = ((1.0 - self.front(mx)) * h).floor();
                    if s.on(mx, my) {
                        p.glow(a.x + mx, a.y + my, 5.0, c[6], 0.18);
                    }
                    mx += 2.0;
                }
            }
            // the cracks running through it, fresh tips white
            if t >= CRACK {
                let k = clamp((t - CRACK) / 0.3, 0.0, 1.0);
                for pts in &self.cracks {
                    let n = (pts.len() as f64 * k).floor();
                    let mut i = 0.0;
                    while i < n {
                        let [x, y] = pts[i as usize];
                        let px = (a.x + x).floor() + sh;
                        let py = (a.y + y).floor();
                        let fresh = i > n - 3.0;
                        p.px(px, py, if fresh { WHITE } else { c[0] });
                        if !fresh {
                            p.px(px, py - 1.0, c[6]);
                        }
                        i += 1.0;
                    }
                }
                p.glow(a.x + self.ox, a.y + self.oy, 12.0, c[6], 0.25 * k);
            }
        }
        self.bits.draw(p);
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
