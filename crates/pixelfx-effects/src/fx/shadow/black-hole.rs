// The dithered tone ramp and the brighter, bluer approaching side are adapted from Sprite Fusion's open-source
// black-hole (https://www.spritefusion.com/pixel-art-vfx/black-hole), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{halo, unlight};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Black hole",
        desc: "A tilted disk of banded rings turns round a black hole, its far side bent up over the top and under the bottom; debris spirals in, stretches and is swallowed.",
        tags: &["shadow", "black-hole", "void", "space", "gravity", "dark", "magic", "loop"],
        geometry: fixed!(size: [184.0, 132.0], origin: [92.0, 124.0]),
        duration: 4.0,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        // palette: VOID
        options: r##"{ "palette": ["#06040b", "#150c26", "#2a1150", "#461a84", "#6f2cc0", "#9d5cec", "#cfa6ff", "#f6eaff"], "rock": ["#120d1c", "#2e2440", "#544468", "#857399"], "tilt": -0.14, "bright": 1.3, "glow": 1, "pulse": 1, "debris": 22, "motes": 40, "pebbles": 10, "seed": 4 }"##,
        controls: &[
            Control { key: "tilt", label: "Disk tilt", group: "Disk", help: "How far the disk leans (negative leans it the other way).", kind: ControlKind::Num { min: -0.4, max: 0.4, step: 0.02 } },
            Control { key: "bright", label: "Disk brightness", group: "Disk", help: "How bright the banded disk burns.", kind: ControlKind::Num { min: 0.6, max: 1.8, step: 0.05 } },
            Control { key: "glow", label: "Glow", group: "Disk", help: "Strength of the glow round the hole.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "pulse", label: "Gulp pulse", group: "Disk", help: "How hard the disk pulses as debris is swallowed.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "debris", label: "Spiralling debris", group: "Debris", help: "Pieces of debris spiralling into the hole.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control { key: "pebbles", label: "Floor pebbles", group: "Debris", help: "Pebbles torn off the floor to join the disk.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "motes", label: "Streaking motes", group: "Debris", help: "Motes streaking in from all round.", kind: ControlKind::Count { min: 0, max: 90 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
            Control { key: "rock", label: "Rock colours", group: "Colour", help: "Colours of the debris, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const Y: f64 = -70.0;
const RS: f64 = 13.5;
const E: f64 = 17.5;
const SI: f64 = 0.25;
const SI_ARCH: f64 = 0.46;
const D: f64 = 4.0;
struct Band {
    r0: f64,
    r1: f64,
    n: f64,
    hot: f64,
    k: f64,
}
const BANDS: [Band; 4] = [
    Band { r0: 18.0, r1: 24.0, n: 5.0, hot: 1.35, k: 0.3 },
    Band { r0: 26.0, r1: 34.0, n: 3.0, hot: 0.92, k: 1.9 },
    Band { r0: 35.5, r1: 46.0, n: 2.0, hot: 0.64, k: 3.7 },
    Band { r0: 47.5, r1: 60.0, n: 1.0, hot: 0.42, k: 5.2 },
];
const ROUT: f64 = 60.0;
const BAYER_I: [f64; 16] = [0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0];

fn ct(tilt: f64) -> f64 {
    js::cos(tilt)
}
fn st(tilt: f64) -> f64 {
    js::sin(tilt)
}

// brightness of the disk at a point of its plane (X across, Z away from us): (I, dop)
fn disk(x: f64, z: f64, t: f64) -> Option<(f64, f64)> {
    let rho = (x * x + z * z).sqrt();
    for b in &BANDS {
        if rho < b.r0 || rho > b.r1 {
            continue;
        }
        let w = (rho - b.r0) / (b.r1 - b.r0);
        let ph = js::atan2(z, x) - (TAU * b.n * t) / D;
        let streak = 0.62 + 0.22 * js::cos(7.0 * ph + rho * 0.8 + b.k) + 0.16 * js::cos(13.0 * ph - rho * 1.6 + b.k * 2.0);
        let lane = 0.72 + 0.28 * js::cos(rho * 2.3 + b.k);
        let edge = smooth(0.0, 0.18, w) * (1.0 - smooth(0.78, 1.0, w));
        return Some((b.hot * streak * lane * (0.35 + 0.65 * edge), -x / rho));
    }
    None
}

fn hole(p: &mut Painter, c: &[u32], t: f64, pulse: f64, tilt: f64, bright: f64) {
    let ramp = [c[1], c[2], c[3], c[4], c[5], c[6], c[7], WHITE];
    let n = ramp.len();
    let nf = n as f64;
    let ice = hex("#e4f7ff");
    let (ct, st) = (ct(tilt), st(tilt));
    let w = ROUT + 2.0;
    let h = 42.0;
    p.shade(-w, Y - h, w, Y + h, |x, y, out| {
        let dx = x;
        let dy = y - Y;
        let u = dx * ct + dy * st;
        let v = -dx * st + dy * ct;
        let r = (u * u + v * v).sqrt();
        let mut s = None;
        if v > 0.0 {
            s = disk(u, -v / SI, t);
        }
        if s.is_none() && r > RS {
            let k = 1.0 - (E * E) / (r * r);
            let bu = u * k;
            let bv = v * k;
            let si = if k > 0.0 { SI_ARCH } else { SI };
            if -bv / si > 0.0 {
                s = disk(bu, -bv / si, t);
            }
        }
        let (si, dop) = match s {
            Some(s) if s.0 >= 0.06 => s,
            _ => {
                if r < RS - 0.4 {
                    return c[0];
                }
                if r < RS + 0.7 {
                    let a = js::atan2(v, u);
                    let f = 0.5 + 0.5 * js::cos(3.0 * a + (TAU * 2.0 * t) / D) + pulse * 0.4;
                    out.k = 0.3;
                    return if f > 0.55 { WHITE } else { c[7] };
                }
                return 0;
            }
        };
        // tone: dithered between ramp steps; the side turning toward us brighter and icier
        let ii = si * bright * (1.0 + 0.55 * dop) * (1.0 + 0.25 * pulse);
        let f = clamp01(ii) * (nf - 1.0);
        let mut i = f.floor();
        let bay = (BAYER_I[(((js::i32(y.floor()) & 3) << 2) | (js::i32(x.floor()) & 3)) as usize] + 0.5) / 16.0;
        if f - i > bay {
            i = js::min(nf - 1.0, i + 1.0);
        }
        if i == 0.0 && ii < 0.12 {
            return 0;
        }
        let mut col = ramp[i as usize];
        if dop > 0.35 && i >= nf - 3.0 {
            col = mix(col, ice, js::min(1.0, (dop - 0.35) * 2.0));
        }
        if dop < -0.4 && i >= 2.0 && i < nf - 2.0 {
            col = mix(col, c[3], 0.35);
        }
        if i >= nf - 4.0 && ((js::i32(x.floor()) + js::i32(y.floor())) & 1) == 0 {
            out.k = 0.3 * js::min(1.0, ii - 0.35);
        }
        col
    });
}

pub fn draw_back(p: &mut Painter, _t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let g = o.num("glow");
    p.glow(0.0, -1.0, 44.0, c[4], 0.12 * g);
    p.glow(0.0, Y, 80.0, c[4], 0.32 * g);
    p.glow(0.0, Y, 46.0, mix(c[6], c[5], 0.5), 0.45 * g);
}

struct At {
    x: f64,
    y: f64,
    z: f64,
    rho: f64,
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let k = fit(&o.ramp("rock"), 4);
    let s = o.num("seed");
    let tilt = o.num("tilt");
    let (ct, st) = (ct(tilt), st(tilt));
    // a gulp as debris is swallowed, twice a loop
    let pulse = js::pow(js::max(0.0, js::cos((TAU * 2.0 * t) / D)), 12.0) * o.num("pulse");
    // pebbles torn off the floor, rising to join the disk
    cycle(t, D, o.num("pebbles") as usize, s + 3.0, |r: &Rng| r.range(1.6, 2.6), |age, l, r, _| {
        let x0 = r.range(-60.0, 60.0);
        let u = js::pow(age / l, 1.5);
        let tx = js::sign(if x0 != 0.0 && !x0.is_nan() { x0 } else { 1.0 }) * r.range(40.0, 56.0);
        let ty = Y + r.range(4.0, 9.0);
        let x = x0 + (tx - x0) * u;
        let y = -1.0 + (ty + 1.0) * u - js::sin(PI * u) * 10.0;
        p.px(x, y, if u > 0.6 { k[3] } else { k[2] });
        if age < 0.25 {
            p.disc(x0, -1.5, 2.0 + age * 8.0, k[2], 0.4 * (1.0 - age / 0.25));
        }
    });
    hole(p, &c, t, pulse, tilt, o.num("bright"));
    // motes streaking in from all round, turning with the disk as they fall
    cycle(t, D, o.num("motes") as usize, s + 7.0, |r: &Rng| r.range(0.5, 0.9), |age, l, r, _| {
        let a0 = r.range(0.0, TAU);
        let d0 = r.range(48.0, 76.0);
        let q = js::pow(age / l, 1.6);
        let d = RS + 2.0 + (d0 - RS - 2.0) * (1.0 - q);
        let a = a0 + 0.9 * q;
        let x = js::cos(a) * d * 1.15;
        let y = Y + js::sin(a) * d * 0.75;
        let q2 = js::pow(js::max(0.0, age - 0.09) / l, 1.6);
        let d2 = RS + 2.0 + (d0 - RS - 2.0) * (1.0 - q2);
        let a2 = a0 + 0.9 * q2;
        if d < RS + 3.0 || y > -3.0 || y < -120.0 || Y + js::sin(a2) * d2 * 0.75 < -120.0 || x.abs() > 90.0 {
            return;
        }
        let col = r.pick(&[WHITE, c[7], c[6], c[5]]);
        let c4 = c[4];
        p.line(js::cos(a2) * d2 * 1.15, Y + js::sin(a2) * d2 * 0.75, x, y, |u: f64| if u > 0.6 { col } else { c4 }, js::min(1.0, age * 6.0));
        p.glow(x, y, 3.0, col, 0.3);
    });
    // debris spiralling in
    cycle(t, D, o.num("debris") as usize, s, |r: &Rng| r.range(1.4, 2.4), |age, l, r, _| {
        let ph0 = r.range(0.0, TAU);
        let rho0 = r.range(58.0, 80.0);
        let hgt = r.range(-8.0, 8.0);
        let size = r.range(1.6, 2.8);
        let at = |aa: f64| -> At {
            let q = clamp01(aa / l);
            let rho = RS + 1.0 + (rho0 - RS - 1.0) * (1.0 - js::pow(q, 1.5));
            let ph = ph0 + 2.4 * js::pow(q, 1.6) * (1.0 + 1.5 * q);
            let xx = js::cos(ph) * rho;
            let z = js::sin(ph) * rho;
            let sx = xx;
            let sy = -z * SI + hgt * (1.0 - q);
            At { x: sx * ct - sy * st, y: Y + sx * st + sy * ct, z, rho }
        };
        let a = at(age);
        let b = at(age - 0.04);
        let hidden = a.z > 0.0 && js::hypot(a.x, a.y - Y) < RS + 1.0;
        if hidden {
            return;
        }
        if a.rho < RS + 3.0 {
            p.px(a.x, a.y, WHITE);
            p.glow(a.x, a.y, 6.0, c[6], 0.6);
            return;
        }
        let heat = 1.0 - smooth(16.0, 34.0, a.rho);
        let len = 1.0 + heat * 7.0;
        if heat > 0.05 {
            let dx = a.x - b.x;
            let dy = a.y - b.y;
            let l = js::hypot(dx, dy);
            let l = if l != 0.0 && !l.is_nan() { l } else { 1.0 };
            let (c6, c4) = (c[6], c[4]);
            p.line(a.x - (dx / l) * len, a.y - (dy / l) * len, a.x, a.y, |u: f64| if u > 0.7 { WHITE } else if u > 0.35 { c6 } else { c4 }, 1.0);
            p.glow(a.x, a.y, 4.0, c[6], 0.4 * heat);
        } else {
            let h1 = js::hypot(a.x, a.y - Y);
            let h1 = if h1 != 0.0 && !h1.is_nan() { h1 } else { 1.0 };
            let lx = -a.x / h1;
            let ly = -(a.y - Y) / h1;
            let cc = at(age - 0.09);
            let dd = at(age - 0.15);
            p.px(b.x, b.y, c[3]);
            p.dot(cc.x, cc.y, c[3], 0.7);
            p.dot(dd.x, dd.y, c[2], 0.5);
            let s2 = size > 2.2;
            p.px(a.x, a.y, k[2]);
            p.px(a.x + 1.0, a.y, k[1]);
            p.px(a.x, a.y + 1.0, k[1]);
            if s2 {
                p.px(a.x + 1.0, a.y + 1.0, k[0]);
                p.px(a.x - 1.0, a.y, k[1]);
                p.px(a.x, a.y - 1.0, k[2]);
            }
            p.px(a.x + js::round(lx * 1.4), a.y + js::round(ly * 1.4), if s2 { c[6] } else { c[5] });
            p.glow(a.x, a.y, 4.0, c[5], 0.15);
        }
    });
    halo(p, 0.0, Y, RS - 0.4, RS + 4.0, c[6], 0.35 + 0.3 * pulse);
    unlight(
        p,
        -RS,
        Y - RS,
        RS,
        Y + RS,
        |x, y| {
            let dx = x;
            let dy = y - Y;
            let v = -dx * st + dy * ct;
            let u = dx * ct + dy * st;
            u * u + v * v < js::pow(RS - 0.6, 2.0) && !(v > 0.0 && disk(u, -v / SI, t).is_some())
        },
        0.0,
    );
}
