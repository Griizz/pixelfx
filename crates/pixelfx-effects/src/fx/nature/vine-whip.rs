// The smear that trails the lash (white at its leading edge, cooling down the ramp as it thins), the glint and
// crack burst at the tip, are adapted from Sprite Fusion's open-source slash (https://www.spritefusion.com/pixel-art-vfx/slash),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{draw_leaf, draw_rock, drops_reach, leaf_reach, polar_launches, rock_r, stone_shape, Drops};
use pixelfx::core::bounds::{box_reach, dust, glow_reach, grit, reach, rect, trig_range, twinkle, Fly};
use pixelfx::core::fx::{Geometry, Step};
use pixelfx::core::js;
use pixelfx::core::*;

const DUR: f64 = 1.4;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Vine whip",
        desc: "A thorny vine bursts from the floor, rears back coiled, then lashes out right in a whip crack that sprays sap and tears off leaves, before sliding back into the ground.",
        tags: &["nature", "vine", "plant", "whip", "melee", "directional", "one-shot"],
        geometry,
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#0c1a10", "#173a1a", "#24582a", "#357a34", "#52a03e", "#86c84e", "#c4ec7a", "#f4ffd0"],
            "thorn": ["#2a1410", "#5e2a1a", "#a04c2e", "#e89a6a"],
            "soil": ["#120c0c", "#251917", "#3b2a24", "#553d31", "#715440", "#8f6e52", "#b8966e", "#e6d0a8"],
            "length": 1,
            "thickness": 1,
            "dirt": 6,
            "sap": 18,
            "leaves": 4,
            "sparks": 8,
            "seed": 3
        }"##,
        steps: &[("length", Step::Num(0.05)), ("thickness", Step::Num(0.05))],
        controls: &[
            Control { key: "length", label: "Length", group: "Vine", help: "How far the vine reaches.", kind: ControlKind::Num { min: 0.6, max: 1.2, step: 0.05 } },
            Control { key: "thickness", label: "Thickness", group: "Vine", help: "How thick the vine is.", kind: ControlKind::Num { min: 0.6, max: 1.5, step: 0.05 } },
            Control { key: "palette", label: "Vine colours", group: "Vine", help: "Ramp of the vine and sap, dark to bright.", kind: ControlKind::Palette },
            Control { key: "thorn", label: "Thorn colours", group: "Vine", help: "Ramp of the thorns.", kind: ControlKind::Palette },
            Control { key: "sap", label: "Sap drops", group: "Crack", help: "Drops of sap sprayed from the tip at the crack.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "leaves", label: "Torn leaves", group: "Crack", help: "Leaves torn off by the lash.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "sparks", label: "Crack sparks", group: "Crack", help: "Bright flecks at the tip when the whip cracks.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "dirt", label: "Dirt", group: "Soil", help: "Chips and dust thrown up where the vine bursts from the floor.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "soil", label: "Soil colours", group: "Soil", help: "Ramp of the thrown-up dirt.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const N: usize = 24;
const LS: f64 = 3.3;
const LASH: f64 = 0.36;
const LAG: f64 = 0.0052;
const TAU_S: f64 = 0.055;
// the vine: how thick it is (at the root, and what it thins by), the edge past that, its thorns' length, the leaves on
// short stalks (which joints, how far off them, size)
const WIDTH: [f64; 2] = [1.2, 4.8];
const VINE_EDGE: f64 = 0.35;
const THORN_LEN: [f64; 2] = [1.8, 2.4];
const LEAVES: [usize; 3] = [7, 13, 18];
const LEAF_AT: f64 = 4.0;
const LEAF: [f64; 2] = [7.0, 2.2];
// the glow along it as it lashes (every how many joints, radius, strength), the glow trailing the smear, the lights at the crack
const LASH_GLOW: [f64; 3] = [6.0, 12.0, 0.18];
const SMEAR_GLOW: [f64; 2] = [14.0, 0.35];
const CRACK_LIGHT_A: [f64; 2] = [22.0, 0.5];
const CRACK_LIGHT_B: [f64; 2] = [50.0, 0.35];
// the crack's burst: how long it shows, the rays (inner radius, how far it grows, how long they are), the sparkle
const BURST: f64 = 0.12;
const BURST_RAYS: [f64; 3] = [4.0, 10.0, 5.0];
const BURST_RING: [f64; 2] = [3.0, 8.0];
const SPARKLE: [f64; 2] = [7.0, 0.4];
// the sim steps this often, so the crack is noticed at most this long after its time
const CRACK_LAG: f64 = SIM_STEP;
// the hole it tears in the floor (half width)
const HOLE: f64 = 5.0;
// dirt thrown up where it bursts (and again as it sinks, at half the speed): spread, speed, start, size, life; the grit; the dust
const DIRT_A: f64 = 1.2;
const DIRT_V: [f64; 2] = [60.0, 200.0];
const DIRT_X: f64 = 3.0;
const DIRT_S: [f64; 2] = [1.4, 2.6];
const DIRT_LIFE: [f64; 2] = [0.6, 0.9];
const DIRT_GRIT_A: f64 = 1.0;
const DIRT_GRIT_V: [f64; 2] = [50.0, 200.0];
const DIRT_GRIT_LIFE: [f64; 2] = [0.5, 0.9];
const DIRT_DUST_X: f64 = 4.0;
const DIRT_DUST_Y: f64 = 3.0;
const DIRT_DUST_VX: [f64; 2] = [15.0, 60.0];
const DIRT_DUST_VY: [f64; 2] = [4.0, 20.0];
const DIRT_DUST_LIFE: [f64; 2] = [0.4, 0.8];
const DIRT_DUST_SIZE: [f64; 2] = [2.0, 4.0];
const SINK_AT: f64 = 1.08;
const SINK_SP: f64 = 0.5;
// how chips fall: gravity, what they keep going up and sideways when they hit the floor
const CHIP_G: f64 = 950.0;
const CHIP_BOUNCE: [f64; 2] = [0.3, 0.6];
// sap sprayed at the crack: spread, speed, how much it is flung up; the leaves it tears off: speed along the lash,
// scatter, rise, life; how they fall (gravity, drag across and up, flutter); the sparks: scatter, speed, life, size
const SAP_A: f64 = 0.7;
const SAP_V: [f64; 2] = [80.0, 260.0];
const SAP_LIFT: f64 = 60.0;
const TEAR_V: [f64; 2] = [40.0, 120.0];
const TEAR_SIDE: f64 = 30.0;
const TEAR_VY: [f64; 2] = [-90.0, -20.0];
const TEAR_LIFE: [f64; 2] = [0.65, 0.8];
const TEAR_LEAF: [f64; 2] = [6.0, 2.0];
const TORN_G: f64 = 160.0;
const TORN_DRAG: [f64; 2] = [2.5, 2.0];
const FLUTTER: f64 = 20.0;
const SPARK_AT: f64 = 6.0;
const SPARK_V: f64 = 20.0;
const SPARK_LIFE: [f64; 2] = [0.15, 0.35];
const SPARK_SIZE: [f64; 2] = [0.6, 1.6];

// how far a chip thrown with speed scale `sp` gets to the right, falling and bouncing, from the corners of its throw
fn chip_reach() -> Extent {
    let dt = 1.0 / 240.0;
    let mut e = Extent::ZERO;
    for j in 0..=16 {
        let a = -PI / 2.0 + DIRT_A * (j as f64 / 8.0 - 1.0);
        for v in DIRT_V {
            let mut c = Chip { x: 0.0, y: -1.0, vx: js::cos(a) * v, vy: js::sin(a) * v, a: 0.0, va: 0.0, s: DIRT_S[1], pts: Vec::new(), life: DIRT_LIFE[1] };
            e = e.union(Extent::point(c.x, c.y));
            for _ in 0..(DIRT_LIFE[1] / dt) as usize {
                c.fall(dt);
                e = e.union(Extent::point(c.x, c.y));
            }
        }
    }
    let both = e.union(Extent::new(e.r, e.t, e.l, e.b));
    both.plus(rect([-DIRT_X, DIRT_X], [0.0; 2])).grow(rock_r(DIRT_S[1]))
}

// how far a torn leaf flies from the tip, whichever way the lash is going (`dir` is the sweep of its direction's cosine)
fn torn_reach(dir: [f64; 2]) -> Extent {
    let dt = 1.0 / 240.0;
    let mut e = Extent::ZERO;
    for c in dir {
        for s in TEAR_V {
            for side in [-TEAR_SIDE, TEAR_SIDE] {
                for vy in TEAR_VY {
                    for fl in 0..8 {
                        for vf in [8.0, 16.0] {
                            let mut l = Torn { x: 0.0, y: 0.0, vx: c * s + side, vy, a: 0.0, va: 0.0, fl: TAU * fl as f64 / 8.0, vf, life: TEAR_LIFE[1] };
                            e = e.union(Extent::point(l.x, l.y));
                            for _ in 0..(TEAR_LIFE[1] / dt) as usize {
                                l.step(dt);
                                e = e.union(Extent::point(l.x, l.y));
                            }
                        }
                    }
                }
            }
        }
    }
    e.grow(leaf_reach(TEAR_LEAF[0]))
}

// the vine in every pose, its thorns, leaves and glow, the smear and crack burst at its tip, and what it throws
fn geometry(o: &Opts) -> Geometry {
    let (ls, th) = (LS * o.num("length"), o.num("thickness"));
    let crack = crack_t();
    let dt = 1.0 / 240.0;
    let thorn = THORN_LEN[0] + THORN_LEN[1];
    let mut e = box_reach(-HOLE, 0.0, HOLE, 0.0);
    for i in 0..=(DUR / dt) as usize {
        let t = i as f64 * dt;
        let pts = pose(t, ls);
        for (j, &[x, y]) in pts.iter().enumerate() {
            let w = width(j as f64 / N as f64, th) / 2.0 + VINE_EDGE;
            if y - w > 0.0 {
                continue;
            }
            e = e.union(box_reach(x - w, y - w, x + w, js::min(y + w, 0.0)));
            if (2..N - 1).contains(&j) && j % 2 == 0 {
                e = e.union(reach(x, y, w + 1.7 * thorn + 1.6));
            }
            if j >= LASH_GLOW[0] as usize && j % LASH_GLOW[0] as usize == 0 && t > LASH && t < crack + 0.35 {
                e = e.union(glow_reach(x, y, LASH_GLOW[1], LASH_GLOW[2]));
            }
        }
        for k in LEAVES {
            if pts[k][1] <= -2.0 {
                e = e.union(reach(pts[k][0], pts[k][1], LEAF_AT + leaf_reach(LEAF[0])));
            }
        }
        let [x, y] = pts[N];
        if t > LASH + 0.04 && t < crack + 0.1 {
            e = e.union(glow_reach(x, y, SMEAR_GLOW[0], SMEAR_GLOW[1]));
        }
        if t >= crack && t < crack + BURST {
            let rays = BURST_RAYS[0] + BURST_RAYS[1];
            e = e.union(reach(x, y, rays.max(BURST_RING[0] + BURST_RING[1] + 1.0)));
            e = e.union(glow_reach(x, y, 4.0 + 2.0 * js::round(SPARKLE[0]), SPARKLE[1]));
        }
    }
    // at the crack: lights, sap, torn leaves, sparks, all from the tip a frame or so after it
    let (mut tx, mut ty, mut ang) = ([f64::MAX, f64::MIN], [f64::MAX, f64::MIN], [f64::MAX, f64::MIN]);
    for i in 0..=12 {
        let tc = crack + CRACK_LAG * i as f64 / 12.0;
        let [x, y] = pose(tc, ls)[N];
        let b = pose(tc - 0.01, ls)[N];
        let a = js::atan2(y - b[1], x - b[0]);
        tx = [tx[0].min(x), tx[1].max(x)];
        ty = [ty[0].min(y), ty[1].max(y)];
        ang = [ang[0].min(a), ang[1].max(a)];
        e = e.union(glow_reach(x, y, CRACK_LIGHT_A[0], CRACK_LIGHT_A[1])).union(glow_reach(x, y, CRACK_LIGHT_B[0], CRACK_LIGHT_B[1]));
    }
    if o.num("sap") > 0.0 {
        let a = [ang[0] - SAP_A, ang[1] + SAP_A];
        let launches: Vec<[f64; 2]> = [0.0, SAP_LIFT].iter().flat_map(|lift| polar_launches(a, SAP_V).into_iter().map(move |[vx, vy]| [vx, vy - lift])).collect();
        e = e.union(drops_reach(tx, ty, &launches, &[1.0, 2.0], 0.0));
    }
    if o.num("leaves") > 0.0 {
        let (c, _) = trig_range(ang);
        e = e.union(torn_reach(c).plus(rect(tx, ty)));
    }
    if o.num("sparks") > 0.0 {
        let f = Fly::over([tx[0] - SPARK_AT, tx[1] + SPARK_AT], [ty[0] - SPARK_AT, ty[1] + SPARK_AT], [-SPARK_V, SPARK_V], [-SPARK_V, SPARK_V], SPARK_LIFE[1]);
        e = e.union(twinkle(&f, SPARK_SIZE[1]));
    }
    // dirt where it bursts and again as it sinks, the same at the root
    if o.num("dirt") > 0.0 {
        e = e.union(chip_reach());
        let f = Fly::over([-DIRT_X, DIRT_X], [-1.0; 2], [0.0; 2], [0.0; 2], DIRT_GRIT_LIFE[1]).polar([-PI / 2.0 - DIRT_GRIT_A, -PI / 2.0 + DIRT_GRIT_A], DIRT_GRIT_V);
        e = e.union(grit(&f, 0.0, 2.0));
        let f = Fly::over([-DIRT_DUST_X, DIRT_DUST_X], [-DIRT_DUST_Y, 0.0], [-DIRT_DUST_VX[1], DIRT_DUST_VX[1]], [-DIRT_DUST_VY[1], -DIRT_DUST_VY[0]], DIRT_DUST_LIFE[1]);
        e = e.union(dust(&f, DIRT_DUST_SIZE[1]));
    }
    e.slack().geometry()
}
#[derive(Clone, Copy)]
struct Shape {
    ls: f64,
    thick: f64,
}
const OMEGA: f64 = TAU / 0.21;
fn crack_t() -> f64 {
    LASH + LAG * N as f64 + (PI - js::atan(OMEGA * TAU_S)) / OMEGA
}

// a damped spring's step: 0 before u = 0, swings past 1, settles
fn spring(u: f64) -> f64 {
    if u <= 0.0 {
        0.0
    } else {
        1.0 - js::exp(-u / TAU_S) * (js::cos(OMEGA * u) + js::sin(OMEGA * u) / (OMEGA * TAU_S))
    }
}

// the vine's points at time t
fn pose(t: f64, ls: f64) -> Vec<[f64; 2]> {
    let grow = ease::out_cubic(clamp01(t / 0.14)) * (1.0 - ease::in_cubic(clamp01((t - 1.0) / 0.3)));
    let rear = smooth(0.1, LASH, t);
    let relax = smooth(0.82, 1.0, t);
    let mut pts = Vec::with_capacity(N + 1);
    pts.push([0.0, (1.0 - grow) * (N as f64 * ls + 6.0)]);
    for i in 0..N {
        let s = i as f64 / N as f64;
        let stand = -PI / 2.0 + 0.25 * js::sin(s * 3.0 + t * 7.0) * s;
        let back = -PI / 2.0 - 0.3 - 1.65 * js::pow(s, 1.3);
        let out = -1.0 + 0.9 * js::pow(s, 0.6);
        let mut a = lerp(stand, back, rear);
        a = lerp(a, out, spring(t - LASH - LAG * i as f64));
        a = lerp(a, stand, relax);
        let [x, y] = pts[i];
        pts.push([x + js::cos(a) * ls, y + js::sin(a) * ls]);
    }
    pts
}

// a translucent polygon: the soft body of the smear under its streaks
fn haze(p: &mut Painter, pts: &[[f64; 2]], c: u32, a: f64) {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for &[x, y] in pts {
        x0 = js::min(x0, x);
        x1 = js::max(x1, x);
        y0 = js::min(y0, y);
        y1 = js::max(y1, y);
    }
    let mut y = y0.floor();
    while y <= y1.ceil() {
        let mut x = x0.floor();
        while x <= x1.ceil() {
            let mut inside = false;
            let mut j = pts.len() - 1;
            for i in 0..pts.len() {
                let [xi, yi] = pts[i];
                let [xj, yj] = pts[j];
                if (yi > y + 0.5) != (yj > y + 0.5) && x + 0.5 < ((xj - xi) * (y + 0.5 - yi)) / (yj - yi) + xi {
                    inside = !inside;
                }
                j = i;
            }
            if inside {
                p.blend(x, y, c, a);
            }
            x += 1.0;
        }
        y += 1.0;
    }
}

fn width(s: f64, th: f64) -> f64 {
    (WIDTH[0] + WIDTH[1] * js::pow(1.0 - s, 0.7)) * th
}

// the vine itself: a thick stroke lit on its upper side with a bright edge, dark beneath, bark notches
fn vine(p: &mut Painter, pts: &[[f64; 2]], c: &[u32], sh: Shape) {
    for i in 0..N {
        let [ax, ay] = pts[i];
        let [bx, by] = pts[i + 1];
        let dx = bx - ax;
        let dy = by - ay;
        let l = js::hypot(dx, dy);
        let l = if l != 0.0 && !l.is_nan() { l } else { 1.0 };
        let nx = -dy / l;
        let ny = dx / l;
        let w0 = width(i as f64 / N as f64, sh.thick) / 2.0;
        let w1 = width((i + 1) as f64 / N as f64, sh.thick) / 2.0;
        let up = if nx * -0.6 + ny * -0.8 > 0.0 { 1.0 } else { -1.0 };
        let xx0 = (js::min(ax, bx) - 4.0).floor();
        let xx1 = (js::max(ax, bx) + 4.0).ceil();
        let yy0 = (js::min(ay, by) - 4.0).floor();
        let yy1 = (js::max(ay, by) + 4.0).ceil();
        let mut y = yy0;
        while y <= yy1 {
            if y > 0.0 {
                y += 1.0;
                continue;
            }
            let mut x = xx0;
            while x <= xx1 {
                let px = x + 0.5 - ax;
                let py = y + 0.5 - ay;
                let u = (px * dx + py * dy) / (l * l);
                if u < -0.15 || u > 1.15 {
                    x += 1.0;
                    continue;
                }
                let d = px * nx + py * ny;
                let w = lerp(w0, w1, clamp01(u)) + VINE_EDGE;
                if d.abs() > w {
                    x += 1.0;
                    continue;
                }
                let side = js::sign(d) * up;
                let q = d.abs() / w;
                let arc = (i as f64 + u) * sh.ls;
                let mut col = if q > 0.8 {
                    if side > 0.0 {
                        c[5]
                    } else {
                        c[1]
                    }
                } else if side > 0.0 {
                    if q > 0.35 {
                        c[4]
                    } else {
                        c[3]
                    }
                } else if q > 0.4 {
                    c[2]
                } else {
                    c[3]
                };
                if w > 1.6 && (((arc + d * 0.8) % 5.0) - 2.5).abs() < 0.45 && q < 0.8 {
                    col = c[2];
                }
                p.px(x, y, col);
                x += 1.0;
            }
            y += 1.0;
        }
    }
}

// thorns along it, alternating sides, hooked back toward the root; leaves on short stalks
fn thorns(p: &mut Painter, pts: &[[f64; 2]], tc: &[u32], c: &[u32], t: f64, sh: Shape) {
    let mut i = 2;
    while i < N - 1 {
        let [ax, ay] = pts[i];
        let [bx, by] = pts[i + 1];
        let dx = bx - ax;
        let dy = by - ay;
        let l = js::hypot(dx, dy);
        let l = if l != 0.0 && !l.is_nan() { l } else { 1.0 };
        let side = if (i / 2) % 2 != 0 { 1.0 } else { -1.0 };
        let nx = (-dy / l) * side;
        let ny = (dx / l) * side;
        let w = width(i as f64 / N as f64, sh.thick) / 2.0;
        let len = THORN_LEN[0] + THORN_LEN[1] * (1.0 - i as f64 / N as f64);
        let tx0 = dx / l;
        let ty0 = dy / l;
        let x0 = ax + nx * (w - 0.5);
        let y0 = ay + ny * (w - 0.5);
        let tx = x0 + nx * len - tx0 * len * 0.7;
        let ty = y0 + ny * len - ty0 * len * 0.7;
        if y0 > 0.0 {
            i += 2;
            continue;
        }
        // a hooked thorn: a broad foot on the stem, a sharp lit point raking back toward the root
        p.tri(x0 - tx0 * 1.6, y0 - ty0 * 1.6, x0 + tx0 * 1.4, y0 + ty0 * 1.4, tx, ty, tc[1], 1.0);
        p.line(x0 + tx0 * 0.8, y0 + ty0 * 0.8, tx, ty, tc[2], 1.0);
        p.px(tx, ty, tc[3]);
        i += 2;
    }
    for k in LEAVES {
        let [ax, ay] = pts[k];
        let [bx, by] = pts[k + 1];
        let a = js::atan2(by - ay, bx - ax);
        let side = if k % 2 != 0 { 1.0 } else { -1.0 };
        if ay > -2.0 {
            continue;
        }
        let la = a + side * 1.1 + js::sin(t * 9.0 + k as f64) * 0.2;
        let lx = ax + js::cos(la) * LEAF_AT;
        let ly = ay + js::sin(la) * LEAF_AT;
        draw_leaf(p, lx, ly, LEAF[0], LEAF[1], la, 0.3 + js::sin(t * 5.0 + k as f64) * 0.4, &[c[1], c[3], c[5], c[6]], 1.0);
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

impl Chip {
    // gravity, then a bounce off the floor
    fn fall(&mut self, dt: f64) {
        self.vy += CHIP_G * dt;
        self.x += self.vx * dt;
        self.y += self.vy * dt;
        self.a += self.va * dt;
        if self.y > 0.0 {
            self.y = 0.0;
            self.vy *= -CHIP_BOUNCE[0];
            self.vx *= CHIP_BOUNCE[1];
        }
    }
}
struct Torn {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    a: f64,
    va: f64,
    fl: f64,
    vf: f64,
    life: f64,
}

impl Torn {
    // drifting down and across, slowing, fluttering as it turns
    fn step(&mut self, dt: f64) {
        self.vy += TORN_G * dt;
        self.vx -= self.vx * TORN_DRAG[0] * dt;
        self.vy -= self.vy * TORN_DRAG[1] * dt;
        self.x += self.vx * dt + js::sin(self.fl) * FLUTTER * dt;
        self.y += self.vy * dt;
        self.a += self.va * dt;
        self.fl += self.vf * dt;
    }
}
struct Spot {
    x: f64,
    t0: f64,
    w: f64,
}

struct VineWhip {
    c: Vec<u32>,
    tc: Vec<u32>,
    s: Vec<u32>,
    r: Rng,
    ps: Particles,
    drops: Drops,
    lights: Lights,
    chips: Vec<Chip>,
    torn: Vec<Torn>,
    spots: Vec<Spot>,
    crack: f64,
    t: f64,
    burst: bool,
    cracked: bool,
    sunk: bool,
    sh: Shape,
    dirt_n: usize,
    sap: usize,
    leaves: usize,
    sparks: usize,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let tc = fit(&o.ramp("thorn"), 4);
    let s = fit(&o.ramp("soil"), 8);
    let r = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[7], c[6], c[5], c[4]]), ..Default::default() });
    let drops = Drops::new(Some(Box::new(|_| 0.0)));
    Box::new(VineWhip {
        c,
        tc,
        s,
        r,
        ps,
        drops,
        lights: Lights::new(),
        chips: Vec::new(),
        torn: Vec::new(),
        spots: Vec::new(),
        crack: crack_t(),
        t: 0.0,
        burst: false,
        cracked: false,
        sunk: false,
        sh: Shape { ls: LS * o.num("length"), thick: o.num("thickness") },
        dirt_n: o.num("dirt") as usize,
        sap: o.num("sap") as usize,
        leaves: o.num("leaves") as usize,
        sparks: o.num("sparks") as usize,
    })
}

impl VineWhip {
    fn dirt(&mut self, n: usize, sp: f64) {
        let t = self.t;
        let r = self.r.clone();
        let s = self.s.clone();
        for _ in 0..n {
            let a = -PI / 2.0 + r.range(-DIRT_A, DIRT_A);
            let v = r.range(DIRT_V[0], DIRT_V[1]) * sp;
            let x = r.range(-DIRT_X, DIRT_X);
            let ca = r.range(0.0, TAU);
            let va = r.range(-15.0, 15.0);
            let sz = r.range(DIRT_S[0], DIRT_S[1]);
            let pts = stone_shape(&r, None);
            let life = js::min(r.range(DIRT_LIFE[0], DIRT_LIFE[1]), DUR - 0.05 - t);
            self.chips.push(Chip { x, y: -1.0, vx: js::cos(a) * v, vy: js::sin(a) * v, a: ca, va, s: sz, pts, life });
        }
        for _ in 0..n * 3 {
            let a = -PI / 2.0 + r.range(-DIRT_GRIT_A, DIRT_GRIT_A);
            let v = r.range(DIRT_GRIT_V[0], DIRT_GRIT_V[1]) * sp;
            let x = r.range(-DIRT_X, DIRT_X);
            let life = js::min(r.range(DIRT_GRIT_LIFE[0], DIRT_GRIT_LIFE[1]), DUR - 0.05 - t);
            let col = r.pick(&[s[5], s[4], s[3]]);
            let size = if r.chance(0.3) { 2.0 } else { 1.0 };
            self.ps.spawn(P::GRIT, x, -1.0, js::cos(a) * v, js::sin(a) * v, life, col, size, 0.0, 0);
        }
        for _ in 0..n {
            let x = r.range(-DIRT_DUST_X, DIRT_DUST_X);
            let y = -r.range(0.0, DIRT_DUST_Y);
            let vx = r.sign() * r.range(DIRT_DUST_VX[0], DIRT_DUST_VX[1]);
            let vy = -r.range(DIRT_DUST_VY[0], DIRT_DUST_VY[1]);
            let life = js::min(r.range(DIRT_DUST_LIFE[0], DIRT_DUST_LIFE[1]), DUR - 0.05 - t);
            let size = r.range(DIRT_DUST_SIZE[0], DIRT_DUST_SIZE[1]);
            self.ps.spawn(P::DUST, x, y, vx, vy, life, s[5], size, 0.0, 0);
        }
    }
}

impl Sim for VineWhip {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (c, r) = (self.c.clone(), self.r.clone());
        if !self.burst {
            self.burst = true;
            self.dirt(self.dirt_n, 1.0);
        }
        if !self.cracked && t >= self.crack {
            self.cracked = true;
            let a = pose(t, self.sh.ls);
            let b = pose(t - 0.01, self.sh.ls);
            let [x, y] = a[N];
            let vx = (x - b[N][0]) / 0.01;
            let vy = (y - b[N][1]) / 0.01;
            let sp = js::hypot(vx, vy);
            let sp = if sp != 0.0 && !sp.is_nan() { sp } else { 1.0 };
            self.lights.add(x, y, CRACK_LIGHT_A[0], WHITE, CRACK_LIGHT_A[1], 0.08);
            self.lights.add(x, y, CRACK_LIGHT_B[0], c[5], CRACK_LIGHT_B[1], 0.4);
            for _ in 0..self.sap {
                let ang = js::atan2(vy, vx) + r.range(-SAP_A, SAP_A);
                let v = r.range(SAP_V[0], SAP_V[1]);
                let dvy = js::sin(ang) * v - r.range(0.0, SAP_LIFT);
                let s = if r.chance(0.3) { 2.0 } else { 1.0 };
                self.drops.add(x, y, js::cos(ang) * v, dvy, s, 0.0);
            }
            for _ in 0..self.leaves {
                let lvx = (vx / sp) * r.range(TEAR_V[0], TEAR_V[1]) + r.range(-TEAR_SIDE, TEAR_SIDE);
                let lvy = r.range(TEAR_VY[0], TEAR_VY[1]);
                let la = r.range(0.0, TAU);
                let va = r.range(-12.0, 12.0);
                let fl = r.range(0.0, TAU);
                let vf = r.range(8.0, 16.0);
                let life = r.range(TEAR_LIFE[0], TEAR_LIFE[1]);
                self.torn.push(Torn { x, y, vx: lvx, vy: lvy, a: la, va, fl, vf, life });
            }
            for _ in 0..self.sparks {
                let px = x + r.range(-SPARK_AT, SPARK_AT);
                let py = y + r.range(-SPARK_AT, SPARK_AT);
                let svx = r.range(-SPARK_V, SPARK_V);
                let svy = r.range(-SPARK_V, SPARK_V);
                let life = r.range(SPARK_LIFE[0], SPARK_LIFE[1]);
                let size = r.range(SPARK_SIZE[0], SPARK_SIZE[1]);
                self.ps.spawn(P::STAR, px, py, svx, svy, life, c[7], size, 0.0, 0);
            }
        }
        if !self.sunk && t >= SINK_AT {
            self.sunk = true;
            self.dirt(self.dirt_n / 2, SINK_SP);
        }
        let spots = &mut self.spots;
        self.drops.update(dt, |d, _g| {
            let w = d.s * 0.7 + r.range(0.2, 1.0);
            spots.push(Spot { x: d.x, t0: t, w });
        });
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
        let mut i = self.torn.len();
        while i > 0 {
            i -= 1;
            let l = &mut self.torn[i];
            l.life -= dt;
            if l.life <= 0.0 {
                self.torn.remove(i);
                continue;
            }
            l.step(dt);
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, s, t) = (&self.c, &self.s, self.t);
        // a hole torn in the floor where it comes up, sap spots where it sprays
        let k = 1.0 - smooth(1.15, 1.35, t);
        for xi in -(HOLE as i32)..=(HOLE as i32) {
            let x = xi as f64;
            p.dot(x, 0.0, if x.abs() < 3.0 { s[0] } else { s[1] }, k * (1.0 - x.abs() / 7.0));
        }
        for sp in &self.spots {
            let a = (1.0 - smooth(0.25, 0.6, t - sp.t0)) * (1.0 - smooth(1.2, 1.35, t));
            let mut x = (sp.x - sp.w).floor();
            while x <= (sp.x + sp.w).ceil() {
                p.dot(x, 0.0, if t - sp.t0 < 0.1 { c[6] } else { c[4] }, a);
                x += 1.0;
            }
        }
        self.ps.draw(p, Some(Pass::Back));
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, s, t, crack, sh) = (&self.c, &self.s, self.t, self.crack, self.sh);
        let pts = pose(t, sh.ls);
        // the smear: a fan of streaks
        if t > LASH + 0.04 && t < crack + 0.1 {
            let age = clamp01((t - crack + 0.02) / 0.12);
            let hist: Vec<Vec<[f64; 2]>> = (0..12).map(|k| pose(t - k as f64 * 0.0045, sh.ls)).collect();
            for k in 0..6 {
                haze(p, &[hist[k][N], hist[k + 1][N], hist[k + 1][N - 12], hist[k][N - 12]], if k < 2 { c[6] } else { c[5] }, 0.4 * (1.0 - k as f64 / 6.0) * (1.0 - age));
            }
            let mut i = N - 12;
            while i <= N {
                let q = (N - i) as f64 / 12.0;
                let col = if q < 0.1 {
                    WHITE
                } else if q < 0.3 {
                    c[7]
                } else if q < 0.55 {
                    c[6]
                } else if q < 0.8 {
                    c[5]
                } else {
                    c[4]
                };
                let len = js::round(11.0 * (1.0 - q * 0.6));
                let mut k = 0usize;
                while (k as f64) < len {
                    let kf = k as f64;
                    p.line(hist[k][i][0], hist[k][i][1], hist[k + 1][i][0], hist[k + 1][i][1], if k < 2 && q < 0.1 { WHITE } else { col }, (1.0 - age) * (if kf < len * 0.5 { 1.0 } else { 2.0 * (1.0 - kf / len) }));
                    k += 1;
                }
                i += 2;
            }
            p.glow_line(hist[0][N][0], hist[0][N][1], hist[6][N][0], hist[6][N][1], SMEAR_GLOW[0], c[5], SMEAR_GLOW[1] * (1.0 - age));
        }
        vine(p, &pts, c, sh);
        thorns(p, &pts, &self.tc, c, t, sh);
        let lk = smooth(LASH, crack, t) * (1.0 - smooth(crack, crack + 0.35, t));
        if lk > 0.0 {
            let mut i = 6;
            while i <= N {
                p.glow(pts[i][0], pts[i][1], LASH_GLOW[1], c[5], LASH_GLOW[2] * lk);
                i += LASH_GLOW[0] as usize;
            }
        }
        // the crack: a white burst of air lines and a glint at the tip
        let e = t - crack;
        if (0.0..BURST).contains(&e) {
            let [x, y] = pts[N];
            let k = 1.0 - e / BURST;
            for j in 0..7 {
                let a = (j as f64 / 7.0) * TAU + 0.3;
                let r0 = BURST_RAYS[0] + BURST_RAYS[1] * (1.0 - k);
                let r1 = r0 + BURST_RAYS[2] * k;
                p.line(x + js::cos(a) * r0, y + js::sin(a) * r0, x + js::cos(a) * r1, y + js::sin(a) * r1, if k > 0.5 { WHITE } else { c[6] }, 1.0);
            }
            p.ring(x, y, BURST_RING[0] + BURST_RING[1] * (1.0 - k), 1.0, c[7], k);
            sparkle(p, x, y, SPARKLE[0] * k, c[7], c[5], SPARKLE[1]);
        }
        for ch in &self.chips {
            draw_rock(p, ch.x, ch.y, ch.s, ch.a, &ch.pts, s, js::min(1.0, ch.life / 0.25), false);
        }
        for l in &self.torn {
            draw_leaf(p, l.x, l.y, TEAR_LEAF[0], TEAR_LEAF[1], l.a, l.fl, &[c[1], c[3], c[5], c[6]], js::min(1.0, l.life / 0.3));
        }
        self.drops.draw(p, c);
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}

