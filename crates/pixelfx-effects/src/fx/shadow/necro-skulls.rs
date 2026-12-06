use super::lib_::halo;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Necro skulls",
        desc: "Spectral skulls circle a cold green flame on a tilted orbit, passing behind and before it, eyes lit, trailing curls of ghost smoke.",
        tags: &["shadow", "necromancy", "skull", "orbit", "ghost", "spectral", "magic", "loop"],
        size: [136.0, 116.0],
        origin: [68.0, 108.0],
        duration: 3.0,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#040e10", "#0a2228", "#0f3d44", "#16615f", "#23907f", "#45c4a0", "#9af0c8", "#e8fff4"],
            "bone": ["#0c1a1c", "#2c4a4a", "#5c847c", "#a6cdb8", "#e4fff0"],
            "seed": 6
        }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Light],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const CY: f64 = -52.0;
const FB: f64 = -32.0;
const FH: f64 = 34.0;
const RX: f64 = 42.0;
const RY: f64 = 11.0;
const TILT: f64 = -0.12;
const D: f64 = 3.0;
const N: usize = 5;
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
fn skull_at(i: usize, t: f64) -> SkullAt {
    let a = (TAU * t) / D + (i as f64 * TAU) / N as f64;
    let ex = js::cos(a) * RX;
    let ey = js::sin(a) * RY;
    let bob = js::sin((TAU * 2.0 * t) / D + i as f64 * 1.7) * 2.0;
    SkullAt { x: ex * js::cos(TILT) - ey * js::sin(TILT), y: CY + ex * js::sin(TILT) + ey * js::cos(TILT) + bob, z: js::sin(a) }
}

// ghost smoke curling off behind each skull along its orbit
fn tail(p: &mut Painter, c: &[u32], i: usize, t: f64) {
    let mut k = 8;
    while k >= 1 {
        let tt = t - k as f64 * 0.05;
        let s = skull_at(i, tt);
        let age = k as f64 / 8.0;
        let r = 2.0 + age * 3.6;
        let a = (1.0 - age) * 0.5 * (0.6 + 0.4 * (s.z + 1.0) / 2.0);
        p.disc(s.x, s.y - age * 7.0 + 2.0, r, if age < 0.4 { c[5] } else if age < 0.7 { c[4] } else { c[3] }, a);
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
    let x0 = js::round(s.x) - 5.0;
    let y0 = js::round(s.y) - 6.0;
    p.sprite(SKULL, &pal, x0, y0, &SpriteOpts::default());
    // eyes: cold points of light in the dark, flaring as the skull swings toward us
    let k = (0.5 + 0.5 * js::sin((TAU * 3.0 * t) / D + i as f64 * 2.1)) * 0.5 + 0.5;
    for ex in [3.0, 7.0] {
        p.px(x0 + ex + 0.5, y0 + 5.5, if front { if k > 0.75 { WHITE } else { c[7] } } else { c[6] });
        if front {
            p.px(x0 + ex + 0.5, y0 + 4.5, c[5]);
        }
        p.glow(x0 + ex + 1.0, y0 + 6.0, 6.0, c[5], 0.45 * depth * k);
    }
    p.glow(s.x, s.y, 11.0, c[4], 0.18 * depth);
}

// the cold flame
fn flame(p: &mut Painter, c: &[u32], t: f64) {
    let w = 10.0;
    let scroll = t / D;
    p.shade(-w - 4.0, FB - FH - 4.0, w + 4.0, FB + 2.0, |x, y, out| {
        let u = (FB - y) / FH;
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
    p.glow(0.0, FB - FH * 0.35, 40.0, c[5], 0.45);
    p.glow(0.0, FB - 5.0, 12.0, c[7], 0.25);
}

fn order(t: f64, front: bool) -> Vec<(usize, SkullAt)> {
    let mut v: Vec<(usize, SkullAt)> = (0..N).map(|i| (i, skull_at(i, t))).filter(|(_, s)| if front { s.z >= 0.0 } else { s.z < 0.0 }).collect();
    v.sort_by(|a, b| (a.1.z - b.1.z).partial_cmp(&0.0).unwrap());
    v
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let k = fit(&o.ramp("bone"), 5);
    p.glow(0.0, -1.0, 40.0, c[4], 0.2);
    // the far half of the orbit: tails and skulls behind the flame, back to front
    let ord = order(t, false);
    for &(i, _) in &ord {
        tail(p, &c, i, t);
    }
    for &(i, s) in &ord {
        draw_skull(p, &c, &k, s, t, i);
    }
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let k = fit(&o.ramp("bone"), 5);
    let s = o.num("seed");
    // motes and cold sparks rising off the flame
    cycle(t, D, 18, s, |r: &Rng| r.range(0.8, 1.4), |age, l, r, _| {
        let x0 = r.range(-6.0, 6.0);
        let u = age / l;
        let x = x0 + js::sin(u * 5.0 + r.range(0.0, 6.0)) * 3.0 * u;
        let y = FB - 6.0 - u * r.range(36.0, 56.0);
        p.dot(x, y, if u < 0.5 { c[7] } else { c[6] }, if u < 0.7 { 1.0 } else { (1.0 - u) * 3.3 });
        p.glow(x, y, 3.0, c[6], 0.3 * (1.0 - u));
    });
    flame(p, &c, t);
    // the near half of the orbit, back to front
    let ord = order(t, true);
    for &(i, _) in &ord {
        tail(p, &c, i, t);
    }
    for &(i, s) in &ord {
        draw_skull(p, &c, &k, s, t, i);
    }
    halo(p, 0.0, CY, 0.0, 46.0, c[4], 0.12);
}
