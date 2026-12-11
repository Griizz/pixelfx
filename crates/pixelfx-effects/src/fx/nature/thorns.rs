// The wave (spikes punching up one after another, each bigger, with overshoot, a white frame, a burst of debris
// and glints, a line running along the floor ahead of them) is adapted from Sprite Fusion's open-source ice
// spikes (https://www.spritefusion.com/pixel-art-vfx/ice), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{draw_leaf, draw_rock, leaf_reach, rock_r, stone_shape};
use pixelfx::core::bounds::{box_reach, dust, glow_reach, grit, mote, rect, smoke, twinkle, Fly};
use pixelfx::core::fx::{Geometry, Step};
use pixelfx::core::js;
use pixelfx::core::*;

const DUR: f64 = 2.4;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Thorns",
        desc: "A seam races along the floor and hooked thorns punch up out of it one after another, each bigger than the last, in bursts of dirt and green light; they hold, then sink.",
        tags: &["nature", "thorns", "plant", "spikes", "ground", "attack", "one-shot"],
        geometry,
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#160c0e", "#2e1418", "#4e2224", "#743a30", "#9a5a3e", "#c08458", "#e2b484", "#fbe8c8"],
            "glow": ["#123818", "#2f7a2a", "#6cb83a", "#c8f070"],
            "soil": ["#120c0c", "#251917", "#3b2a24", "#553d31", "#715440", "#8f6e52", "#b8966e", "#e6d0a8"],
            "count": 6,
            "span": 104,
            "height": 1,
            "width": 1,
            "pace": 0.075,
            "debris": 1,
            "dust": 1,
            "motes": 4,
            "seed": 8
        }"##,
        steps: &[("height", Step::Num(0.05)), ("width", Step::Num(0.05)), ("pace", Step::Num(0.005)), ("debris", Step::Num(0.1)), ("dust", Step::Num(0.1))],
        controls: &[
            Control { key: "count", label: "Thorns", group: "Thorns", help: "How many thorns punch up along the seam.", kind: ControlKind::Count { min: 2, max: 10 } },
            Control { key: "span", label: "Length of the line", group: "Thorns", help: "How far the line of thorns runs along the floor.", kind: ControlKind::Num { min: 50.0, max: 150.0, step: 1.0 } },
            Control { key: "height", label: "Height", group: "Thorns", help: "How tall the thorns grow.", kind: ControlKind::Num { min: 0.5, max: 1.4, step: 0.05 } },
            Control { key: "width", label: "Thickness", group: "Thorns", help: "How thick the thorns are at the base.", kind: ControlKind::Num { min: 0.5, max: 1.4, step: 0.05 } },
            Control { key: "pace", label: "Stagger", group: "Timing", help: "Seconds between one thorn and the next.", kind: ControlKind::Num { min: 0.03, max: 0.12, step: 0.005 } },
            Control { key: "debris", label: "Dirt and chips", group: "Debris", help: "How much dirt and rock each thorn throws up.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "dust", label: "Dust", group: "Debris", help: "How much dust each thorn raises.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "motes", label: "Green motes", group: "Light", help: "Motes of green light rising from each thorn.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "palette", label: "Thorn colours", group: "Colour", help: "Ramp of the thorns, dark to bright.", kind: ControlKind::Palette },
            Control { key: "glow", label: "Glow colours", group: "Colour", help: "Ramp of the green light.", kind: ControlKind::Palette },
            Control { key: "soil", label: "Soil colours", group: "Colour", help: "Ramp of the thrown-up dirt.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const RISE: f64 = 0.11;
const SINK: f64 = 0.36;
// the thorns: their height (at the first, and how much more at the last, give or take), where the first stands, how
// far each strays, their thickness, lean and hook, the overshoot as they punch up, when each sinks, what k is divided by
const H: [f64; 2] = [12.0, 36.0];
const H_JIT: f64 = 1.5;
const X0: f64 = 10.0;
const X_JIT: f64 = 3.0;
const W: [f64; 2] = [6.0, 9.0];
const LEAN: [f64; 2] = [-1.0, 1.5];
const LEAN_K: f64 = 2.0;
const HOOK: [f64; 2] = [0.14, 0.22];
const OVERSHOOT: f64 = 2.4;
const SINK_AT: f64 = 1.45;
const SINK_STEP: f64 = 0.06;
const SIZE: f64 = 48.0;
// the seam along the floor: where it starts, how far past the last thorn it runs, its glow
const SEAM_FROM: f64 = -2.0;
const SEAM_PAST: f64 = 8.0;
const SEAM_GLOW: [f64; 2] = [6.0, 0.3];
// the flash round each thorn as it rises (height share, radius per px of height, radius, strength), the lights, the collar
const FLASH: [f64; 4] = [0.5, 0.6, 6.0, 0.35];
const LIGHT_A: [f64; 4] = [0.5, 18.0, 18.0, 0.45];
const LIGHT_B: [f64; 4] = [0.4, 26.0, 26.0, 0.45];
const COLLAR: [[f64; 3]; 3] = [[-1.0, -2.5, 1.0], [1.0, -0.55, 0.9], [-1.0, -1.9, 0.7]];
const COLLAR_LEN: [f64; 2] = [5.0, 0.45];
const COLLAR_WID: [f64; 2] = [1.4, 0.1];
const COLLAR_GLOW: [f64; 3] = [-2.0, 6.0, 0.18];
// chips: spread, speed, how far they start from the thorn, size, life; how they fall (gravity, the speed past which
// they bounce, what they keep going up and sideways), and the speed scale when a thorn rises and when it sinks
const CHIP_A: f64 = 1.1;
const CHIP_V: [f64; 2] = [60.0, 210.0];
const CHIP_X: f64 = 3.0;
const CHIP_S: [f64; 2] = [1.3, 2.6];
const CHIP_LIFE: [f64; 2] = [0.7, 1.1];
const CHIP_G: f64 = 950.0;
const CHIP_BOUNCE: [f64; 3] = [120.0, 0.3, 0.6];
const CHIP_RISE: [f64; 2] = [0.6, 0.6];
const CHIP_SINK: f64 = 0.35;
// the grit it throws up (spread, speed, speed scale, life), the dust (start height, sideways speed, rise, life,
// size, size scale), the glints (hook share, height share), the motes, the dust as it sinks, the glints while it stands
const GRIT_A: f64 = 1.0;
const GRIT_V: [f64; 2] = [60.0, 230.0];
const GRIT_K: [f64; 2] = [0.6, 0.6];
const GRIT_LIFE: [f64; 2] = [0.6, 1.1];
const DUST_X: f64 = 4.0;
const DUST_Y: [f64; 2] = [1.0, 4.0];
const DUST_VX: [f64; 2] = [20.0, 80.0];
const DUST_VY: [f64; 2] = [5.0, 25.0];
const DUST_LIFE: [f64; 2] = [0.7, 1.2];
const DUST_SIZE: [f64; 2] = [3.0, 5.5];
const DUST_K: [f64; 2] = [0.6, 0.5];
const STAR_HOOK: f64 = 0.8;
const STAR_X: f64 = 3.0;
const STAR_Y: [f64; 2] = [0.5, 1.0];
const STAR_VX: f64 = 10.0;
const STAR_VY: [f64; 2] = [5.0, 20.0];
const STAR_LIFE: [f64; 2] = [0.3, 0.6];
const STAR_SIZE: [f64; 2] = [0.8, 2.0];
const MOTE_X: f64 = 3.0;
const MOTE_Y: [f64; 2] = [2.0, 0.6];
const MOTE_VX: f64 = 20.0;
const MOTE_VY: [f64; 2] = [30.0, 70.0];
const MOTE_LIFE: [f64; 2] = [0.4, 0.8];
const LAND_Y: f64 = 3.0;
const LAND_VX: [f64; 2] = [15.0, 50.0];
const LAND_VY: [f64; 2] = [2.0, 10.0];
const LAND_LIFE: [f64; 2] = [0.4, 0.7];
const LAND_SIZE: [f64; 2] = [2.0, 4.0];
const GLINT_X: [f64; 2] = [0.5, -0.15];
const GLINT_Y: [f64; 2] = [0.3, 0.8];
const GLINT_VY: f64 = -3.0;
const GLINT_LIFE: [f64; 2] = [0.25, 0.45];
const GLINT_SIZE: [f64; 2] = [0.8, 1.8];

// how far a chip thrown with speed scale `sp` gets to the right, falling and bouncing, from the corners of its throw
fn chip_reach(sp: f64, size: f64) -> Extent {
    let dt = 1.0 / 240.0;
    let mut e = Extent::ZERO;
    for j in 0..=16 {
        let a = -PI / 2.0 + CHIP_A * (j as f64 / 8.0 - 1.0);
        for v in CHIP_V {
            let v = v * sp;
            let mut c = Chip { x: 0.0, y: -1.0, vx: js::cos(a) * v, vy: js::sin(a) * v, a: 0.0, va: 0.0, s: size, pts: Vec::new(), life: CHIP_LIFE[1] };
            e = e.union(Extent::point(c.x, c.y));
            for _ in 0..(CHIP_LIFE[1] / dt) as usize {
                c.fall(dt);
                e = e.union(Extent::point(c.x, c.y));
            }
        }
    }
    let both = e.union(Extent::new(e.r, e.t, e.l, e.b));
    both.plus(rect([-CHIP_X, CHIP_X], [0.0; 2])).grow(rock_r(size))
}

// everything one thorn does, measured from where it stands, at the worst of its jitter
fn thorn_reach(k: f64, o: &Opts) -> Extent {
    let (hs, ws) = (o.num("height"), o.num("width"));
    let (debris, dust_n) = (o.num("debris"), o.num("dust"));
    let h = (H[0] + H[1] * k + H_JIT) * hs;
    let w = (W[0] + W[1] * k) * ws;
    let (lean_lo, lean_hi, hook) = (LEAN[0], LEAN[1] + LEAN_K * k, h * HOOK[1]);
    let kk = h / SIZE;
    let up = (0..=100).map(|i| ease::out_back_s(i as f64 / 100.0, OVERSHOOT)).fold(1.0, f64::max);
    // the body, its barb, its outline
    let half = w / 2.0 + 0.25;
    let mut e = rect([lean_lo - half - w * 0.45, lean_hi + hook + half], [-h * up, 0.0]).grow(1.5);
    // the flash round it, the lights, the collar of leaves and its glow
    e = e.union(glow_reach(0.0, -h * FLASH[0] * up, h * FLASH[1] + FLASH[2], FLASH[3]));
    e = e.union(glow_reach(0.0, 0.0, h * FLASH[1] + FLASH[2], FLASH[3]));
    e = e.union(glow_reach(0.0, -h * LIGHT_A[0], LIGHT_A[1] + LIGHT_A[2] * kk, LIGHT_A[3]));
    e = e.union(glow_reach(0.0, -h * LIGHT_B[0], LIGHT_B[1] + LIGHT_B[2] * kk, LIGHT_B[3]));
    let len = (COLLAR_LEN[0] + w * COLLAR_LEN[1]) * COLLAR.iter().map(|c| c[2]).fold(0.0, f64::max);
    let lw = w * 0.5;
    e = e.union(rect([-lw - len / 2.0, lw + len / 2.0], [-1.0 - len / 2.0, -1.0 + len / 2.0]).grow(leaf_reach(len)));
    e = e.union(glow_reach(0.0, COLLAR_GLOW[0], w + COLLAR_GLOW[1], COLLAR_GLOW[2]));
    // chips as it rises and as it sinks
    if debris > 0.0 {
        for sp in [CHIP_RISE[0] + CHIP_RISE[1] * kk, CHIP_SINK] {
            e = e.union(chip_reach(sp, CHIP_S[1] * sp.sqrt()));
        }
        let sp = GRIT_K[0] + GRIT_K[1] * kk;
        let f = Fly::over([-w / 3.0, w / 3.0], [-1.0; 2], [0.0; 2], [0.0; 2], GRIT_LIFE[1]).polar([-PI / 2.0 - GRIT_A, -PI / 2.0 + GRIT_A], [GRIT_V[0] * sp, GRIT_V[1] * sp]);
        e = e.union(grit(&f, 0.0, 2.0));
    }
    if dust_n > 0.0 {
        let f = Fly::over([-DUST_X, DUST_X], [-DUST_Y[1], -DUST_Y[0]], [-DUST_VX[1], DUST_VX[1]], [-DUST_VY[1], -DUST_VY[0]], DUST_LIFE[1]);
        e = e.union(smoke(&f, DUST_SIZE[1] * (DUST_K[0] + DUST_K[1] * kk), false));
        let f = Fly::over([-w / 2.0, w / 2.0], [-LAND_Y, 0.0], [-LAND_VX[1], LAND_VX[1]], [-LAND_VY[1], -LAND_VY[0]], LAND_LIFE[1]);
        e = e.union(dust(&f, LAND_SIZE[1]));
    }
    let f = Fly::over([hook * STAR_HOOK - STAR_X, hook * STAR_HOOK + STAR_X], [-h * STAR_Y[1], -h * STAR_Y[0]], [-STAR_VX, STAR_VX], [-STAR_VY[1], -STAR_VY[0]], STAR_LIFE[1]);
    e = e.union(twinkle(&f, STAR_SIZE[1]));
    if o.num("motes") > 0.0 {
        let f = Fly::over([-MOTE_X, MOTE_X], [-h * MOTE_Y[1], -MOTE_Y[0]], [-MOTE_VX, MOTE_VX], [-MOTE_VY[1], -MOTE_VY[0]], MOTE_LIFE[1]);
        e = e.union(mote(&f, 0.7));
    }
    let gx = [lean_lo * GLINT_X[0] - w * GLINT_X[1].abs(), lean_hi * GLINT_X[0] + w * GLINT_X[1].abs()];
    let f = Fly::over(gx, [-h * GLINT_Y[1], -h * GLINT_Y[0]], [0.0; 2], [GLINT_VY; 2], GLINT_LIFE[1]);
    e.union(twinkle(&f, GLINT_SIZE[1]))
}

// the seam along the floor and every thorn along it, the last one the biggest
fn geometry(o: &Opts) -> Geometry {
    let n = js::max(2.0, o.num("count"));
    let span = o.num("span");
    let last = X0 + span + X_JIT;
    let mut e = box_reach(SEAM_FROM, -1.0, last + SEAM_PAST, 1.0);
    e = e.union(glow_reach(SEAM_FROM, 0.0, SEAM_GLOW[0], SEAM_GLOW[1])).union(glow_reach(last + SEAM_PAST, 0.0, SEAM_GLOW[0], SEAM_GLOW[1]));
    for i in 0..n as usize {
        let x = X0 + i as f64 * (span / (n - 1.0));
        e = e.union(thorn_reach(i as f64 / (n - 1.0), o).plus(rect([x - X_JIT, x + X_JIT], [0.0; 2])));
    }
    e.slack().geometry()
}

struct Thorn {
    x: f64,
    h: f64,
    w: f64,
    lean: f64,
    hook: f64,
    at: f64,
    sink: f64,
    seed: f64,
    up: bool,
    down: bool,
}

// a hooked thorn. JS opts: { white, base = 0, a = 1 }
fn thorn(p: &mut Painter, s: &Thorn, h: f64, c: &[u32], white: bool, base: f64) {
    if h < 1.5 {
        return;
    }
    let (x, w, hook, lean) = (s.x, s.w, s.hook, s.lean);
    let a = 1.0;
    let cx = |u: f64| x + lean * u + hook * js::pow(u, 2.4);
    let hw = |u: f64| (w / 2.0) * js::pow(1.0 - u, 0.9) + 0.25;
    let inside = |px: f64, py: f64| -> bool {
        let u = (base - (py + 0.5)) / h;
        if u < 0.0 || u > 1.0 || py + 0.5 > 0.0 {
            return false;
        }
        let cc = cx(u);
        let fx = px + 0.5;
        (fx - cc).abs() <= hw(u)
    };
    let x0 = (x - w - 6.0).floor();
    let x1 = (x + w / 2.0 + lean.abs() + hook.abs() + 2.0).ceil();
    let mut py = (base - h).floor() - 1.0;
    while py <= js::min(0.0, base.ceil()) {
        let mut px = x0;
        while px <= x1 {
            if !inside(px, py) {
                if py <= 0.0 && (inside(px - 1.0, py) || inside(px + 1.0, py) || inside(px, py + 1.0) || inside(px, py - 1.0)) {
                    p.dot(px, py, c[0], a);
                }
                px += 1.0;
                continue;
            }
            if white {
                p.px(px, py, WHITE);
                px += 1.0;
                continue;
            }
            let u = (base - (py + 0.5)) / h;
            let cc = cx(u);
            let r = hw(u);
            let q = (px + 0.5 - (cc - r)) / (2.0 * r);
            let mut i: usize = if q < 0.0 {
                4
            } else if q < 0.16 {
                6
            } else if q < 0.36 {
                5
            } else if q < 0.46 {
                7
            } else if q < 0.7 {
                4
            } else if q < 0.86 {
                3
            } else {
                2
            };
            if u > 0.86 {
                i = if q < 0.6 { 7 } else { 5 };
            }
            if i < 7 && i > 2 && rand!(px, ((py + 0.5 - base) / 3.0).floor(), s.seed) < 0.12 {
                i -= 1;
            }
            p.px(px, py, c[i]);
            px += 1.0;
        }
        py += 1.0;
    }
    // a barb off its back, raking up and away
    if !white && h > 14.0 {
        let u0 = 0.34;
        let u1 = 0.46;
        let y0 = base - u0 * h;
        let y1 = base - u1 * h;
        let e0 = cx(u0) - hw(u0);
        let e1 = cx(u1) - hw(u1);
        let l = w * 0.45;
        if y0 <= 0.0 {
            p.tri(e0 + 0.5, y0, e1 + 0.5, y1, e1 - l, y1 - l * 0.7, c[3], 1.0);
            p.line(e1, y1, e1 - l, y1 - l * 0.7, c[6], 1.0);
            p.px(e1 - l, y1 - l * 0.7, c[7]);
            p.line(e0, y0 + 1.0, e1 - l + 1.0, y1 - l * 0.7 + 1.0, c[0], 1.0);
        }
    }
}

impl Chip {
    // gravity, then a bounce off the floor if it hits hard, or a stop if it lands soft
    fn fall(&mut self, dt: f64) {
        self.vy += CHIP_G * dt;
        self.x += self.vx * dt;
        self.y += self.vy * dt;
        self.a += self.va * dt;
        if self.y > 0.0 && self.vy > 0.0 {
            if self.vy > CHIP_BOUNCE[0] {
                self.y = 0.0;
                self.vy *= -CHIP_BOUNCE[1];
                self.vx *= CHIP_BOUNCE[2];
                self.va *= 0.5;
            } else {
                self.y = 0.0;
                self.va = 0.0;
                self.vx = 0.0;
                self.vy = 0.0;
            }
        }
    }
}

struct Chip {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    a: f64,
    va: f64,
    s: f64,
    pts: Vec<[f64; 2]>,
    life: f64,
}

struct Thorns {
    c: Vec<u32>,
    g: Vec<u32>,
    s: Vec<u32>,
    r: Rng,
    ps: Particles,
    lights: Lights,
    chips: Vec<Chip>,
    list: Vec<Thorn>,
    reach: f64,
    t: f64,
    debris: f64,
    dust: f64,
    motes: usize,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let g = fit(&o.ramp("glow"), 4);
    let s = fit(&o.ramp("soil"), 8);
    let r = Rng::new(o.num("seed"));
    let n = js::max(2.0, o.num("count"));
    let (span, hs, ws, pace) = (o.num("span"), o.num("height"), o.num("width"), o.num("pace"));
    let pk = pace / 0.075;
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![g[3], g[2], g[1], g[0]]), ..Default::default() });
    let list: Vec<Thorn> = (0..n as usize)
        .map(|i| {
            let i = i as f64;
            let k = i / (n - 1.0);
            let h = (H[0] + H[1] * k + r.range(-H_JIT, H_JIT)) * hs;
            let x = X0 + i * (span / (n - 1.0)) + r.range(-X_JIT, X_JIT);
            let w = (W[0] + W[1] * k) * ws;
            let lean = r.range(LEAN[0], LEAN[1]) + k * LEAN_K;
            let hook = h * r.range(HOOK[0], HOOK[1]);
            let seed = r.int(1.0, 999.0);
            Thorn { x, h, w, lean, hook, at: 0.12 + i * pace, sink: SINK_AT + i * SINK_STEP * pk, seed, up: false, down: false }
        })
        .collect();
    let reach = list[list.len() - 1].x + SEAM_PAST;
    Box::new(Thorns { c, g, s, r, ps, lights: Lights::new(), chips: Vec::new(), list, reach, t: 0.0, debris: o.num("debris"), dust: o.num("dust"), motes: o.num("motes") as usize })
}

impl Thorns {
    fn chip(&mut self, x: f64, sp: f64, nn: f64) {
        let r = &self.r;
        let t = self.t;
        let mut i = 0.0;
        while i < nn {
            let a = -PI / 2.0 + r.range(-CHIP_A, CHIP_A);
            let v = r.range(CHIP_V[0], CHIP_V[1]) * sp;
            let cx = x + r.range(-CHIP_X, CHIP_X);
            let ca = r.range(0.0, TAU);
            let va = r.range(-15.0, 15.0);
            let s = r.range(CHIP_S[0], CHIP_S[1]) * sp.sqrt();
            let pts = stone_shape(r, None);
            let life = js::min(r.range(CHIP_LIFE[0], CHIP_LIFE[1]), DUR - 0.05 - t);
            self.chips.push(Chip { x: cx, y: -1.0, vx: js::cos(a) * v, vy: js::sin(a) * v, a: ca, va, s, pts, life });
            i += 1.0;
        }
    }
    fn grown(&self, s: &Thorn) -> f64 {
        if self.t < s.at {
            0.0
        } else {
            ease::out_back_s(clamp01((self.t - s.at) / RISE), OVERSHOOT)
        }
    }
    fn sunk(&self, s: &Thorn) -> f64 {
        smooth(s.sink, s.sink + SINK, self.t)
    }
}

impl Sim for Thorns {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (c, g, s, r) = (self.c.clone(), self.g.clone(), self.s.clone(), self.r.clone());
        let f = js::min(1.0, dt * 120.0);
        for i in 0..self.list.len() {
            let th = &self.list[i];
            let (x, h, w, lean, hook, at, sink) = (th.x, th.h, th.w, th.lean, th.hook, th.at, th.sink);
            let k = h / SIZE;
            if !self.list[i].up && t >= at {
                self.list[i].up = true;
                self.lights.add(x, -h * LIGHT_A[0], LIGHT_A[1] + LIGHT_A[2] * k, WHITE, LIGHT_A[3], 0.08);
                self.lights.add(x, -h * LIGHT_B[0], LIGHT_B[1] + LIGHT_B[2] * k, g[2], LIGHT_B[3], 0.4);
                self.chip(x, CHIP_RISE[0] + CHIP_RISE[1] * k, (3.0 + js::round(5.0 * k)) * self.debris);
                let mut j = 0.0;
                while j < (10.0 + 18.0 * k) * self.debris {
                    let a = -PI / 2.0 + r.range(-GRIT_A, GRIT_A);
                    let v = r.range(GRIT_V[0], GRIT_V[1]) * (GRIT_K[0] + GRIT_K[1] * k);
                    let px = x + r.range(-w / 3.0, w / 3.0);
                    let life = r.range(GRIT_LIFE[0], GRIT_LIFE[1]);
                    let col = r.pick(&[s[5], s[4], s[3]]);
                    let size = if r.chance(0.3) { 2.0 } else { 1.0 };
                    self.ps.spawn(P::GRIT, px, -1.0, js::cos(a) * v, js::sin(a) * v, life, col, size, 0.0, 0);
                    j += 1.0;
                }
                let mut j = 0.0;
                while j < (3.0 + 5.0 * k) * self.dust {
                    let px = x + r.range(-DUST_X, DUST_X);
                    let py = -r.range(DUST_Y[0], DUST_Y[1]);
                    let vx = r.sign() * r.range(DUST_VX[0], DUST_VX[1]);
                    let vy = -r.range(DUST_VY[0], DUST_VY[1]);
                    let life = r.range(DUST_LIFE[0], DUST_LIFE[1]);
                    let size = r.range(DUST_SIZE[0], DUST_SIZE[1]) * (DUST_K[0] + DUST_K[1] * k);
                    self.ps.spawn(P::SMOKE, px, py, vx, vy, life, s[5], size, 0.0, 0);
                    j += 1.0;
                }
                let mut j = 0.0;
                while j < 2.0 + 3.0 * k {
                    let px = x + hook * STAR_HOOK + r.range(-STAR_X, STAR_X);
                    let py = -h * r.range(STAR_Y[0], STAR_Y[1]);
                    let vx = r.range(-STAR_VX, STAR_VX);
                    let vy = -r.range(STAR_VY[0], STAR_VY[1]);
                    let life = r.range(STAR_LIFE[0], STAR_LIFE[1]);
                    let size = r.range(STAR_SIZE[0], STAR_SIZE[1]);
                    let delay = r.range(0.0, 0.12);
                    self.ps.spawn(P::STAR, px, py, vx, vy, life, g[3], size, delay, 0);
                    j += 1.0;
                }
                for _ in 0..self.motes {
                    let px = x + r.range(-MOTE_X, MOTE_X);
                    let py = -r.range(MOTE_Y[0], h * MOTE_Y[1]);
                    let vx = r.range(-MOTE_VX, MOTE_VX);
                    let vy = -r.range(MOTE_VY[0], MOTE_VY[1]);
                    let life = r.range(MOTE_LIFE[0], MOTE_LIFE[1]);
                    self.ps.spawn(P::MOTE, px, py, vx, vy, life, g[3], 0.7, 0.0, 0);
                }
            }
            if !self.list[i].down && t >= sink {
                self.list[i].down = true;
                self.chip(x, CHIP_SINK, (2.0 + js::round(2.0 * k)) * self.debris);
                let mut j = 0.0;
                while j < (3.0 + 3.0 * k) * self.dust {
                    let px = x + r.range(-w / 2.0, w / 2.0);
                    let py = -r.range(0.0, LAND_Y);
                    let vx = r.sign() * r.range(LAND_VX[0], LAND_VX[1]);
                    let vy = -r.range(LAND_VY[0], LAND_VY[1]);
                    let life = js::min(r.range(LAND_LIFE[0], LAND_LIFE[1]), DUR - 0.05 - t);
                    let size = r.range(LAND_SIZE[0], LAND_SIZE[1]);
                    self.ps.spawn(P::DUST, px, py, vx, vy, life, s[5], size, 0.0, 0);
                    j += 1.0;
                }
            }
            // while they stand, glints run up their lit edges
            if self.list[i].up && !self.list[i].down && t > at + 0.2 && r.chance(0.05 * f) {
                let py = -h * r.range(GLINT_Y[0], GLINT_Y[1]);
                let life = r.range(GLINT_LIFE[0], GLINT_LIFE[1]);
                let size = r.range(GLINT_SIZE[0], GLINT_SIZE[1]);
                self.ps.spawn(P::STAR, x + lean * GLINT_X[0] - w * GLINT_X[1].abs(), py, 0.0, GLINT_VY, life, c[7], size, 0.0, 0);
            }
        }
        let mut i = self.chips.len();
        while i > 0 {
            i -= 1;
            let ch = &mut self.chips[i];
            ch.life -= dt;
            if ch.life <= 0.0 {
                self.chips.remove(i);
                continue;
            }
            ch.fall(dt);
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (g, s, t) = (&self.g, &self.s, self.t);
        // the seam racing ahead along the floor
        let run = ease::out_cubic(clamp01((t - 0.04) / 0.5)) * self.reach;
        let fade = 1.0 - smooth(1.9, 2.3, t);
        let mut x = -2.0;
        while x <= run {
            let hot = clamp01(1.0 - (run - x) / 18.0) * (1.0 - smooth(0.6, 1.2, t));
            let h = rand!(x, 31);
            p.dot(x, 0.0, if hot > 0.4 { g[3] } else if hot > 0.1 { g[2] } else { s[0] }, fade);
            if h < 0.5 {
                p.dot(x, 1.0, s[1], fade * 0.8);
            }
            if h < 0.15 {
                p.dot(x, -1.0, s[4], fade);
            }
            if hot > 0.3 && (js::i32(x) & 3) == 0 {
                p.glow(x, 0.0, 6.0, g[2], 0.3 * hot);
            }
            x += 1.0;
        }
        self.ps.draw(p, Some(Pass::Back));
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, g, s, t) = (&self.c, &self.g, &self.s, self.t);
        for th in &self.list {
            let gr = self.grown(th);
            let k = self.sunk(th);
            if gr <= 0.0 || k >= 1.0 {
                continue;
            }
            thorn(p, th, th.h * gr, c, t - th.at < 0.035, k * th.h * 1.05);
            if t - th.at < 0.3 {
                p.glow(th.x, -th.h * FLASH[0] * gr, th.h * FLASH[1] + FLASH[2], g[2], FLASH[3] * (1.0 - (t - th.at) / 0.3));
            }
            // a collar of leaves round its foot
            let lk = clamp01((t - th.at - 0.04) / 0.18) * (1.0 - k);
            let lw = th.w * 0.5;
            if lk > 0.05 {
                for [sd, a0, sz] in COLLAR {
                    let la = a0 + sd * 0.25 * (1.0 - lk) + js::sin(t * 4.0 + th.x) * 0.06;
                    let l = (COLLAR_LEN[0] + th.w * COLLAR_LEN[1]) * sz * lk;
                    draw_leaf(p, th.x + sd * lw + js::cos(la) * l * 0.5, -1.0 + js::sin(la) * l * 0.5, l, COLLAR_WID[0] + th.w * COLLAR_WID[1] * sz, la, 0.35, &[g[0], g[1], g[2], g[3]], 1.0);
                }
            }
            p.glow(th.x, COLLAR_GLOW[0], th.w + COLLAR_GLOW[1], g[2], COLLAR_GLOW[2] * lk);
        }
        for ch in &self.chips {
            draw_rock(p, ch.x, ch.y, ch.s, ch.a, &ch.pts, s, js::min(1.0, ch.life / 0.25), false);
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}

