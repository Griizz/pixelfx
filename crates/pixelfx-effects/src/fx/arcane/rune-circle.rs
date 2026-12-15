// The floor glow and the specks rising off it follow Sprite Fusion's open-source mana heal
// (https://www.spritefusion.com/pixel-art-vfx/heal), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{floor_ring, glyph, mote};
use pixelfx::core::bounds::{cell_box, ellipse_reach, glow_reach, halo_reach};
use pixelfx::core::js;
use pixelfx::core::*;

// turning a quarter a loop keeps every part seamless: 16 ticks, a square, and 12 runes in a pattern of three
const D: f64 = 4.0;
const R: f64 = 46.0;
const RR: f64 = 39.0;
const RI: f64 = 23.0;
const RC: f64 = 7.0;
const SY: f64 = 0.3;
const NR: usize = 12;
// what reaches: the floor glow and the two beside it (radius and spacing in rings; strength), the column of light
// (radius, strength, height it fades out at, step), the studs outside the ring, the runes and the chasing sparks (how
// far a glyph and a sparkle reach), the motes (rise, lift off the floor, size) and the twinkles (height, nearest the
// middle); the pixels of each light source that can sit within one block of the halo's cells: the runes and chasing
// sparks, and the motes and twinkles
const FLOOR: (f64, f64) = (1.4, 0.24);
const SIDE: (f64, f64, f64) = (0.55, 0.7, 0.12);
const COLUMN: (f64, f64, f64, f64) = (26.0, 0.11, 80.0, 6.0);
const STUD: f64 = 3.5;
const RUNE_REACH: f64 = 6.0;
const CHASE_REACH: f64 = 5.0;
const CIRCLE_PX: f64 = 150.0;
const MOTES_PX: f64 = 40.0;
const MOTE_RISE: [f64; 2] = [26.0, 52.0];
const MOTE_LIFT: f64 = 2.0;
const MOTE_SIZE: f64 = 1.1;
const TWINKLE_H: [f64; 2] = [6.0, 34.0];
const TWINKLE_R: f64 = 8.0;

// the circle at its widest: its rings, studs and the sparks round them, the runes (a glyph above the band), the column
// of light and the glows on the floor, which have no source drawn there: they stay glows, at the circle's strength;
// the motes rising off it and the twinkles hanging over it
fn extent(o: &Opts) -> Extent {
    let cf = Cfg::new(o);
    let [ro, rr, ..] = cf.radii();
    let g = o.num("circle_glow");
    let ring = ellipse_reach(0.0, 0.0, ro + STUD + 1.0, (ro + STUD) * SY + 1.0);
    let lit = ellipse_reach(0.0, -3.0, rr, rr * SY).grow(RUNE_REACH).union(ellipse_reach(0.0, 0.0, ro, ro * SY).grow(CHASE_REACH));
    let mut e = ring.union(lit);
    e = e.union(glow_reach(0.0, 0.0, ro * FLOOR.0, FLOOR.1 * g));
    for s in [-1.0, 1.0] {
        e = e.union(glow_reach(s * ro * SIDE.0, 1.0, ro * SIDE.1, SIDE.2 * g));
    }
    let mut h = 0.0;
    while h < cf.column {
        e = e.union(glow_reach(0.0, -h, COLUMN.0, COLUMN.1 * (1.0 - h / COLUMN.2) * g));
        h += COLUMN.3;
    }
    let mut motes = Extent::ZERO;
    if cf.motes > 0 {
        // a streak of at most 16 cells a size, its speed that of the sway and the rise
        let len = js::min(16.0, 0.5 + js::hypot(0.8 * ro, 46.0) * 0.026) * MOTE_SIZE;
        motes = cell_box(-ro, -ro * SY - MOTE_LIFT - MOTE_RISE[1], ro, ro * SY - MOTE_LIFT).grow(len + 1.0);
    }
    if cf.twinkles > 0 {
        motes = motes.union(cell_box(-ro, -ro * SY - TWINKLE_H[1], ro, ro * SY - TWINKLE_H[0]).grow(6.0));
    }
    e = e.union(motes);
    e = e.union(halo_reach(lit, CIRCLE_PX, g));
    e.union(halo_reach(motes, MOTES_PX, o.num("motes_glow")))
}

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Rune circle",
        desc: "A rune circle turns on the floor in perspective: a carousel of runes lit by chasing light, a turning square, ticks, motes rising off it.",
        tags: &["arcane", "rune", "circle", "magic", "aura", "ground", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        // palette: PAL.arcane
        options: r##"{ "palette": ["#140a26", "#2b1252", "#481c88", "#6b2cc0", "#9a48ec", "#c684ff", "#ecc8ff", "#ffffff"], "size": 1, "turn": 1, "chase": 2, "circle_glow": 1, "column": 66, "motes": 76, "twinkles": 14, "motes_glow": 1, "seed": 8 }"##,
        controls: &[
            Control { key: "size", label: "Circle size", group: "Circle", help: "Scales the whole circle and its runes.", kind: ControlKind::Num { min: 0.5, max: 1.3, step: 0.05 } },
            Control { key: "turn", label: "Turn speed", group: "Circle", help: "Quarter turns the runes and square make each loop.", kind: ControlKind::Count { min: 0, max: 4 } },
            Control { key: "chase", label: "Chasing lights", group: "Circle", help: "Laps the two chasing sparks run round the ring each loop.", kind: ControlKind::Count { min: 0, max: 4 } },
            Control::glow("circle_glow", "Circle"),
            Control { key: "column", label: "Light column", group: "Glow", help: "Height of the soft column of light standing over the circle.", kind: ControlKind::Num { min: 0.0, max: 100.0, step: 2.0 } },
            Control { key: "motes", label: "Rising motes", group: "Motes", help: "Motes rising off the circle.", kind: ControlKind::Count { min: 0, max: 150 } },
            Control { key: "twinkles", label: "Twinkles", group: "Motes", help: "Twinkles hanging over the circle.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control::glow("motes_glow", "Motes"),
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

struct Cfg {
    k: f64,
    turn: f64,
    chase: f64,
    column: f64,
    motes: usize,
    twinkles: usize,
    // the glow of the circle and of the motes
    glow: [f64; 2],
}
impl Cfg {
    fn new(o: &Opts) -> Cfg {
        Cfg { k: o.num("size"), turn: o.num("turn"), chase: o.num("chase"), column: o.num("column"), motes: o.num("motes") as usize, twinkles: o.num("twinkles") as usize, glow: [o.num("circle_glow"), o.num("motes_glow")] }
    }
    // outer ring, rune band, inner ring, centre ring
    fn radii(&self) -> [f64; 4] {
        [R * self.k, RR * self.k, RI * self.k, RC * self.k]
    }
}
fn at(g: f64, r: f64) -> [f64; 2] {
    [js::cos(g) * r, js::sin(g) * r * SY]
}
fn gap(a: f64, b: f64) -> f64 {
    js::atan2(js::sin(a - b), js::cos(a - b)).abs()
}
fn tone(g: f64, hi: u32, lo: u32) -> u32 {
    if js::sin(g) < 0.0 {
        lo
    } else {
        hi
    }
}

fn circle(p: &mut Painter, c: &[u32], t: f64, far: bool, cf: &Cfg) {
    let ph = t / D;
    let [ro, rr, ri, rc] = cf.radii();
    let spin = (ph * TAU * cf.turn) / 4.0;
    let keep = move |g: f64| if far { js::sin(g) < 0.0 } else { js::sin(g) >= 0.0 };
    p.on(Layer::Back);
    // two sparks of light chase round the outer ring, twice a loop
    let chase = ph * TAU * cf.chase;
    let lit = |g: f64, w: f64| gap(g, chase) < w || gap(g, chase + PI) < w;
    floor_ring(
        p,
        0.0,
        0.0,
        ro,
        SY,
        |g: f64| {
            if lit(g, 0.22) {
                WHITE
            } else if lit(g, 0.5) {
                c[6]
            } else {
                tone(g, c[6], c[5])
            }
        },
        |_| 1.0,
        Some(&keep),
    );
    floor_ring(p, 0.0, 0.0, ri, SY, |g: f64| tone(g, c[5], c[4]), |_| 1.0, Some(&keep));
    floor_ring(p, 0.0, 0.0, rc, SY, |g: f64| tone(g, c[6], c[5]), |_| 1.0, Some(&keep));
    // studs set round the outside of the ring, turning with it
    for j in 0..16 {
        let g = spin + ((j as f64 + 0.5) * TAU) / 16.0;
        if (js::sin(g) < 0.0) != far {
            continue;
        }
        let [x, y] = at(g, ro + STUD);
        let hot = lit(g, 0.3);
        p.px(x, y, if hot { WHITE } else { tone(g, if j % 2 != 0 { c[5] } else { c[6] }, c[4]) });
        if j % 2 == 0 {
            for [dx, dy] in [[1.0, 0.0], [-1.0, 0.0]] {
                p.px(x + dx, y + dy, if hot { c[6] } else { tone(g, c[4], c[3]) });
            }
        }
    }
    // a square turning the other way inside the inner ring, its corners touching it
    let pts: Vec<[f64; 2]> = (0..4).map(|k| at(-spin + (k as f64 * TAU) / 4.0 + PI / 4.0, ri)).collect();
    for k in 0..4 {
        let [mut ax, mut ay] = pts[k];
        let [mut bx, mut by] = pts[(k + 1) % 4];
        if (ay < 0.0) != (by < 0.0) {
            let u = ay / (ay - by);
            let mx = ax + (bx - ax) * u;
            if (ay < 0.0) == far {
                bx = mx;
                by = 0.0;
            } else {
                ax = mx;
                ay = 0.0;
            }
        } else if (ay < 0.0) != far {
            continue;
        }
        p.line(ax, ay, bx, by, if far { c[4] } else { c[5] }, 1.0);
    }
    p.on(if far { Layer::Back } else { Layer::Base });
    // the runes stand in the band, riding round; bright at the front, dim behind, flaring as the light passes
    let mut gs: Vec<(usize, f64)> = (0..NR).map(|k| (k, spin + ((k as f64 + 0.5) * TAU) / NR as f64)).filter(|&(_, g)| (js::sin(g) < 0.0) == far).collect();
    gs.sort_by(|a, b| (js::sin(a.1) - js::sin(b.1)).partial_cmp(&0.0).unwrap());
    p.glowing(cf.glow[0], |p| {
    for (k, g) in gs {
        let [x, y] = at(g, rr);
        let hot = lit(g, 0.2);
        let bob = js::sin(ph * TAU * 4.0 + 4.0 * g) * 0.5;
        // the runes the light passes light most, the far ones least
        p.glowing(if hot { 1.0 } else if far { 0.25 } else { 0.45 }, |p| {
            glyph(
                p,
                [0.0, 3.0, 5.0][k % 3],
                x,
                y - 1.0 + bob,
                if hot {
                    WHITE
                } else if far {
                    c[5]
                } else {
                    c[6]
                },
                1.0,
                if hot {
                    c[5]
                } else if far {
                    c[2]
                } else {
                    c[3]
                },
            )
        });
    }
    });
}

// motes rising off the circle on a slow helix round its axis, swaying in; twinkles hanging over it
fn motes(p: &mut Painter, c: &[u32], t: f64, s: f64, far: bool, cf: &Cfg) {
    let [ro, rm, ri, _] = cf.radii();
    p.glowing(cf.glow[1], |p| {
    cycle(t, D, cf.motes, s * 5.0 + 1.0, |g: &Rng| g.range(1.1, 1.9), |age, life, r, _| {
        let g0 = r.range(0.0, TAU);
        let r0 = r.pick(&[ro, ro, rm, rm, ri]);
        let q = age / life;
        let g = g0 + q * r.range(0.6, 1.4);
        if (js::sin(g) < 0.0) != far {
            return;
        }
        let rr = r0 * (1.0 - 0.35 * q);
        let h = MOTE_LIFT + ease::out_quad(q) * r.range(MOTE_RISE[0], MOTE_RISE[1]);
        let x = js::cos(g) * rr;
        let y = js::sin(g) * rr * SY - h;
        let a = js::min(1.0, q * 5.0) * (1.0 - smooth(0.65, 1.0, q));
        let big = r.chance(0.2);
        let col = if r.chance(0.3) {
            WHITE
        } else if r.chance(0.6) {
            c[6]
        } else {
            c[5]
        };
        let size = if big { 1.1 } else { r.range(0.55, 0.9) };
        p.glowing(if big { 1.0 } else { 0.6 }, |p| mote(p, x, y, -js::sin(g) * rr * 0.8, -36.0 * (1.0 - q) - 10.0, col, size, a));
    });
    cycle(t, D, cf.twinkles, s * 5.0 + 2.0, 0.45, |age, life, r, _| {
        let g = r.range(0.0, TAU);
        if (js::sin(g) < 0.0) != far {
            return;
        }
        let rr = r.range(TWINKLE_R, ro);
        let x = js::cos(g) * rr;
        let y = js::sin(g) * rr * SY - r.range(TWINKLE_H[0], TWINKLE_H[1]);
        let k = js::sin((age / life) * PI);
        sparkle(p, x, y, 1.0 + 2.4 * k, c[6], c[5], 0.0);
    });
    });
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let cf = Cfg::new(o);
    let ro = cf.radii()[0];
    let pulse = 0.85 + 0.15 * js::sin((t / D) * TAU * 4.0);
    // the floor glows under the circle, and a soft light stands over it
    p.glow(0.0, 0.0, ro * FLOOR.0, c[4], FLOOR.1 * pulse * cf.glow[0]);
    for s in [-1.0, 1.0] {
        p.glow(s * ro * SIDE.0, 1.0, ro * SIDE.1, c[5], SIDE.2 * pulse * cf.glow[0]);
    }
    // a soft column of light standing over it, fading as it rises
    let mut h = 0.0;
    while h < cf.column {
        p.glow(0.0, -h, COLUMN.0, c[4], COLUMN.1 * pulse * (1.0 - h / COLUMN.2) * cf.glow[0]);
        h += COLUMN.3;
    }
    circle(p, &c, t, true, &cf);
    p.on(Layer::Back);
    motes(p, &c, t, o.num("seed"), true, &cf);
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let cf = Cfg::new(o);
    let ro = cf.radii()[0];
    let chase = (t / D) * TAU * cf.chase;
    circle(p, &c, t, false, &cf);
    p.on(Layer::Base);
    motes(p, &c, t, o.num("seed"), false, &cf);
    // the two sparks of light running round the ring
    p.glowing(cf.glow[0], |p| {
        for g in [chase, chase + PI] {
            let [x, y] = at(g, ro);
            sparkle(p, x, y, 2.5 + js::sin(t * 30.0) * 0.8, c[6], c[5], 0.0);
        }
    });
}
