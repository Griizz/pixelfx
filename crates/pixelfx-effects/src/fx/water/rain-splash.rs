// The streaks falling in (a dim body, a bright head) follow Sprite Fusion's open-source rain
// (https://www.spritefusion.com/pixel-art-vfx/rain), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bead, bead_reach, ring, ring_reach, RingOpts};
use pixelfx::core::bounds::{ellipse_reach, halo_reach, rect, sweep};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Rain splash",
        desc: "A low close-up on one puddle in the rain: big drops land in crowns that throw beads and a rebound jet, rings spread and interfere, a lamp's reflection wobbles on the water.",
        tags: &["water", "rain", "splash", "puddle", "close-up", "ambient", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        // palette: WATER
        options: r##"{
            "palette": ["#0a1630", "#123063", "#1b5596", "#2a7fc4", "#45a9e3", "#86d3f5", "#cdf1ff", "#ffffff"],
            "drops": 8,
            "crown": 1,
            "fingers": 10,
            "jet": 1,
            "rings": 1,
            "drizzle": 16,
            "lamp": 34,
            "drops_glow": 1,
            "puddle_glow": 1,
            "lamp_glow": 1,
            "seed": 9
        }"##,
        steps: &[("crown", Step::Num(0.05)), ("jet", Step::Num(0.05)), ("rings", Step::Num(0.05)), ("lamp_glow", Step::Num(0.1))],
        controls: &[
            Control { key: "drops", label: "Big drops", group: "Drops", help: "Big drops landing on the puddle each loop.", kind: ControlKind::Count { min: 1, max: 16 } },
            Control { key: "crown", label: "Crown height", group: "Drops", help: "How high each drop's crown stands.", kind: ControlKind::Num { min: 0.5, max: 1.6, step: 0.05 } },
            Control { key: "fingers", label: "Crown fingers", group: "Drops", help: "Fingers of water thrown up round each crown.", kind: ControlKind::Count { min: 4, max: 16 } },
            Control { key: "jet", label: "Rebound jet", group: "Drops", help: "How high the jet springs up after the crown falls.", kind: ControlKind::Num { min: 0.0, max: 1.8, step: 0.05 } },
            Control::glow("drops_glow", "Drops"),
            Control { key: "rings", label: "Ring reach", group: "Puddle", help: "How far the rings spread across the puddle.", kind: ControlKind::Num { min: 0.4, max: 1.4, step: 0.05 } },
            Control { key: "drizzle", label: "Drizzle", group: "Puddle", help: "Fine rain dimpling the water.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "palette", label: "Water colours", group: "Puddle", help: "Ramp of the water, dark to bright.", kind: ControlKind::Palette },
            Control::glow("puddle_glow", "Puddle"),
            Control { key: "lamp", label: "Lamp position", group: "Lamp", help: "Where the lamp's reflection sits across the puddle.", kind: ControlKind::Num { min: -60.0, max: 60.0, step: 1.0 } },
            Control::glow("lamp_glow", "Lamp"),
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const D: f64 = 2.4;
const SY: f64 = 0.3;
const RX: f64 = 92.0;
const G: f64 = 640.0;
/// where drops land (across, deep: the span they are spread over) and how tall their crown (base, range) and rebound
/// jet (base, range) stand
const SPAN: [f64; 2] = [120.0, 50.0];
const CROWN_H: [f64; 2] = [10.0, 4.0];
const JET_H: [f64; 2] = [7.0, 4.0];
/// a crown finger's lean (of its height), a torn-off bead's speed across and up (base, range), how long the ring it
/// makes on landing lasts and its radius (base, growth)
const LEAN: f64 = 0.35;
const BEAD_V: [f64; 2] = [22.0, 18.0];
const BEAD_VH: [f64; 2] = [40.0, 30.0];
const LAND_LIFE: f64 = 0.35;
const LAND_RING: [f64; 2] = [1.0, 12.0];
/// the rebound bead (start above the jet, speed up), the main rings' wander, the drizzle's span (across, deep) and
/// its rings' radius (base, growth), and the rows below which the streaks are cut off (old canvas top)
const REBOUND: [f64; 2] = [1.0, 24.0];
const MAIN_WOB: f64 = 0.5;
const DRIZZLE: [f64; 2] = [80.0, 26.0];
const DIMPLE: [f64; 2] = [1.0, 9.0];
const CULL_TOP: f64 = 48.0;
/// the pixels a crown with its hit, a jet, a ring (with the dimples round it) and the lamp's reflection can put
/// inside one block of the halo's cells
const CROWN_PX: f64 = 300.0;
const JET_PX: f64 = 30.0;
const RINGS_PX: f64 = 40.0;
const LAMP_PX: f64 = 200.0;

#[derive(Clone, Copy)]
struct Drop {
    x: f64,
    z: f64,
    t0: f64,
    h: f64,
    j: f64,
    spin: f64,
    i: usize,
}
// the big drops: where each lands on the puddle (x across, z into it), when, how tall its crown stands
fn drops(o: &Opts) -> Vec<Drop> {
    let (s, n, ch, jj) = (o.num("seed"), o.num("drops") as usize, o.num("crown"), o.num("jet"));
    (0..n)
        .map(|i| Drop {
            x: (rand!(i, s) - 0.5) * SPAN[0],
            z: (rand!(i, s + 1.0) - 0.5) * SPAN[1],
            t0: ((i as f64 + 0.25 * rand!(i, s + 2.0)) / n as f64) * D,
            h: (CROWN_H[0] + CROWN_H[1] * rand!(i, s + 3.0)) * ch,
            j: (JET_H[0] + JET_H[1] * rand!(i, s + 4.0)) * jj,
            spin: rand!(i, s + 5.0) * TAU,
            i,
        })
        .collect()
}
fn age_of(t: f64, t0: f64) -> f64 {
    (((t - t0) % D) + D) % D
}
// a ring's radius and strength at age a
fn ring_r(a: f64, rs: f64) -> f64 {
    3.0 + 34.0 * rs * js::pow(a / 1.8, 0.7)
}
fn ring_k(a: f64) -> f64 {
    if a < 1.8 {
        1.3 * js::pow(1.0 - a / 1.8, 1.3) * js::min(1.0, a / 0.06)
    } else {
        0.0
    }
}
// the crown at age a: how high its walls stand and how wide its foot is
fn crown_h(a: f64, h: f64) -> f64 {
    h * js::pow(js::sin(PI * clamp01(a / 0.3)), 0.8) * (if a < 0.3 { 1.0 } else { 0.0 })
}
fn crown_r(a: f64) -> f64 {
    1.5 + 4.5 * clamp01(a / 0.3).sqrt()
}
// the rebound jet: up and back down after the crown has fallen
fn jet_h(a: f64, j: f64) -> f64 {
    if a > 0.26 && a < 0.56 {
        j * js::sin((PI * (a - 0.26)) / 0.3)
    } else {
        0.0
    }
}

/// the columns the puddle is drawn over (half-width), and the age window in which a crown throws beads (the crown
/// as it stood at the start)
const COLS: f64 = 88.0;
const BEADS: [f64; 2] = [0.16, 0.8];

// the puddle (`COLS` columns by its rows), the drops (spread over `SPAN`) with a streak falling in to the old top at
// `CULL_TOP`, a crown at its tallest and its light, the beads it throws (in the air up to the highest throw; the rings
// where they land, which move on at the bead's speed for the rest of `BEADS`), the jet and the bead that follows
// it, the main rings (to the last radius `ring_r` gives), the drizzle's rings, and the lamp's reflection with its light
fn extent(o: &Opts) -> Extent {
    let (ch, jj, rs, lamp) = (o.num("crown"), o.num("jet"), o.num("rings"), o.num("lamp"));
    let (dg, pg, lg) = (o.num("drops_glow"), o.num("puddle_glow"), o.num("lamp_glow"));
    let (hx, hz) = (SPAN[0] / 2.0, SPAN[1] / 2.0);
    let landed = |e: Extent| sweep(e, [-hx, hx], [-hz * SY, hz * SY]);
    let mut e = ellipse_reach(0.0, 0.0, COLS, RX * SY);
    e = e.union(rect([-DRIZZLE[0], DRIZZLE[0]], [-CULL_TOP, 0.0]));
    let dimples = sweep(ring_reach(0.0, 0.0, DIMPLE[0] + 0.4 * DIMPLE[1], SY, 0.0), [-DRIZZLE[0], DRIZZLE[0]], [-DRIZZLE[1] * SY, DRIZZLE[1] * SY]);
    let main = landed(ring_reach(0.0, 0.0, ring_r(1.8, rs), SY, MAIN_WOB + 1.8));
    e = e.union(dimples).union(main).union(halo_reach(dimples.union(main), RINGS_PX, pg));
    // the crown at its tallest: fingers lean out of it (`crown_r` at its widest) and its light stands on it
    let big = (CROWN_H[0] + CROWN_H[1]) * ch;
    let wide = crown_r(0.3) + LEAN * big;
    let crown = landed(rect([-wide, wide], [-big - wide * SY - 1.0, crown_r(0.3) * SY]).grow(0.5));
    e = e.union(crown).union(halo_reach(crown, CROWN_PX, dg));
    if o.num("fingers") > 0.0 && o.num("drops") > 0.0 {
        // beads: thrown from the tips of the crown as it stood at `BEADS.0`
        let tip = crown_h(BEADS[0], big);
        let r0 = crown_r(BEADS[0]) + tip * LEAN;
        let (v, vh) = (BEAD_V[0] + BEAD_V[1], BEAD_VH[0] + BEAD_VH[1]);
        let down = (vh * vh + 2.0 * G * tip).sqrt();
        let flight = (vh + down) / G;
        let air = r0 + v * flight;
        let apex = tip + vh * vh / (2.0 * G);
        let speed = js::hypot(v, down + v * SY);
        e = e.union(sweep(bead_reach(0.0, 0.0, speed), [-hx - air, hx + air], [-(hz + air) * SY - apex, (hz + air) * SY]));
        let late = r0 + v * (BEADS[1] - BEADS[0]);
        e = e.union(sweep(ring_reach(0.0, 0.0, LAND_RING[0] + LAND_LIFE * LAND_RING[1], SY, 0.0), [-hx - late, hx + late], [-(hz + late) * SY, (hz + late) * SY]));
    }
    // the jet and the bead after it
    let jmax = (JET_H[0] + JET_H[1]) * jj;
    let top = jmax + REBOUND[0] + REBOUND[1] * REBOUND[1] / (2.0 * G) + 2.2;
    let jet = landed(rect([-2.0, 2.0], [-top, 1.0]).grow(0.5));
    e = e.union(jet).union(halo_reach(jet, JET_PX, dg));
    let lamp_at = rect([lamp - 14.0, lamp + 14.0], [-RX * SY, RX * SY]).grow(0.5);
    e.union(halo_reach(lamp_at, LAMP_PX, lg))
}

struct Live {
    x: f64,
    z: f64,
    a: f64,
    r: f64,
    k: f64,
}
// the water's height at a point: every ring's swell summed, so where two cross they add and cancel
fn field(x: f64, z: f64, list: &[&Live]) -> f64 {
    let mut h = 0.0;
    for q in list {
        let dx = x - q.x;
        if dx > q.r + 10.0 || dx < -q.r - 10.0 {
            continue;
        }
        let d = js::hypot(dx, z - q.z) - q.r;
        let w = 3.6 + q.a * 3.0;
        if d > 2.0 * w || d < -3.0 * w {
            continue;
        }
        h += q.k * js::cos(d * 1.1) * js::exp(-js::pow(d / w, 2.0));
    }
    h
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let (lamp, lg, rs) = (o.num("lamp"), o.num("lamp_glow"), o.num("rings"));
    let ry = RX * SY;
    // the lamp's reflection throws the light of the lamp onto the water
    let ph = t / D;
    let list: Vec<Live> = drops(o)
        .iter()
        .map(|q| (q, age_of(t, q.t0)))
        .filter(|&(_, a)| a < 1.8)
        .map(|(q, a)| Live { x: q.x, z: q.z, a, r: ring_r(a, rs), k: ring_k(a) })
        .collect();
    // the lamp's dashes are drawn last, together, so their light is shined once
    let mut dashes: Vec<(f64, f64, u32, f64)> = Vec::new();
    let mut yy = (-ry).floor();
    while yy < ry {
        let y = yy + 0.5;
        let z = y / SY;
        let act: Vec<&Live> = list.iter().filter(|q| (z - q.z).abs() <= q.r + 12.0).collect();
        let far = (y + ry) / (2.0 * ry);
        // the lamp's reflection on this row: a dash of light, its width shimmering, pushed about by the swell
        let dash_w = (1.5 + far * 4.0) * (0.35 + 0.65 * (0.5 + 0.5 * js::sin(yy * 1.73 + ph * TAU * 3.0 + js::sin(yy * 0.61) * 3.0)));
        let mut h_prev = 0.0;
        for xi in -(COLS as i32)..COLS as i32 {
            let xx = xi as f64;
            let x = xx + 0.5;
            let d = js::pow(x / RX, 2.0) + js::pow(y / ry, 2.0);
            if d > 1.0 {
                continue;
            }
            let edge = js::min(1.0, (1.0 - d) * 6.0);
            // the puddle: dark see-through water, the far part holding a little of the sky
            p.blend(x, y, c[0], (0.62 + 0.2 * far) * edge);
            if far < 0.45 {
                p.blend(x, y, c[2], 0.3 * (1.0 - far / 0.45) * edge);
            }
            // its swell: every ring summed, so crests catch the light, troughs go dark, and crossings beat
            let h = if !act.is_empty() { field(x, z, &act) } else { 0.0 };
            let hx = h - h_prev;
            h_prev = h;
            if h > 0.24 {
                p.blend(x, y, if h > 0.75 { c[5] } else { c[4] }, js::min(0.95, (h - 0.24) * 2.2) * edge);
            } else if h < -0.4 {
                p.blend(x, y, c[0], js::min(0.85, (-h - 0.4) * 1.8) * edge);
            }
            if x < lamp - 14.0 || x > lamp + 14.0 {
                continue;
            }
            let lx = (x - lamp - hx * 9.0 - js::sin(y * 0.8 + ph * TAU * 2.0) * 1.4).abs();
            if lx < dash_w {
                let k = (1.0 - lx / dash_w) * edge;
                dashes.push((
                    xx,
                    yy,
                    if k > 0.72 {
                        WHITE
                    } else if k > 0.35 {
                        c[6]
                    } else {
                        c[5]
                    },
                    k,
                ));
            }
        }
        yy += 1.0;
    }
    p.glowing(lg, |p| {
        for (x, y, col, k) in dashes {
            p.glowing(k, |p| p.px(x, y, col));
        }
    });
    // the far rim of the puddle catches the light
    for xi in -82..82 {
        let xx = xi as f64;
        let x = xx + 0.5;
        let y = -js::max(0.0, 1.0 - js::pow(x / RX, 2.0)).sqrt() * ry;
        p.px(xx, y + 0.5, if (x - lamp).abs() < 10.0 { c[6] } else { c[3] });
    }
    p.on(Layer::Base);
    // the back halves of the crowns, behind their own front walls
    let nf = o.num("fingers") as usize;
    for q in drops(o) {
        crown(p, &c, &q, age_of(t, q.t0), true, nf, 0.0);
    }
}

// a crown: a ring of fingers thrown up round the drop's hole, a bead on each tip until they tear away; its front
// throws light (`dg`)
#[allow(clippy::too_many_arguments)]
fn crown(p: &mut Painter, c: &[u32], q: &Drop, a: f64, back: bool, nf: usize, dg: f64) {
    let h = crown_h(a, q.h);
    if h < 1.0 {
        return;
    }
    let r0 = crown_r(a);
    let cy = q.z * SY;
    p.glowing(dg * (h / q.h), |p| {
        for f in 0..nf {
            let ang = q.spin + (f as f64 / nf as f64) * TAU;
            let s = js::sin(ang);
            if (s < 0.0) != back {
                continue;
            }
            let tip = h * (0.75 + 0.25 * rand!(q.i, f, 7));
            let lean = LEAN * tip;
            let x0 = q.x + js::cos(ang) * r0;
            let y0 = cy + s * r0 * SY;
            let x1 = q.x + js::cos(ang) * (r0 + lean);
            let y1 = cy + s * (r0 + lean) * SY - tip;
            let (c3, c5, c6) = (c[3], c[5], c[6]);
            p.line(
                x0,
                y0,
                x1,
                y1,
                move |u: f64| {
                    if back {
                        if u > 0.7 {
                            c5
                        } else {
                            c3
                        }
                    } else if u > 0.75 {
                        WHITE
                    } else if u > 0.35 {
                        c6
                    } else {
                        c5
                    }
                },
                1.0,
            );
            if a > 0.08 && a < 0.17 {
                p.px(x1, y1 - 1.0, if back { c[5] } else { WHITE });
            }
        }
    });
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let (s, nf, rs) = (o.num("seed"), o.num("fingers") as usize, o.num("rings"));
    let (dg, pg) = (o.num("drops_glow"), o.num("puddle_glow"));
    p.glowing(1.0, |p| {
    for q in drops(o) {
        let a = age_of(t, q.t0);
        let cy = q.z * SY;
        // falling in: a streak dropping into the frame just before it lands
        let pre = D - a;
        if pre < 0.14 && cy - pre * 520.0 - 10.0 > -CULL_TOP {
            let y = cy - pre * 520.0;
            p.glowing(0.0, |p| {
                p.line(q.x, y - 10.0, q.x, y - 4.0, c[4], 1.0);
                p.line(q.x, y - 4.0, q.x, y, c[6], 1.0);
            });
        }
        // the hit: a white fleck and a flash of light, then the crown
        if a < 0.05 {
            p.glowing(dg * (1.0 - a / 0.05), |p| p.px(q.x, cy, WHITE));
        }
        crown(p, &c, &q, a, false, nf, dg);
        // beads torn off the crown's tips arc out and fall back, each with a fleck and a little ring
        if a > BEADS[0] && a < BEADS[1] {
            let mut f = 0;
            while f < nf {
                let ang = q.spin + (f as f64 / nf as f64) * TAU;
                let tip = crown_h(BEADS[0], q.h) * (0.75 + 0.25 * rand!(q.i, f, 7));
                let r0 = crown_r(BEADS[0]) + tip * LEAN;
                let v = BEAD_V[0] + BEAD_V[1] * rand!(q.i, f, 8);
                let vh = BEAD_VH[0] + BEAD_VH[1] * rand!(q.i, f, 9);
                let tt = a - BEADS[0];
                let hh = tip + vh * tt - 0.5 * G * tt * tt;
                let bx = q.x + js::cos(ang) * (r0 + v * tt);
                let bz = q.z + js::sin(ang) * (r0 + v * tt);
                let by = bz * SY;
                if hh > 0.0 {
                    p.glowing(0.0, |p| bead(p, bx, by - hh, js::cos(ang) * v, -(vh - G * tt) + js::sin(ang) * v * SY, if rand!(q.i, f, 10) < 0.4 { 2.0 } else { 1.0 }, &c, 1.0));
                } else {
                    let land = (vh + (vh * vh + 2.0 * G * tip).sqrt()) / G;
                    let since = tt - land;
                    p.glowing(pg, |p| {
                        if since < 0.05 {
                            p.px(bx, by, WHITE);
                        }
                        if since < LAND_LIFE {
                            ring(p, bx, by, LAND_RING[0] + since * LAND_RING[1], SY, 1.0 - since / LAND_LIFE, &c, &RingOpts { n: 1.0, half: 1.0, seed: (q.i * 10 + f) as f64, ..RingOpts::DEFAULT });
                        }
                    });
                }
                f += 2;
            }
        }
        // the rebound jet, with a bead that pinches off its top and drops back
        let jh = jet_h(a, q.j);
        if jh > 0.8 {
            let c6 = c[6];
            p.glowing(dg, |p| {
                p.line(q.x, cy - 1.0, q.x, cy - jh, move |u: f64| if u > 0.6 { WHITE } else { c6 }, 1.0);
                p.px(q.x + 1.0, cy - 1.0, c[5]);
                if a < 0.41 {
                    p.circle(q.x, cy - jh - 0.5, 1.2, c[6], 1.0);
                }
            });
        }
        let ba = a - 0.41;
        let bh = q.j + REBOUND[0] + REBOUND[1] * ba - 0.5 * G * ba * ba;
        if ba > 0.0 && bh > 0.0 {
            p.glowing(0.0, |p| {
                p.circle(q.x, cy - bh, 1.1, c[6], 1.0);
                p.px(q.x, cy - bh - 1.0, WHITE);
            });
        }
    }
    // the near halves of the main rings, crisp, so each splash has its own edge in the swell
    p.glowing(pg, |p| {
        for q in drops(o) {
            let a = age_of(t, q.t0);
            if a < 1.8 {
                ring(p, q.x, q.z * SY, ring_r(a, rs), SY, 0.75 * ring_k(a), &c, &RingOpts { n: 1.0, half: 1.0, hot: a < 0.1, seed: q.i as f64, wob: MAIN_WOB + a, ..RingOpts::DEFAULT });
            }
        }
    });
    // finer rain dimpling the water, and a few streaks falling past
    p.glowing(pg, |p| cycle(t, D, o.num("drizzle") as usize, s + 20.0, 0.5, |age, _, r, _| {
        let x = r.range(-DRIZZLE[0], DRIZZLE[0]);
        let z = r.range(-DRIZZLE[1], DRIZZLE[1]);
        let y = z * SY;
        let sa = age - 0.1;
        if sa < 0.0 {
            let yy = y - (0.1 - age) * 600.0;
            if yy - 6.0 < -CULL_TOP {
                return;
            }
            let (c3, c5) = (c[3], c[5]);
            p.glowing(0.0, |p| p.line(x, yy - 6.0, x, yy, move |u: f64| if u > 0.6 { c5 } else { c3 }, 1.0));
        } else if sa < 0.4 && js::pow(x / RX, 2.0) + js::pow(y / (RX * SY), 2.0) < 0.9 {
            if sa < 0.04 {
                p.px(x, y, c[6]);
            }
            ring(p, x, y, DIMPLE[0] + sa * DIMPLE[1], SY, 0.8 * (1.0 - sa / 0.4), &c, &RingOpts { n: 1.0, half: 1.0, seed: 40.0, ..RingOpts::DEFAULT });
        }
    }));
    });
}
