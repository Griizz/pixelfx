use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 4.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Poison cloud",
        desc: "A miasma hugging the floor: ragged sheets of gas lit yellow-green from within, fading to violet, creep out in tongues that curl over at their tips; plumes twist up as ribbons.",
        tags: &["nature", "poison", "gas", "cloud", "miasma", "toxic", "area", "ground", "loop"],
        size: [256.0, 100.0],
        origin: [128.0, 86.0],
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
            "glow": 1,
            "seed": 3
        }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        steps: &[("spread", Step::Num(0.05)), ("height", Step::Num(0.05)), ("density", Step::Num(0.05)), ("glow", Step::Num(0.1))],
        controls: &[
            Control { key: "spread", label: "Spread", group: "Cloud", help: "How far the gas creeps out along the floor.", kind: ControlKind::Num { min: 0.4, max: 1.0, step: 0.05 } },
            Control { key: "height", label: "Cloud height", group: "Cloud", help: "How tall the sheets of gas rise.", kind: ControlKind::Num { min: 0.5, max: 1.4, step: 0.05 } },
            Control { key: "density", label: "Gas density", group: "Cloud", help: "How thick and opaque the gas is.", kind: ControlKind::Num { min: 0.4, max: 1.5, step: 0.05 } },
            Control { key: "plumes", label: "Plumes", group: "Plumes", help: "Ribbons of gas twisting up off the cloud.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "specks", label: "Specks", group: "Specks", help: "Twinkling specks drifting out through the gas.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "pockets", label: "Light pockets", group: "Light", help: "Pockets of light wandering inside the cloud.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "glow", label: "Glow", group: "Light", help: "Strength of the light inside the gas.", kind: ControlKind::Num { min: 0.0, max: 1.5, step: 0.1 } },
            Control { key: "palette", label: "Gas colours", group: "Colour", help: "Ramp of the gas, dark to bright.", kind: ControlKind::Palette },
        ],
        layers_fn: Some(layers),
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
            out.push(Tongue { s, q, x: s * e * (0.3 + 0.82 * q), h: sh.h * (0.75 - 0.45 * q) });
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
    let xm = (e * 1.25).ceil();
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
        let r = 1.8 + g.h * 0.22;
        let cx = g.x - g.s * r * 0.6;
        let cy = -g.h * 0.72;
        let spin = -g.s * g.q * TAU * 2.2;
        let mut a = 0.0;
        while a < 4.6 {
            let rr = r * (1.0 - a * 0.12);
            let px = cx + g.s * js::cos(spin + a) * rr;
            let py = cy + js::sin(spin + a) * rr;
            let w = 1.6 * (1.0 - a / 6.0);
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
    cycle(t, D, n, seed, |g: &Rng| g.range(2.4, 3.2), |age, l, r, _| {
        let u = age / l;
        let x0 = r.range(-0.55, 0.55) * e;
        let rise = r.range(13.0, 19.0);
        let len = r.range(34.0, 48.0);
        let ph = r.range(0.0, TAU);
        let amp = r.range(3.0, 5.0);
        let head = 14.0 + rise * age;
        let tail = js::max(10.0, head - len);
        let fade = smooth(0.0, 0.15, u) * (1.0 - smooth(0.5, 1.0, u));
        let mut h = tail;
        while h <= head {
            let s = (h - tail) / js::max(1.0, head - tail);
            let tw = js::cos(h * 0.22 + age * 2.4 + ph);
            let w = 0.6 + 2.2 * tw.abs() * (1.0 - s * 0.5);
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
    cycle(t, D, n, seed, |g: &Rng| g.range(1.5, 2.6), |age, l, r, _| {
        let u = age / l;
        let s = r.sign();
        let x = s * (r.range(0.05, 0.7) * e + age * r.range(6.0, 14.0));
        let y = -r.range(2.0, 20.0) - js::sin(age * r.range(1.5, 3.0) + r.next() * TAU) * 2.0;
        let a = js::min(1.0, u * 5.0) * js::min(1.0, (1.0 - u) * 3.0) * (0.6 + 0.4 * js::sin(age * r.range(6.0, 10.0) + r.next() * TAU));
        if a < 0.1 {
            return;
        }
        p.dot(x, y, if a > 0.7 { c[7] } else { c[6] }, a * 1.3);
        p.glow(x, y, 4.0, c[6], 0.3 * a);
    });
}

// the sheets with the height and density the options ask for
fn sheets(o: &Opts) -> [Sheet; 3] {
    let (hs, dens) = (o.num("height"), o.num("density"));
    SHEETS.map(|s| Sheet { h: s.h * hs, a: s.a * dens, ..s })
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let e = 96.0 * o.num("spread");
    let seed = o.num("seed");
    let gl = o.num("glow");
    let pulse = 0.85 + 0.15 * js::sin((TAU * t * 2.0) / D);
    // lit from within, low down: a soft line of light along the floor under it all
    let mut x = -e;
    while x <= e {
        p.glow(x, -3.0, 30.0, c[5], 0.14 * pulse * (1.0 - x.abs() / (e * 1.3)) * gl);
        x += 22.0;
    }
    // pockets of light wandering inside it, low down
    for i in 0..o.num("pockets") as usize {
        let r = rng!(seed, i, 7);
        let x = js::sin((TAU * t) / D + r.range(0.0, TAU)) * e * r.range(0.2, 0.7) + r.range(-0.3, 0.3) * e;
        let k = 0.6 + 0.4 * js::sin((TAU * t * 3.0) / D + i as f64);
        let y = -r.range(4.0, 10.0);
        let rad = r.range(14.0, 22.0);
        p.glow(x, y, rad, c[6], 0.2 * k * gl);
    }
    for (i, sh) in sheets(o).iter().enumerate() {
        if sh.back {
            sheet(p, &c, sh, i, e, t, seed);
        }
    }
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let e = 96.0 * o.num("spread");
    let seed = o.num("seed");
    p.on(Layer::Front);
    plumes(p, &c, e, t, seed * 7.0 + 2.0, o.num("plumes") as usize);
    for (i, sh) in sheets(o).iter().enumerate() {
        if !sh.back {
            sheet(p, &c, sh, i, e, t, seed);
        }
    }
    p.on(Layer::Base);
    specks(p, &c, e, t, seed * 11.0 + 5.0, o.num("specks") as usize);
    p.glow(0.0, -6.0, e * 0.9, c[5], 0.1 * o.num("glow"));
}

// base is drawn on only by the specks
fn layers(o: &Opts) -> &'static [Layer] {
    if o.num("specks") > 0.0 {
        &[Layer::Back, Layer::Base, Layer::Front, Layer::Light]
    } else {
        &[Layer::Back, Layer::Front, Layer::Light]
    }
}
