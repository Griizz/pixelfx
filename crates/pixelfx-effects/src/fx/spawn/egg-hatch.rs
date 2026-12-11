#![allow(clippy::type_complexity)]
// The cracks that open in stages and the burst into tumbling pieces follow Sprite Fusion's open-source ice
// shatter (https://www.spritefusion.com/pixel-art-vfx/ice), MIT License, Copyright (c) 2026 Hugo Duprez.
use pixelfx::core::bounds::{box_reach, dust, glow_radius, glow_reach, mote, ray_reach, shard, spark, sweep, twinkle, Fly};
use pixelfx::core::js;
use pixelfx::core::*;
use std::collections::{HashMap, HashSet};

const DUR: f64 = 3.1;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Egg hatch",
        desc: "A speckled egg rocks three times, each rock cracking it further with warm light leaking out, then pops: light pours out of the opening and lit shell halves tumble away.",
        tags: &["spawn", "egg", "hatch", "birth", "crack", "shell", "light", "ground", "one-shot"],
        canvas: reach!(extent),
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#1e1826", "#4a3e52", "#857684", "#c4b4ac", "#ece0d2", "#fffaf0"],
            "glow": ["#ff8a2a", "#ffd25a", "#fff3c0"],
            "speckle": "#9a6a52",
            "rock": 1,
            "pieces": 6,
            "crumble": 4,
            "launch": 1,
            "shards": 14,
            "rays": 7,
            "ray_len": 36,
            "stars": 12,
            "sparks": 10,
            "seed": 31
        }"##,
        controls: &[
            Control { key: "rock", label: "Rocking", group: "Egg", help: "How hard the egg rocks before it cracks.", kind: ControlKind::Num { min: 0.3, max: 2.0, step: 0.05 } },
            Control { key: "pieces", label: "Shell pieces", group: "Shell", help: "Lit shell pieces that fly off at the pop.", kind: ControlKind::Count { min: 3, max: 10 } },
            Control { key: "launch", label: "Pop force", group: "Shell", help: "How hard the pieces are thrown up.", kind: ControlKind::Num { min: 0.5, max: 1.4, step: 0.05 } },
            Control { key: "shards", label: "Shell shards", group: "Shell", help: "Tiny shards thrown out of the opening.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "crumble", label: "Crumbled bits", group: "Shell", help: "Pieces the lower half falls apart into.", kind: ControlKind::Count { min: 2, max: 8 } },
            Control { key: "rays", label: "Light rays", group: "Light", help: "Rays of light pouring out of the opening.", kind: ControlKind::Count { min: 0, max: 11 } },
            Control { key: "ray_len", label: "Ray length", group: "Light", help: "How far the rays reach, in pixels.", kind: ControlKind::Num { min: 10.0, max: 50.0, step: 1.0 } },
            Control { key: "stars", label: "Light stars", group: "Light", help: "Stars drifting out with the light.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "sparks", label: "Sparks", group: "Light", help: "Fast sparks shooting out of the opening.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "palette", label: "Shell colours", group: "Colour", help: "Shell ramp, dark to light.", kind: ControlKind::Palette },
            Control { key: "glow", label: "Glow colours", group: "Colour", help: "Light leaking out of the cracks.", kind: ControlKind::Palette },
            Control { key: "speckle", label: "Speckle colour", group: "Colour", help: "Colour of the shell speckles.", kind: ControlKind::Color },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const WOBBLES: [[f64; 2]; 3] = [[0.3, 0.11], [0.85, 0.19], [1.4, 0.28]];
const POP: f64 = 1.98;
const EW: f64 = 16.0;
const EH: f64 = 20.0;
const ZY: f64 = 11.0;
const LIGHT: [f64; 3] = [-0.72, 0.5, 0.48];
const CRUMBLE: f64 = DUR - 0.55;

// what reaches: the box the egg is drawn in (half width, above, below), its glow behind (and the least of how far it
// rocks), the opening's glow, flash and beam at the pop, the rays (fan step, wobble, glow), the glow of the unpopped
// egg and the glint; the shell pieces (their pop and crumble throws, the fall, the drag, the floor, the bounce, the
// least speed that bounces, the glow of a hot one); the shards, stars, sparks, dust and motes thrown at the pop, the
// rocks and the crumble, and the lights
const SHADE: [f64; 3] = [12.0, 4.0, 1.0];
const BACK_GLOW: (f64, f64) = (22.0, 0.18);
const BACK_GLOW_MAX: f64 = 1.2;
const INNER_POP: f64 = 1.6;
const OPEN_GLOW: (f64, f64) = (16.0, 0.6);
const FLASH_GLOW: (f64, f64, f64) = (-4.0, 30.0, 0.6);
const BEAM: (f64, f64, f64) = (26.0, 8.0, 0.25);
const RAY_STEP: f64 = 0.24;
const RAY_WOBBLE: f64 = 0.05;
const RAY_GLOW: (f64, f64) = (5.0, 0.35);
const EGG_GLOW: (f64, f64, f64) = (7.0, 2.0, 0.05);
const EGG_GLOW_AT: f64 = 0.55;
const INNER_RISE: f64 = 0.25;
const GLINT: (f64, f64, f64, f64) = (-3.0, -6.0, 4.0, 0.4);
const LIGHT_POP: [(f64, f64, f64); 2] = [(40.0, 0.9, -10.0), (18.0, 0.9, -2.0)];
const LIGHT_ROCK: (f64, f64, f64, f64, f64) = (8.0, 2.0, 0.25, 0.08, -14.0);
const PIECE_G: f64 = 900.0;
const PIECE_DRAG: f64 = 0.6;
const PIECE_FLOOR: f64 = 0.45;
const PIECE_BOUNCE: f64 = 0.35;
const PIECE_KEEP: f64 = 0.6;
const PIECE_REST_V: f64 = 80.0;
const PIECE_GLOW: (f64, f64) = (6.0, 0.3);
const POP_PUSH: [f64; 2] = [8.0, 13.0];
const POP_JIT: f64 = 14.0;
const POP_VY: [f64; 2] = [140.0, 210.0];
const POP_LIFE: [f64; 2] = [0.95, 1.15];
const CRUMBLE_PUSH: [f64; 2] = [4.0, 8.0];
const CRUMBLE_VY: [f64; 2] = [40.0, 80.0];
const CRUMBLE_LIFE: [f64; 2] = [0.38, 0.48];
const SHARD_POP: (f64, f64, f64, f64) = (0.9, 0.6, 0.3, 2.4);
const SHARD_X: f64 = 5.0;
const SHARD_UP: f64 = 4.0;
const SHARD_A: f64 = 1.2;
const SHARD_V: [f64; 2] = [70.0, 170.0];
const SHARD_LIFE: [f64; 2] = [0.55, 0.85];
const SHARD_ROCK: (f64, f64, f64, f64) = (0.9, 0.5, 0.3, 1.6);
const ROCK_SHARD_X: f64 = 4.0;
const ROCK_SHARD_Y: [f64; 2] = [10.0, 16.0];
const ROCK_SHARD_VX: f64 = 50.0;
const ROCK_SHARD_VY: [f64; 2] = [40.0, 90.0];
const ROCK_SHARD_LIFE: [f64; 2] = [0.5, 0.8];
const STAR_X: f64 = 3.0;
const STAR_A: f64 = 1.1;
const STAR_V: [f64; 2] = [50.0, 110.0];
const STAR_LIFE: [f64; 2] = [0.4, 0.9];
const STAR_SIZE: [f64; 2] = [1.0, 2.2];
const SPARK_A: f64 = 1.0;
const SPARK_V: [f64; 2] = [100.0, 200.0];
const SPARK_LIFE: [f64; 2] = [0.2, 0.45];
const POP_DUST: ([f64; 2], [f64; 2], [f64; 2], [f64; 2], [f64; 2]) = ([5.0, 8.0], [25.0, 50.0], [2.0, 6.0], [0.15, 0.25], [1.0, 1.8]);
const ROCK_DUST: ([f64; 2], [f64; 2], [f64; 2], [f64; 2], [f64; 2]) = ([5.0, 7.0], [8.0, 18.0], [1.0, 3.0], [0.15, 0.25], [0.8, 1.4]);
const CRUMBLE_DUST_X: f64 = 6.0;
const CRUMBLE_DUST: ([f64; 2], [f64; 2], [f64; 2], [f64; 2]) = ([10.0, 25.0], [2.0, 6.0], [0.15, 0.25], [1.0, 1.6]);
const ROCK_STAR_X: f64 = 5.0;
const ROCK_STAR_Y: [f64; 2] = [8.0, 17.0];
const ROCK_STAR_VX: f64 = 20.0;
const ROCK_STAR_VY: [f64; 2] = [10.0, 30.0];
const ROCK_STAR_LIFE: [f64; 2] = [0.25, 0.5];
const ROCK_STAR_SIZE: [f64; 2] = [0.6, 1.4];
const MOTE_X: f64 = 4.0;
const MOTE_VX: f64 = 8.0;
const MOTE_VY: [f64; 2] = [40.0, 80.0];
const MOTE_LIFE: [f64; 2] = [0.4, 0.8];

struct Egg {
    x: f64,
    y: f64,
    u: f64,
    v: f64,
    half: f64,
    c: u32,
    lit: f64,
}

type Key = (i64, i64);
fn key(x: f64, y: f64) -> Key {
    (x as i64, y as i64)
}

struct Piece {
    id: f64,
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    a: f64,
    va: f64,
    r: f64,
    map: HashMap<Key, (u32, bool)>,
    life: f64,
    rest: bool,
    born: f64,
}

struct Knobs {
    rock: f64,
    launch: f64,
    ray_len: f64,
    pieces: usize,
    crumble: usize,
    shards: usize,
    rays: usize,
    stars: usize,
    sparks: usize,
}

struct Hatch {
    c: Vec<u32>,
    g: Vec<u32>,
    spk: u32,
    r: Rng,
    egg: Vec<Egg>,
    at: HashMap<Key, usize>,
    crack: HashMap<Key, u8>,
    zig: Vec<f64>,
    near: Vec<Vec<f64>>,
    ps: Particles,
    lights: Lights,
    bits: Bits,
    pieces: Vec<Piece>,
    t: f64,
    popped: bool,
    crumbled: bool,
    cup_a: f64,
    cup_v: f64,
    done: [bool; 3],
    k: Knobs,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 6);
    let g = fit(&o.ramp("glow"), 3);
    let spk = o.color("speckle");
    let r = Rng::new(o.num("seed"));
    let mut egg = Vec::new();
    let mut y = 0.0;
    while y < EH {
        let mut x = -EW / 2.0;
        while x < EW / 2.0 {
            let v = (y + 0.5) / EH;
            let u = (x + 0.5) / (EW / 2.0);
            let half = js::max(0.0, 1.0 - js::pow(2.0 * v - 1.0, 2.0)).sqrt() * (1.08 - 0.22 * v);
            if u.abs() <= half {
                egg.push(Egg { x, y, u, v, half, c: 0, lit: 0.0 });
            }
            x += 1.0;
        }
        y += 1.0;
    }
    let mut at = HashMap::new();
    for (i, e) in egg.iter().enumerate() {
        at.insert(key(e.x, e.y), i);
    }
    let has = |x: f64, y: f64| at.contains_key(&key(x, y));
    for e in &mut egg {
        let nx = clamp(e.u / js::max(0.05, e.half), -1.0, 1.0);
        let ny = (2.0 * e.v - 1.0) * 0.9;
        let nz = js::max(0.0, 1.0 - nx * nx - ny * ny).sqrt();
        let d = nx * LIGHT[0] + ny * LIGHT[1] + nz * LIGHT[2];
        let edge = !has(e.x - 1.0, e.y) || !has(e.x + 1.0, e.y) || !has(e.x, e.y - 1.0) || !has(e.x, e.y + 1.0);
        let mut col = if d > 0.9 {
            WHITE
        } else if d > 0.62 {
            c[5]
        } else if d > 0.32 {
            c[4]
        } else if d > 0.02 {
            c[3]
        } else if d > -0.3 {
            c[2]
        } else {
            c[1]
        };
        if edge && nx > 0.25 && ny < 0.55 {
            col = c[3];
        } else if rand!(e.x, e.y, 3) < 0.08 && e.v > 0.12 && !edge {
            col = if d > 0.2 { spk } else { mix(spk, c[1], 0.5) };
        }
        e.c = col;
        e.lit = d;
    }
    let mut crack: HashMap<Key, u8> = HashMap::new();
    let mut walk = |mut x: f64, mut y: f64, mut a: f64, len: usize, s: u8| {
        let mut px = js::round(x);
        let mut py = js::round(y);
        for i in 0..len {
            let side = (if i % 2 != 0 { 1.0 } else { -1.0 }) * r.range(0.6, 1.3);
            a += r.range(-0.25, 0.25);
            x += js::cos(a) * 1.8 - js::sin(a) * side * 0.6;
            y += js::sin(a) * 1.8 + js::cos(a) * side * 0.6;
            let nx = js::round(x);
            let ny = js::round(y);
            let n = js::max((nx - px).abs(), (ny - py).abs());
            let mut j = 1.0;
            while j <= n {
                let k = key(js::round(px + ((nx - px) * j) / n), js::round(py + ((ny - py) * j) / n));
                if !at.contains_key(&k) {
                    return;
                }
                crack.entry(k).or_insert(s);
                j += 1.0;
            }
            px = nx;
            py = ny;
        }
    };
    walk(2.0, 15.0, -2.2, 3, 0);
    walk(2.0, 15.0, 0.3, 2, 0);
    walk(-2.0, 13.0, -0.6, 3, 1);
    walk(-2.0, 13.0, 2.7, 3, 1);
    walk(3.0, 11.0, 1.9, 2, 1);
    walk(2.0, 15.0, 1.5, 2, 1);
    let mut zig = Vec::new();
    let mut x = -EW / 2.0;
    while x < EW / 2.0 {
        let m = (x + 8.0) % 3.0;
        let y = ZY + (if m == 0.0 { 1.0 } else if m == 1.0 { 0.0 } else { -1.0 });
        zig.push(y);
        if has(x, y) {
            crack.insert(key(x, y), 2);
        }
        x += 1.0;
    }
    let near: Vec<Vec<f64>> = (0..3u8)
        .map(|s| {
            let pts: Vec<Key> = crack.iter().filter(|(_, &cs)| cs <= s).map(|(&k, _)| k).collect();
            egg.iter()
                .map(|e| {
                    let mut m = 9.0;
                    for &(cx, cy) in &pts {
                        m = js::min(m, js::hypot(cx as f64 - e.x, cy as f64 - e.y));
                    }
                    m
                })
                .collect()
        })
        .collect();
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![WHITE, g[2], g[1], g[0]]), ..Default::default() });
    let bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    let k = Knobs {
        rock: o.num("rock"),
        launch: o.num("launch"),
        ray_len: o.num("ray_len"),
        pieces: o.num("pieces") as usize,
        crumble: o.num("crumble") as usize,
        shards: o.num("shards") as usize,
        rays: o.num("rays") as usize,
        stars: o.num("stars") as usize,
        sparks: o.num("sparks") as usize,
    };
    Box::new(Hatch {
        c,
        g,
        spk,
        r,
        egg,
        at,
        crack,
        zig,
        near,
        ps,
        lights: Lights::new(),
        bits,
        pieces: Vec::new(),
        t: 0.0,
        popped: false,
        crumbled: false,
        cup_a: 0.0,
        cup_v: 0.0,
        done: [false; 3],
        k,
    })
}

fn stage(t: f64) -> f64 {
    if t > WOBBLES[2][0] + 0.05 {
        3.0
    } else if t > WOBBLES[1][0] + 0.05 {
        2.0
    } else if t > WOBBLES[0][0] + 0.05 {
        1.0
    } else {
        0.0
    }
}
fn angle(t: f64, rock: f64) -> f64 {
    let mut a = 0.0;
    for [t0, amp] in WOBBLES {
        let u = t - t0;
        if u > 0.0 && u < 0.55 {
            a += amp * rock * js::sin(u * 22.0) * js::exp(-u * 5.0);
        }
    }
    if t > POP - 0.14 && t < POP {
        a += 0.05 * js::sin(t * 120.0);
    }
    a
}
fn inner(t: f64) -> f64 {
    if t < POP {
        stage(t) / 3.0 + INNER_RISE * js::max(0.0, js::sin(t * 9.0)) * (stage(t) / 3.0)
    } else {
        INNER_POP * js::exp(-(t - POP) * 2.6)
    }
}

impl Hatch {
    fn zig_at(&self, x: f64) -> f64 {
        self.zig[clamp(x + EW / 2.0, 0.0, self.zig.len() as f64 - 1.0) as usize]
    }
    fn has(&self, x: f64, y: f64) -> bool {
        self.at.contains_key(&key(x, y))
    }
    /// breakUp(keep, n, v, life): `pop` picks the JS v/life closures of pop() (true) or the crumble (false).
    fn break_up(&mut self, n: usize, pop: bool) {
        let r = &self.r;
        let seeds: Vec<[f64; 2]> = (0..n)
            .map(|_| {
                let sx = r.range(-EW / 2.0 + 1.0, EW / 2.0 - 1.0);
                let sy = r.range(0.0, EH);
                [sx, sy]
            })
            .collect();
        let mut order: Vec<usize> = Vec::new();
        let mut cells: HashMap<usize, Vec<usize>> = HashMap::new();
        for (ei, e) in self.egg.iter().enumerate() {
            let keep = if pop { e.y >= self.zig_at(e.x) } else { e.y < self.zig_at(e.x) };
            if !keep {
                continue;
            }
            let mut best = 0;
            let mut bd = 1e9;
            for (i, &[sx, sy]) in seeds.iter().enumerate() {
                let d = js::hypot(e.x - sx, e.y - sy);
                if d < bd {
                    bd = d;
                    best = i;
                }
            }
            cells
                .entry(best)
                .or_insert_with(|| {
                    order.push(best);
                    Vec::new()
                })
                .push(ei);
        }
        let c = &self.c;
        for b in order {
            let px = &cells[&b];
            let (mut cx, mut cy) = (0.0, 0.0);
            for &ei in px {
                cx += self.egg[ei].x + 0.5;
                cy += self.egg[ei].y + 0.5;
            }
            cx /= px.len() as f64;
            cy /= px.len() as f64;
            let mine: HashSet<Key> = px.iter().map(|&ei| key(self.egg[ei].x, self.egg[ei].y)).collect();
            let mut map = HashMap::new();
            for &ei in px {
                let e = &self.egg[ei];
                let edge = [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]].iter().any(|&[dx, dy]| !mine.contains(&key(e.x + dx, e.y + dy)) && self.has(e.x + dx, e.y + dy));
                let col = if e.c == c[1] || e.c == c[2] { c[3] } else { e.c };
                map.insert(key(js::round(e.x + 0.5 - cx), js::round(-(e.y + 0.5 - cy))), (col, edge));
            }
            let rr = js::max_n(&px.iter().map(|&ei| js::hypot(self.egg[ei].x + 0.5 - cx, self.egg[ei].y + 0.5 - cy)).collect::<Vec<_>>()) + 1.0;
            let (vx, vy) = if pop {
                let vx = cx * r.range(POP_PUSH[0], POP_PUSH[1]) + r.range(-POP_JIT, POP_JIT);
                (vx, -r.range(POP_VY[0], POP_VY[1]) * self.k.launch)
            } else {
                let vx = cx * r.range(CRUMBLE_PUSH[0], CRUMBLE_PUSH[1]);
                (vx, -r.range(CRUMBLE_VY[0], CRUMBLE_VY[1]))
            };
            let l = if pop { r.range(POP_LIFE[0], POP_LIFE[1]) } else { r.range(CRUMBLE_LIFE[0], CRUMBLE_LIFE[1]) };
            let va = r.range(-10.0, 10.0);
            let id = self.pieces.len() as f64 + 1.0;
            self.pieces.push(Piece { id, x: cx, y: -cy, vx, vy, a: 0.0, va, r: rr, map, life: l, rest: false, born: self.t });
        }
    }
    fn pop(&mut self) {
        self.popped = true;
        self.break_up(self.k.pieces, true);
        let (c, g, r) = (&self.c, &self.g, &self.r);
        for _ in 0..self.k.shards {
            let a = -PI / 2.0 + r.range(-SHARD_A, SHARD_A);
            let sp = r.range(SHARD_V[0], SHARD_V[1]);
            self.bits.add(Bit {
                kind: B::SHARD,
                x: r.range(-SHARD_X, SHARD_X),
                y: -ZY - r.range(0.0, SHARD_UP),
                vx: js::cos(a) * sp,
                vy: js::sin(a) * sp,
                g: SHARD_POP.0,
                drag: SHARD_POP.1,
                bounce: SHARD_POP.2,
                life: r.range(SHARD_LIFE[0], SHARD_LIFE[1]),
                a: r.range(0.0, TAU),
                va: r.range(-20.0, 20.0),
                s: r.range(1.2, SHARD_POP.3),
                c: r.pick(&[c[5], c[5], c[4], g[2]]),
                ..Bit::default()
            });
        }
        for _ in 0..self.k.stars {
            let a = -PI / 2.0 + r.range(-STAR_A, STAR_A);
            let sp = r.range(STAR_V[0], STAR_V[1]);
            self.ps.spawn(P::STAR, r.range(-STAR_X, STAR_X), -ZY - 2.0, js::cos(a) * sp, js::sin(a) * sp, r.range(STAR_LIFE[0], STAR_LIFE[1]), r.pick(&[WHITE, g[2], g[1]]), r.range(STAR_SIZE[0], STAR_SIZE[1]), 0.0, 0);
        }
        for _ in 0..self.k.sparks {
            let a = -PI / 2.0 + r.range(-SPARK_A, SPARK_A);
            let sp = r.range(SPARK_V[0], SPARK_V[1]);
            self.ps.spawn(P::SPARK, r.range(-STAR_X, STAR_X), -ZY - 1.0, js::cos(a) * sp, js::sin(a) * sp, r.range(SPARK_LIFE[0], SPARK_LIFE[1]), WHITE, 1.0, 0.0, 0);
        }
        for _ in 0..4 {
            let s = r.sign();
            self.ps.spawn(P::DUST, s * r.range(POP_DUST.0[0], POP_DUST.0[1]), -1.0, s * r.range(POP_DUST.1[0], POP_DUST.1[1]), -r.range(POP_DUST.2[0], POP_DUST.2[1]), r.range(POP_DUST.3[0], POP_DUST.3[1]), c[5], r.range(POP_DUST.4[0], POP_DUST.4[1]), 0.0, 0);
        }
        self.lights.add(0.0, -ZY + LIGHT_POP[0].2, LIGHT_POP[0].0, g[1], LIGHT_POP[0].1, 0.55);
        self.lights.add(0.0, -ZY + LIGHT_POP[1].2, LIGHT_POP[1].0, WHITE, LIGHT_POP[1].1, 0.12);
        self.cup_v = r.sign() * 3.0;
    }
}

// where a shell piece's centre goes: it starts anywhere in `x` and `y`, leaves at a vertical speed in `vy` and a
// sideways one of `cx * push + jitter` (the centre `cx` is its start), and steps the way `update` does for `life`
// seconds; the floor is taken at the lowest, a piece of radius 1
fn piece_span(x: [f64; 2], y: [f64; 2], push: [f64; 2], jit: f64, vy: [f64; 2], life: f64) -> ([f64; 2], [f64; 2]) {
    let (mut sx, mut sy) = ([f64::MAX, f64::MIN], [f64::MAX, f64::MIN]);
    const STEPS: usize = 8;
    for i in 0..=STEPS {
        let cx = x[0] + (x[1] - x[0]) * i as f64 / STEPS as f64;
        for k in push {
            for j in [-jit, jit] {
                for v in vy {
                    for y0 in y {
                        let (mut px, mut py, mut vx, mut vy) = (cx, y0, cx * k + j, v);
                        let mut t = 0.0;
                        while t < life {
                            t += SIM_STEP;
                            vy += PIECE_G * SIM_STEP;
                            vx -= vx * PIECE_DRAG * SIM_STEP;
                            px += vx * SIM_STEP;
                            py += vy * SIM_STEP;
                            sx = [sx[0].min(px), sx[1].max(px)];
                            sy = [sy[0].min(py), sy[1].max(py)];
                            let floor = -PIECE_FLOOR;
                            if py > floor && vy > 0.0 {
                                py = floor;
                                if vy > PIECE_REST_V {
                                    vy *= -PIECE_BOUNCE;
                                    vx *= PIECE_KEEP;
                                } else {
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    (sx, sy)
}

// the egg's own box and glow behind it; at the pop the opening's glow, flash, beam and rays (a fan round straight up)
// and the glint; the glow of the unpopped egg; the lights; the shell pieces thrown at the pop and by the crumble (their
// centres, and a radius as long as the egg's half is across); the shards, stars, sparks, dust and motes
fn extent(o: &Opts) -> Extent {
    let (launch, ray_len, rays) = (o.num("launch"), o.num("ray_len"), o.num("rays"));
    let oy = -ZY + 0.5;
    let mut e = box_reach(-SHADE[0], -EH - SHADE[1], SHADE[0], SHADE[2]).union(glow_reach(0.0, -3.0, BACK_GLOW.0, BACK_GLOW.1 * BACK_GLOW_MAX));
    e = e.union(glow_reach(0.0, oy, OPEN_GLOW.0, OPEN_GLOW.1 * INNER_POP)).union(glow_reach(0.0, oy + FLASH_GLOW.0, FLASH_GLOW.1, FLASH_GLOW.2));
    e = e.union(ray_reach(0.0, oy, [-PI / 2.0; 2], BEAM.0, glow_radius(BEAM.1, BEAM.2 * INNER_POP)));
    if rays > 0.0 {
        let half = (rays - 1.0) / 2.0 * RAY_STEP + RAY_WOBBLE;
        e = e.union(ray_reach(0.0, oy, [-PI / 2.0 - half, -PI / 2.0 + half], ray_len, glow_radius(RAY_GLOW.0, RAY_GLOW.1)));
    }
    e = e.union(glow_reach(0.0, -EH * EGG_GLOW_AT, EGG_GLOW.0 + EGG_GLOW.1 * 3.0, EGG_GLOW.2 * (1.0 + INNER_RISE)));
    e = e.union(glow_reach(GLINT.0, -ZY + GLINT.1, 4.0 + 2.0 * GLINT.2, GLINT.3));
    for l in LIGHT_POP {
        e = e.union(glow_reach(0.0, -ZY + l.2, l.0, l.1));
    }
    for i in 0..3 {
        let fi = i as f64;
        for x in [-3.0, 2.0] {
            e = e.union(glow_reach(x, LIGHT_ROCK.4 + fi, LIGHT_ROCK.0 + fi * LIGHT_ROCK.1, LIGHT_ROCK.2 + fi * LIGHT_ROCK.3));
        }
    }
    // the pieces: the farthest a cell of a piece lies from its centre is two thirds of the egg half's diagonal, and one more
    let half = |h: f64| (2.0 / 3.0 * js::hypot(EW, h) + 1.0).ceil() + 1.0;
    let pop = piece_span([-EW / 2.0, EW / 2.0], [-EH, -(ZY - 1.0)], POP_PUSH, POP_JIT, [-POP_VY[1] * launch, -POP_VY[0] * launch], POP_LIFE[1]);
    let crumble = piece_span([-EW / 2.0, EW / 2.0], [-(ZY + 1.0), 0.0], CRUMBLE_PUSH, 0.0, [-CRUMBLE_VY[1], -CRUMBLE_VY[0]], CRUMBLE_LIFE[1]);
    e = e.union(sweep(Extent::ZERO.grow(half(EH - ZY + 1.0)), pop.0, pop.1));
    e = e.union(sweep(Extent::ZERO.grow(half(ZY + 1.0)), crumble.0, crumble.1));
    e = e.union(sweep(glow_reach(0.0, 0.0, PIECE_GLOW.0, PIECE_GLOW.1), pop.0, pop.1));
    if o.num("shards") > 0.0 {
        let f = Fly::at(0.0, 0.0, SHARD_LIFE[1]).x(-SHARD_X, SHARD_X).y(-ZY - SHARD_UP, -ZY).polar([-PI / 2.0 - SHARD_A, -PI / 2.0 + SHARD_A], SHARD_V);
        e = e.union(shard(&f, SHARD_POP.0, SHARD_POP.1, SHARD_POP.2, SHARD_POP.3));
    }
    let f = Fly::over([-ROCK_SHARD_X, ROCK_SHARD_X], [-ROCK_SHARD_Y[1], -ROCK_SHARD_Y[0]], [-ROCK_SHARD_VX, ROCK_SHARD_VX], [-ROCK_SHARD_VY[1], -ROCK_SHARD_VY[0]], ROCK_SHARD_LIFE[1]);
    e = e.union(shard(&f, SHARD_ROCK.0, SHARD_ROCK.1, SHARD_ROCK.2, SHARD_ROCK.3));
    if o.num("stars") > 0.0 {
        let f = Fly::at(0.0, -ZY - 2.0, STAR_LIFE[1]).x(-STAR_X, STAR_X).polar([-PI / 2.0 - STAR_A, -PI / 2.0 + STAR_A], STAR_V);
        e = e.union(twinkle(&f, STAR_SIZE[1]));
    }
    if o.num("sparks") > 0.0 {
        let f = Fly::at(0.0, -ZY - 1.0, SPARK_LIFE[1]).x(-STAR_X, STAR_X).polar([-PI / 2.0 - SPARK_A, -PI / 2.0 + SPARK_A], SPARK_V);
        e = e.union(spark(&f, 0.0));
    }
    let f = Fly::over([-ROCK_STAR_X, ROCK_STAR_X], [-ROCK_STAR_Y[1], -ROCK_STAR_Y[0]], [-ROCK_STAR_VX, ROCK_STAR_VX], [-ROCK_STAR_VY[1], -ROCK_STAR_VY[0]], ROCK_STAR_LIFE[1]);
    e = e.union(twinkle(&f, ROCK_STAR_SIZE[1]));
    let d = POP_DUST;
    e = e.union(dust(&Fly::over([-d.0[1], d.0[1]], [-1.0, -1.0], [-d.1[1], d.1[1]], [-d.2[1], -d.2[0]], d.3[1]), d.4[1]));
    let d = ROCK_DUST;
    e = e.union(dust(&Fly::over([-d.0[1], d.0[1]], [-0.5, -0.5], [-d.1[1], d.1[1]], [-d.2[1], -d.2[0]], d.3[1]), d.4[1]));
    let d = CRUMBLE_DUST;
    e = e.union(dust(&Fly::over([-CRUMBLE_DUST_X, CRUMBLE_DUST_X], [-1.0, -1.0], [-d.0[1], d.0[1]], [-d.1[1], -d.1[0]], d.2[1]), d.3[1]));
    e.union(mote(&Fly::over([-MOTE_X, MOTE_X], [-ZY - 1.0, -ZY - 1.0], [-MOTE_VX, MOTE_VX], [-MOTE_VY[1], -MOTE_VY[0]], MOTE_LIFE[1]), 0.7))
}

impl Sim for Hatch {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        for (i, &[t0, _]) in WOBBLES.iter().enumerate() {
            if !self.done[i] && t >= t0 + 0.05 {
                self.done[i] = true;
                let (c, g, r) = (&self.c, &self.g, &self.r);
                let fi = i as f64;
                self.lights.add(if i == 1 { -3.0 } else { 2.0 }, LIGHT_ROCK.4 + fi, LIGHT_ROCK.0 + fi * LIGHT_ROCK.1, g[1], LIGHT_ROCK.2 + fi * LIGHT_ROCK.3, 0.18);
                for _ in 0..2 + i * 2 {
                    self.ps.spawn(P::STAR, r.range(-ROCK_STAR_X, ROCK_STAR_X), -r.range(ROCK_STAR_Y[0], ROCK_STAR_Y[1]), r.range(-ROCK_STAR_VX, ROCK_STAR_VX), -r.range(ROCK_STAR_VY[0], ROCK_STAR_VY[1]), r.range(ROCK_STAR_LIFE[0], ROCK_STAR_LIFE[1]), r.pick(&[WHITE, g[2]]), r.range(ROCK_STAR_SIZE[0], ROCK_STAR_SIZE[1]), 0.0, 0);
                }
                for _ in 0..i + 1 {
                    self.bits.add(Bit {
                        kind: B::SHARD,
                        x: r.range(-ROCK_SHARD_X, ROCK_SHARD_X),
                        y: -r.range(ROCK_SHARD_Y[0], ROCK_SHARD_Y[1]),
                        vx: r.range(-ROCK_SHARD_VX, ROCK_SHARD_VX),
                        vy: -r.range(ROCK_SHARD_VY[0], ROCK_SHARD_VY[1]),
                        g: SHARD_ROCK.0,
                        drag: SHARD_ROCK.1,
                        bounce: SHARD_ROCK.2,
                        life: r.range(ROCK_SHARD_LIFE[0], ROCK_SHARD_LIFE[1]),
                        a: r.range(0.0, TAU),
                        va: r.range(-20.0, 20.0),
                        s: r.range(1.0, SHARD_ROCK.3),
                        c: c[4],
                        ..Bit::default()
                    });
                }
                self.ps.spawn(P::DUST, r.sign() * r.range(ROCK_DUST.0[0], ROCK_DUST.0[1]), -0.5, r.sign() * r.range(ROCK_DUST.1[0], ROCK_DUST.1[1]), -r.range(ROCK_DUST.2[0], ROCK_DUST.2[1]), r.range(ROCK_DUST.3[0], ROCK_DUST.3[1]), c[5], r.range(ROCK_DUST.4[0], ROCK_DUST.4[1]), 0.0, 0);
            }
        }
        if !self.popped && t >= POP {
            self.pop();
        }
        if self.popped && t < POP + 0.6 && self.r.chance(0.35) {
            let (g, r) = (&self.g, &self.r);
            self.ps.spawn(P::MOTE, r.range(-MOTE_X, MOTE_X), -ZY - 1.0, r.range(-MOTE_VX, MOTE_VX), -r.range(MOTE_VY[0], MOTE_VY[1]), js::min(r.range(MOTE_LIFE[0], MOTE_LIFE[1]), DUR - 0.1 - t), r.pick(&[g[2], g[1], WHITE]), 0.7, 0.0, 0);
        }
        if self.popped && !self.crumbled && t >= CRUMBLE {
            self.crumbled = true;
            self.break_up(self.k.crumble, false);
            let (c, r) = (&self.c, &self.r);
            for _ in 0..3 {
                self.ps.spawn(P::DUST, r.range(-CRUMBLE_DUST_X, CRUMBLE_DUST_X), -1.0, r.sign() * r.range(CRUMBLE_DUST.0[0], CRUMBLE_DUST.0[1]), -r.range(CRUMBLE_DUST.1[0], CRUMBLE_DUST.1[1]), r.range(CRUMBLE_DUST.2[0], CRUMBLE_DUST.2[1]), c[5], r.range(CRUMBLE_DUST.3[0], CRUMBLE_DUST.3[1]), 0.0, 0);
            }
        }
        if self.popped {
            self.cup_v += (-self.cup_a * 90.0 - self.cup_v * 4.0) * dt;
            self.cup_a += self.cup_v * dt;
        }
        let mut i = self.pieces.len();
        while i > 0 {
            i -= 1;
            let q = &mut self.pieces[i];
            q.life -= dt;
            if q.life <= 0.0 {
                self.pieces.remove(i);
                continue;
            }
            if q.rest {
                continue;
            }
            q.vy += PIECE_G * dt;
            q.vx -= q.vx * PIECE_DRAG * dt;
            q.x += q.vx * dt;
            q.y += q.vy * dt;
            q.a += q.va * dt;
            let g = -q.r * PIECE_FLOOR;
            if q.y > g && q.vy > 0.0 {
                q.y = g;
                if q.vy > PIECE_REST_V {
                    q.vy *= -PIECE_BOUNCE;
                    q.vx *= PIECE_KEEP;
                    q.va *= 0.5;
                } else {
                    q.rest = true;
                    q.vx = 0.0;
                    q.vy = 0.0;
                }
            }
        }
        self.bits.update(dt);
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let t = self.t;
        let (c, g) = (&self.c, &self.g);
        if !self.crumbled {
            let sx = if self.popped { 0.0 } else { -angle(t, self.k.rock) * 8.0 };
            let k = if self.popped { 1.0 - smooth(POP, CRUMBLE, t) * 0.4 } else { 1.0 };
            for y in -1..=1 {
                for x in -10..=10 {
                    let (x, y) = (x as f64, y as f64);
                    let d = js::pow((x + 0.5 - sx) / 9.5, 2.0) + js::pow((y + 0.5) / 1.8, 2.0);
                    if d < 1.0 {
                        p.blend(x, y, c[0], 0.5 * k * (1.0 - d));
                    }
                }
            }
        }
        let gi = inner(t);
        if gi > 0.05 {
            p.glow(0.0, -3.0, BACK_GLOW.0, g[0], BACK_GLOW.1 * js::min(BACK_GLOW_MAX, gi));
        }
        self.ps.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let t = self.t;
        let (c, gg, spk) = (&self.c, &self.g, self.spk);
        let st = stage(t);
        let popped = self.popped;
        let a = if popped { self.cup_a * 0.03 } else { angle(t, self.k.rock) };
        let ca = js::cos(a);
        let sa = js::sin(a);
        let g = inner(t);
        if !self.crumbled {
            let this = &*self;
            let inside_cell = |ux: f64, uy: f64| this.at.get(&key(ux, uy)).is_some_and(|_| !(popped && uy >= this.zig_at(ux)));
            p.shade(-SHADE[0], -EH - SHADE[1], SHADE[0], SHADE[2], |x, y, out| {
                let ux = (x * ca + y * sa).floor();
                let uy = (-(-x * sa + y * ca)).floor();
                let e = this.at.get(&key(ux, uy)).map(|&i| &this.egg[i]);
                let inside = e.is_some() && !(popped && uy >= this.zig_at(ux));
                if !inside {
                    let n = [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]].iter().any(|&[dx, dy]| inside_cell(ux + dx, uy + dy));
                    if n && !(popped && uy >= this.zig_at(ux) && uy <= this.zig_at(ux) + 1.0) {
                        out.c = c[0];
                    }
                    return 0;
                }
                let e = e.unwrap();
                let k0 = key(ux, uy);
                let cs = this.crack.get(&k0).copied();
                if popped {
                    let rimz = uy >= this.zig_at(ux) - 1.0;
                    out.c = if rimz {
                        if g > 0.9 {
                            WHITE
                        } else if g > 0.4 {
                            gg[2]
                        } else if g > 0.12 {
                            gg[1]
                        } else {
                            c[4]
                        }
                    } else {
                        e.c
                    };
                    if rimz {
                        out.k = 0.25 * g;
                        out.l = gg[1];
                    }
                    return 0;
                }
                if let Some(cs) = cs {
                    if (cs as f64) < st {
                        let fresh = t - WOBBLES[cs as usize][0] < 0.17;
                        out.c = if fresh {
                            WHITE
                        } else if rand!(ux, uy, js::i32(t * 20.0)) < 0.25 + 0.1 * st {
                            gg[1]
                        } else {
                            gg[0]
                        };
                        out.k = 0.14 + 0.06 * st;
                        out.l = gg[1];
                        return 0;
                    }
                }
                let below = this.crack.get(&key(ux, uy + 1.0)).is_some_and(|&v| (v as f64) < st);
                let right = this.crack.get(&key(ux + 1.0, uy)).is_some_and(|&v| (v as f64) < st);
                if below || right {
                    out.c = if e.lit > 0.3 { c[2] } else { c[1] };
                    return 0;
                }
                let ei = this.at[&k0];
                let dn = if st > 0.0 { this.near[st as usize - 1][ei] } else { 9.0 };
                let k = js::min(1.0, g * 1.5);
                let base = if st > 0.0 && e.c != spk { mix(e.c, gg[0], 0.05 * st * k) } else { e.c };
                out.c = if dn < 1.6 {
                    mix(base, gg[1], (if st >= 2.0 { 0.32 } else { 0.2 }) * k)
                } else if dn < 2.7 && st >= 2.0 {
                    mix(base, gg[1], 0.14 * k)
                } else {
                    base
                };
                0
            });
        }
        let q = t - POP;
        if popped && q < 1.2 && !self.crumbled && g > 0.22 {
            let oy = -ZY + 0.5;
            let rx = 7.0;
            for y in -2..=2 {
                for x in -7..=7 {
                    let (x, y) = (x as f64, y as f64);
                    let d = js::hypot((x + 0.5) / rx, (y + 0.5) / 2.2);
                    if d > 1.0 {
                        continue;
                    }
                    if g < 0.6 && d > 0.75 {
                        continue;
                    }
                    p.px(
                        x,
                        oy + y,
                        if g > 1.0 {
                            if d < 0.7 { WHITE } else { gg[2] }
                        } else if g > 0.6 {
                            if d < 0.5 { gg[2] } else { gg[1] }
                        } else if d < 0.45 {
                            gg[1]
                        } else {
                            gg[0]
                        },
                    );
                }
            }
            p.glow(0.0, oy, OPEN_GLOW.0, gg[1], OPEN_GLOW.1 * g);
            if q < 0.65 {
                let rk = q / 0.65;
                let l = self.k.ray_len * ease::out_cubic(clamp01(q / 0.1)) * (1.0 - rk * 0.6);
                for i in 0..self.k.rays {
                    let fi = i as f64;
                    let an = -PI / 2.0 + (fi - (self.k.rays as f64 - 1.0) / 2.0) * RAY_STEP + RAY_WOBBLE * js::sin(t * 6.0 + fi);
                    let len = l * (if i % 2 != 0 { 0.65 } else { 1.0 });
                    let w = if i % 2 != 0 { 1 } else { 2 };
                    let x1 = js::cos(an) * len;
                    let y1 = oy + js::sin(an) * len;
                    for j in 0..w {
                        let fj = j as f64;
                        p.line(fj * 0.8 - 0.4, oy - 1.0, x1 + fj * 0.8 - 0.4, y1, |u: f64| if u < 0.3 { WHITE } else if u < 0.65 { gg[2] } else { gg[1] }, |u: f64| (1.0 - u * u) * (1.1 - rk));
                    }
                    p.glow_line(0.0, oy, x1, y1, RAY_GLOW.0, gg[1], RAY_GLOW.1 * (1.0 - rk));
                }
            }
            if q < 0.1 {
                p.glow(0.0, oy + FLASH_GLOW.0, FLASH_GLOW.1, WHITE, FLASH_GLOW.2 * (1.0 - q / 0.1));
            }
            p.glow_line(0.0, oy, 0.0, oy - BEAM.0, BEAM.1, gg[1], BEAM.2 * g);
        }
        if !popped && g > 0.0 {
            p.glow(0.0, -EH * EGG_GLOW_AT, EGG_GLOW.0 + EGG_GLOW.1 * st, gg[1], EGG_GLOW.2 * g);
        }
        for s in &self.pieces {
            let c2 = js::cos(s.a);
            let s2 = js::sin(s.a);
            let f = js::min(1.0, s.life / 0.4);
            let r = s.r.ceil();
            let hot = t - s.born < 0.35;
            let mut py = -r;
            while py <= r {
                let mut px = -r;
                while px <= r {
                    let ux = js::round(px * c2 + py * s2);
                    let uy = js::round(-px * s2 + py * c2);
                    if let Some(&(mc, edge)) = s.map.get(&key(ux, uy)) {
                        if rand!(ux, uy, s.id) < f {
                            p.px(s.x.floor() + px, s.y.floor() + py, if edge { if hot { gg[2] } else { c[4] } } else { mc });
                        }
                    }
                    px += 1.0;
                }
                py += 1.0;
            }
            if hot {
                p.glow(s.x, s.y, PIECE_GLOW.0, gg[1], PIECE_GLOW.1);
            }
        }
        self.bits.draw(p);
        if popped && q < 0.9 {
            sparkle(p, GLINT.0, -ZY + GLINT.1, js::round(GLINT.2 * (1.0 - q / 0.9)), WHITE, gg[1], GLINT.3);
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
