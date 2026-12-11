use super::lib_::{halo, lit};
use pixelfx::core::bounds::{box_reach, glow_reach, reach, rect};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Necro skulls",
        desc: "Spectral skulls circle a cold green flame on a tilted orbit, passing behind and before it, eyes lit, trailing curls of ghost smoke.",
        tags: &["shadow", "necromancy", "skull", "orbit", "ghost", "spectral", "magic", "loop"],
        canvas: reach!(extent),
        duration: 3.0,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#040e10", "#0a2228", "#0f3d44", "#16615f", "#23907f", "#45c4a0", "#9af0c8", "#e8fff4"],
            "bone": ["#0c1a1c", "#2c4a4a", "#5c847c", "#a6cdb8", "#e4fff0"],
            "skulls": 5,
            "orbit": 42,
            "tilt": -0.12,
            "turns": 1,
            "trail": 8,
            "flame_h": 34,
            "flame_w": 10,
            "sparks": 18,
            "seed": 6
        }"##,
        controls: &[
            Control { key: "skulls", label: "Skulls", group: "Skulls", help: "Spectral skulls circling the flame.", kind: ControlKind::Count { min: 2, max: 8 } },
            Control { key: "orbit", label: "Orbit width", group: "Skulls", help: "Half-width of the skulls' orbit.", kind: ControlKind::Num { min: 25.0, max: 55.0, step: 1.0 } },
            Control { key: "tilt", label: "Orbit tilt", group: "Skulls", help: "How far the orbit leans (negative leans it the other way).", kind: ControlKind::Num { min: -0.4, max: 0.4, step: 0.02 } },
            Control { key: "turns", label: "Orbits per loop", group: "Skulls", help: "Laps the skulls make each loop.", kind: ControlKind::Count { min: 1, max: 3 } },
            Control { key: "trail", label: "Smoke trail", group: "Skulls", help: "Puffs of ghost smoke trailing each skull.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "flame_h", label: "Flame height", group: "Flame", help: "How tall the cold flame burns.", kind: ControlKind::Num { min: 20.0, max: 48.0, step: 1.0 } },
            Control { key: "flame_w", label: "Flame width", group: "Flame", help: "How wide the cold flame burns.", kind: ControlKind::Num { min: 5.0, max: 16.0, step: 0.5 } },
            Control { key: "sparks", label: "Rising motes", group: "Flame", help: "Motes and cold sparks rising off the flame.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
            Control { key: "bone", label: "Bone colours", group: "Colour", help: "Colours of the skulls, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const CY: f64 = -52.0;
const FB: f64 = -32.0;
const D: f64 = 3.0;

/// the orbit's shape: skull count, half-width, tilt, laps per loop
#[derive(Clone, Copy)]
struct Orbit {
    n: usize,
    rx: f64,
    tilt: f64,
    turns: f64,
}
impl Orbit {
    fn from(o: &Opts) -> Orbit {
        Orbit { n: o.num("skulls") as usize, rx: o.num("orbit"), tilt: o.num("tilt"), turns: o.num("turns") }
    }
}

// the orbit's depth: the skulls bob this much, and the ring is this fraction of its width tall
const BOB: f64 = 2.0;
fn ring_y(rx: f64) -> f64 {
    (rx * 11.0) / 42.0
}
// a skull's sprite sits this far (x, y) up and left of its place; its glows (radius, strength) at the eyes and body
const SPRITE_AT: (f64, f64) = (5.0, 6.0);
const EYE_GLOW: (f64, f64) = (6.0, 0.45);
const BODY_GLOW: (f64, f64) = (11.0, 0.18);
// the smoke: the puffs' radius (start, growth), how far they rise over their life, and drop below the skull
const TAIL: (f64, f64, f64, f64) = (2.0, 3.6, 7.0, 2.0);
// the flame's margin round its shader box, its glows (height share / y, radius, strength), and the orbit's own
const FLAME_PAD: f64 = 4.0;
const FLAME_FOOT: f64 = 2.0;
const FLAME_GLOW: (f64, f64, f64) = (0.35, 40.0, 0.45);
const HEART_GLOW: (f64, f64, f64) = (5.0, 12.0, 0.25);
const BASE_GLOW: (f64, f64, f64) = (-1.0, 40.0, 0.2);
const HALO: (f64, f64) = (46.0, 0.12);
// the rising motes: spread, sway, where they start above the flame's foot, how far they rise, their glow
const MOTE_X: f64 = 6.0;
const MOTE_SWAY: f64 = 3.0;
const MOTE_FROM: f64 = 6.0;
const MOTE_RISE: (f64, f64) = (36.0, 56.0);
const MOTE_GLOW: (f64, f64) = (3.0, 0.3);

// the orbit's ellipse, tilted, and what rides on it (the skulls, their eyes' light and glow, their smoke), the flame,
// the motes rising off it, and the glows round it
fn extent(o: &Opts) -> Extent {
    let (ob, fh, w) = (Orbit::from(o), o.num("flame_h"), o.num("flame_w"));
    let (ax, ay) = (ob.rx, ring_y(ob.rx));
    let (hx, hy) = ((ax * js::cos(ob.tilt)).hypot(ay * js::sin(ob.tilt)), (ax * js::sin(ob.tilt)).hypot(ay * js::cos(ob.tilt)) + BOB);
    let place = rect([-hx, hx], [CY - hy, CY + hy]);
    let sprite = place.plus(rect([-SPRITE_AT.0 - 0.5, SKULL[0].len() as f64 - SPRITE_AT.0 + 0.5], [-SPRITE_AT.1 - 0.5, SKULL.len() as f64 - SPRITE_AT.1 + 0.5]));
    let skulls = sprite.union(lit(sprite, EYE_GLOW.0, EYE_GLOW.1)).union(lit(place, BODY_GLOW.0, BODY_GLOW.1));
    let smoke = place.plus(rect([0.0; 2], [-TAIL.2 + TAIL.3, TAIL.3])).grow(TAIL.0 + TAIL.1 + 0.5);
    let flame = box_reach(-w - FLAME_PAD, FB - fh - FLAME_PAD, w + FLAME_PAD, FB + FLAME_FOOT).union(glow_reach(0.0, FB - fh * FLAME_GLOW.0, FLAME_GLOW.1, FLAME_GLOW.2)).union(glow_reach(0.0, FB - HEART_GLOW.0, HEART_GLOW.1, HEART_GLOW.2));
    let motes = rect([-MOTE_X - MOTE_SWAY, MOTE_X + MOTE_SWAY], [FB - MOTE_FROM - MOTE_RISE.1, FB - MOTE_FROM]);
    let motes = motes.grow(1.0).union(lit(motes, MOTE_GLOW.0, MOTE_GLOW.1));
    let ring = glow_reach(0.0, BASE_GLOW.0, BASE_GLOW.1, BASE_GLOW.2).union(reach(0.0, CY, HALO.0));
    skulls.union(smoke).union(flame).union(motes).union(ring)
}
const SKULL: &[&str] = &[
    "...kkkkk...",
    ".kkhhhllkk.",
    "khhhhlllmmk",
    "khhllllllmk",
    "kleeeleeemk",
    "kleeeleeedk",
    "kmleelleedk",
    ".kmllnllmk.",
    ".kmmlnlmdk.",
    "..kmmmmmk..",
    "..ktgtgtk..",
    "...kkkkk...",
];

#[derive(Clone, Copy)]
struct SkullAt {
    x: f64,
    y: f64,
    z: f64,
}

// a skull's place at t: round the tilted orbit, bobbing; z > 0 is in front of the flame
fn skull_at(i: usize, t: f64, ob: Orbit) -> SkullAt {
    let a = (TAU * ob.turns * t) / D + (i as f64 * TAU) / ob.n as f64;
    let ex = js::cos(a) * ob.rx;
    let ey = js::sin(a) * ring_y(ob.rx);
    let bob = js::sin((TAU * 2.0 * t) / D + i as f64 * 1.7) * BOB;
    SkullAt { x: ex * js::cos(ob.tilt) - ey * js::sin(ob.tilt), y: CY + ex * js::sin(ob.tilt) + ey * js::cos(ob.tilt) + bob, z: js::sin(a) }
}

// ghost smoke curling off behind each skull along its orbit
fn tail(p: &mut Painter, c: &[u32], i: usize, t: f64, ob: Orbit, trail: usize) {
    let mut k = trail;
    while k >= 1 {
        let tt = t - k as f64 * 0.05;
        let s = skull_at(i, tt, ob);
        let age = k as f64 / trail as f64;
        let r = TAIL.0 + age * TAIL.1;
        let a = (1.0 - age) * 0.5 * (0.6 + 0.4 * (s.z + 1.0) / 2.0);
        p.disc(s.x, s.y - age * TAIL.2 + TAIL.3, r, if age < 0.4 { c[5] } else if age < 0.7 { c[4] } else { c[3] }, a);
        k -= 1;
    }
}

fn draw_skull(p: &mut Painter, c: &[u32], kk: &[u32], s: SkullAt, t: f64, i: usize) {
    let front = s.z >= 0.0;
    let depth = 0.55 + 0.45 * (s.z + 1.0) / 2.0;
    let pal: [(char, u32); 9] = if front {
        [('k', kk[0]), ('d', kk[1]), ('m', kk[2]), ('l', kk[3]), ('h', kk[4]), ('e', c[0]), ('n', c[0]), ('t', kk[3]), ('g', kk[0])]
    } else {
        [('k', kk[0]), ('d', kk[0]), ('m', kk[1]), ('l', kk[2]), ('h', kk[3]), ('e', c[0]), ('n', c[0]), ('t', kk[2]), ('g', kk[0])]
    };
    let x0 = js::round(s.x) - SPRITE_AT.0;
    let y0 = js::round(s.y) - SPRITE_AT.1;
    p.sprite(SKULL, &pal, x0, y0, &SpriteOpts::default());
    // eyes: cold points of light in the dark, flaring as the skull swings toward us
    let k = (0.5 + 0.5 * js::sin((TAU * 3.0 * t) / D + i as f64 * 2.1)) * 0.5 + 0.5;
    for ex in [3.0, 7.0] {
        p.px(x0 + ex + 0.5, y0 + 5.5, if front { if k > 0.75 { WHITE } else { c[7] } } else { c[6] });
        if front {
            p.px(x0 + ex + 0.5, y0 + 4.5, c[5]);
        }
        p.glow(x0 + ex + 1.0, y0 + 6.0, EYE_GLOW.0, c[5], EYE_GLOW.1 * depth * k);
    }
    p.glow(s.x, s.y, BODY_GLOW.0, c[4], BODY_GLOW.1 * depth);
}

// the cold flame
fn flame(p: &mut Painter, c: &[u32], t: f64, fh: f64, w: f64) {
    let scroll = t / D;
    p.shade(-w - FLAME_PAD, FB - fh - FLAME_PAD, w + FLAME_PAD, FB + FLAME_FOOT, |x, y, out| {
        let u = (FB - y) / fh;
        if u < -0.04 || u >= 1.0 {
            return 0;
        }
        let n1 = tile_noise(x * 0.3, y * 0.2 + scroll * 8.0, 0.0, 8.0, 3.0);
        let n2 = tile_noise(x * 0.6, y * 0.45 + scroll * 16.0, 0.0, 16.0, 5.0);
        let prof = if u < 0.22 { 0.35 + 0.65 * (js::max(0.0, u) / 0.22).sqrt() } else { js::pow(1.0 - (u - 0.22) / 0.78, 0.85) };
        let ww = w * prof * (1.0 + 0.3 * n1) + n2 * 2.2 * u;
        let sway = n1 * 3.0 * u * u;
        let d = (x - sway).abs() / js::max(0.6, ww);
        if d > 1.0 {
            return 0;
        }
        let heat = js::pow(1.0 - d, 0.7) * js::pow(js::max(0.0, 1.0 - u), 0.55) + n2 * 0.12;
        if ((js::i32(x.floor()) + js::i32(y.floor())) & 1) == 0 {
            out.k = 0.16 * heat;
        }
        if heat > 0.82 {
            WHITE
        } else if heat > 0.66 {
            c[7]
        } else if heat > 0.46 {
            c[6]
        } else if heat > 0.27 {
            c[5]
        } else if heat > 0.12 {
            c[4]
        } else {
            c[3]
        }
    });
    p.glow(0.0, FB - fh * FLAME_GLOW.0, FLAME_GLOW.1, c[5], FLAME_GLOW.2);
    p.glow(0.0, FB - HEART_GLOW.0, HEART_GLOW.1, c[7], HEART_GLOW.2);
}

fn order(t: f64, front: bool, ob: Orbit) -> Vec<(usize, SkullAt)> {
    let mut v: Vec<(usize, SkullAt)> = (0..ob.n).map(|i| (i, skull_at(i, t, ob))).filter(|(_, s)| if front { s.z >= 0.0 } else { s.z < 0.0 }).collect();
    v.sort_by(|a, b| (a.1.z - b.1.z).partial_cmp(&0.0).unwrap());
    v
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let k = fit(&o.ramp("bone"), 5);
    let (ob, trail) = (Orbit::from(o), o.num("trail") as usize);
    p.glow(0.0, BASE_GLOW.0, BASE_GLOW.1, c[4], BASE_GLOW.2);
    // the far half of the orbit: tails and skulls behind the flame, back to front
    let ord = order(t, false, ob);
    for &(i, _) in &ord {
        tail(p, &c, i, t, ob, trail);
    }
    for &(i, s) in &ord {
        draw_skull(p, &c, &k, s, t, i);
    }
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let k = fit(&o.ramp("bone"), 5);
    let s = o.num("seed");
    let (ob, trail) = (Orbit::from(o), o.num("trail") as usize);
    // motes and cold sparks rising off the flame
    cycle(t, D, o.num("sparks") as usize, s, |r: &Rng| r.range(0.8, 1.4), |age, l, r, _| {
        let x0 = r.range(-MOTE_X, MOTE_X);
        let u = age / l;
        let x = x0 + js::sin(u * 5.0 + r.range(0.0, 6.0)) * MOTE_SWAY * u;
        let y = FB - MOTE_FROM - u * r.range(MOTE_RISE.0, MOTE_RISE.1);
        p.dot(x, y, if u < 0.5 { c[7] } else { c[6] }, if u < 0.7 { 1.0 } else { (1.0 - u) * 3.3 });
        p.glow(x, y, MOTE_GLOW.0, c[6], MOTE_GLOW.1 * (1.0 - u));
    });
    flame(p, &c, t, o.num("flame_h"), o.num("flame_w"));
    // the near half of the orbit, back to front
    let ord = order(t, true, ob);
    for &(i, _) in &ord {
        tail(p, &c, i, t, ob, trail);
    }
    for &(i, s) in &ord {
        draw_skull(p, &c, &k, s, t, i);
    }
    halo(p, 0.0, CY, 0.0, HALO.0, c[4], HALO.1);
}
