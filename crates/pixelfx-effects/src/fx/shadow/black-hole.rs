// The dithered tone ramp and the brighter, bluer approaching side are adapted from Sprite Fusion's open-source
// black-hole (https://www.spritefusion.com/pixel-art-vfx/black-hole), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::unlight;
use pixelfx::core::bounds::{box_reach, glow_reach, halo_reach, rect, reach, sweep, trace};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Black hole",
        desc: "A tilted disk of banded rings turns round a black hole, its far side bent up over the top and under the bottom; debris spirals in, stretches and is swallowed.",
        tags: &["shadow", "black-hole", "void", "space", "gravity", "dark", "magic", "loop"],
        canvas: reach!(extent),
        duration: 4.0,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        // palette: VOID
        options: r##"{ "palette": ["#06040b", "#150c26", "#2a1150", "#461a84", "#6f2cc0", "#9d5cec", "#cfa6ff", "#f6eaff"], "rock": ["#120d1c", "#2e2440", "#544468", "#857399"], "tilt": -0.14, "bright": 1.3, "disk_glow": 1, "pulse": 1, "debris": 22, "motes": 40, "pebbles": 10, "debris_glow": 1, "seed": 4 }"##,
        controls: &[
            Control { key: "tilt", label: "Disk tilt", group: "Disk", help: "How far the disk leans (negative leans it the other way).", kind: ControlKind::Num { min: -0.4, max: 0.4, step: 0.02 } },
            Control { key: "bright", label: "Disk brightness", group: "Disk", help: "How bright the banded disk burns.", kind: ControlKind::Num { min: 0.6, max: 1.8, step: 0.05 } },
            Control { key: "pulse", label: "Gulp pulse", group: "Disk", help: "How hard the disk pulses as debris is swallowed.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control::glow("disk_glow", "Disk"),
            Control { key: "debris", label: "Spiralling debris", group: "Debris", help: "Pieces of debris spiralling into the hole.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control { key: "pebbles", label: "Floor pebbles", group: "Debris", help: "Pebbles torn off the floor to join the disk.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "motes", label: "Streaking motes", group: "Debris", help: "Motes streaking in from all round.", kind: ControlKind::Count { min: 0, max: 90 } },
            Control::glow("debris_glow", "Debris"),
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
// the glow pooled on the floor: (y, radius, strength)
const FLOOR_GLOW: (f64, f64, f64) = (-1.0, 44.0, 0.12);
// the lit pixels of the disk that can sit within one block of the halo's cells
const DISK_PX: f64 = 2500.0;
// the same for a visible mote's streak and a piece of debris (streak, trail and rock), as shares of a block's worth
const MOTE_PX: f64 = 1.6;
const DEBRIS_PX: f64 = 7.0;
// the disk's shader box: half-width past the outer band, half-height
const HOLE_W: f64 = ROUT + 2.0;
const HOLE_H: f64 = 42.0;
// pebbles: where on the floor they start (x, y), where they climb to (x, y above the hole's centre), how high they
// arc on the way, the dust disc they kick up (radius, growth per second of age, age it lasts to, its y)
const PEBBLE_X: f64 = 60.0;
const PEBBLE_TX: (f64, f64) = (40.0, 56.0);
const PEBBLE_TY: (f64, f64) = (4.0, 9.0);
const PEBBLE_FROM: f64 = -1.0;
const PEBBLE_ARC: f64 = 10.0;
const PEBBLE_DUST: (f64, f64, f64, f64) = (2.0, 8.0, 0.25, -1.5);
// motes: the distance they start from, the squash of their ring, the box they are culled to
const MOTE_D: (f64, f64) = (48.0, 76.0);
const MOTE_SQUASH: (f64, f64) = (1.15, 0.75);
const MOTE_CULL: (f64, f64, f64) = (-120.0, -3.0, 90.0);
// debris: the distance it starts from, its height above the disk's plane, a streak's length (least, and more per
// heat)
const DEBRIS_RHO: (f64, f64) = (58.0, 80.0);
const DEBRIS_HGT: f64 = 8.0;
const DEBRIS_LEN: (f64, f64) = (1.0, 7.0);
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

// the disk's lit pixels, or with `core` only the black of the hole, which throws no light
fn hole(p: &mut Painter, c: &[u32], t: f64, pulse: f64, tilt: f64, bright: f64, core: bool) {
    let ramp = [c[1], c[2], c[3], c[4], c[5], c[6], c[7], WHITE];
    let n = ramp.len();
    let nf = n as f64;
    let ice = hex("#e4f7ff");
    let (ct, st) = (ct(tilt), st(tilt));
    let (w, h) = if core { (RS, RS) } else { (HOLE_W, HOLE_H) };
    p.shade(-w, Y - h, w, Y + h, |x, y, _out| {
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
                    return if core { c[0] } else { 0 };
                }
                if core {
                    return 0;
                }
                if r < RS + 0.7 {
                    let a = js::atan2(v, u);
                    let f = 0.5 + 0.5 * js::cos(3.0 * a + (TAU * 2.0 * t) / D) + pulse * 0.4;
                    return if f > 0.55 { WHITE } else { c[7] };
                }
                return 0;
            }
        };
        if core {
            return 0;
        }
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
        col
    });
}

// the glows behind the disk, the disk's own box, and what flies round it
fn extent(o: &Opts) -> Extent {
    let (dg, bg) = (o.num("disk_glow"), o.num("debris_glow"));
    let floor = glow_reach(0.0, FLOOR_GLOW.0, FLOOR_GLOW.1, FLOOR_GLOW.2 * dg);
    let disk = halo_reach(box_reach(-HOLE_W, Y - HOLE_H, HOLE_W, Y + HOLE_H), DISK_PX, dg);
    // pebbles: from the floor to a spot near the disk's rim, arcing over the way (the height is linear in the
    // target's, so its ends decide); their dust is a disc over the floor
    let mut y = [f64::INFINITY, f64::NEG_INFINITY];
    for ty in [Y + PEBBLE_TY.0, Y + PEBBLE_TY.1] {
        let (_, h) = trace(1.0, |u| [0.0, PEBBLE_FROM + (ty - PEBBLE_FROM) * u - js::sin(PI * u) * PEBBLE_ARC]);
        y = [y[0].min(h[0]), y[1].max(h[1])];
    }
    let dust_r = PEBBLE_DUST.0 + PEBBLE_DUST.2 * PEBBLE_DUST.1;
    let pebbles = rect([-PEBBLE_X, PEBBLE_X], y).grow(1.0).union(sweep(reach(0.0, PEBBLE_DUST.3, dust_r), [-PEBBLE_X, PEBBLE_X], [0.0; 2]));
    // motes: on a squashed ring, cut to a box; the line behind a head stays in the same box
    let rim = MOTE_D.1;
    let mote = rect([-js::min(MOTE_CULL.2, rim * MOTE_SQUASH.0), js::min(MOTE_CULL.2, rim * MOTE_SQUASH.0)], [js::max(MOTE_CULL.0, Y - rim * MOTE_SQUASH.1), js::min(MOTE_CULL.1, Y + rim * MOTE_SQUASH.1)]);
    let motes = mote.grow(1.0);
    // debris: a ring in the disk's plane, squashed to SI, tilted, with a streak behind it
    let tilt = o.num("tilt");
    let (c, s) = (ct(tilt).abs(), st(tilt).abs());
    let (a, b) = (DEBRIS_RHO.1, DEBRIS_RHO.1 * SI + DEBRIS_HGT);
    let spot = rect([-(a * c + b * s), a * c + b * s], [Y - (a * s + b * c), Y + (a * s + b * c)]);
    let debris = spot.grow(DEBRIS_LEN.0 + DEBRIS_LEN.1 + 1.0);
    // the streaks and rocks throw the light, half of what flies sitting in one block of cells
    let flying = halo_reach(motes.union(debris), (o.num("motes") * MOTE_PX + o.num("debris") * DEBRIS_PX) * 0.5, bg);
    floor.union(disk).union(pebbles).union(flying)
}

pub fn draw_back(p: &mut Painter, _t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    // the light the disk pools on the floor has no drawn source of its own
    p.glow(0.0, FLOOR_GLOW.0, FLOOR_GLOW.1, c[4], FLOOR_GLOW.2 * o.num("disk_glow"));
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
        let x0 = r.range(-PEBBLE_X, PEBBLE_X);
        let u = js::pow(age / l, 1.5);
        let tx = js::sign(if x0 != 0.0 && !x0.is_nan() { x0 } else { 1.0 }) * r.range(PEBBLE_TX.0, PEBBLE_TX.1);
        let ty = Y + r.range(PEBBLE_TY.0, PEBBLE_TY.1);
        let x = x0 + (tx - x0) * u;
        let y = PEBBLE_FROM + (ty - PEBBLE_FROM) * u - js::sin(PI * u) * PEBBLE_ARC;
        p.px(x, y, if u > 0.6 { k[3] } else { k[2] });
        if age < PEBBLE_DUST.2 {
            p.disc(x0, PEBBLE_DUST.3, PEBBLE_DUST.0 + age * PEBBLE_DUST.1, k[2], 0.4 * (1.0 - age / PEBBLE_DUST.2));
        }
    });
    // the gulp lights the disk harder
    p.glowing(o.num("disk_glow") * (1.0 + 0.5 * pulse), |p| hole(p, &c, t, pulse, tilt, o.num("bright"), false));
    hole(p, &c, t, pulse, tilt, o.num("bright"), true);
    // motes streaking in from all round, turning with the disk as they fall, and debris spiralling in: both throw light
    p.glowing(o.num("debris_glow"), |p| {
        cycle(t, D, o.num("motes") as usize, s + 7.0, |r: &Rng| r.range(0.5, 0.9), |age, l, r, _| {
            let a0 = r.range(0.0, TAU);
            let d0 = r.range(MOTE_D.0, MOTE_D.1);
            let q = js::pow(age / l, 1.6);
            let d = RS + 2.0 + (d0 - RS - 2.0) * (1.0 - q);
            let a = a0 + 0.9 * q;
            let x = js::cos(a) * d * MOTE_SQUASH.0;
            let y = Y + js::sin(a) * d * MOTE_SQUASH.1;
            let q2 = js::pow(js::max(0.0, age - 0.09) / l, 1.6);
            let d2 = RS + 2.0 + (d0 - RS - 2.0) * (1.0 - q2);
            let a2 = a0 + 0.9 * q2;
            if d < RS + 3.0 || y > MOTE_CULL.1 || y < MOTE_CULL.0 || Y + js::sin(a2) * d2 * MOTE_SQUASH.1 < MOTE_CULL.0 || x.abs() > MOTE_CULL.2 {
                return;
            }
            let col = r.pick(&[WHITE, c[7], c[6], c[5]]);
            let c4 = c[4];
            p.line(js::cos(a2) * d2 * MOTE_SQUASH.0, Y + js::sin(a2) * d2 * MOTE_SQUASH.1, x, y, |u: f64| if u > 0.6 { col } else { c4 }, js::min(1.0, age * 6.0));
        });
        cycle(t, D, o.num("debris") as usize, s, |r: &Rng| r.range(1.4, 2.4), |age, l, r, _| {
            let ph0 = r.range(0.0, TAU);
            let rho0 = r.range(DEBRIS_RHO.0, DEBRIS_RHO.1);
            let hgt = r.range(-DEBRIS_HGT, DEBRIS_HGT);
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
                return;
            }
            let heat = 1.0 - smooth(16.0, 34.0, a.rho);
            let len = DEBRIS_LEN.0 + heat * DEBRIS_LEN.1;
            if heat > 0.05 {
                let dx = a.x - b.x;
                let dy = a.y - b.y;
                let l = js::hypot(dx, dy);
                let l = if l != 0.0 && !l.is_nan() { l } else { 1.0 };
                let (c6, c4) = (c[6], c[4]);
                p.line(a.x - (dx / l) * len, a.y - (dy / l) * len, a.x, a.y, |u: f64| if u > 0.7 { WHITE } else if u > 0.35 { c6 } else { c4 }, 1.0);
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
            }
        });
    });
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
