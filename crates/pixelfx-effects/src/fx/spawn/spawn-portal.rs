// The streaks pulled in, the rings and lights at the burst and the collapse pop are adapted from Sprite
// Fusion's open-source black-hole (https://www.spritefusion.com/pixel-art-vfx/black-hole),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::back_peak;
use pixelfx::core::bounds::{bits, box_reach, dust, ellipse_reach, glow_radius, glow_reach, mote, reach, rect, smoke, spark, sweep, twinkle, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Spawn portal",
        desc: "A rift tears open on the floor and swirls, belches violet smoke and sparks, spits a fountain of wisps up out of itself, then twists shut with a pop.",
        tags: &["spawn", "portal", "summon", "rift", "arcane", "smoke", "ground", "one-shot"],
        canvas: reach!(extent),
        duration: 3.8,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#12081f", "#2a0f4d", "#481b8c", "#7330d0", "#a35cff", "#cf9bff", "#f1dcff", "#ffffff"],
            "width": 28,
            "belch": 6,
            "drift": 0.16,
            "burst_smoke": 18,
            "burst_sparks": 34,
            "wisps": 5,
            "rocks": 12,
            "stars": 14,
            "seed": 6
        }"##,
        controls: &[
            Control { key: "width", label: "Portal width", group: "Portal", help: "Half width of the rift, in pixels.", kind: ControlKind::Num { min: 12.0, max: 40.0, step: 1.0 } },
            Control { key: "belch", label: "Belch puffs", group: "Smoke", help: "Smoke puffs of the first belch (the second adds two).", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "drift", label: "Rising smoke", group: "Smoke", help: "Chance per frame of a wisp of smoke while open.", kind: ControlKind::Num { min: 0.0, max: 0.6, step: 0.02 } },
            Control { key: "burst_smoke", label: "Burst smoke", group: "Smoke", help: "Big smoke puffs at the burst.", kind: ControlKind::Count { min: 0, max: 36 } },
            Control { key: "wisps", label: "Wisps", group: "Wisps", help: "Wisps spat out of the portal.", kind: ControlKind::Count { min: 0, max: 9 } },
            Control { key: "burst_sparks", label: "Burst sparks", group: "Sparks", help: "Sparks thrown up at the burst.", kind: ControlKind::Count { min: 0, max: 70 } },
            Control { key: "stars", label: "Burst stars", group: "Sparks", help: "Stars flashing around the burst.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "rocks", label: "Rocks", group: "Debris", help: "Chunks of floor thrown up at the burst.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "palette", label: "Portal colours", group: "Colour", help: "Rift and glow ramp, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const OPEN: f64 = 0.3;
const BELCH: [f64; 2] = [0.52, 0.76];
const BURST: f64 = 1.0;
const SHUT: f64 = 1.9;
const POP: f64 = 2.22;
const SY: f64 = 0.34;
const STONE: [&str; 5] = ["#1a1424", "#2b2639", "#4a4263", "#6c6488", "#9a91b4"];

// what reaches: the rift (its radius at the most), the lip, glows and rings round it, the swirls and the streaks
// pulled in, the smoke belched and sparks thrown, the pillar of the burst with its flare, the fountain of wisps (and
// what they shed when they end), the rocks and the pop
const RADIUS_BACK: f64 = 2.2;
const RADIUS_WOBBLE: f64 = 0.035;
const RADIUS_SURGE: f64 = 0.1;
const RADIUS_SWELL: f64 = 0.1;
const RADIUS_SHUT: f64 = 1.1;
const LIP_WOBBLE: [f64; 2] = [0.05, 0.035];
const HOLE_GLOW: (f64, f64) = (0.45, 0.35);
const LIP_OUT: (f64, f64) = (1.2, 1.0);
const LIP_GLOW: (f64, f64, f64, f64) = (7.0, 0.3, 0.2, 1.4);
const RING_FLAT: f64 = 0.62;
const SWIRL_GLOW: (f64, f64) = (3.0, 0.35);
const SWIRL_R: f64 = 1.5;
const GLOW: (f64, f64, f64) = (1.8, 10.0, 0.32);
const GLOW_LINE: (f64, f64, f64, f64) = (44.0, 0.7, 6.0, 0.16);
const SLIT: (f64, f64, f64) = (1.1, 7.0, 0.6);
const PULL_A: [f64; 2] = [1.03, 1.97];
const PULL_D: [f64; 2] = [40.0, 86.0];
const PULL_T: [f64; 2] = [0.24, 0.42];
const PULL_SQUASH: [f64; 2] = [1.08, 0.85];
const PULL_SIZE: [f64; 2] = [1.0, 1.7];
const PUFF_AT: f64 = 0.55;
const PUFF_Y: f64 = 2.0;
const PUFF_SIDE: f64 = 0.6;
const PUFF_RISE: [f64; 2] = [0.4, 1.0];
const PUFF_LIFE: [f64; 2] = [1.2, 2.2];
const PUFF_LIFE_K: (f64, f64) = (1.15, 0.8);
const PUFF_SIZE: [f64; 2] = [2.8, 4.6];
const PUFF_SIZE_K: (f64, f64) = (1.15, 0.9);
const BELCH_PUFF: [f64; 2] = [34.0, 40.0];
const BURST_PUFF: f64 = 70.0;
const DRIFT_PUFF: f64 = 22.0;
const SPARK_SP: [f64; 2] = [0.5, 1.0];
const SPARK_X: f64 = 0.5;
const SPARK_LIFE: [f64; 2] = [0.35, 0.8];
const BELCH_SPARKS: [(f64, f64); 2] = [(210.0, 0.55), (240.0, 0.6)];
const BURST_SPARKS: (f64, f64) = (400.0, 0.8);
const IDLE_SPARK: (f64, f64) = (160.0, 0.4);
const STREAK_D: [f64; 2] = [1.3, 2.4];
const STREAK_Y: f64 = 3.0;
const STREAK_VY: f64 = 2.0;
const STREAK_REACH: f64 = 7.5;
const LIGHTS: [(f64, f64, f64); 7] = [(-8.0, 50.0, 0.75), (-6.0, 44.0, 0.6), (-6.0, 48.0, 0.65), (-26.0, 74.0, 1.0), (-10.0, 40.0, 0.85), (-4.0, 50.0, 0.95), (-2.0, 28.0, 0.9)];
const RINGS: [(f64, f64, f64); 4] = [(0.8, 1.9, 2.5), (1.0, 2.5, 3.5), (0.8, 1.8, 2.0), (0.0, 1.9, 2.5)];
const OPEN_DUST_X: [f64; 2] = [0.7, 1.1];
const OPEN_DUST_VX: [f64; 2] = [10.0, 45.0];
const OPEN_DUST_VY: [f64; 2] = [4.0, 14.0];
const OPEN_DUST_LIFE: f64 = 0.7;
const OPEN_DUST_SIZE: f64 = 3.0;
const WISP_STEP: f64 = 0.27;
const WISP_JIT: f64 = 0.08;
const WISP_SP: [f64; 2] = [185.0, 235.0];
const WISP_X: f64 = 4.0;
const WISP_LIFE: f64 = 1.0;
const WISP_G: f64 = 360.0;
const WISP_SWAY: f64 = 160.0;
const WISP_DRAG: f64 = 1.1;
const WISP_SMOKE: (f64, f64, f64) = (0.05, 4.0, 2.4);
const WISP_MOTE: (f64, f64, f64) = (0.2, 15.0, 0.4);
const WISP_END_SP: [f64; 2] = [30.0, 120.0];
const WISP_END_KEEP: f64 = 0.2;
const WISP_END_LIFE: f64 = 0.5;
const WISP_END_STAR: f64 = 2.4;
const WISP_END_LIGHT: (f64, f64) = (24.0, 0.65);
const WISP_DRAW: (f64, f64, f64) = (2.0, 12.0, 0.5);
const ROCK_X: [f64; 2] = [0.75, 1.05];
const ROCK_VX: f64 = 100.0;
const ROCK_VY: [f64; 2] = [150.0, 280.0];
const ROCK_LIFE: f64 = 1.9;
const ROCK_BITS: (f64, f64, f64, f64) = (1.0, 0.4, 0.3, 2.4);
const ROCK_DUST_X: f64 = 1.5;
const ROCK_DUST_VX: [f64; 2] = [6.0, 30.0];
const ROCK_DUST_VY: [f64; 2] = [2.0, 12.0];
const ROCK_DUST_LIFE: f64 = 0.6;
const ROCK_DUST_SIZE: f64 = 2.4;
const BURST_STAR_X: f64 = 0.8;
const BURST_STAR_Y: [f64; 2] = [4.0, 34.0];
const BURST_STAR_VX: f64 = 30.0;
const BURST_STAR_VY: [f64; 2] = [10.0, 60.0];
const BURST_STAR_LIFE: f64 = 1.1;
const BURST_STAR_SIZE: f64 = 2.0;
const PILLAR: (f64, f64, f64, f64) = (84.0, 60.0, 0.55, 12.0);
const PILLAR_GLOW: f64 = 0.55;
const FLARE: f64 = 36.0;
const POP_ARM: (f64, f64, f64) = (4.0, 12.0, 0.7);
const POP_SPARK_SP: [f64; 2] = [90.0, 270.0];
const POP_SPARK_FLAT: f64 = 0.8;
const POP_SPARK_LIFE: f64 = 0.6;
const POP_STAR_SP: [f64; 2] = [30.0, 95.0];
const POP_STAR_FLAT: f64 = 0.5;
const POP_STAR_LIFT: f64 = 20.0;
const POP_STAR_LIFE: f64 = 0.9;
const POP_STAR_SIZE: f64 = 1.8;
const POP_SMOKE_X: f64 = 6.0;
const POP_SMOKE_Y: f64 = 4.0;
const POP_SMOKE_VX: f64 = 34.0;
const POP_SMOKE_VY: f64 = 30.0;
const POP_SMOKE_LIFE: f64 = 1.3;
const POP_SMOKE_SIZE: f64 = 4.5;
const POP_DOT_X: f64 = 0.9;
const POP_DOT_Y: f64 = 2.0;
const POP_DOT_VX: f64 = 4.0;
const POP_DOT_VY: f64 = 4.0;
const POP_DOT_LIFE: f64 = 1.4;
const POP_DOT_SIZE: f64 = 0.9;

fn radius(t: f64, rx: f64) -> f64 {
    if t < OPEN {
        return rx * ease::out_back_s(clamp01(t / OPEN), RADIUS_BACK);
    }
    if t < SHUT {
        return rx * (1.0 + RADIUS_WOBBLE * js::sin(t * 9.0) + RADIUS_SURGE * js::exp(-js::pow(t - BURST - 0.05, 2.0) / 0.006));
    }
    let k = clamp01((t - SHUT) / (POP - SHUT));
    rx * (if k < 0.35 { 1.0 + RADIUS_SWELL * js::sin((k / 0.35) * PI * 0.5) } else { RADIUS_SHUT * (1.0 - js::pow((k - 0.35) / 0.65, 1.6)) })
}
fn spin_at(t: f64) -> f64 {
    t * 2.4 + 1.5 * smooth(BURST - 0.1, BURST + 0.3, t) + 10.0 * js::pow(clamp01((t - SHUT) / (POP - SHUT)), 2.2)
}
fn lip_at(th: f64, spin: f64) -> f64 {
    1.0 + LIP_WOBBLE[0] * noise(th * 3.0 + spin * 0.6, 5.0) + LIP_WOBBLE[1] * noise(th * 8.0 - spin * 1.3, 9.0)
}

#[allow(clippy::too_many_arguments)]
fn hole(p: &mut Painter, c: &[u32], void: u32, rx: f64, spin: f64, heat: f64, wind: f64) {
    if rx < 1.0 {
        return;
    }
    let ry = rx * SY;
    p.shade(-rx - 2.0, -ry - 2.0, rx + 2.0, ry + 2.0, |x, y, out| {
        let u = x / rx;
        let v = y / ry;
        let q = js::hypot(u, v);
        let th = js::atan2(v, u);
        let lip = lip_at(th, spin);
        if q > lip {
            return 0;
        }
        let w = q / lip;
        out.c = if v < 0.0 && w > 0.72 {
            if w > 0.86 { c[2] } else { c[1] }
        } else if w > 0.55 {
            c[0]
        } else {
            void
        };
        0
    });
    let n = js::max(40.0, js::round(rx * 5.0));
    for i in 0..3 {
        let mut j = 0.0;
        while j <= n {
            let q = 0.14 + 0.82 * (j / n);
            let th = spin + (i as f64 * TAU) / 3.0 - wind * js::log(q);
            let lip = lip_at(th, spin);
            let x = js::cos(th) * q * lip * rx;
            let y = js::sin(th) * q * lip * ry;
            let col = if q > 0.8 {
                if heat > 1.1 { WHITE } else { c[6] }
            } else if q > 0.55 {
                c[5]
            } else if q > 0.32 {
                c[4]
            } else {
                c[3]
            };
            p.dot(x, y, col, if q > 0.3 { 1.0 } else { q / 0.3 });
            if q > 0.4 && j % 2.0 == 0.0 {
                let t2 = th - 0.32;
                let x2 = js::cos(t2) * q * 0.94 * lip * rx;
                let y2 = js::sin(t2) * q * 0.94 * lip * ry;
                p.dot(x2, y2, if q > 0.7 { c[4] } else { c[3] }, 0.85);
            }
            j += 1.0;
        }
    }
    p.glow(0.0, 0.0, rx * HOLE_GLOW.0, c[3], HOLE_GLOW.1 * heat);
}

#[allow(clippy::too_many_arguments)]
fn lip(p: &mut Painter, c: &[u32], rx: f64, spin: f64, heat: f64, near: bool) {
    if rx < 1.0 {
        return;
    }
    let ry = rx * SY;
    let n = (rx * 7.0).ceil();
    let mut j = 0.0;
    while j < n {
        let th = (j / n) * TAU;
        let s = js::sin(th);
        if (s >= 0.0) != near {
            j += 1.0;
            continue;
        }
        let l = lip_at(th, spin);
        let x = js::cos(th) * rx * l;
        let y = s * ry * l;
        let f = noise(th * 9.0 + spin * 3.0, 13.0);
        p.dot(js::cos(th) * (rx * l + LIP_OUT.0), s * (ry * l + LIP_OUT.1), c[1], 1.0);
        p.dot(x, y, if near { if f > -0.3 || heat > 1.1 { WHITE } else { c[6] } } else if f > 0.2 { c[6] } else { c[5] }, 1.0);
        if j % 6.0 == 0.0 {
            p.glow(x, y, LIP_GLOW.0, c[5], (if near { LIP_GLOW.1 } else { LIP_GLOW.2 }) * js::min(LIP_GLOW.3, heat));
        }
        j += 1.0;
    }
}

struct Swirl {
    a: f64,
    r: f64,
    w: f64,
    inw: f64,
    c: u32,
}
struct Wisp {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    life: f64,
    max: f64,
    tr: Vec<[f64; 2]>,
    acc: f64,
    ph: f64,
}
struct Ring {
    t0: f64,
    life: f64,
    r0: f64,
    r1: f64,
    th: f64,
    hot: bool,
}

fn ring(p: &mut Painter, c: &[u32], r: &Ring, t: f64, near: bool) {
    let k = (t - r.t0) / r.life;
    if !(0.0..1.0).contains(&k) {
        return;
    }
    band(p, 0.0, 0.0, r.r0 + (r.r1 - r.r0) * ease::out_cubic(k), SY * RING_FLAT, js::max(1.0, r.th * (1.0 - k)), 1.15 - k, c, |g| (js::sin(g) >= 0.0) == near, r.hot && k < 0.15);
}

struct Knobs {
    belch: usize,
    burst_smoke: usize,
    burst_sparks: usize,
    wisps: usize,
    rocks: usize,
    stars: usize,
    drift: f64,
}

struct Portal {
    c: Vec<u32>,
    sm: [u32; 3],
    void: u32,
    dust: u32,
    stone: Vec<u32>,
    rxw: f64,
    r: Rng,
    ps: Particles,
    rocks: Bits,
    dusted: Vec<bool>,
    lights: Lights,
    swirl: Vec<Swirl>,
    wisps: Vec<Wisp>,
    rings: Vec<Ring>,
    done: [bool; 5],
    t: f64,
    k: Knobs,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let fume = hex("#3a3046");
    let sm = [mix(c[4], fume, 0.4), mix(c[3], fume, 0.3), mix(c[5], fume, 0.55)];
    let r = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[7], c[6], c[5], c[3]]), ..Default::default() });
    let rocks = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    Box::new(Portal {
        c,
        sm,
        void: hex("#06030b"),
        dust: hex("#5a5070"),
        stone: ramp(&STONE),
        rxw: o.num("width"),
        r,
        ps,
        rocks,
        dusted: Vec::new(),
        lights: Lights::new(),
        swirl: Vec::new(),
        wisps: Vec::new(),
        rings: Vec::new(),
        done: [false; 5],
        t: 0.0,
        k: Knobs {
            belch: o.num("belch") as usize,
            burst_smoke: o.num("burst_smoke") as usize,
            burst_sparks: o.num("burst_sparks") as usize,
            wisps: o.num("wisps") as usize,
            rocks: o.num("rocks") as usize,
            stars: o.num("stars") as usize,
            drift: o.num("drift"),
        },
    })
}

// a wisp's centre over the fountain: it leaves `x` at an angle in `a` and a speed in `sp`, with the sway's phase
// anywhere, and steps the way `update` does until its life or its landing ends it
fn wisp_span(a: [f64; 2], x: [f64; 2]) -> ([f64; 2], [f64; 2], [f64; 2]) {
    let (mut sx, mut sy, mut sv) = ([f64::MAX, f64::MIN], [f64::MAX, f64::MIN], [0.0f64; 2]);
    const STEPS: usize = 6;
    for i in 0..=STEPS {
        let ang = a[0] + (a[1] - a[0]) * i as f64 / STEPS as f64;
        for sp in WISP_SP {
            for x0 in x {
                for k in 0..12 {
                    let ph = TAU * k as f64 / 12.0;
                    let (mut px, mut py) = (x0, -2.0);
                    let (mut vx, mut vy) = (js::cos(ang) * sp, js::sin(ang) * sp);
                    let mut age = 0.0;
                    while age < WISP_LIFE {
                        age += SIM_STEP;
                        if vy > 0.0 && py > -2.0 {
                            break;
                        }
                        vy += WISP_G * SIM_STEP;
                        vx += js::sin(age * 16.0 + ph) * WISP_SWAY * SIM_STEP;
                        vx -= vx * WISP_DRAG * SIM_STEP;
                        vy -= vy * WISP_DRAG * SIM_STEP;
                        px += vx * SIM_STEP;
                        py += vy * SIM_STEP;
                        sx = [sx[0].min(px), sx[1].max(px)];
                        sy = [sy[0].min(py), sy[1].max(py)];
                        sv = [sv[0].max(vx.abs()), sv[1].max(vy.abs())];
                    }
                }
            }
        }
    }
    (sx, sy, sv)
}

fn extent(o: &Opts) -> Extent {
    let w = o.num("width");
    let rm = w * back_peak(RADIUS_BACK).max(1.0 + RADIUS_WOBBLE + RADIUS_SURGE).max(1.0 + RADIUS_SWELL).max(RADIUS_SHUT);
    let lip = 1.0 + LIP_WOBBLE[0] + LIP_WOBBLE[1];
    let (lrx, lry) = (rm * lip + LIP_OUT.0, rm * SY * lip + LIP_OUT.1);
    let mut e = box_reach(-rm - 2.0, -rm * SY - 2.0, rm + 2.0, rm * SY + 2.0).union(ellipse_reach(0.0, 0.0, lrx, lry));
    let lg = glow_radius(LIP_GLOW.0, LIP_GLOW.1 * LIP_GLOW.3);
    e = e.union(ellipse_reach(0.0, 0.0, lrx, lry).grow(lg)).union(glow_reach(0.0, 0.0, rm * HOLE_GLOW.0, HOLE_GLOW.1 * 2.0));
    e = e.union(glow_reach(0.0, -4.0, rm * GLOW.0 + GLOW.1, GLOW.2));
    e = e.union(sweep(reach(0.0, 0.0, glow_radius(rm * GLOW_LINE.1 + GLOW_LINE.2, GLOW_LINE.3)), [0.0; 2], [-GLOW_LINE.0, -2.0]));
    e = e.union(sweep(reach(0.0, 0.0, glow_radius(SLIT.1, SLIT.2)), [-w * SLIT.0, w * SLIT.0], [0.0; 2]));
    for r in RINGS {
        e = e.union(ellipse_reach(0.0, 0.0, w * r.1, w * r.1 * SY * RING_FLAT));
    }
    e = e.union(ellipse_reach(0.0, 0.0, SWIRL_R * rm, SWIRL_R * rm * SY).grow(glow_radius(SWIRL_GLOW.0, SWIRL_GLOW.1) + 1.0));
    for l in LIGHTS {
        e = e.union(glow_reach(0.0, l.0, l.1, l.2));
    }
    // streaks fall in from either side, motes from the upper half-plane (they end at the rift, so only their start
    // and the streak they trail count)
    e = e.union(sweep(Extent::ZERO.grow(STREAK_REACH), [-w * STREAK_D[1], w * STREAK_D[1]], [-STREAK_Y - STREAK_VY, STREAK_VY]));
    let (px, py) = (PULL_D[1] * PULL_SQUASH[0], PULL_D[1] * PULL_SQUASH[1]);
    let speed = 0.6 * js::hypot(px, py) / (1.0 - js::exp(-0.6 * PULL_T[0]));
    let trail = js::min(16.0, 0.5 + speed * 0.026) * PULL_SIZE[1];
    e = e.union(rect([-px, px], [-py, 0.0]).grow(trail.max(2.5 + PULL_SIZE[1]) + 0.5));
    // smoke and sparks: the belches, the burst, the drift and the idle spark
    let puff = |sp: f64, big: bool| {
        let k = if big { 0 } else { 1 };
        let (life, size) = (PUFF_LIFE[1] * [PUFF_LIFE_K.0, PUFF_LIFE_K.1][k], PUFF_SIZE[1] * [PUFF_SIZE_K.0, PUFF_SIZE_K.1][k]);
        let at = PUFF_AT * w;
        smoke(&Fly::over([-at, at], [-at * SY - PUFF_Y, at * SY - PUFF_Y], [-sp * PUFF_SIDE, sp * PUFF_SIDE], [-sp * PUFF_RISE[1], -sp * PUFF_RISE[0]], life + 0.3), size, big)
    };
    if o.num("belch") > 0.0 {
        e = e.union(puff(BELCH_PUFF[1], false));
    }
    if o.num("drift") > 0.0 {
        e = e.union(puff(DRIFT_PUFF, false));
    }
    if o.num("burst_smoke") > 0.0 {
        e = e.union(puff(BURST_PUFF, true));
    }
    let sparks = |n: (f64, f64)| {
        let x = SPARK_X * w;
        spark(&Fly::at(0.0, -1.0, SPARK_LIFE[1]).x(-x, x).polar([-PI / 2.0 - n.1, -PI / 2.0 + n.1], [SPARK_SP[0] * n.0, SPARK_SP[1] * n.0]), 0.0)
    };
    for n in BELCH_SPARKS.into_iter().chain([IDLE_SPARK]) {
        e = e.union(sparks(n));
    }
    if o.num("burst_sparks") > 0.0 {
        e = e.union(sparks(BURST_SPARKS));
    }
    e = e.union(dust(&Fly::over([-w * OPEN_DUST_X[1], w * OPEN_DUST_X[1]], [-1.0; 2], [-OPEN_DUST_VX[1], OPEN_DUST_VX[1]], [-OPEN_DUST_VY[1], -OPEN_DUST_VY[0]], OPEN_DUST_LIFE), OPEN_DUST_SIZE));
    if o.num("stars") > 0.0 {
        e = e.union(twinkle(&Fly::over([-BURST_STAR_X * w, BURST_STAR_X * w], [-BURST_STAR_Y[1], -BURST_STAR_Y[0]], [-BURST_STAR_VX, BURST_STAR_VX], [-BURST_STAR_VY[1], -BURST_STAR_VY[0]], BURST_STAR_LIFE), BURST_STAR_SIZE));
    }
    // the pillar: its width, height and glow, the flare and the pop's glint
    let w0 = w * PILLAR.2;
    e = e.union(box_reach(-w0 - 1.0, -PILLAR.0, w0 + 1.0, -1.0));
    e = e.union(sweep(reach(0.0, 0.0, glow_radius(w0 + PILLAR.3, PILLAR_GLOW)), [0.0; 2], [-PILLAR.0, -1.0 - PILLAR.1]));
    e = e.union(reach(0.0, -4.0, FLARE)).union(reach(0.0, -1.0, POP_ARM.1)).union(glow_reach(0.0, -1.0, 4.0 + 2.0 * POP_ARM.1, POP_ARM.2));
    // the pop: sparks, stars, smoke and the dots along the floor
    e = e.union(spark(&Fly::over([0.0; 2], [-1.0; 2], [-POP_SPARK_SP[1], POP_SPARK_SP[1]], [-POP_SPARK_SP[1] * POP_SPARK_FLAT, 0.0], POP_SPARK_LIFE), 0.0));
    let sv = POP_STAR_SP[1];
    e = e.union(twinkle(&Fly::over([0.0; 2], [-2.0; 2], [-sv, sv], [-sv * POP_STAR_FLAT - POP_STAR_LIFT, sv * POP_STAR_FLAT - POP_STAR_LIFT], POP_STAR_LIFE), POP_STAR_SIZE));
    e = e.union(smoke(&Fly::over([-POP_SMOKE_X, POP_SMOKE_X], [-POP_SMOKE_Y, -1.0], [-POP_SMOKE_VX, POP_SMOKE_VX], [-POP_SMOKE_VY, -10.0], POP_SMOKE_LIFE), POP_SMOKE_SIZE, false));
    e = e.union(twinkle(&Fly::over([-w * POP_DOT_X, w * POP_DOT_X], [-POP_DOT_Y, -0.5], [-POP_DOT_VX, POP_DOT_VX], [-POP_DOT_VY, 0.0], POP_DOT_LIFE + 0.25), POP_DOT_SIZE));
    // the rocks the burst throws, and the dust where they land
    if o.num("rocks") > 0.0 {
        let f = Fly::over([-w * ROCK_X[1], w * ROCK_X[1]], [-1.0; 2], [-ROCK_VX, ROCK_VX], [-ROCK_VY[1], -ROCK_VY[0]], ROCK_LIFE);
        let rocks = bits(B::CHUNK, &f, ROCK_BITS.0, ROCK_BITS.1, ROCK_BITS.2, ROCK_BITS.3, 1.3 * ROCK_BITS.3 + 1.0);
        e = e.union(rocks);
        let xs = [-(rocks.l), rocks.r];
        e = e.union(dust(&Fly::over([xs[0] - ROCK_DUST_X, xs[1] + ROCK_DUST_X], [-0.5; 2], [-ROCK_DUST_VX[1], ROCK_DUST_VX[1]], [-ROCK_DUST_VY[1], -ROCK_DUST_VY[0]], ROCK_DUST_LIFE), ROCK_DUST_SIZE));
    }
    // the wisps: their centres (the angle fanned by their number), the glow and discs, and what they shed
    let wn = o.num("wisps");
    if wn > 0.0 {
        let spread = (wn - 1.0) / 2.0 * WISP_STEP + WISP_JIT;
        let (cx, cy, v) = wisp_span([-PI / 2.0 - spread, -PI / 2.0 + spread], [-WISP_X, WISP_X]);
        let body = rect(cx, cy);
        e = e.union(body.grow(glow_radius(WISP_DRAW.1, WISP_DRAW.2 + 0.2).max(WISP_DRAW.0 + 1.0) + 1.0));
        e = e.union(sweep(glow_reach(0.0, 0.0, WISP_END_LIGHT.0, WISP_END_LIGHT.1), cx, cy));
        let (kx, ky) = (WISP_END_SP[1] + WISP_END_KEEP * v[0], WISP_END_SP[1] + WISP_END_KEEP * v[1]);
        e = e.union(spark(&Fly::over(cx, cy, [-kx, kx], [-ky, ky], WISP_END_LIFE), 0.0));
        e = e.union(twinkle(&Fly::over(cx, cy, [0.0; 2], [-6.0; 2], 0.45), WISP_END_STAR));
        let sm = Fly::over(cx, cy, [-v[0] * WISP_SMOKE.0, v[0] * WISP_SMOKE.0], [-v[1] * WISP_SMOKE.0 - WISP_SMOKE.1, v[1] * WISP_SMOKE.0 - WISP_SMOKE.1], 1.0);
        e = e.union(smoke(&sm, WISP_SMOKE.2, false));
        let mt = Fly::over(cx, cy, [-v[0] * WISP_MOTE.0 - WISP_MOTE.1, v[0] * WISP_MOTE.0 + WISP_MOTE.1], [-v[1] * WISP_MOTE.0 - WISP_MOTE.1, v[1] * WISP_MOTE.0 + WISP_MOTE.1], WISP_MOTE.2);
        e = e.union(mote(&mt, 0.6));
    }
    e
}

impl Portal {
    fn once(&mut self, k: usize, at: f64) -> bool {
        if !self.done[k] && self.t >= at {
            self.done[k] = true;
            true
        } else {
            false
        }
    }
    fn add_swirl(&mut self, r0: f64) {
        let (c, r) = (&self.c, &self.r);
        let a = r.range(0.0, TAU);
        let w = r.range(2.2, 4.0);
        let inw = r.range(0.3, 0.7);
        let col = r.pick(&[WHITE, c[6], c[6], c[5]]);
        self.swirl.push(Swirl { a, r: r0, w, inw, c: col });
    }
    fn pull(&mut self) {
        let (c, r) = (&self.c, &self.r);
        let a = r.range(PI * PULL_A[0], PI * PULL_A[1]);
        let d = r.range(PULL_D[0], PULL_D[1]);
        let tt = r.range(PULL_T[0], PULL_T[1]);
        let x = js::cos(a) * d * PULL_SQUASH[0];
        let y = js::sin(a) * d * PULL_SQUASH[1];
        let l = js::hypot(x, y);
        let v = (0.6 * l) / (1.0 - js::exp(-0.6 * tt));
        self.ps.spawn(P::MOTE, x, y, (-x / l) * v, (-y / l) * v, tt, r.pick(&[WHITE, c[6], c[5], c[5], c[4]]), r.range(PULL_SIZE[0], PULL_SIZE[1]), 0.0, 0);
    }
    fn puff(&mut self, n: usize, big: bool, sp: f64) {
        let r = &self.r;
        let rx = self.rxw;
        for _ in 0..n {
            let a = r.range(0.0, TAU);
            let d = r.range(0.0, PUFF_AT) * rx;
            self.ps.spawn(
                P::SMOKE,
                js::cos(a) * d,
                js::sin(a) * d * SY - PUFF_Y,
                r.range(-1.0, 1.0) * sp * PUFF_SIDE,
                -r.range(PUFF_RISE[0], PUFF_RISE[1]) * sp,
                r.range(PUFF_LIFE[0], PUFF_LIFE[1]) * (if big { PUFF_LIFE_K.0 } else { PUFF_LIFE_K.1 }),
                r.pick(&self.sm),
                r.range(PUFF_SIZE[0], PUFF_SIZE[1]) * (if big { PUFF_SIZE_K.0 } else { PUFF_SIZE_K.1 }),
                if big { r.range(0.0, 0.3) } else { r.range(0.0, 0.1) },
                if big { PF::BIG } else { 0 },
            );
        }
    }
    fn sparks(&mut self, n: usize, up: f64, spread: f64) {
        let r = &self.r;
        for _ in 0..n {
            let a = -PI / 2.0 + r.range(-spread, spread);
            let sp = r.range(SPARK_SP[0], SPARK_SP[1]) * up;
            self.ps.spawn(P::SPARK, r.range(-SPARK_X, SPARK_X) * self.rxw, -1.0, js::cos(a) * sp, js::sin(a) * sp, r.range(SPARK_LIFE[0], SPARK_LIFE[1]), WHITE, 1.0, 0.0, 0);
        }
    }
    fn draw_swirl(&self, p: &mut Painter, near: bool) {
        let rx = radius(self.t, self.rxw);
        let c = &self.c;
        for s in &self.swirl {
            for j in 0..3 {
                let fj = j as f64;
                let a = s.a - fj * 0.08 * (1.4 / js::max(0.3, s.r));
                let x = js::cos(a) * s.r * rx;
                let y = js::sin(a) * s.r * rx * SY;
                if (js::sin(a) >= 0.0) != near {
                    continue;
                }
                p.dot(x, y - 0.5, if j != 0 { c[5] } else { s.c }, if j != 0 { 0.9 - fj * 0.3 } else { 1.0 });
                if j == 0 {
                    p.glow(x, y, SWIRL_GLOW.0, c[5], SWIRL_GLOW.1);
                }
            }
        }
    }
}

impl Sim for Portal {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let rxw = self.rxw;
        let shutting = t > SHUT && t < POP;
        if (t < OPEN + 0.15 || shutting) && self.r.chance(0.55) {
            let (c, r) = (&self.c, &self.r);
            let s = r.sign();
            let d = r.range(rxw * STREAK_D[0], rxw * STREAK_D[1]);
            let tt = r.range(0.18, 0.3);
            let v = (d * 3.0) / (js::exp(3.0 * tt) - 1.0);
            self.ps.spawn(P::STREAK, s * d, -r.range(0.0, STREAK_Y), -s * v, r.range(-STREAK_VY, STREAK_VY), tt, if r.chance(0.5) { c[6] } else { c[5] }, 1.0, 0.0, 0);
        }
        if t > 0.1 && t < POP - 0.1 && self.r.chance(if shutting { 0.85 } else if t < BURST { 0.55 } else { 0.1 }) {
            self.pull();
        }
        if t < POP && t > 0.12 && self.r.chance(if shutting { 0.5 } else { 0.25 }) {
            let r0 = self.r.range(1.1, 1.5);
            self.add_swirl(r0);
        }
        if self.once(0, OPEN * 0.7) {
            let (c, r) = (&self.c, &self.r);
            self.lights.add(0.0, LIGHTS[0].0, LIGHTS[0].1, c[4], LIGHTS[0].2, 0.45);
            self.rings.push(Ring { t0: t, life: 0.42, r0: rxw * RINGS[0].0, r1: rxw * RINGS[0].1, th: RINGS[0].2, hot: true });
            for _ in 0..8 {
                self.ps.spawn(P::DUST, r.sign() * r.range(OPEN_DUST_X[0], OPEN_DUST_X[1]) * rxw, -1.0, r.sign() * r.range(OPEN_DUST_VX[0], OPEN_DUST_VX[1]), -r.range(OPEN_DUST_VY[0], OPEN_DUST_VY[1]), r.range(0.4, OPEN_DUST_LIFE), self.dust, r.range(1.5, OPEN_DUST_SIZE), 0.0, 0);
            }
        }
        if self.once(1, BELCH[0]) {
            self.puff(self.k.belch, false, BELCH_PUFF[0]);
            self.sparks(8, BELCH_SPARKS[0].0, BELCH_SPARKS[0].1);
            self.lights.add(0.0, LIGHTS[1].0, LIGHTS[1].1, self.c[4], LIGHTS[1].2, 0.3);
        }
        if self.once(2, BELCH[1]) {
            self.puff(self.k.belch + 2, false, BELCH_PUFF[1]);
            self.sparks(12, BELCH_SPARKS[1].0, BELCH_SPARKS[1].1);
            self.lights.add(0.0, LIGHTS[2].0, LIGHTS[2].1, self.c[4], LIGHTS[2].2, 0.3);
        }
        if self.once(3, BURST) {
            self.lights.add(0.0, LIGHTS[3].0, LIGHTS[3].1, self.c[4], LIGHTS[3].2, 0.75);
            self.lights.add(0.0, LIGHTS[4].0, LIGHTS[4].1, WHITE, LIGHTS[4].2, 0.14);
            self.rings.push(Ring { t0: t, life: 0.55, r0: rxw * RINGS[1].0, r1: rxw * RINGS[1].1, th: RINGS[1].2, hot: true });
            self.rings.push(Ring { t0: t + 0.06, life: 0.45, r0: rxw * RINGS[2].0, r1: rxw * RINGS[2].1, th: RINGS[2].2, hot: false });
            self.puff(self.k.burst_smoke, true, BURST_PUFF);
            self.sparks(self.k.burst_sparks, BURST_SPARKS.0, BURST_SPARKS.1);
            let (c, r) = (&self.c, &self.r);
            let nw = self.k.wisps;
            for i in 0..nw {
                let a = -PI / 2.0 + (i as f64 - (nw as f64 - 1.0) / 2.0) * WISP_STEP + r.range(-WISP_JIT, WISP_JIT);
                let sp = r.range(WISP_SP[0], WISP_SP[1]);
                let x = r.range(-WISP_X, WISP_X);
                let life = r.range(0.75, WISP_LIFE);
                let ph = r.range(0.0, TAU);
                self.wisps.push(Wisp { x, y: -2.0, vx: js::cos(a) * sp, vy: js::sin(a) * sp, life, max: 1.0, tr: Vec::new(), acc: 0.0, ph });
            }
            for _ in 0..self.k.rocks {
                self.rocks.add(Bit {
                    kind: B::CHUNK,
                    x: r.sign() * r.range(ROCK_X[0], ROCK_X[1]) * rxw,
                    y: -1.0,
                    vx: r.range(-ROCK_VX, ROCK_VX),
                    vy: -r.range(ROCK_VY[0], ROCK_VY[1]),
                    g: ROCK_BITS.0,
                    drag: ROCK_BITS.1,
                    bounce: ROCK_BITS.2,
                    life: r.range(1.3, ROCK_LIFE),
                    a: r.range(0.0, TAU),
                    va: r.range(-14.0, 14.0),
                    s: r.range(1.0, ROCK_BITS.3),
                    ramp: Some(self.stone.clone()),
                    ..Bit::default()
                });
                self.dusted.push(false);
            }
            for _ in 0..self.k.stars {
                self.ps.spawn(P::STAR, r.range(-BURST_STAR_X, BURST_STAR_X) * rxw, -r.range(BURST_STAR_Y[0], BURST_STAR_Y[1]), r.range(-BURST_STAR_VX, BURST_STAR_VX), -r.range(BURST_STAR_VY[0], BURST_STAR_VY[1]), r.range(0.5, BURST_STAR_LIFE), r.pick(&[WHITE, c[6], c[5]]), r.range(0.8, BURST_STAR_SIZE), 0.0, 0);
            }
        }
        if t > OPEN && t < SHUT && self.r.chance(self.k.drift) {
            self.puff(1, false, DRIFT_PUFF);
        }
        if t > OPEN && t < SHUT + 0.1 && self.r.chance(0.06) {
            self.sparks(1, IDLE_SPARK.0, IDLE_SPARK.1);
        }
        if self.once(4, POP) {
            let (c, r) = (&self.c, &self.r);
            self.lights.add(0.0, LIGHTS[5].0, LIGHTS[5].1, c[4], LIGHTS[5].2, 0.5);
            self.lights.add(0.0, LIGHTS[6].0, LIGHTS[6].1, WHITE, LIGHTS[6].2, 0.12);
            self.rings.push(Ring { t0: t, life: 0.35, r0: 2.0, r1: rxw * RINGS[3].1, th: RINGS[3].2, hot: true });
            for _ in 0..18 {
                let a = r.range(-PI, 0.0);
                let sp = r.range(POP_SPARK_SP[0], POP_SPARK_SP[1]);
                self.ps.spawn(P::SPARK, 0.0, -1.0, js::cos(a) * sp, js::sin(a) * sp * POP_SPARK_FLAT, r.range(0.25, POP_SPARK_LIFE), WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..9 {
                let a = r.range(0.0, TAU);
                let sp = r.range(POP_STAR_SP[0], POP_STAR_SP[1]);
                self.ps.spawn(P::STAR, 0.0, -2.0, js::cos(a) * sp, js::sin(a) * sp * POP_STAR_FLAT - POP_STAR_LIFT, r.range(0.4, POP_STAR_LIFE), r.pick(&[WHITE, c[6]]), r.range(0.8, POP_STAR_SIZE), 0.0, 0);
            }
            for _ in 0..6 {
                self.ps.spawn(P::SMOKE, r.range(-POP_SMOKE_X, POP_SMOKE_X), -r.range(1.0, POP_SMOKE_Y), r.range(-POP_SMOKE_VX, POP_SMOKE_VX), -r.range(10.0, POP_SMOKE_VY), r.range(0.8, POP_SMOKE_LIFE), self.sm[2], r.range(2.5, POP_SMOKE_SIZE), 0.0, 0);
            }
            for _ in 0..14 {
                self.ps.spawn(P::STAR, r.range(-1.0, 1.0) * rxw * POP_DOT_X, -r.range(0.5, POP_DOT_Y), r.range(-POP_DOT_VX, POP_DOT_VX), -r.range(0.0, POP_DOT_VY), r.range(0.6, POP_DOT_LIFE), r.pick(&[c[6], c[5], c[5]]), r.range(0.4, POP_DOT_SIZE), r.range(0.0, 0.25), 0);
            }
        }
        let mut i = self.swirl.len();
        while i > 0 {
            i -= 1;
            let s = &mut self.swirl[i];
            let k = if shutting { 2.4 } else { 1.0 };
            s.a += s.w * k * dt * (1.4 / js::max(0.3, s.r));
            s.r -= s.inw * k * dt;
            if s.r < 0.25 || t > POP {
                self.swirl.remove(i);
            }
        }
        let (c, r, sm) = (&self.c, &self.r, &self.sm);
        let ps = &mut self.ps;
        let mut i = self.wisps.len();
        while i > 0 {
            i -= 1;
            let w = &mut self.wisps[i];
            w.tr.insert(0, [w.x, w.y]);
            if w.tr.len() > 12 {
                w.tr.pop();
            }
            w.life -= dt;
            if w.life <= 0.0 || (w.vy > 0.0 && w.y > -2.0) {
                for _ in 0..8 {
                    let a = r.range(0.0, TAU);
                    let sp = r.range(WISP_END_SP[0], WISP_END_SP[1]);
                    ps.spawn(P::SPARK, w.x, w.y, js::cos(a) * sp + w.vx * WISP_END_KEEP, js::sin(a) * sp + w.vy * WISP_END_KEEP, r.range(0.2, WISP_END_LIFE), WHITE, 1.0, 0.0, 0);
                }
                ps.spawn(P::STAR, w.x, w.y, 0.0, -6.0, 0.45, WHITE, WISP_END_STAR, 0.0, 0);
                self.lights.add(w.x, w.y, WISP_END_LIGHT.0, c[5], WISP_END_LIGHT.1, 0.25);
                self.wisps.remove(i);
                continue;
            }
            w.vy += WISP_G * dt;
            w.vx += js::sin((w.max - w.life) * 16.0 + w.ph) * WISP_SWAY * dt;
            w.vx -= w.vx * WISP_DRAG * dt;
            w.vy -= w.vy * WISP_DRAG * dt;
            w.x += w.vx * dt;
            w.y += w.vy * dt;
            w.acc += dt;
            while w.acc > 0.03 {
                ps.spawn(P::SMOKE, w.x, w.y, w.vx * WISP_SMOKE.0, w.vy * WISP_SMOKE.0 - WISP_SMOKE.1, r.range(0.6, 1.0), sm[0], r.range(1.5, WISP_SMOKE.2), 0.0, 0);
                w.acc -= 0.03;
            }
            if r.chance(0.3) {
                ps.spawn(P::MOTE, w.x, w.y, -w.vx * WISP_MOTE.0 + r.range(-WISP_MOTE.1, WISP_MOTE.1), -w.vy * WISP_MOTE.0 + r.range(-WISP_MOTE.1, WISP_MOTE.1), r.range(0.2, WISP_MOTE.2), c[6], 0.6, 0.0, 0);
            }
        }
        let mut i = self.rings.len();
        while i > 0 {
            i -= 1;
            if t - self.rings[i].t0 > self.rings[i].life {
                self.rings.remove(i);
            }
        }
        // Bits.update drops exactly the bits whose life runs out this step: keep the per-rock `dusted` flags in step
        let mut k = 0;
        let lives: Vec<bool> = self.rocks.list.iter().map(|b| b.life - dt > 0.0).collect();
        self.dusted.retain(|_| {
            k += 1;
            lives[k - 1]
        });
        self.rocks.update(dt);
        for (b, d) in self.rocks.list.iter().zip(self.dusted.iter_mut()) {
            if b.rest && !*d {
                *d = true;
                for _ in 0..2 {
                    ps.spawn(P::DUST, b.x + r.range(-ROCK_DUST_X, ROCK_DUST_X), -0.5, r.sign() * r.range(ROCK_DUST_VX[0], ROCK_DUST_VX[1]), -r.range(ROCK_DUST_VY[0], ROCK_DUST_VY[1]), r.range(0.3, ROCK_DUST_LIFE), self.dust, r.range(1.2, ROCK_DUST_SIZE), 0.0, 0);
                }
            }
        }
        ps.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c, rxw) = (self.t, &self.c, self.rxw);
        let rx = radius(t, rxw);
        let spin = spin_at(t);
        let heat = 0.85 + 0.15 * js::sin(t * 7.0) + 0.6 * js::exp(-js::pow(t - BURST, 2.0) / 0.01);
        if t < POP {
            p.glow(0.0, -4.0, rx * GLOW.0 + GLOW.1, c[4], GLOW.2 * clamp01(rx / rxw));
            p.glow_line(0.0, -2.0, 0.0, -GLOW_LINE.0, rx * GLOW_LINE.1 + GLOW_LINE.2, c[4], GLOW_LINE.3 * clamp01(rx / rxw));
        }
        if t < OPEN * 0.6 {
            let k = t / (OPEN * 0.6);
            let l = rxw * SLIT.0 * ease::out_cubic(k);
            p.line(-l, 0.0, l, 0.0, |u: f64| if (u - 0.5).abs() < 0.3 { WHITE } else { c[6] }, 1.0);
            p.glow_line(-l, 0.0, l, 0.0, SLIT.1, c[5], SLIT.2);
        }
        if t > OPEN * 0.35 && t < POP {
            hole(p, c, self.void, rx, spin, heat + 0.4 * smooth(SHUT, POP, t), 2.3 + 2.6 * smooth(SHUT, POP - 0.05, t));
            lip(p, c, rx, spin, heat, false);
        }
        for rg in &self.rings {
            ring(p, c, rg, t, false);
        }
        self.draw_swirl(p, false);
        self.ps.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c, rxw) = (self.t, &self.c, self.rxw);
        let rx = radius(t, rxw);
        let spin = spin_at(t);
        let heat = 0.85 + 0.15 * js::sin(t * 7.0) + 0.6 * js::exp(-js::pow(t - BURST, 2.0) / 0.01);
        if t > OPEN * 0.35 && t < POP {
            lip(p, c, rx, spin, heat, true);
        }
        for rg in &self.rings {
            ring(p, c, rg, t, true);
        }
        self.draw_swirl(p, true);
        let b = t - BURST;
        if b > 0.0 && b < 0.45 {
            let k = b / 0.45;
            let top = -PILLAR.0 * ease::out_expo(clamp01(b / 0.14));
            let bot = -1.0 - PILLAR.1 * ease::in_quad(k);
            let w0 = rxw * PILLAR.2 * (1.0 - k * 0.8);
            p.shade(-w0 - 1.0, top, w0 + 1.0, bot, |x, y, out| {
                let u = (y - bot) / (top - bot);
                let half = w0 * js::pow(1.0 - u, 0.8) * (0.85 + 0.15 * js::sin(y * 0.7 + t * 40.0));
                let d = x.abs() / js::max(0.5, half);
                if d > 1.0 {
                    return 0;
                }
                out.c = if d < 0.35 {
                    WHITE
                } else if d < 0.7 {
                    c[6]
                } else {
                    c[5]
                };
                0
            });
            p.glow_line(0.0, bot, 0.0, top, w0 + PILLAR.3, c[5], PILLAR_GLOW * (1.0 - k));
            if b < 0.14 {
                flare(p, 0.0, -4.0, FLARE * (1.0 - b / 0.14), 1.0 - b / 0.14, c);
            }
        }
        let q = t - POP;
        if q > -0.08 && q < 0.25 {
            sparkle(p, 0.0, -1.0, js::round((if q < 0.0 { POP_ARM.0 } else { POP_ARM.1 }) * (1.0 - clamp01(q / 0.25))), WHITE, c[5], POP_ARM.2 * (1.0 - clamp01(q / 0.25)));
        }
        self.rocks.draw(p);
        for w in &self.wisps {
            let k = w.life / w.max;
            let n = w.tr.len();
            for i in 1..n {
                let [x0, y0] = w.tr[i - 1];
                let [x1, y1] = w.tr[i];
                let u = i as f64 / n as f64;
                p.line(x0, y0, x1, y1, if u < 0.25 { WHITE } else if u < 0.55 { c[6] } else { c[4] }, 1.15 - u);
                if u < 0.35 {
                    p.line(x0 + 1.0, y0, x1 + 1.0, y1, c[5], 1.0);
                }
            }
            p.circle(w.x, w.y, WISP_DRAW.0, c[5], 1.0);
            p.circle(w.x, w.y, 1.2, c[6], 1.0);
            p.px(w.x, w.y, WHITE);
            p.glow(w.x, w.y, WISP_DRAW.1, c[5], WISP_DRAW.2 * k + 0.2);
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
