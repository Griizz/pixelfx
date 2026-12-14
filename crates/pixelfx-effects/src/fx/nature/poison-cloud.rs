use pixelfx::core::bounds::{box_reach, glow_reach, halo_reach, rect, reach};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 4.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Poison cloud",
        desc: "A miasma hugging the floor: ragged sheets of gas lit yellow-green from within, fading to violet, creep out in tongues that curl over at their tips; plumes twist up as ribbons.",
        tags: &["nature", "poison", "gas", "cloud", "miasma", "toxic", "area", "ground", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#0e0816", "#24123a", "#3e2056", "#5a3a62", "#6a6a3a", "#96aa30", "#cce040", "#f4ffa0"],
            "spread": 1,
            "height": 1,
            "density": 1,
            "plumes": 5,
            "specks": 30,
            "pockets": 6,
            "cloud_glow": 1,
            "specks_glow": 1,
            "seed": 3
        }"##,
        steps: &[("spread", Step::Num(0.05)), ("height", Step::Num(0.05)), ("density", Step::Num(0.05))],
        controls: &[
            Control { key: "spread", label: "Spread", group: "Cloud", help: "How far the gas creeps out along the floor.", kind: ControlKind::Num { min: 0.4, max: 1.0, step: 0.05 } },
            Control { key: "height", label: "Cloud height", group: "Cloud", help: "How tall the sheets of gas rise.", kind: ControlKind::Num { min: 0.5, max: 1.4, step: 0.05 } },
            Control { key: "density", label: "Gas density", group: "Cloud", help: "How thick and opaque the gas is.", kind: ControlKind::Num { min: 0.4, max: 1.5, step: 0.05 } },
            Control { key: "pockets", label: "Light pockets", group: "Cloud", help: "Pockets of light wandering inside the cloud.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control::glow("cloud_glow", "Cloud"),
            Control { key: "plumes", label: "Plumes", group: "Plumes", help: "Ribbons of gas twisting up off the cloud.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "specks", label: "Specks", group: "Specks", help: "Twinkling specks drifting out through the gas.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control::glow("specks_glow", "Specks"),
            Control { key: "palette", label: "Gas colours", group: "Colour", help: "Ramp of the gas, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

#[derive(Clone, Copy)]
struct Sheet {
    h: f64,
    e: f64,
    a: f64,
    dim: usize,
    flow: f64,
    n: usize,
    back: bool,
}
// sheets of gas, back to front
const SHEETS: [Sheet; 3] = [
    Sheet { h: 36.0, e: 0.84, a: 0.46, dim: 2, flow: 4.0, n: 2, back: true },
    Sheet { h: 26.0, e: 0.96, a: 0.5, dim: 1, flow: 8.0, n: 2, back: true },
    Sheet { h: 16.0, e: 1.04, a: 0.56, dim: 0, flow: 8.0, n: 3, back: false },
];
// how far the gas creeps at full spread, and how far past that the sheets are drawn
const SPREAD: f64 = 96.0;
const SHEET_X: f64 = 1.25;
// the tongues: where they reach (start, growth) and how tall they are (start, shrink) as a fraction of the sheet
const TONGUE_X: [f64; 2] = [0.3, 0.82];
const TONGUE_H: [f64; 2] = [0.75, 0.45];
// the curl at a tongue's tip: its radius (start, per px of height), how far it sits back, how wide its stroke is
const CURL_R: [f64; 2] = [1.8, 0.22];
const CURL_BACK: f64 = 0.6;
const CURL_W: f64 = 1.6;
// the soft line of light on the floor (height, radius, strength; spacing) and the pockets of light in the gas: light
// with no pixels of its own, at the cloud's glow
const FLOOR_GLOW: [f64; 3] = [-3.0, 30.0, 0.14];
const FLOOR_STEP: f64 = 22.0;
const POCKET_X: [f64; 2] = [0.2, 0.7];
const POCKET_JITTER: f64 = 0.3;
const POCKET_Y: [f64; 2] = [4.0, 10.0];
const POCKET_R: [f64; 2] = [14.0, 22.0];
const POCKET_K: f64 = 0.2;
// the plumes: where they start, how fast they rise, how long they live, how they sway, how wide, from what height
const PLUME_X: f64 = 0.55;
const PLUME_RISE: [f64; 2] = [13.0, 19.0];
const PLUME_LIFE: [f64; 2] = [2.4, 3.2];
const PLUME_AMP: [f64; 2] = [3.0, 5.0];
const PLUME_W: [f64; 2] = [0.6, 2.2];
const PLUME_BASE: f64 = 14.0;
const PLUME_TAIL: f64 = 10.0;
// the specks: where they start, how fast they drift, how high they sit, how they bob, how long they live, how many sit in one block of the halo's cells
const SPECK_X: [f64; 2] = [0.05, 0.7];
const SPECK_DRIFT: [f64; 2] = [6.0, 14.0];
const SPECK_Y: [f64; 2] = [2.0, 20.0];
const SPECK_BOB: f64 = 2.0;
const SPECK_LIFE: [f64; 2] = [1.5, 2.6];
const SPECK_PX: f64 = 0.4;
// the haze over it all: height, radius as a fraction of the spread, strength
const HAZE: [f64; 3] = [-6.0, 0.9, 0.1];

// the sheets of gas and their curls, the plumes and specks above them, and the lights
fn extent(o: &Opts) -> Extent {
    let e = SPREAD * o.num("spread");
    let gl = o.num("cloud_glow");
    let hmax = sheets(o).iter().fold(0.0, |m, s| f64::max(m, s.h));
    // a curl's stroke reaches (1 - CURL_BACK) of its radius past a tongue's tip
    let curl = CURL_R[0] + CURL_R[1] * hmax * TONGUE_H[0];
    let tip = e * (TONGUE_X[0] + TONGUE_X[1]) + (1.0 - CURL_BACK) * curl + CURL_W + 1.0;
    let xs = (e * SHEET_X).ceil().max(tip);
    let mut g = box_reach(-xs, -hmax - 0.5, xs, 1.0);
    g = g.union(glow_reach(-e, FLOOR_GLOW[0], FLOOR_GLOW[1], FLOOR_GLOW[2] * gl)).union(glow_reach(e, FLOOR_GLOW[0], FLOOR_GLOW[1], FLOOR_GLOW[2] * gl));
    g = g.union(glow_reach(0.0, HAZE[0], e * HAZE[1], HAZE[2] * gl));
    if o.num("pockets") > 0.0 {
        let x = e * (POCKET_X[1] + POCKET_JITTER);
        g = g.union(rect([-x, x], [-POCKET_Y[1], -POCKET_Y[0]]).plus(glow_reach(0.0, 0.0, POCKET_R[1], POCKET_K * gl)));
    }
    if o.num("plumes") > 0.0 {
        let x = PLUME_X * e + PLUME_AMP[1] * (0.4 + 1.0) + PLUME_W[0] + PLUME_W[1];
        let top = PLUME_BASE + PLUME_RISE[1] * PLUME_LIFE[1];
        g = g.union(rect([-x, x], [-top, -PLUME_TAIL]).plus(reach(0.0, 0.0, 0.5)));
    }
    if o.num("specks") > 0.0 {
        let x = SPECK_X[1] * e + SPECK_DRIFT[1] * SPECK_LIFE[1];
        let seen = rect([-x, x], [-SPECK_Y[1] - SPECK_BOB, SPECK_BOB - SPECK_Y[0]]).plus(reach(0.0, 0.0, 0.5));
        g = g.union(halo_reach(seen, SPECK_PX * o.num("specks"), o.num("specks_glow")));
    }
    g
}

struct Tongue {
    s: f64,
    q: f64,
    x: f64,
    h: f64,
}

// tongues creeping out along the floor from the middle
fn tongues(sh: &Sheet, si: usize, e: f64, ph: f64) -> Vec<Tongue> {
    let mut out = Vec::new();
    for s in [-1.0, 1.0] {
        for i in 0..sh.n {
            let nf = sh.n as f64;
            let q = (ph + i as f64 / nf + si as f64 * 0.17 + if s > 0.0 { 0.5 / nf } else { 0.0 }) % 1.0;
            out.push(Tongue { s, q, x: s * e * (TONGUE_X[0] + TONGUE_X[1] * q), h: sh.h * (TONGUE_H[0] - TONGUE_H[1] * q) });
        }
    }
    out
}

// a sheet's height above the floor at x
#[allow(clippy::too_many_arguments)]
fn height(sh: &Sheet, si: usize, e: f64, x: f64, ph: f64, tg: &[Tongue], seed: f64) -> f64 {
    let ax = x.abs();
    let env = 1.0 - smooth(0.5, 1.0, ax / (e * sh.e));
    let r = tile_noise(ax * 0.07 - ph * sh.flow, si as f64 * 3.7, sh.flow, 0.0, seed + si as f64);
    let mut h = sh.h * env * (0.55 + 0.45 * r);
    for g in tg {
        let behind = g.s * (g.x - x);
        if behind < -1.5 || behind > 30.0 {
            continue;
        }
        h = js::max(h, g.h * js::max(0.0, 1.0 - behind / 30.0).sqrt() * smooth(-1.5, 1.5, behind) * (1.0 - smooth(0.75, 1.0, g.q)));
    }
    h
}

// one sheet
#[allow(clippy::too_many_arguments)]
fn sheet(p: &mut Painter, c: &[u32], sh: &Sheet, si: usize, e: f64, t: f64, seed: f64) {
    let ph = t / D;
    let tg = tongues(sh, si, e, ph);
    let d = sh.dim;
    let xm = (e * SHEET_X).ceil();
    let mut x = -xm;
    while x <= xm {
        let hh = height(sh, si, e, x + 0.5, ph, &tg, seed);
        if hh < 0.6 {
            x += 1.0;
            continue;
        }
        let top = -js::round(hh);
        let mut y = top;
        while y <= 1.0 {
            let v = clamp01(-y / hh);
            let sx = if x != 0.0 { x } else { 1.0 };
            let streak = 0.7 + 0.3 * tile_noise(x * 0.05 - ph * sh.flow * js::sign(sx), y * 0.55, sh.flow, 0.0, seed + 9.0 + si as f64);
            let lv = v - (streak - 0.7) * 0.6;
            let col = if y == top {
                c[std::cmp::max(1, 4 - d as i64) as usize]
            } else if lv < 0.16 {
                c[6 - d]
            } else if lv < 0.42 {
                c[5 - d]
            } else if lv < 0.68 {
                c[4 - d]
            } else {
                c[std::cmp::max(1, 3 - d as i64) as usize]
            };
            p.blend(x, y, col, sh.a * (if y == top { 0.65 } else { (0.6 + 0.4 * (1.0 - v)) * streak }));
            y += 1.0;
        }
        x += 1.0;
    }
    // the tongues' leading edges roll over in curls as they creep forward
    for g in &tg {
        let k = js::sin(PI * g.q);
        if k < 0.15 || g.h < 4.0 {
            continue;
        }
        let r = CURL_R[0] + g.h * CURL_R[1];
        let cx = g.x - g.s * r * CURL_BACK;
        let cy = -g.h * 0.72;
        let spin = -g.s * g.q * TAU * 2.2;
        let mut a = 0.0;
        while a < 4.6 {
            let rr = r * (1.0 - a * 0.12);
            let px = cx + g.s * js::cos(spin + a) * rr;
            let py = cy + js::sin(spin + a) * rr;
            let w = CURL_W * (1.0 - a / 6.0);
            let mut o = -w;
            while o <= w {
                let qx = px + g.s * js::cos(spin + a) * o;
                let qy = py + js::sin(spin + a) * o;
                p.blend(qx, qy, if o > w * 0.4 { c[5 - d] } else { c[4 - d] }, sh.a * 0.75 * k * (1.0 - a / 5.5));
                o += 0.8;
            }
            a += 0.1;
        }
    }
}

// plumes: columns that lift off the sheets and twist into ribbons, thinning as they climb
fn plumes(p: &mut Painter, c: &[u32], e: f64, t: f64, seed: f64, n: usize) {
    cycle(t, D, n, seed, |g: &Rng| g.range(PLUME_LIFE[0], PLUME_LIFE[1]), |age, l, r, _| {
        let u = age / l;
        let x0 = r.range(-PLUME_X, PLUME_X) * e;
        let rise = r.range(PLUME_RISE[0], PLUME_RISE[1]);
        let len = r.range(34.0, 48.0);
        let ph = r.range(0.0, TAU);
        let amp = r.range(PLUME_AMP[0], PLUME_AMP[1]);
        let head = PLUME_BASE + rise * age;
        let tail = js::max(PLUME_TAIL, head - len);
        let fade = smooth(0.0, 0.15, u) * (1.0 - smooth(0.5, 1.0, u));
        let mut h = tail;
        while h <= head {
            let s = (h - tail) / js::max(1.0, head - tail);
            let tw = js::cos(h * 0.22 + age * 2.4 + ph);
            let w = PLUME_W[0] + PLUME_W[1] * tw.abs() * (1.0 - s * 0.5);
            let x = x0 + amp * js::sin(h * 0.12 + age + ph) * (0.4 + s);
            let a = fade * js::sin(PI * js::min(1.0, s * 1.2)) * 0.32;
            let mut o = -w;
            while o <= w {
                let col = if tw > 0.0 {
                    if o.abs() < w * 0.5 {
                        c[6]
                    } else {
                        c[5]
                    }
                } else if o.abs() < w * 0.5 {
                    c[3]
                } else {
                    c[2]
                };
                p.blend(x + o, -h, col, a);
                o += 1.0;
            }
            h += 0.7;
        }
    });
}

// specks drifting out through the gas with its flow, twinkling
fn specks(p: &mut Painter, c: &[u32], e: f64, t: f64, seed: f64, n: usize) {
    cycle(t, D, n, seed, |g: &Rng| g.range(SPECK_LIFE[0], SPECK_LIFE[1]), |age, l, r, _| {
        let u = age / l;
        let s = r.sign();
        let x = s * (r.range(SPECK_X[0], SPECK_X[1]) * e + age * r.range(SPECK_DRIFT[0], SPECK_DRIFT[1]));
        let y = -r.range(SPECK_Y[0], SPECK_Y[1]) - js::sin(age * r.range(1.5, 3.0) + r.next() * TAU) * SPECK_BOB;
        let a = js::min(1.0, u * 5.0) * js::min(1.0, (1.0 - u) * 3.0) * (0.6 + 0.4 * js::sin(age * r.range(6.0, 10.0) + r.next() * TAU));
        if a < 0.1 {
            return;
        }
        p.dot(x, y, if a > 0.7 { c[7] } else { c[6] }, a * 1.3);
    });
}

// the sheets with the height and density the options ask for
fn sheets(o: &Opts) -> [Sheet; 3] {
    let (hs, dens) = (o.num("height"), o.num("density"));
    SHEETS.map(|s| Sheet { h: s.h * hs, a: s.a * dens, ..s })
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let e = SPREAD * o.num("spread");
    let seed = o.num("seed");
    let gl = o.num("cloud_glow");
    let pulse = 0.85 + 0.15 * js::sin((TAU * t * 2.0) / D);
    // lit from within, low down: a soft line of light along the floor under it all
    let mut x = -e;
    while x <= e {
        p.glow(x, FLOOR_GLOW[0], FLOOR_GLOW[1], c[5], FLOOR_GLOW[2] * pulse * (1.0 - x.abs() / (e * 1.3)) * gl);
        x += FLOOR_STEP;
    }
    // pockets of light wandering inside it, low down
    for i in 0..o.num("pockets") as usize {
        let r = rng!(seed, i, 7);
        let x = js::sin((TAU * t) / D + r.range(0.0, TAU)) * e * r.range(POCKET_X[0], POCKET_X[1]) + r.range(-POCKET_JITTER, POCKET_JITTER) * e;
        let k = 0.6 + 0.4 * js::sin((TAU * t * 3.0) / D + i as f64);
        let y = -r.range(POCKET_Y[0], POCKET_Y[1]);
        let rad = r.range(POCKET_R[0], POCKET_R[1]);
        p.glow(x, y, rad, c[6], POCKET_K * k * gl);
    }
    for (i, sh) in sheets(o).iter().enumerate() {
        if sh.back {
            sheet(p, &c, sh, i, e, t, seed);
        }
    }
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let e = SPREAD * o.num("spread");
    let seed = o.num("seed");
    p.on(Layer::Front);
    plumes(p, &c, e, t, seed * 7.0 + 2.0, o.num("plumes") as usize);
    for (i, sh) in sheets(o).iter().enumerate() {
        if !sh.back {
            sheet(p, &c, sh, i, e, t, seed);
        }
    }
    p.on(Layer::Base);
    p.glowing(o.num("specks_glow"), |p| specks(p, &c, e, t, seed * 11.0 + 5.0, o.num("specks") as usize));
    p.glow(0.0, HAZE[0], e * HAZE[1], c[5], HAZE[2] * o.num("cloud_glow"));
}

