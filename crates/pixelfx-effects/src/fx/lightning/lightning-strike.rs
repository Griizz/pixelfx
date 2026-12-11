//! The stepped leader, the stroke flicker, the cooling channel and the scorch follow Sprite Fusion's open-source
//! lightning (https://www.spritefusion.com/pixel-art-vfx/lightning), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bend, crackle, crackle_margin, heat, scorch, scorch_reach, stroke, stroke_margin, trace, zigzag, zigzag_reach, Bolt, Path, StrokeOpts, SOOT, SOOT2};
use pixelfx::core::bounds::{dust, ellipse_reach, ember, glow_reach, grit, mote, reach, smoke, spark, Fly};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Lightning strike",
        desc: "A targeted strike: a sigil charges on the floor, the scene darkens, a thick bolt slams into it, arcs race out along the cracks it splits, the channel crumbles to a scorch.",
        tags: &["lightning", "electric", "strike", "spell", "target", "impact", "ground", "one-shot"],
        geometry,
        duration: 3.0,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        // palette: VOLT, sparks: PLASMA
        options: r##"{ "palette": ["#120a33", "#2a1b78", "#4630c0", "#5a62f0", "#58a6ff", "#9ed8ff", "#e4f6ff", "#ffffff"], "sparks": ["#ffffff", "#c8f8ff", "#7ff3ff", "#1ab8e6"], "reach": 52, "cracks": 6, "sigil": 28, "dark": 0.5, "flash": 0.42, "strike_sparks": 44, "embers": 5, "grit": 18, "dust": 8, "smoke": 4, "seed": 5 }"##,
        controls: &[
            Control { key: "sigil", label: "Sigil size", group: "Sigil", help: "Radius of the sigil that charges on the floor.", kind: ControlKind::Num { min: 14.0, max: 50.0, step: 1.0 } },
            Control { key: "dark", label: "Scene darkening", group: "Sigil", help: "How far the scene dims just before the strike.", kind: ControlKind::Num { min: 0.0, max: 0.9, step: 0.05 } },
            Control { key: "flash", label: "Flash glow", group: "Bolt", help: "Strength of the glow round the bolt.", kind: ControlKind::Num { min: 0.0, max: 0.9, step: 0.02 } },
            Control { key: "reach", label: "Crack reach", group: "Cracks", help: "How far the cracks run along the floor.", kind: ControlKind::Num { min: 20.0, max: 90.0, step: 1.0 } },
            Control { key: "cracks", label: "Crack count", group: "Cracks", help: "Cracks the strike splits in the floor.", kind: ControlKind::Count { min: 2, max: 12 } },
            Control { key: "strike_sparks", label: "Sparks", group: "Impact", help: "Sparks thrown up by each stroke.", kind: ControlKind::Count { min: 0, max: 100 } },
            Control { key: "embers", label: "Embers", group: "Impact", help: "Glowing embers thrown up by each stroke.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "grit", label: "Grit", group: "Impact", help: "Chips of stone thrown up by each stroke.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "dust", label: "Dust", group: "Impact", help: "Dust blown out sideways by each stroke.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "smoke", label: "Smoke puffs", group: "Impact", help: "Smoke rising from the scorch.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
            Control { key: "sparks", label: "Spark colours", group: "Colour", help: "Colours of the sparks, bright to dark.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const W: f64 = 120.0;
const TOP: f64 = -224.0;
const SY: f64 = 0.22;
const LEAD0: f64 = 0.48;
const STEPS: f64 = 9.0;
const MEET: f64 = -30.0;
/// (t, k)
const STROKES: [(f64, f64); 3] = [(0.76, 1.0), (1.04, 0.8), (1.26, 0.55)];
const FLICK: [f64; 7] = [1.0, 0.72, 0.3, 0.95, 0.5, 0.8, 0.22];
fn level(a: f64) -> f64 {
    if a < 0.0 {
        0.0
    } else {
        *FLICK.get((a * 30.0 + 1e-4).floor() as usize).unwrap_or(&0.0)
    }
}
const S1: f64 = STROKES[0].0;
// the dark overlay: the box it is painted over, and the ellipse in it (centre y, radius y) that darkens
const DARK_Y: [i32; 2] = [-228, 36];
const DARK_C: [f64; 2] = [-96.0, 132.0];
// the sigil: rays reach this far past its ring, a glow sits on the ring; a beacon pulses at its heart
const SIGIL_RAY: f64 = 5.0;
const SIGIL_GLOW: f64 = 5.0;
const BEACON_R: f64 = 10.0;
// static climbing off the sigil: how far it rises (times 0.6 + charge) and strays sideways
const STATIC_RISE: [f64; 2] = [4.0, 9.0];
const STATIC_X: f64 = 2.5;
const CHARGE_GLOW: f64 = 36.0;
// the leader's tip crackle strays this far sideways
const LEAD_X: f64 = 2.0;
// cracks: a step along them, the floor they lie on (y runs 0 to CRACK_Y), their glow, the arcs that crawl on them
const CRACK_STEP: f64 = 1.5;
const CRACK_Y: f64 = 5.0;
const CRACK_GLOW: f64 = 7.0;
const ARC_JIT: f64 = 0.6;
const ARC_LIFT: f64 = 1.5;
const ARC_LIFT_VAR: f64 = 2.5;
const SCORCH_R: f64 = 12.0;
const SCORCH_GLOW: f64 = 34.0;
// the trunk: where it starts (x either side), how it strays and forks, how far its copies drift sideways
const X0: [f64; 2] = [8.0, 18.0];
const TRUNK_JAG: f64 = 0.17;
const TRUNK_FORKS: f64 = 0.5;
const DRIFT: [f64; 2] = [1.5, 3.0];
// forks stay inside this box (x either side, y from .. to)
const KEEP_X: f64 = W - 5.0;
const KEEP_Y: [f64; 2] = [TOP + 6.0, -3.0];
// a stroke: the ball at the floor, the sparkle's arm, the glows (y, radius, strength)
const BALL: f64 = 4.5;
const SPARKLE: f64 = 12.0;
const FLASH: [f64; 2] = [-16.0, 96.0];
const CORE_GLOW: [f64; 3] = [-3.0, 22.0, 0.3];
const HERO_GLOW: [f64; 3] = [-110.0, 170.0, 0.3];
// the lights a stroke flares (y, radius, strength)
const LIGHT_BIG: [f64; 3] = [-50.0, 120.0, 0.55];
const LIGHT_SMALL: [f64; 3] = [-3.0, 24.0, 0.5];
// what a stroke throws up, as ranges: the spread of the angle round straight up, speed, start x, start y, life
const SPARK_SPREAD: f64 = 1.3;
const SPARK_V: [f64; 2] = [110.0, 320.0];
const SPARK_X: f64 = 1.5;
const SPARK_LIFE: [f64; 2] = [0.2, 0.55];
const HOT_SPREAD: f64 = 1.2;
const HOT_V: [f64; 2] = [70.0, 220.0];
const HOT_X: f64 = 2.0;
const HOT_LIFE: [f64; 2] = [0.5, 1.0];
const EMBER_X: f64 = 4.0;
const EMBER_VX: f64 = 25.0;
const EMBER_VY: [f64; 2] = [30.0, 80.0];
const EMBER_LIFE: [f64; 2] = [0.8, 1.5];
const GRIT_SPREAD: f64 = 1.1;
const GRIT_V: [f64; 2] = [50.0, 190.0];
const GRIT_X: f64 = 3.0;
const GRIT_LIFE: [f64; 2] = [1.0, 1.5];
const DUST_X: f64 = 3.0;
const DUST_VX: [f64; 2] = [30.0, 110.0];
const DUST_VY: [f64; 2] = [4.0, 24.0];
const DUST_LIFE: [f64; 2] = [0.4, 0.8];
const DUST_SIZE: [f64; 2] = [1.5, 3.0];
const SMOKE_X: f64 = 8.0;
const SMOKE_VX: f64 = 10.0;
const SMOKE_VY: [f64; 2] = [10.0, 25.0];
const SMOKE_LIFE: [f64; 2] = [1.1, 1.6];
const SMOKE_SIZE: [f64; 2] = [3.0, 6.0];
// a thin smoke that keeps leaking from the scorch
const LEAK_X: f64 = 8.0;
const LEAK_VX: f64 = 4.0;
const LEAK_VY: [f64; 2] = [9.0, 17.0];
const LEAK_LIFE: [f64; 2] = [1.0, 1.3];
const LEAK_SIZE: [f64; 2] = [2.0, 3.5];
// motes shed by the crumbling channel
const MOTE_VX: f64 = 8.0;
const MOTE_VY: [f64; 2] = [6.0, 22.0];
const MOTE_LIFE: [f64; 2] = [0.4, 0.8];
const MOTE_SIZE: [f64; 2] = [0.5, 0.9];

// the dark, the sigil and what climbs off it, the cracks, the strokes with their light, and what each stroke throws up
fn geometry(o: &Opts) -> Geometry {
    let (rx, run, flash) = (o.num("sigil"), o.num("reach"), o.num("flash"));
    let mut e = if o.num("dark") > 0.01 { Extent::new(W, -f64::from(DARK_Y[0]), W, f64::from(DARK_Y[1])) } else { Extent::ZERO };
    let ring = rx + SIGIL_RAY;
    e = e.union(ellipse_reach(0.0, 0.0, ring, ring * SY));
    for [x, y] in [[rx, 0.0], [-rx, 0.0], [0.0, rx * SY], [0.0, -rx * SY]] {
        e = e.union(glow_reach(x, y, SIGIL_GLOW, 0.3));
    }
    e = e.union(glow_reach(0.0, -1.0, 2.0 * BEACON_R, 0.7)).union(glow_reach(0.0, -2.0, CHARGE_GLOW, 0.42));
    let rise = STATIC_RISE[1] * 1.6;
    let up = zigzag_reach(0.0, 0.0, -STATIC_X, -rise, 0.45, true, 0.0).union(zigzag_reach(0.0, 0.0, STATIC_X, -rise, 0.45, true, 0.0));
    for [x, y] in [[rx, rx * SY], [rx, -rx * SY], [-rx, rx * SY], [-rx, -rx * SY]] {
        e = e.union(up.translate(x, y).grow(crackle_margin(0.3)));
    }
    // a crack point has run at most `reach` (the front) along its branch, a step of which is 1.5 px
    let cx = 1.0 + run;
    e = e.union(Extent::new(cx, 0.0, cx, CRACK_Y).grow(CRACK_GLOW));
    e = e.union(Extent::new(cx + ARC_JIT, ARC_LIFT + ARC_LIFT_VAR, cx + ARC_JIT, CRACK_Y).grow(crackle_margin(0.35)));
    e = e.union(scorch_reach(0.0, SCORCH_R)).union(glow_reach(0.0, -2.0, SCORCH_GLOW, 0.3));
    for l in [LIGHT_BIG, LIGHT_SMALL, CORE_GLOW, [-2.0, 4.0 + 2.0 * SPARKLE, 0.25]] {
        e = e.union(glow_reach(0.0, l[0], l[1], l[2]));
    }
    e = e.union(glow_reach(0.0, FLASH[0], FLASH[1], flash)).union(reach(0.0, -1.0, BALL + 1.5));
    for s in [-1.0, 1.0] {
        e = e.union(glow_reach(s * X0[1] * 0.5, HERO_GLOW[0], HERO_GLOW[1], HERO_GLOW[2]));
    }
    // the leader's tip crackle
    let tip = [-LEAD_X, LEAD_X].iter().fold(Extent::ZERO, |m, &x| m.union(zigzag_reach(0.0, -1.0, x, MEET, 0.3, true, 0.0)));
    e = e.union(tip.grow(crackle_margin(0.45).max(9.5)));
    // the channel strays from its chord and forks inside the box; the copies drift sideways
    let chord = |forks: bool| [-X0[1], X0[1]].iter().fold(Extent::ZERO, |m, &x| m.union(zigzag_reach(x, TOP, 0.0, -1.0, TRUNK_JAG, forks, 0.0)));
    let line = chord(false);
    let trunk = Extent::new(line.l + DRIFT[1], line.t, line.r + DRIFT[1], line.b);
    let bolt = trunk.union(chord(true).intersect(Extent::new(KEEP_X, -KEEP_Y[0], KEEP_X, KEEP_Y[1])));
    e = e.union(bolt.grow(stroke_margin(1.5, 0.5, 1.2)));
    // what a stroke throws up
    let up = -PI / 2.0;
    let slow = SPARK_V[0] * (0.65 + 0.35 * STROKES[2].1);
    let sparks = Fly::at(0.0, -2.0, SPARK_LIFE[1]).x(-SPARK_X, SPARK_X).polar([up - SPARK_SPREAD, up + SPARK_SPREAD], [slow, SPARK_V[1]]);
    let hot = Fly::at(0.0, -1.0, HOT_LIFE[1]).x(-HOT_X, HOT_X).polar([up - HOT_SPREAD, up + HOT_SPREAD], HOT_V);
    e = e.union(spark(&sparks, 0.0)).union(spark(&hot, 0.0));
    e = e.union(ember(&Fly::at(0.0, -2.0, EMBER_LIFE[1]).x(-EMBER_X, EMBER_X).speed([-EMBER_VX, EMBER_VX], [-EMBER_VY[1], -EMBER_VY[0]]), 1.0));
    e = e.union(grit(&Fly::at(0.0, -1.0, GRIT_LIFE[1]).x(-GRIT_X, GRIT_X).polar([up - GRIT_SPREAD, up + GRIT_SPREAD], GRIT_V), 0.0, 2.0));
    e = e.union(dust(&Fly::at(0.0, -1.0, DUST_LIFE[1]).x(-DUST_X, DUST_X).speed([-DUST_VX[1], DUST_VX[1]], [-DUST_VY[1], -DUST_VY[0]]), DUST_SIZE[1]));
    e = e.union(smoke(&Fly::at(0.0, -4.0, SMOKE_LIFE[1]).x(-SMOKE_X, SMOKE_X).speed([-SMOKE_VX, SMOKE_VX], [-SMOKE_VY[1], -SMOKE_VY[0]]), SMOKE_SIZE[1], false));
    e = e.union(smoke(&Fly::at(0.0, -2.0, LEAK_LIFE[1]).x(-LEAK_X, LEAK_X).speed([-LEAK_VX, LEAK_VX], [-LEAK_VY[1], -LEAK_VY[0]]), LEAK_SIZE[1], false));
    let shed = Fly::at(0.0, 0.0, MOTE_LIFE[1]).x(-trunk.l, trunk.r).y(-trunk.t, trunk.b).speed([-MOTE_VX, MOTE_VX], MOTE_VY);
    e.union(mote(&shed, MOTE_SIZE[1])).slack().geometry()
}

struct Branch {
    pts: Vec<[f64; 3]>,
    w: f64,
}

#[allow(clippy::too_many_arguments)]
fn grow(r: &Rng, out: &mut Vec<Branch>, mut x: f64, mut y: f64, mut a: f64, len: f64, w: f64, mut d: f64, depth: u32) {
    let mut pts = vec![[x, y, d]];
    let mut s = 0.0;
    while s < len {
        a += r.range(-0.32, 0.32);
        x += js::cos(a) * CRACK_STEP;
        y = clamp(y + js::sin(a) * 0.45, 0.0, CRACK_Y);
        d += CRACK_STEP;
        pts.push([x, y, d]);
        if depth < 2 && s > 3.0 && r.chance(0.09) {
            let a2 = a + r.sign() * r.range(0.5, 1.2);
            let l2 = (len - s) * r.range(0.3, 0.6);
            grow(r, out, x, y, a2, l2, w * 0.6, d, depth + 1);
        }
        s += CRACK_STEP;
    }
    out.push(Branch { pts, w });
}

// the cracks the strike splits in the floor: Lichtenberg branches lying on the floor's face
fn cracks(r: &Rng, n: usize, reach: f64) -> Vec<Branch> {
    let mut out = Vec::new();
    for i in 0..n {
        let x = r.range(-1.0, 1.0);
        let y = r.range(0.0, 1.0);
        let a = if i % 2 != 0 { r.range(-0.5, 0.7) } else { PI + r.range(-0.7, 0.5) };
        let len = reach * r.range(0.55, 1.0);
        grow(r, &mut out, x, y, a, len, 1.0, 0.0, 0);
    }
    out
}

// the sigil on the floor; near picks the near part, else the far one
fn sigil(p: &mut Painter, t: f64, c: &[u32], k: f64, near: bool, rx: f64) {
    let reveal = clamp01(t / 0.22);
    let spin = t * 0.8;
    let burnt = if t > S1 { t - S1 } else { -1.0 };
    if burnt > 0.45 {
        return;
    }
    let a0 = if burnt < 0.0 || burnt < 0.07 { 1.0 } else { 1.0 - (burnt - 0.07) / 0.38 };
    let hot = (0.0..0.07).contains(&burnt);
    let on = |a: f64| (js::sin(a) >= 0.0) == near;
    let from = |a: f64| (((((a - PI / 2.0) % TAU) + TAU + PI) % TAU) - PI).abs() / PI;
    for i in 0..22 {
        let a = (i as f64 / 22.0) * TAU + spin;
        if !on(a) || from(a) > reveal {
            continue;
        }
        for da in [0.0, 0.06, 0.12] {
            let x = js::cos(a + da) * rx;
            let y = js::sin(a + da) * rx * SY;
            let col = if hot {
                WHITE
            } else if near {
                if k > 0.7 {
                    c[6]
                } else {
                    c[5]
                }
            } else if k > 0.7 {
                c[4]
            } else {
                c[3]
            };
            p.dot(x, y, col, a0);
            if near {
                p.dot(x, y + 1.0, if hot { c[6] } else { c[2] }, a0);
            }
        }
        if i % 3 == 0 {
            p.glow(js::cos(a) * rx, js::sin(a) * rx * SY, SIGIL_GLOW, c[4], 0.3 * k * a0);
        }
    }
    for j in 0..4 {
        let a = spin * -0.5 + (j as f64 * TAU) / 4.0 + PI / 4.0;
        if !on(a) || reveal < 1.0 {
            continue;
        }
        p.line(
            js::cos(a) * (rx - SIGIL_RAY),
            js::sin(a) * (rx - SIGIL_RAY) * SY,
            js::cos(a) * (rx + SIGIL_RAY),
            js::sin(a) * (rx + SIGIL_RAY) * SY,
            if hot {
                WHITE
            } else if near {
                c[6]
            } else {
                c[4]
            },
            a0,
        );
    }
    if t > 0.3 {
        let mut a = 0.0;
        while a < TAU {
            if on(a) {
                p.dot(js::cos(a) * 14.0, js::sin(a) * 14.0 * SY, if hot { WHITE } else if near { c[4] } else { c[2] }, a0 * clamp01((t - 0.3) / 0.12));
            }
            a += 0.09;
        }
    }
    if near && burnt < 0.0 {
        let pulse = 0.6 + 0.4 * js::sin(t * (10.0 + 30.0 * k));
        p.px(0.0, 0.0, if k > 0.5 { WHITE } else { c[6] });
        for [dx, dy] in [[1.0, 0.0], [-1.0, 0.0], [0.0, -1.0]] {
            p.px(dx, dy, c[5]);
        }
        p.glow(0.0, -1.0, BEACON_R + BEACON_R * k, c[5], 0.3 + 0.4 * k * pulse);
    }
}

// keep forks on the canvas and above the floor
fn keep(b: Bolt) -> Bolt {
    let mut paths = Vec::new();
    for q in b.paths {
        let mut pts = Vec::new();
        for &pt in &q.pts {
            if pt[0].abs() > KEEP_X || pt[1] > KEEP_Y[1] || pt[1] < KEEP_Y[0] {
                break;
            }
            pts.push(pt);
        }
        if q.w >= 1.0 || pts.len() > 3 {
            let w = q.w;
            paths.push(Path { w, pts: if w >= 1.0 { q.pts } else { pts } });
        }
    }
    Bolt { paths }
}

struct Now {
    i: usize,
    k_s: f64,
    a: f64,
    k: f64,
}

struct Strike {
    c: Vec<u32>,
    r: Rng,
    ps: Particles,
    hot: Particles,
    lights: Lights,
    x0: f64,
    bolts: Vec<Bolt>,
    tree: Vec<Branch>,
    gone: Vec<f64>,
    t: f64,
    struck: i32,
    seed: f64,
    reach: f64,
    rx: f64,
    dark: f64,
    flash: f64,
    n_sparks: f64,
    n_embers: f64,
    n_grit: f64,
    n_dust: usize,
    n_smoke: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let seed = o.num("seed");
    let r = Rng::new(seed);
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(o.ramp("sparks")), ..Default::default() });
    let hot = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), ..Default::default() });
    let lights = Lights::new();
    let x0 = r.range(X0[0], X0[1]) * if r.chance(0.5) { 1.0 } else { -1.0 };
    let main = keep(zigzag(&r, x0, TOP, 0.0, -1.0, TRUNK_JAG, TRUNK_FORKS, 1.0, 0.0));
    let trunk = main.paths[0].pts.clone();
    let drift = |dx: f64| move |x: f64, y: f64| [x + dx * js::sin((PI * y) / TOP), y];
    let tb = Bolt { paths: vec![Path { pts: trunk, w: 1.0 }] };
    let b1 = bend(&tb, drift(DRIFT[0]));
    let b2 = bend(&tb, drift(DRIFT[1]));
    let bolts = vec![main, b1, b2];
    let reach = o.num("reach");
    let tree = cracks(&r, o.num("cracks") as usize, reach);
    let last_t = STROKES[STROKES.len() - 1].0;
    // the spent channel breaks up from the top down, each piece at its own moment
    let gone = bolts[STROKES.len() - 1].paths[0]
        .pts
        .iter()
        .enumerate()
        .map(|(i, &[_, y])| last_t + 0.25 + 0.75 * (0.55 * rand!(seed, i, 5) + 0.45 * (1.0 - y / TOP)))
        .collect();
    Box::new(Strike {
        c,
        r,
        ps,
        hot,
        lights,
        x0,
        bolts,
        tree,
        gone,
        t: 0.0,
        struck: -1,
        seed,
        reach,
        rx: o.num("sigil"),
        dark: o.num("dark"),
        flash: o.num("flash"),
        n_sparks: o.num("strike_sparks"),
        n_embers: o.num("embers"),
        n_grit: o.num("grit"),
        n_dust: o.num("dust") as usize,
        n_smoke: o.num("smoke"),
    })
}

impl Strike {
    fn chan(&self, i: usize) -> &[[f64; 2]] {
        &self.bolts[i].paths[0].pts
    }
    fn now(&self) -> Option<Now> {
        let t = self.t;
        for i in (0..STROKES.len()).rev() {
            let (st, sk) = STROKES[i];
            if t >= st {
                return Some(Now { i, k_s: sk, a: t - st, k: level(t - st) * sk });
            }
        }
        None
    }
    fn charge(&self) -> f64 {
        js::pow(clamp01(self.t / S1), 1.5)
    }
    fn heat_at(&self) -> f64 {
        if self.struck < 0 {
            return 0.0;
        }
        let t = self.t;
        let v: Vec<f64> = STROKES[..self.struck as usize + 1].iter().map(|&(st, sk)| sk * js::pow(clamp01(1.0 - (t - st) / 1.6), 1.4)).collect();
        js::max_n(&v)
    }
}

impl Sim for Strike {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let (c, r, t, seed) = (&self.c, &self.r, self.t, self.seed);
        let dust = hex("#6e6382");
        let ash = hex("#5b5566");
        let (n_sparks, n_embers, n_grit, n_dust, n_smoke) = (self.n_sparks, self.n_embers, self.n_grit, self.n_dust, self.n_smoke);
        let stone = ramp(&["#655b7a", "#4a4263", "#342d45"]);
        for (i, &(st, k)) in STROKES.iter().enumerate() {
            if self.struck >= i as i32 || t < st {
                continue;
            }
            self.struck = i as i32;
            self.lights.add(0.0, LIGHT_BIG[0], LIGHT_BIG[1], c[4], LIGHT_BIG[2] * k, 0.4);
            self.lights.add(0.0, LIGHT_SMALL[0], LIGHT_SMALL[1], WHITE, LIGHT_SMALL[2] * k, 0.1);
            let mut j = 0.0;
            while j < js::round(n_sparks * k) {
                let a = -PI / 2.0 + r.range(-SPARK_SPREAD, SPARK_SPREAD);
                let sp = r.range(SPARK_V[0], SPARK_V[1]) * (0.65 + 0.35 * k);
                let x = r.range(-SPARK_X, SPARK_X);
                let life = r.range(SPARK_LIFE[0], SPARK_LIFE[1]);
                self.ps.spawn(P::SPARK, x, -2.0, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
                j += 1.0;
            }
            let mut j = 0.0;
            while j < js::round(12.0 * k) {
                let a = -PI / 2.0 + r.range(-HOT_SPREAD, HOT_SPREAD);
                let sp = r.range(HOT_V[0], HOT_V[1]);
                let x = r.range(-HOT_X, HOT_X);
                let life = r.range(HOT_LIFE[0], HOT_LIFE[1]);
                self.hot.spawn(P::SPARK, x, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
                j += 1.0;
            }
            let mut j = 0.0;
            while j < js::round(n_embers * k) {
                let x = r.range(-EMBER_X, EMBER_X);
                let vx = r.range(-EMBER_VX, EMBER_VX);
                let vy = -r.range(EMBER_VY[0], EMBER_VY[1]);
                let life = r.range(EMBER_LIFE[0], EMBER_LIFE[1]);
                self.hot.spawn(P::EMBER, x, -2.0, vx, vy, life, WHITE, 1.0, 0.0, 0);
                j += 1.0;
            }
            let mut j = 0.0;
            while j < js::round(n_grit * k) {
                let a = -PI / 2.0 + r.range(-GRIT_SPREAD, GRIT_SPREAD);
                let sp = r.range(GRIT_V[0], GRIT_V[1]);
                let x = r.range(-GRIT_X, GRIT_X);
                let life = r.range(GRIT_LIFE[0], GRIT_LIFE[1]);
                let col = r.pick(&stone);
                let size = if r.chance(0.35) { 2.0 } else { 1.0 };
                self.ps.spawn(P::GRIT, x, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, col, size, 0.0, 0);
                j += 1.0;
            }
            for _ in 0..n_dust {
                let x = r.range(-DUST_X, DUST_X);
                let vx = r.sign() * r.range(DUST_VX[0], DUST_VX[1]);
                let vy = -r.range(DUST_VY[0], DUST_VY[1]);
                let life = r.range(DUST_LIFE[0], DUST_LIFE[1]);
                let size = r.range(DUST_SIZE[0], DUST_SIZE[1]);
                self.ps.spawn(P::DUST, x, -1.0, vx, vy, life, dust, size, 0.0, 0);
            }
            let mut j = 0.0;
            while j < js::round(n_smoke * k) {
                let x = r.range(-SMOKE_X, SMOKE_X);
                let vx = r.range(-SMOKE_VX, SMOKE_VX);
                let vy = -r.range(SMOKE_VY[0], SMOKE_VY[1]);
                let life = r.range(SMOKE_LIFE[0], SMOKE_LIFE[1]);
                let col = mix(ash, c[2], 0.3);
                let size = r.range(SMOKE_SIZE[0], SMOKE_SIZE[1]);
                let delay = r.range(0.05, 0.25);
                self.ps.spawn(P::SMOKE, x, -4.0, vx, vy, life, col, size, delay, 0);
                j += 1.0;
            }
        }
        if self.struck >= 0 && t < 1.7 && r.chance(6.0 * dt) {
            let x = r.range(-LEAK_X, LEAK_X);
            let vx = r.range(-LEAK_VX, LEAK_VX);
            let vy = -r.range(LEAK_VY[0], LEAK_VY[1]);
            let life = r.range(LEAK_LIFE[0], LEAK_LIFE[1]);
            let size = r.range(LEAK_SIZE[0], LEAK_SIZE[1]);
            self.ps.spawn(P::SMOKE, x, -2.0, vx, vy, life, 0, size, 0.0, 0);
        }
        let end = &self.bolts[STROKES.len() - 1].paths[0].pts;
        for i in 0..self.gone.len().saturating_sub(1) {
            if self.gone[i] <= t && self.gone[i] > t - dt && rand!(seed, i, 6) < 0.5 {
                let [x, y] = end[i];
                let vx = r.range(-MOTE_VX, MOTE_VX);
                let vy = r.range(MOTE_VY[0], MOTE_VY[1]);
                let life = r.range(MOTE_LIFE[0], MOTE_LIFE[1]);
                let col = if r.chance(0.5) { c[5] } else { c[4] };
                let size = r.range(MOTE_SIZE[0], MOTE_SIZE[1]);
                self.ps.spawn(P::MOTE, x, y, vx, vy, life, col, size, 0.0, 0);
            }
        }
        self.ps.update(dt);
        self.hot.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        // the scene darkens a beat before the strike
        let dark = self.dark * smooth(0.46, 0.66, t) * (1.0 - smooth(S1 - 0.01, S1 + 0.02, t));
        if dark > 0.01 {
            let night = hex("#04030a");
            for yi in DARK_Y[0]..DARK_Y[1] {
                let y = yi as f64;
                for xi in -(W as i32)..(W as i32) {
                    let x = xi as f64;
                    let d = js::hypot(x / W, (y - DARK_C[0]) / DARK_C[1]);
                    let a = dark * (1.0 - smooth(0.55, 1.0, d));
                    if a > 0.01 {
                        p.blend(x + 0.5, y + 0.5, night, a);
                    }
                }
            }
        }
        sigil(p, t, c, self.charge(), false, self.rx);
        // the cracks
        if self.struck >= 0 {
            let s = self.now().unwrap();
            let front = self.reach * ease::out_cubic(clamp01((t - S1) / 0.35));
            let t0 = self.heat_at();
            let fade = 1.0 - smooth(2.3, 2.95, t);
            let elec = if s.a < 0.14 { s.k_s * (1.0 - s.a / 0.14) } else { 0.0 };
            for br in &self.tree {
                for &[x, y, d] in &br.pts {
                    if d > front {
                        break;
                    }
                    let q = d / self.reach;
                    let n = rand!(js::round(x * 2.0), js::round(y * 2.0), 9);
                    let fresh = d > front - 6.0 && front < self.reach;
                    let tt = t0 * (1.15 - q) * (if br.w < 1.0 { 0.8 } else { 1.0 }) - n * 0.25;
                    let col = if fresh || (elec > 0.3 && n < 0.85) {
                        if q < 0.5 {
                            WHITE
                        } else {
                            c[6]
                        }
                    } else {
                        let h = heat(tt);
                        if h != 0 {
                            h
                        } else {
                            *SOOT2
                        }
                    };
                    p.dot(x, y + 1.0, *SOOT, fade);
                    p.dot(x, y, col, fade);
                    if br.w >= 1.0 && d < 9.0 {
                        p.dot(x, y + 2.0, *SOOT, fade);
                    }
                    let every = (js::i32(js::round(d)) & 3) == 0;
                    if (fresh || elec > 0.3) && every {
                        p.glow(x, y, CRACK_GLOW, c[5], 0.4);
                    } else if tt > 0.2 && every {
                        p.glow(x, y, 5.0, col, 0.2 * tt);
                    }
                }
            }
            scorch(p, 0.0, 0.0, SCORCH_R, t0, fade, None);
            if t0 > 0.0 {
                p.glow(0.0, -2.0, SCORCH_GLOW, heat(0.55), 0.3 * t0);
            }
        }
        p.on(Layer::Base);
        self.ps.draw(p, Some(Pass::Back));
        self.hot.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let s = self.now();
        let (c, t, seed) = (&self.c, self.t, self.seed);
        let f = (t * 30.0 + 1e-4).floor();
        let k = self.charge();
        sigil(p, t, c, k, true, self.rx);
        // static rising off the charging sigil
        if t > 0.15 && t < S1 {
            let r = rng!(seed, 61, f);
            let mut i = 0.0;
            while i < js::round(1.0 + 4.0 * k) {
                let a = r.range(0.0, TAU);
                let x = js::cos(a) * self.rx;
                let y = js::sin(a) * self.rx * SY;
                let x1 = x + r.range(-STATIC_X, STATIC_X);
                let y1 = y - r.range(STATIC_RISE[0], STATIC_RISE[1]) * (0.6 + k);
                let b = zigzag(&r, x, y, x1, y1, 0.45, 0.3, 1.0, 0.0);
                crackle(p, &b, 0.45 + 0.4 * k, c, 0.3, 1.0);
                i += 1.0;
            }
            p.glow(0.0, -2.0, CHARGE_GLOW, c[4], 0.12 + 0.3 * k);
        }
        // the stepped leader feels down from above; a streamer climbs out of the sigil to meet it
        if (LEAD0..S1).contains(&t) {
            let u = clamp01((t - LEAD0) / (S1 - LEAD0));
            let st = js::min(STEPS, (u * STEPS).floor() + 1.0);
            let fresh = 1.0 - ((u * STEPS) % 1.0);
            let reach = TOP + (MEET - TOP) * js::pow(st / STEPS, 1.2);
            let prev = TOP + (MEET - TOP) * js::pow((st - 1.0) / STEPS, 1.2);
            for q in &self.bolts[0].paths {
                let tk = q.w >= 1.0;
                for i in 0..q.pts.len() - 1 {
                    let [ax, ay] = q.pts[i];
                    let [bx, by] = q.pts[i + 1];
                    if by > reach {
                        if ay <= reach && i > 0 {
                            p.px(ax, ay, WHITE);
                            p.glow(ax, ay, 7.0, c[5], 0.5 * fresh + 0.15);
                        }
                        break;
                    }
                    let young = by > prev;
                    let col = if young {
                        if fresh > 0.4 {
                            if tk {
                                c[6]
                            } else {
                                c[5]
                            }
                        } else {
                            c[4]
                        }
                    } else if tk {
                        c[3]
                    } else {
                        c[2]
                    };
                    p.line(ax, ay, bx, by, col, 1.0);
                    if i % 4 == 0 && ay > TOP + 14.0 {
                        p.glow(ax, ay, if young { 8.0 } else { 5.0 }, c[4], if young { 0.3 * fresh + 0.1 } else { 0.12 });
                    }
                }
            }
            if t > 0.62 {
                let h = -MEET * ease::out_quad((t - 0.62) / (S1 - 0.62));
                let r = rng!(seed, 77, f);
                let x1 = r.range(-LEAD_X, LEAD_X);
                let b = zigzag(&r, 0.0, -1.0, x1, -js::max(3.0, h), 0.3, 0.3, 1.0, 0.0);
                let tip = *b.paths[0].pts.last().unwrap();
                crackle(p, &b, 0.85, c, 0.45, 1.0);
                p.px(tip[0], tip[1], WHITE);
                p.glow(tip[0], tip[1], 9.0, c[5], 0.5);
            }
        }
        // the strokes, the dart that runs down the channel before each flicker, the channel cooling and crumbling
        let next = STROKES.iter().position(|q| q.0 > t);
        let last_t = STROKES[STROKES.len() - 1].0;
        if let Some(ni) = next.filter(|&ni| ni != 0 && t > STROKES[ni].0 - 0.06) {
            let tr = self.chan(ni);
            let u = (t - (STROKES[ni].0 - 0.06)) / 0.06;
            let i1 = (u * tr.len() as f64).floor();
            trace(p, tr, c[3], 1.0, 0.0, tr.len() as f64 - 1.0);
            trace(p, tr, c[6], 1.0, i1 - 18.0, i1);
            let mut i = js::max(0.0, i1 - 18.0);
            while i < js::min(tr.len() as f64, i1) {
                let pt = tr[i as usize];
                if pt[1] > TOP + 14.0 {
                    p.glow(pt[0], pt[1], 9.0, c[4], 0.35);
                }
                i += 4.0;
            }
        } else if let Some(s) = s.as_ref().filter(|s| s.k > 0.0) {
            let hero = s.i == 0 && s.a < 1.0 / 30.0;
            let core = if s.k > 0.6 {
                if hero {
                    1.2
                } else {
                    0.8
                }
            } else {
                0.0
            };
            stroke(p, &self.bolts[s.i], s.k, c, if s.i == 0 { 1.5 } else { 1.2 }, &StrokeOpts { hero, core, min_y: Some(TOP + 14.0), ..StrokeOpts::default() });
            let r = BALL * s.k;
            p.circle(0.0, -1.0, r + 1.5, c[2], 1.0);
            p.circle(0.0, -1.0, r + 0.5, c[5], 1.0);
            p.circle(0.0, -1.0, r * 0.65, WHITE, 1.0);
            if s.a < 0.07 {
                sparkle(p, 0.0, -2.0, js::round(SPARKLE * s.k * (1.0 - s.a / 0.07)), c[6], c[4], 0.25);
            }
            p.glow(0.0, FLASH[0], FLASH[1], c[3], self.flash * s.k);
            p.glow(0.0, CORE_GLOW[0], CORE_GLOW[1], c[5], CORE_GLOW[2] * s.k);
            if hero {
                p.glow(self.x0 * 0.5, HERO_GLOW[0], HERO_GLOW[1], c[3], HERO_GLOW[2]);
            }
        } else if let Some(s) = &s {
            let crumble = s.i == STROKES.len() - 1;
            let cool = clamp01((s.a - 0.23) / 0.45);
            let tr = self.chan(s.i);
            for i in 0..tr.len() - 1 {
                if crumble && t >= self.gone[i] {
                    continue;
                }
                let h = if crumble { 1.0 - clamp01((t - last_t - 0.23) / (self.gone[i] - last_t - 0.23)) } else { 1.0 - cool };
                p.line(
                    tr[i][0],
                    tr[i][1],
                    tr[i + 1][0],
                    tr[i + 1][1],
                    if h > 0.7 {
                        c[5]
                    } else if h > 0.4 {
                        c[4]
                    } else if h > 0.15 {
                        c[3]
                    } else {
                        c[2]
                    },
                    1.0,
                );
                if i % 6 == 0 && h > 0.3 && tr[i][1] > TOP + 14.0 {
                    p.glow(tr[i][0], tr[i][1], 6.0, c[4], 0.15 * h);
                }
            }
        }
        // arcs crawl out along the cracks as they split, and again with every flicker
        if let Some(s) = s.as_ref().filter(|s| s.a < 0.4) {
            let r = rng!(seed, 91, f);
            let run = if s.i == 0 { self.reach * ease::out_cubic(clamp01(s.a / 0.35)) } else { self.reach * clamp01(s.a / 0.22) };
            for br in &self.tree {
                if br.w < 1.0 || r.next() < 0.3 {
                    continue;
                }
                let j1 = br.pts.iter().position(|pt| pt[2] > run).unwrap_or(br.pts.len());
                let j0 = js::max(0.0, j1 as f64 - r.int(7.0, 13.0)) as usize;
                let pts: Vec<[f64; 2]> = br.pts[j0..j1]
                    .iter()
                    .map(|&[x, y, _]| {
                        let nx = x + r.range(-ARC_JIT, ARC_JIT);
                        [nx, y - ARC_LIFT - r.range(0.0, ARC_LIFT_VAR)]
                    })
                    .collect();
                if pts.len() > 1 {
                    crackle(p, &Bolt { paths: vec![Path { pts, w: 1.0 }] }, 0.9 * (1.0 - s.a / 0.4) + 0.1, c, 0.35, 1.0);
                }
            }
        }
        self.ps.draw(p, Some(Pass::Front));
        self.hot.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
