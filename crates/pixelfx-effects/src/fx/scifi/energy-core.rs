// The plasma ball (a lit rim, filaments from a white-hot heart, motes riding round it, zaps that spark where
// they land) follows Sprite Fusion's open-source energy orb (https://www.spritefusion.com/pixel-art-vfx/energy),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{arc_grow, bolt_dev, since, stroke_arc, Ghosts, GhostsOpts};
use pixelfx::core::bounds::{box_reach, glow_reach, halo_reach, mote, reach, rect, spark, Fly};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;
use std::sync::Arc;

const D: f64 = 2.4;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Energy core",
        desc: "A plasma core beating in a steel cage: it swells and throws a shock ring on each beat, two tilted rings orbit it, and arcs jump to the bars and spark.",
        tags: &["scifi", "reactor", "core", "power", "plasma", "machine", "prop", "ground", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#1a0516", "#3d0a33", "#701560", "#b0228f", "#f53cd1", "#ff86e6", "#ffd2f6", "#ffffff"],
            "metal": ["#0e0d14", "#1e1c27", "#312e3e", "#4b4759", "#6f6a82", "#9d98b0"],
            "core": 11,
            "swell": 1,
            "bars": 6,
            "rings": 2,
            "arcs": 1,
            "sparks": 5,
            "motes": 12,
            "core_glow": 1,
            "cage_glow": 1,
            "arcs_glow": 1,
            "seed": 35
        }"##,
        steps: &[("swell", Step::Num(0.05)), ("arcs", Step::Num(0.05))],
        controls: &[
            Control { key: "core", label: "Core size", group: "Core", help: "How big the plasma core is.", kind: ControlKind::Num { min: 6.0, max: 15.0, step: 1.0 } },
            Control { key: "swell", label: "Beat swell", group: "Core", help: "How much the core swells on each heartbeat.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.05 } },
            Control { key: "motes", label: "Beat motes", group: "Core", help: "Motes thrown off the core on each thump.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control::glow("core_glow", "Core"),
            Control { key: "bars", label: "Cage bars", group: "Cage", help: "Steel bars round the core.", kind: ControlKind::Count { min: 3, max: 12 } },
            Control { key: "rings", label: "Orbit rings", group: "Cage", help: "Tilted rings orbiting the core.", kind: ControlKind::Count { min: 0, max: 2 } },
            Control::glow("cage_glow", "Cage"),
            Control { key: "arcs", label: "Arc rate", group: "Arcs", help: "How often arcs jump from the core to the bars.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control { key: "sparks", label: "Arc sparks", group: "Arcs", help: "Sparks thrown where an arc lands.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control::glow("arcs_glow", "Arcs"),
            Control { key: "palette", label: "Plasma colours", group: "Colour", help: "Ramp of the plasma, dark to white-hot.", kind: ControlKind::Palette },
            Control { key: "metal", label: "Steel colours", group: "Colour", help: "Ramp of the steel cage and plinth.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const CY: f64 = -36.0;
const RC: f64 = 24.0;
const TOPY: f64 = -64.0;
const BOTY: f64 = -9.0;
const SLOT: f64 = 0.1;
// two heartbeats a loop, each a strong thump and a softer echo
const BEATS: [(f64, f64, bool); 4] = [(0.05, 1.0, true), (0.25, 0.5, false), (1.25, 1.0, true), (1.45, 0.5, false)];

// what the beat swells the core by, and the box the sparks and motes are kept in (a spark trails `TRAIL` behind)
const SWELL_K: f64 = 0.14;
const GHOST_BOX: [f64; 4] = [-54.0, -98.0, 54.0, 11.0];
const TRAIL: f64 = 9.5;
// the arcs: where on a bar they land, jag, depth, how far inside the bar, weight; their forks
const ARC_TY: [f64; 2] = [TOPY + 8.0, BOTY - 6.0];
const ARC_JAG: f64 = 0.3;
const ARC_DEPTH: f64 = 4.0;
const ARC_END: f64 = 1.5;
const ARC_W: f64 = 1.0;
const FORK_LEN: f64 = 7.0;
const FORK_JAG: f64 = 0.35;
const FORK_DEPTH: f64 = 3.0;
const FORK_W: f64 = 0.6;
// the sparks where an arc lands (spread, speed, life, kick up) and the motes of a thump (speed, life, size)
const ARC_SPARK_SPREAD: f64 = 1.2;
const ARC_SPARK_V: [f64; 2] = [60.0, 170.0];
const ARC_SPARK_LIFE: [f64; 2] = [0.2, 0.5];
const ARC_SPARK_KICK: f64 = 40.0;
const MOTE_V: [f64; 2] = [40.0, 110.0];
const MOTE_LIFE: [f64; 2] = [0.25, 0.5];
const MOTE_SIZE: f64 = 0.7;
// the plinth (box, the floor light's y, radius, strength at rest and per pulse), the cage hoops' depth, the cap (half
// width, height)
const PLINTH: [f64; 4] = [-30.0, -10.0, 30.0, 2.0];
const PLINTH_Y: f64 = -8.0;
const PLINTH_GLOW: [f64; 3] = [26.0, 0.25, 0.3];
const HOOP_DEPTH: f64 = 4.0;
const CAP: [f64; 2] = [15.0, 7.0];
// a thump's shock ring (reach past the core, thickness)
const SHOCK: [f64; 2] = [34.0, 3.0];
// the pixels that can sit within one block of the halo's cells: the core's body, the shock ring, an arc's body, a
// spark's line, a mote, a status light, bead or emitter
const CORE_PX: f64 = 500.0;
const SHOCK_PX: f64 = 120.0;
const ARC_PX: f64 = 30.0;
const SPARK_PX: f64 = 10.0;
const MOTE_PX: f64 = 4.0;
const CAGE_PX: f64 = 8.0;

// the plinth and its floor light, the cage (hoops, with the bars inside them), the cap, the core at its biggest beat and
// its shock ring, the rings, the arcs (a bolt strays `bolt_dev` from its chord, a fork starts anywhere on one), the
// sparks and motes (which the ghost box keeps in) and what throws light of them
fn extent(o: &Opts) -> Extent {
    let (r0, cg, kg, ag) = (o.num("core"), o.num("core_glow"), o.num("cage_glow"), o.num("arcs_glow"));
    let rb = r0 * (1.0 + SWELL_K * o.num("swell"));
    let ghost = Extent::new(-GHOST_BOX[0], -GHOST_BOX[1], GHOST_BOX[2], GHOST_BOX[3]).grow(TRAIL);
    let chord = js::max(0.0, js::hypot(RC, js::max((ARC_TY[0] - CY).abs(), (ARC_TY[1] - CY).abs())) - r0);
    let fork = FORK_LEN + bolt_dev(FORK_LEN, FORK_JAG, FORK_DEPTH) + arc_grow(FORK_W);
    let arcs = rect([-RC, RC], ARC_TY).grow(bolt_dev(chord, ARC_JAG, ARC_DEPTH) + js::max(arc_grow(ARC_W), fork));
    let core = box_reach(-rb - 2.0, CY - rb - 2.0, rb + 2.0, CY + rb + 2.0);
    let shock = reach(0.0, CY, r0 + SHOCK[0] + 1.0);
    let cap = box_reach(-CAP[0], TOPY - CAP[1], CAP[0], TOPY);
    let mut e = box_reach(PLINTH[0], PLINTH[1], PLINTH[2], PLINTH[3])
        // the plinth's floor light has no drawn source: it follows the core's glow
        .union(glow_reach(0.0, PLINTH_Y, PLINTH_GLOW[0], (PLINTH_GLOW[1] + PLINTH_GLOW[2]) * cg))
        .union(rect([-RC, RC], [TOPY - HOOP_DEPTH - 1.0, BOTY + HOOP_DEPTH + 1.0]).grow(2.0))
        .union(cap)
        .union(halo_reach(cap, CAGE_PX, kg))
        .union(halo_reach(box_reach(PLINTH[0], -4.0, PLINTH[2], -2.0), CAGE_PX, kg))
        .union(core)
        .union(halo_reach(core, CORE_PX, cg))
        .union(shock)
        .union(halo_reach(shock, SHOCK_PX, cg))
        .union(arcs)
        .union(halo_reach(arcs, ARC_PX, ag));
    for rg in RINGS.iter().take(o.num("rings") as usize) {
        let ring = reach(0.0, CY, rg.r + 1.0);
        e = e.union(ring).union(halo_reach(ring, CAGE_PX, kg));
    }
    let sparks = spark(&Fly::over([-RC, RC], ARC_TY, [0.0; 2], [0.0; 2], ARC_SPARK_LIFE[1]).polar([-PI, PI], ARC_SPARK_V).push([0.0; 2], [-ARC_SPARK_KICK; 2]), 0.0);
    let motes = mote(&Fly::over([-r0, r0], [CY - r0, CY + r0], [0.0; 2], [0.0; 2], MOTE_LIFE[1]).polar([0.0, TAU], MOTE_V), MOTE_SIZE);
    let (sparks, motes) = (sparks.intersect(ghost), motes.intersect(ghost));
    e.union(sparks).union(halo_reach(sparks, SPARK_PX, ag)).union(motes).union(halo_reach(motes, MOTE_PX, cg))
}

fn ns() -> f64 {
    js::round(D / SLOT)
}
fn env(a: f64) -> f64 {
    if a < 0.03 {
        a / 0.03
    } else {
        js::exp(-(a - 0.03) / 0.12)
    }
}
fn pulse_at(t: f64) -> f64 {
    BEATS.iter().fold(0.0, |m, &(b, k, _)| js::max(m, k * env(since(t, b, D))))
}

// the cage's bars round the core: x, depth (> 0 in front)
#[derive(Clone, Copy)]
struct Bar {
    x: f64,
    z: f64,
}
fn bars(n: usize) -> Vec<Bar> {
    (0..n)
        .map(|i| {
            let a = (i as f64 / n as f64) * TAU + PI / n as f64;
            Bar { x: RC * js::sin(a), z: js::cos(a) }
        })
        .collect()
}

// a point on an orbiting ring, tilted and turning: [x, y, depth]
fn ring_pt(r: f64, tilt: f64, spin: f64, a: f64) -> [f64; 3] {
    let x = r * js::cos(a);
    let z0 = r * js::sin(a);
    let y = -z0 * js::sin(tilt);
    let z = z0 * js::cos(tilt);
    [x * js::cos(spin) + z * js::sin(spin), CY - y, -x * js::sin(spin) + z * js::cos(spin)]
}
struct RingDef {
    r: f64,
    tilt: f64,
    spin: fn(f64) -> f64,
}
const RINGS: [RingDef; 2] = [RingDef { r: 17.0, tilt: 1.15, spin: |t| TAU * (t / D) }, RingDef { r: 19.0, tilt: -0.9, spin: |t| -TAU * 2.0 * (t / D) + 1.0 }];

struct ArcDef {
    s: f64,
    path: Vec<[f64; 2]>,
    fk: Vec<Vec<[f64; 2]>>,
}

// the arcs and the ghosts, worked out from the seed (JS caches them per seed and palette)
fn setup(o: &Opts, c: &[u32]) -> (Vec<ArcDef>, Ghosts) {
    let rn = Rng::new(o.num("seed"));
    let mut g = Ghosts::new(D, GhostsOpts { ground: Some(Arc::new(|_| 0.0)), sparks: Some(vec![WHITE, c[6], c[5], c[4]]), haze: Some(c[5]), box_: Some(GHOST_BOX) });
    // the arcs' sparks are the arcs', the thumps' motes the core's
    g.ps.glow[P::SPARK as usize] = o.num("arcs_glow");
    g.ps.glow[P::MOTE as usize] = o.num("core_glow");
    let r0 = o.num("core");
    let front: Vec<Bar> = bars(o.num("bars") as usize).into_iter().filter(|b| b.z > -0.2).collect();
    // arcs: each slot of the loop may fire one or two, more just after a thump
    let mut arcs = Vec::new();
    let mut s = 0.0;
    while s < ns() {
        let ts = s * SLOT;
        let hot = BEATS.iter().any(|&(b, _, strong)| strong && since(ts, b, D) < 0.16);
        for _ in 0..(if hot { 2 } else { 1 }) {
            if !hot && !rn.chance(0.4 * o.num("arcs")) {
                continue;
            }
            let bar = rn.pick(&front);
            let ty = rn.range(ARC_TY[0], ARC_TY[1]);
            let ang = js::atan2(ty - CY, bar.x);
            let sx = js::cos(ang) * r0;
            let sy = CY + js::sin(ang) * r0;
            let path = bolt(&rn, sx, sy, bar.x - js::sign(bar.x) * ARC_END, ty, ARC_JAG, ARC_DEPTH);
            let count = rn.int(0.0, 1.0);
            let fk = forks(&rn, &path, ForkOpts { count, len: FORK_LEN, jag: FORK_JAG, ..ForkOpts::default() });
            arcs.push(ArcDef { s, path, fk });
            for _ in 0..o.num("sparks") as usize {
                let a = js::atan2(ty - sy, bar.x - sx) + PI + rn.range(-ARC_SPARK_SPREAD, ARC_SPARK_SPREAD);
                let sp = rn.range(ARC_SPARK_V[0], ARC_SPARK_V[1]);
                let life = rn.range(ARC_SPARK_LIFE[0], ARC_SPARK_LIFE[1]);
                g.add(ts, P::SPARK, bar.x, ty, js::cos(a) * sp, js::sin(a) * sp - ARC_SPARK_KICK, life, WHITE, 1.0, 0);
            }
        }
        s += 1.0;
    }
    // each thump throws motes off the core
    for &(b, _, strong) in &BEATS {
        if !strong {
            continue;
        }
        for _ in 0..o.num("motes") as usize {
            let a = rn.range(0.0, TAU);
            let sp = rn.range(MOTE_V[0], MOTE_V[1]);
            let life = rn.range(MOTE_LIFE[0], MOTE_LIFE[1]);
            let col = rn.pick(&[WHITE, c[6], c[5]]);
            g.add(b + 0.02, P::MOTE, js::cos(a) * r0, CY + js::sin(a) * r0, js::cos(a) * sp, js::sin(a) * sp, life, col, MOTE_SIZE, 0);
        }
    }
    (arcs, g)
}

// the plinth on the floor: a steel drum with a lit top and a row of status lights
fn plinth(p: &mut Painter, c: &[u32], h: &[u32], t: f64, pulse: f64, cage: f64, core: f64) {
    p.shade(PLINTH[0], PLINTH[1], PLINTH[2], PLINTH[3], |x, y, out| {
        let top = js::pow(x / 29.0, 2.0) + js::pow((y + 7.0) / 4.0, 2.0) <= 1.0;
        let side = x.abs() <= 29.0 && y > -7.0 && y <= 0.0;
        if !top && !side {
            return 0;
        }
        if top {
            out.c = if js::pow(x / 29.0, 2.0) + js::pow((y + 7.0) / 4.0, 2.0) > 0.82 {
                h[0]
            } else if y < -8.0 {
                h[5]
            } else if x < 0.0 {
                h[4]
            } else {
                h[3]
            };
        } else {
            out.c = if x.abs() > 28.0 || y == 0.0 {
                h[0]
            } else if y == -6.0 {
                h[4]
            } else if x < -14.0 {
                h[3]
            } else if x > 14.0 {
                h[1]
            } else {
                h[2]
            };
        }
        0
    });
    p.glowing(cage, |p| {
        for i in 0..7 {
            let fi = i as f64;
            let x = -18.0 + fi * 6.0;
            let k = 0.5 + 0.5 * js::cos(TAU * (2.0 * (t / D) - fi / 7.0));
            p.glowing(if k > 0.6 { 1.0 } else { 0.0 }, |p| p.px(x, -3.0, if k > 0.75 { WHITE } else if k > 0.4 { c[5] } else { c[2] }));
        }
    });
    // the floor light of the plinth has no drawn source: the core's glow
    p.glow(0.0, PLINTH_Y, PLINTH_GLOW[0], c[4], (PLINTH_GLOW[1] + PLINTH_GLOW[2] * pulse) * core);
}

// a cage bar: steel, lit on the face toward the core
fn bar_draw(p: &mut Painter, b: &Bar, c: &[u32], h: &[u32], pulse: f64, back: bool) {
    let lit = if back {
        c[3]
    } else if pulse > 0.5 {
        c[6]
    } else {
        c[5]
    };
    let inward = -js::sign(b.x);
    let mut y = TOPY + 2.0;
    while y < BOTY {
        for i in -1..=1 {
            let fi = i as f64;
            let face = fi == inward;
            p.px(
                b.x + fi,
                y,
                if back {
                    if face { lit } else { h[1] }
                } else if face {
                    lit
                } else if i == 0 {
                    h[3]
                } else {
                    h[1]
                },
            );
        }
        y += 1.0;
    }
}

// the cage's rings top and bottom: the far half or the near half of a steel hoop
#[allow(clippy::too_many_arguments)]
fn hoop(p: &mut Painter, y: f64, rx: f64, h: &[u32], c: &[u32], near: bool, pulse: f64) {
    let n = (rx * 8.0).ceil();
    let mut i = 0.0;
    while i < n {
        let g = (i / n) * TAU;
        let s = js::sin(g);
        if (s >= 0.0) == near {
            let x = js::cos(g) * rx;
            let yy = y + s * HOOP_DEPTH;
            p.px(x, yy, if near { if s > 0.6 { h[4] } else { h[3] } } else { h[1] });
            p.px(x, yy + 1.0, if near { h[1] } else { h[0] });
            if near && s < 0.3 {
                p.px(x, yy - 1.0, if pulse > 0.5 { c[5] } else { c[3] });
            }
        }
        i += 1.0;
    }
}

// the core: dark plasma held in a hard rim, thin bright bands churning round a white-hot heart, filaments
// flickering out from it; a thump floods it with light
fn core(p: &mut Painter, t: f64, c: &[u32], r: f64, pulse: f64, seed: f64) {
    let ph = t / D;
    p.shade(-r - 2.0, CY - r - 2.0, r + 2.0, CY + r + 2.0, |x, y, out| {
        let dx = x;
        let dy = y - CY;
        let d = (dx * dx + dy * dy).sqrt() / r;
        if d > 1.1 {
            return 0;
        }
        if d > 1.0 {
            return c[2];
        }
        if d > 0.9 {
            return if dy < -r * 0.3 && dx < r * 0.3 { c[6] } else { c[4] };
        }
        let a = js::atan2(dy, dx);
        let n = 0.5 + 0.5 * tile_fbm((a / TAU) * 6.0 + ph * 6.0 + d * 1.5, d * 2.2 - ph * 4.0, 6.0, 4.0, seed, 2.0);
        let band = (n - 0.5).abs() < 0.05 + 0.05 * pulse;
        let heat = js::pow(1.0 - d, 2.0) + pulse * 0.45;
        out.c = if band {
            if heat > 0.5 {
                WHITE
            } else if heat > 0.2 {
                c[6]
            } else {
                c[5]
            }
        } else if heat > 0.7 {
            c[6]
        } else if heat > 0.42 {
            c[5]
        } else if heat > 0.2 {
            c[3]
        } else if n > 0.5 {
            c[2]
        } else {
            c[1]
        };
        0
    });
    // filaments, redrawn every other frame
    let f = (t * 15.0).floor();
    let rr = rng!(seed, f, 5);
    for i in 0..3 {
        let a = (i as f64 / 3.0) * TAU + f * 0.7 + rr.range(-0.4, 0.4);
        let pts = bolt(&rr, 0.0, CY, js::cos(a) * r * 0.88, CY + js::sin(a) * r * 0.88, 0.32, 3.0);
        p.polyline(&pts, |u: f64| if u < 0.4 { WHITE } else { c[6] }, 1.0);
        let [ex, ey] = pts[pts.len() - 1];
        p.px(ex, ey, WHITE);
    }
    p.circle(0.0, CY, 1.8 + pulse * 2.0, WHITE, 1.0);
    p.circle(0.0, CY, 3.0 + pulse * 2.0, |d: f64, _: f64| if d > 0.6 { c[6] } else { WHITE }, 0.0001);
    // a glassy highlight top left
    p.px(-r * 0.45, CY - r * 0.55, WHITE);
    p.px(-r * 0.45 + 1.0, CY - r * 0.55, c[6]);
}

fn ring(p: &mut Painter, t: f64, rg: &RingDef, c: &[u32], front: bool, pulse: f64) {
    let spin = (rg.spin)(t);
    let bead = (t / D) * TAU * 3.0;
    let n = (rg.r * 9.0).ceil();
    let mut i = 0.0;
    while i < n {
        let a = (i / n) * TAU;
        let [x, y, z] = ring_pt(rg.r, rg.tilt, spin, a);
        if (z >= 0.0) == front {
            let u = ((((a - bead) / TAU) % 1.0) + 1.0) % 1.0;
            let head = u > 0.9;
            // the bead's head throws light, the rest of the ring none
            p.glowing(if head && front { 1.0 } else { 0.0 }, |p| p.px(x, y, if head { WHITE } else if !front { c[3] } else if z > 0.5 * rg.r || pulse > 0.6 { c[6] } else { c[5] }));
        }
        i += 1.0;
    }
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let h = fit(&o.ramp("metal"), 6);
    let pulse = pulse_at(t);
    let (nb, nr) = (o.num("bars") as usize, o.num("rings") as usize);
    hoop(p, BOTY, RC, &h, &c, false, pulse);
    hoop(p, TOPY, RC, &h, &c, false, pulse);
    for b in bars(nb) {
        if b.z < 0.0 {
            bar_draw(p, &b, &c, &h, pulse, true);
        }
    }
    for rg in RINGS.iter().take(nr) {
        ring(p, t, rg, &c, false, pulse);
    }
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let (arcs, mut g) = setup(o, &c);
    let h = fit(&o.ramp("metal"), 6);
    let pulse = pulse_at(t);
    let (r0, cg, kg, ag, nb, nr) = (o.num("core"), o.num("core_glow"), o.num("cage_glow"), o.num("arcs_glow"), o.num("bars") as usize, o.num("rings") as usize);
    let r = r0 * (1.0 + SWELL_K * o.num("swell") * pulse);
    plinth(p, &c, &h, t, pulse, kg, cg);
    p.glowing(cg, |p| core(p, t, &c, r, pulse, o.num("seed")));
    p.glowing(kg, |p| {
        for rg in RINGS.iter().take(nr) {
            ring(p, t, rg, &c, true, pulse);
        }
    });
    for b in bars(nb) {
        if b.z >= 0.0 {
            bar_draw(p, &b, &c, &h, pulse, false);
        }
    }
    hoop(p, BOTY, RC, &h, &c, true, pulse);
    hoop(p, TOPY, RC, &h, &c, true, pulse);
    // the cap: a steel dome with an emitter on top
    p.shade(-CAP[0], TOPY - CAP[1], CAP[0], TOPY, |x, y, out| {
        let d = js::pow(x / 14.5, 2.0) + js::pow((y - TOPY) / 6.5, 2.0);
        if d > 1.0 {
            return 0;
        }
        let l = -x * 0.05 - (y - TOPY) * 0.12;
        out.c = if d > 0.8 {
            h[0]
        } else if l > 0.55 {
            h[5]
        } else if l > 0.3 {
            h[4]
        } else {
            h[3]
        };
        0
    });
    p.glowing(kg, |p| p.px(0.0, TOPY - CAP[1], if pulse > 0.4 { WHITE } else { c[5] }));
    // the arcs firing now
    let s = (t / SLOT).floor() % ns();
    let k = 1.0 - (t - (t / SLOT).floor() * SLOT) / SLOT;
    p.glowing(ag, |p| {
        for a in &arcs {
            if a.s != s {
                continue;
            }
            stroke_arc(p, &a.path, &[c[2], c[5]], k, ARC_W);
            for f in &a.fk {
                stroke_arc(p, f, &[c[2], c[5]], k, FORK_W);
            }
        }
    });
    // each thump: a shock ring rolls out from the core
    p.glowing(cg, |p| {
        for &(b, _, strong) in &BEATS {
            let a = since(t, b, D);
            if !strong || a > 0.45 {
                continue;
            }
            let q = a / 0.45;
            let rr = r0 + SHOCK[0] * ease::out_cubic(q);
            p.ring(0.0, CY, rr, js::max(1.0, SHOCK[1] * (1.0 - q)), if q < 0.25 { WHITE } else if q < 0.5 { c[6] } else { c[5] }, 1.1 - q);
        }
    });
    p.glowing(1.0, |p| g.at(t).draw(p, None));
}

