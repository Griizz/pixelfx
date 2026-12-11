// The column recipe (ramp bands out from a white core, drifting strands, dithered edges, light every few rows)
// is adapted from Sprite Fusion's open-source holy light (https://www.spritefusion.com/pixel-art-vfx/holy-light),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{blob_shadow, blob_shadow_reach, glint, glint_reach, pool, Offscreen};
use pixelfx::core::bounds::{box_reach, ellipse_reach, glow_radius, glow_reach, reach, sweep};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 2.4;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Loot beam",
        desc: "A dropped sword in a tall pillar of rarity light: a white core thinning to the sky, rings pulsing across the floor, motes streaming up, a glint racing up the shaft.",
        tags: &["pickup", "loot", "beam", "rarity", "drop", "item", "loop"],
        geometry,
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#140a24", "#2c1250", "#4b1d86", "#7330c0", "#a050f0", "#c890ff", "#ecd4ff", "#ffffff"],
            "height": 150,
            "width": 4.2,
            "swell": 0.2,
            "haze": 0.2,
            "rings": 2,
            "reach": 24,
            "motes": 30,
            "seed": 4
        }"##,
        controls: &[
            Control { key: "height", label: "Beam height", group: "Beam", help: "How tall the pillar of light stands, in pixels.", kind: ControlKind::Num { min: 60.0, max: 150.0, step: 5.0 } },
            Control { key: "width", label: "Beam width", group: "Beam", help: "How wide the pillar is at its foot.", kind: ControlKind::Num { min: 2.0, max: 5.5, step: 0.1 } },
            Control { key: "swell", label: "Beat swell", group: "Beam", help: "How much the pillar swells as each ring leaves.", kind: ControlKind::Num { min: 0.0, max: 0.5, step: 0.02 } },
            Control { key: "haze", label: "Haze", group: "Beam", help: "Strength of the wide haze round the pillar.", kind: ControlKind::Num { min: 0.0, max: 0.5, step: 0.02 } },
            Control { key: "rings", label: "Floor rings", group: "Rings", help: "Rings pulsing out across the floor each cycle.", kind: ControlKind::Count { min: 1, max: 4 } },
            Control { key: "reach", label: "Ring reach", group: "Rings", help: "How far the rings spread, in pixels.", kind: ControlKind::Num { min: 12.0, max: 36.0, step: 1.0 } },
            Control { key: "motes", label: "Motes", group: "Motes", help: "Motes streaming up round the beam.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "palette", label: "Rarity colours", group: "Colour", help: "Rarity ramp, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const STEEL: &[&str] = &["#151726", "#2c3149", "#4f5775", "#8a93b3", "#d6dcef", "#ffffff"];
const GOLD: &[&str] = &["#3a2008", "#7a4a10", "#b8801c", "#e8b432", "#ffe27a", "#fff6cc"];
const LEATHER: &[&str] = &["#1e0f0e", "#3e2016", "#633620"];
// what reaches: the beat's peak, the sword's scratch layer (size, where it starts) and the glint on its blade (arm,
// strength), the shadow's half-width, the floor's pool (half-width, half-height, strength) and the light in front
// of it (half-width, half-height), the dots of the floor (half-width, rows), the rings (start radius, flattening,
// thickness, glow radius and strength at their ends), the column (narrowing with height, width at the foot and
// its fall-off, how far its edge goes out of its width, close glow: radius per width, extra, strength, swell with
// the beat; haze: radius; fade from; near from and to), the glint racing up (arm, strength, glow radius and
// strength), the flare at the foot (centre, radius, swell with the beat, wobble, strength, swell), the glow over
// the foot (height, radius, strength, swell) and the motes (life, reach out of the column base and spread,
// speed, sway, rise, glint arm and strength, glow radius and strength)
const BEAT_MAX: f64 = 1.0;
const SWORD_SIZE: [usize; 2] = [40, 24];
const SWORD_AT: [f64; 2] = [-16.0, -12.0];
const BLADE_GLINT: [f64; 2] = [2.6, 0.5];
const SHADOW_RX: f64 = 12.5;
const FLOOR_POOL: [f64; 3] = [34.0, 5.0, 0.14];
const FRONT_POOL: [f64; 2] = [30.0, 6.0];
const FLOOR_DOTS: [f64; 2] = [16.0, 2.0];
const RING_R0: f64 = 3.0;
const RING_SY: f64 = 0.2;
const RING_TH: f64 = 3.2;
const RING_GLOW: [f64; 2] = [8.0, 0.35];
const TAPER: f64 = 0.45;
const FOOT_W: [f64; 2] = [3.2, 7.0];
const EDGE: f64 = 1.6;
const CLOSE: [f64; 4] = [2.6, 6.0, 0.36, 0.4];
const HAZE_R: f64 = 34.0;
const FADE_FROM: f64 = 0.25;
const NEAR: [f64; 2] = [8.0, 20.0];
const RUN_GLINT: [f64; 4] = [3.5, 0.6, 14.0, 0.45];
const FLARE: [f64; 6] = [-5.0, 8.0, 3.0, 0.8, 0.6, 0.4];
const OVER_FOOT: [f64; 4] = [-16.0, 16.0, 0.12, 0.25];
const MOTE_LIFE: [f64; 2] = [1.0, 2.2];
const MOTE_OUT: [f64; 4] = [3.0, 4.0, 15.0, 1.6];
const MOTE_SPEED: [f64; 2] = [22.0, 52.0];
const MOTE_INNER: f64 = 1.5;
const MOTE_UP: [f64; 2] = [1.0, 10.0];
const MOTE_GLINT: [f64; 2] = [2.0, 0.4];
const MOTE_GLOW: [f64; 2] = [3.5, 0.35];

// the time since the last ring left the foot, in loop phase, for ring k of n
fn since(ph: f64, k: usize, n: usize) -> f64 {
    (((ph - (0.08 + k as f64 / n as f64)) % 1.0) + 1.0) % 1.0
}

// the sword lying where it fell, 22 px from pommel to point: it rests on its guard and its tip, so the hilt
// lifts off the floor. Built column by column on a stepped axis so its lines stay crisp at 1x.
// The beam rises from the guard; the blade reaches out of the light to the right.
const OX: f64 = 4.0;
fn axis(x: f64) -> f64 {
    (-4.0 + (x + 4.0) / 7.0 + 0.5).floor()
}

// the column's rows, from the foot to `height`: its edge, the close glow and the haze, from the same numbers as the
// drawing at the beat's peak; round it go the haze and glows at the top, the glint racing up with its glow, the flare
// and the glow at its foot, the motes (out to their reach, up to the column's top), the rings across the floor (the
// band, and the glows at its ends) and, on the floor, the dots, the pools, the sword and its shadow
fn geometry(o: &Opts) -> Geometry {
    let (hh, bw, swell, haze) = (o.num("height"), o.num("width"), o.num("swell"), o.num("haze"));
    let mut e = Extent::ZERO;
    let mut y = -1.0;
    while y >= -hh {
        let h = -y - 0.5;
        let u = h / hh;
        let fade = 1.0 - smooth(FADE_FROM, 1.0, u);
        let w = (bw * (1.0 - TAPER * u) + FOOT_W[0] * js::exp(-h / FOOT_W[1])) * (1.0 + swell * BEAT_MAX);
        let xmax = (w * EDGE).ceil();
        e = e.union(Extent::new(xmax, -y, xmax + 1.0, 0.0));
        let near = smooth(NEAR[0], NEAR[1], h);
        if js::i32(y) & 3 == 0 {
            e = e.union(glow_reach(0.5, y, w * CLOSE[0] + CLOSE[1], CLOSE[2] * near * (0.3 + 0.7 * fade) * (1.0 + CLOSE[3] * BEAT_MAX)));
        }
        if js::i32(y) & 15 == 0 {
            e = e.union(glow_reach(0.5, y, HAZE_R, haze * near * (0.25 + 0.75 * fade)));
        }
        y -= 1.0;
    }
    e = e.union(sweep(glint_reach(RUN_GLINT[0], RUN_GLINT[1]), [0.0, 0.0], [-hh, -4.0]));
    e = e.union(sweep(reach(0.5, 0.0, glow_radius(RUN_GLINT[2], RUN_GLINT[3])), [0.0, 0.0], [-hh, -4.0]));
    e = e.union(reach(0.5, FLARE[0], FLARE[1] + FLARE[2] * BEAT_MAX + FLARE[3] + 1.0));
    e = e.union(reach(0.5, OVER_FOOT[0], glow_radius(OVER_FOOT[1], OVER_FOOT[2] + OVER_FOOT[3] * BEAT_MAX)));
    if o.num("motes") > 0.0 {
        let x = MOTE_OUT[2] + MOTE_OUT[3];
        let mote = glint_reach(MOTE_GLINT[0], MOTE_GLINT[1]).union(reach(0.5, 0.5, glow_radius(MOTE_GLOW[0], MOTE_GLOW[1])).plus(Extent::new(0.0, 0.0, 0.0, 3.0)));
        e = e.union(sweep(mote, [-x, x], [-hh, -MOTE_UP[0]]));
    }
    let r = RING_R0 + o.num("reach");
    let glow = glow_radius(RING_GLOW[0], RING_GLOW[1]);
    e = e.union(ellipse_reach(0.5, 0.0, r + 0.5, r * RING_SY + 0.5)).union(reach(0.5 + r, -1.0, glow)).union(reach(0.5 - r, -1.0, glow));
    e = e.union(box_reach(0.5 - FLOOR_POOL[0], -FLOOR_POOL[1], 0.5 + FLOOR_POOL[0], FLOOR_POOL[1]));
    e = e.union(box_reach(-FRONT_POOL[0], -0.5, FRONT_POOL[0] + 1.0, FRONT_POOL[1]));
    e = e.union(Extent::new(FLOOR_DOTS[0], 0.0, FLOOR_DOTS[0] + 1.0, FLOOR_DOTS[1] + 1.0));
    e = e.union(Extent::new(-SWORD_AT[0], -SWORD_AT[1], SWORD_AT[0] + SWORD_SIZE[0] as f64, SWORD_AT[1] + SWORD_SIZE[1] as f64));
    e = e.union(sweep(glint_reach(BLADE_GLINT[0], BLADE_GLINT[1]), [3.0, 12.0], [-6.0, -2.0]));
    e.union(blob_shadow_reach([OX - 0.5, OX - 0.5], SHADOW_RX, 0.0)).slack().geometry()
}

fn sword(p: &mut Painter, c: &[u32], ph: f64) {
    let steel = ramp(STEEL);
    let gold = ramp(GOLD);
    let leather = ramp(LEATHER);
    let edge_lit = |x: f64| if (x + OX - 0.5).abs() < 6.0 { c[6] } else { mix(steel[4], c[6], 0.45) };
    let mut l = Offscreen::new(SWORD_SIZE[0], SWORD_SIZE[1]);
    l.begin(SWORD_AT[0], SWORD_AT[1]);
    let mut set = |x: f64, y: f64, col: u32| l.set(x + OX, y, col);
    for xi in -11..=10 {
        let x = xi as f64;
        let a = axis(x);
        if xi <= -9 {
            // the pommel: a stone that holds the beam's colour
            let m = xi + 10;
            if m == 0 {
                set(x, a - 1.0, c[6]);
                set(x, a, WHITE);
                set(x, a + 1.0, c[4]);
            } else {
                set(x, a, if m < 0 { c[5] } else { c[3] });
            }
        } else if xi <= -5 {
            // the grip, wrapped in leather
            set(x, a, leather[if xi % 2 != 0 { 2 } else { 1 }]);
            set(x, a + 1.0, leather[if xi % 2 != 0 { 1 } else { 0 }]);
        } else if xi <= -3 {
            // the guard, gold catching the beam on its lit face, a small stone at its heart
            let mut y = a - 3.0;
            while y <= a + 3.0 {
                let end = y == a - 3.0 || y == a + 3.0;
                let col = if y == a {
                    if xi == -4 {
                        c[6]
                    } else {
                        c[4]
                    }
                } else if xi == -4 {
                    if end {
                        gold[3]
                    } else {
                        mix(gold[4], c[6], 0.3)
                    }
                } else if end {
                    gold[0]
                } else {
                    gold[1]
                };
                set(x, y, col);
                y += 1.0;
            }
        } else {
            // the blade: backlit by the beam, a dark body with the beam's colour running along its upper edge
            let tip = xi - 8;
            if tip < 1 {
                set(x, a - 1.0, edge_lit(x));
            }
            if tip < 2 {
                set(x, a, if tip == 1 { edge_lit(x) } else { mix(steel[3], c[4], 0.2) });
            }
            set(x, a + 1.0, if tip == 2 { steel[2] } else { steel[0] });
        }
    }
    l.outline(hex("#0d0b14"), false).draw(p, 0.0, 0.0, 1.0, None);
    // a glint slides down the blade's edge once a loop
    let g = (ph - 0.72) / 0.16;
    if g > 0.0 && g < 1.0 {
        let x = -1.0 + 9.0 * ease::in_out_sine(g);
        glint(p, x + OX, axis(js::round(x)) - 1.0, BLADE_GLINT[0] * js::sin(g * PI), WHITE, BLADE_GLINT[1], scale(WHITE, 0.8));
    }
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ph = t / D;
    // the floor: a pool of rarity light, a bright spot right under the item
    pool(p, 0.5, 0.0, FLOOR_POOL[0], FLOOR_POOL[1], c[4], FLOOR_POOL[2]);
    // light thrown on the floor in front, kept off the item itself
    p.shade(-FRONT_POOL[0], -0.5, FRONT_POOL[0] + 1.0, FRONT_POOL[1], |x, y, out| {
        let dx = (x - 0.5) / FRONT_POOL[0];
        let dy = y / FRONT_POOL[1];
        let d = dx * dx + dy * dy;
        if d >= 1.0 {
            return 0;
        }
        out.l = c[5];
        out.k = 0.4 * js::pow(1.0 - d.sqrt(), 2.0);
        0
    });
    for xi in -16..=16 {
        let x = xi as f64;
        let q = x.abs() / 16.5;
        let a = 1.35 - q * 1.25;
        p.dot(x, 0.0, if q < 0.3 { WHITE } else if q < 0.6 { c[6] } else { c[5] }, a);
        if q < 0.75 {
            p.dot(x, 1.0, if q < 0.3 { c[6] } else if q < 0.55 { c[5] } else { c[4] }, a * 0.8);
        }
        if q < 0.4 {
            p.dot(x, 2.0, c[4], a * 0.5);
        }
    }
    // the far half of each ring, behind the item and the beam
    let n = o.num("rings") as usize;
    let reach = o.num("reach");
    for k in 0..n {
        ring(p, &c, since(ph, k, n) * D, true, reach);
    }
    p.on(Layer::Base);
    column(p, &c, t, D, o);
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ph = t / D;
    // a soft shadow where it lies, dark in the middle of the lit floor
    p.on(Layer::Back);
    blob_shadow(p, OX - 0.5, SHADOW_RX, 0.95, 0.0);
    p.on(Layer::Base);
    sword(p, &c, ph);
    let n = o.num("rings") as usize;
    let reach = o.num("reach");
    for k in 0..n {
        ring(p, &c, since(ph, k, n) * D, false, reach);
    }
    motes(p, &c, t, D, o);
}

// a ring of light that pulses out across the floor from the item's foot
fn ring(p: &mut Painter, c: &[u32], a: f64, back: bool, reach: f64) {
    let l1 = 1.1;
    let k = a / l1;
    if k >= 1.0 {
        return;
    }
    let r = RING_R0 + reach * ease::out_cubic(k);
    let th = js::max(1.0, RING_TH * (1.0 - k));
    band(p, 0.5, 0.0, r, RING_SY, th, js::min(1.0, 1.25 * (1.0 - k)), &[c[2], c[4], c[5], c[6]], |g| (js::sin(g) < 0.0) == back, k < 0.12);
    if !back {
        for s in [-1.0, 1.0] {
            p.glow(0.5 + s * r, -1.0, RING_GLOW[0], c[5], RING_GLOW[1] * (1.0 - k));
        }
    }
}

// the column: bands of the ramp out from a white core, strands drifting through it, pulses climbing it, the
// whole thing thinning and dithering away towards the sky; it swells as each ring leaves its foot
fn column(p: &mut Painter, c: &[u32], t: f64, tt: f64, o: &Opts) {
    let ph = t / tt;
    let (hh, bw, swell, haze, n) = (o.num("height"), o.num("width"), o.num("swell"), o.num("haze"), o.num("rings") as usize);
    let mut beat = 0.0;
    for k in 0..n {
        let s = since(ph, k, n) * tt;
        beat = js::max_n(&[beat, js::exp(-s * 7.0) * (if s < 0.5 { 1.0 } else { 0.0 }), js::exp(-((tt - s) * 30.0))]);
    }
    // the glint racing up the shaft once a loop
    let gq = (ph - 0.22) / 0.42;
    let gh = if gq > 0.0 && gq < 1.0 { 4.0 + (hh - 4.0) * ease::in_quad(gq) } else { -100.0 };
    let shimmer = (ph * 24.0).floor();
    let mut y = -1.0;
    while y >= -hh {
        let h = -y - 0.5;
        let u = h / hh;
        let fade = 1.0 - smooth(FADE_FROM, 1.0, u);
        // it narrows with height until only the core is left, and the core breaks into dashes near the top
        let w = (bw * (1.0 - TAPER * u) + FOOT_W[0] * js::exp(-h / FOOT_W[1])) * (1.0 + swell * beat);
        // dashes of uneven length, flickering, as the column gives out
        let seg = (h / 3.0 + rand!((h / 9.0).floor(), 5) * 2.0).floor();
        let flick = (ph * 12.0).floor();
        if u > 0.66 && rand!(seg, flick, 7) > 1.75 - u * 1.65 {
            y -= 1.0;
            continue;
        }
        let thread = u > 0.58 && rand!(seg, flick, 9) < (u - 0.58) * 3.0;
        let climb = if ((((h / 30.0 - ph * 3.0) % 1.0) + 1.0) % 1.0) < 0.1 { 1.0 } else { 0.0 };
        let trail = if gh - h > 0.0 && gh - h < 18.0 { 1.0 - (gh - h) / 18.0 } else { 0.0 };
        let xmax = if thread { 0.0 } else { (w * EDGE).ceil() };
        let mut x = -xmax;
        while x <= xmax {
            let q = x.abs() / w;
            let cw = 0.2 + 0.18 * (1.0 - smooth(0.0, 0.5, u));
            let mut lvl: f64 = if q < cw {
                0.0
            } else if q < 0.47 {
                1.0
            } else if q < 0.72 {
                2.0
            } else if q < 1.0 {
                3.0
            } else {
                4.0
            };
            for s in 0..3 {
                let s = s as f64;
                let sx = (s - 1.0) * w * 0.55 + js::sin(h * 0.09 + ph * TAU * (s + 1.0) + s * 2.0) * 0.9;
                if (x - sx).abs() < 0.5 {
                    lvl = js::max(0.0, lvl - 1.0);
                }
            }
            if rand!(y, shimmer, 3) < 0.05 && lvl > 0.0 {
                lvl -= 1.0;
            }
            if q < 0.72 {
                lvl = js::max(0.0, lvl - climb - (if trail > 0.3 { 1.0 } else { 0.0 }));
            }
            // the core and inner bands are solid light; only the fringe is dithered, and it goes first
            let a = if lvl <= 2.0 { 1.0 } else { ((1.55 - q) / 0.75) * fade * 1.2 };
            if a > 0.0 {
                let col = if thread {
                    if u > 0.85 {
                        c[6]
                    } else {
                        WHITE
                    }
                } else if lvl == 0.0 {
                    if u > 0.8 {
                        c[6]
                    } else {
                        WHITE
                    }
                } else {
                    c[(7.0 - lvl) as usize]
                };
                p.dot(x, y, col, a);
            }
            x += 1.0;
        }
        // light all along it: a close glow, and a wide haze that fades with the column
        let near = smooth(NEAR[0], NEAR[1], h);
        if js::i32(y) & 3 == 0 {
            p.glow(0.5, y, w * CLOSE[0] + CLOSE[1], c[5], CLOSE[2] * near * (0.3 + 0.7 * fade) * (1.0 + CLOSE[3] * beat));
        }
        if js::i32(y) & 15 == 0 {
            p.glow(0.5, y, HAZE_R, c[4], haze * near * (0.25 + 0.75 * fade));
        }
        y -= 1.0;
    }
    if gh > 0.0 {
        glint(p, 0.0, -gh, RUN_GLINT[0] * (1.0 - gq * 0.5), c[6], RUN_GLINT[1], scale(c[6], 0.8));
        p.glow(0.5, -gh, RUN_GLINT[2], c[5], RUN_GLINT[3]);
    }
    // the foot of the beam burns brightest: a small flare where it rises out of the item
    flare(p, 0.5, FLARE[0], FLARE[1] + FLARE[2] * beat + js::sin(ph * TAU * 4.0) * FLARE[3], FLARE[4] + FLARE[5] * beat, c);
    p.glow(0.5, OVER_FOOT[0], OVER_FOOT[1], c[4], OVER_FOOT[2] + OVER_FOOT[3] * beat);
}

// motes streaming up round the beam, a few twinkling
fn motes(p: &mut Painter, c: &[u32], t: f64, tt: f64, o: &Opts) {
    let (seed, hh) = (o.num("seed"), o.num("height"));
    cycle(t, tt, o.num("motes") as usize, seed, |g: &Rng| g.range(MOTE_LIFE[0], MOTE_LIFE[1]), |age, life, r, _| {
        let inner = r.chance(0.3);
        let side = r.sign();
        let x0 = if inner { r.range(-MOTE_OUT[0], MOTE_OUT[0]) } else { side * r.range(MOTE_OUT[1], MOTE_OUT[2]) };
        let vy = r.range(MOTE_SPEED[0], MOTE_SPEED[1]) * (if inner { MOTE_INNER } else { 1.0 });
        let fr = r.range(1.5, 3.5);
        let x = x0 + js::sin(age * fr + r.range(0.0, TAU)) * MOTE_OUT[3];
        let y = -r.range(MOTE_UP[0], MOTE_UP[1]) - vy * age;
        let k = js::min_n(&[1.0, age / 0.25, (life - age) / 0.5]);
        if k <= 0.0 || y < -hh {
            return;
        }
        if r.chance(0.22) {
            let fr = r.range(9.0, 14.0);
            let tw = 0.5 + 0.5 * js::sin(age * fr + r.range(0.0, TAU));
            if tw * k > 0.3 {
                glint(p, x, y, if tw > 0.75 { MOTE_GLINT[0] } else { 1.0 }, c[6], MOTE_GLINT[1] * k, scale(c[6], 0.8));
            }
            return;
        }
        p.dot(x, y, if inner { WHITE } else { c[6] }, k * 1.5);
        p.dot(x, y + 1.0, if inner { c[6] } else { c[4] }, k);
        p.dot(x, y + 2.0, c[3], k * 0.6);
        p.glow(x + 0.5, y + 0.5, MOTE_GLOW[0], c[5], MOTE_GLOW[1] * k);
    });
}
