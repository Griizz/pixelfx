//! The bolt's forked shape, its halo-body-core inking and its flicker follow Sprite Fusion's open-source
//! lightning (https://www.spritefusion.com/pixel-art-vfx/lightning), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{crackle, crackle_margin, flight, flight_reach, glow_reach, spark, stroke, stroke_margin, zigzag, zigzag_reach, StrokeOpts, FLOOR0, SPARK_TRAIL};
use pixelfx::core::bounds::{reach, Fly};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Storm cloud",
        desc: "A storm cloud boils overhead, billows lit from inside by flickering discharges, ragged scud under its flat dark base; rain slants down and once a loop a bolt cracks to the floor.",
        tags: &["lightning", "storm", "weather", "cloud", "rain", "ambient", "loop"],
        geometry,
        duration: 3.0,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        // palette: VOLT, sparks: PLASMA
        options: r##"{ "palette": ["#120a33", "#2a1b78", "#4630c0", "#5a62f0", "#58a6ff", "#9ed8ff", "#e4f6ff", "#ffffff"], "sparks": ["#ffffff", "#c8f8ff", "#7ff3ff", "#1ab8e6"], "cloud": ["#09070f", "#120f1e", "#1b182e", "#252640", "#323758", "#464d78", "#646b9c"], "rain": ["#2b3250", "#46527a", "#6d7cab", "#a5b5e0"], "drops": 150, "slant": 0.18, "boil": 0.3, "flash_glow": 0.4, "scud": 6, "floor_sparks": 16, "seed": 8 }"##,
        controls: &[
            Control { key: "boil", label: "Boil", group: "Cloud", help: "How much the top of the cloud billows and churns.", kind: ControlKind::Num { min: 0.0, max: 0.6, step: 0.02 } },
            Control { key: "scud", label: "Scud wisps", group: "Cloud", help: "Ragged wisps under the flat base of the cloud.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "flash_glow", label: "Flash glow", group: "Cloud", help: "How brightly discharges light the cloud from inside.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.02 } },
            Control { key: "drops", label: "Raindrops", group: "Rain", help: "Raindrops falling at any moment.", kind: ControlKind::Count { min: 0, max: 400 } },
            Control { key: "slant", label: "Rain slant", group: "Rain", help: "How far the wind slants the rain (negative leans the other way).", kind: ControlKind::Num { min: -0.4, max: 0.4, step: 0.02 } },
            Control { key: "floor_sparks", label: "Floor sparks", group: "Bolt", help: "Sparks thrown up where the bolt hits the floor.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "palette", label: "Bolt colours", group: "Colour", help: "Colours of the lightning, dark to bright.", kind: ControlKind::Palette },
            Control { key: "sparks", label: "Spark colours", group: "Colour", help: "Colours of the sparks, bright to dark.", kind: ControlKind::Palette },
            Control { key: "cloud", label: "Cloud colours", group: "Colour", help: "Colours of the cloud, dark to light.", kind: ControlKind::Palette },
            Control { key: "rain", label: "Rain colours", group: "Colour", help: "Colours of the rain, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const FPS: f64 = 30.0;
const N: f64 = 90.0;
const P: f64 = 3.0;
const BASE: f64 = -100.0;
const TOP: f64 = -156.0;
const TH: f64 = 0.35;
// the billows: [x, y, visible radius, squash]
const BILLOWS: [[f64; 4]; 17] = [
    [-6.0, -132.0, 17.0, 1.0],
    [18.0, -127.0, 14.0, 1.0],
    [-28.0, -122.0, 12.0, 1.0],
    [38.0, -118.0, 10.0, 1.0],
    [0.0, -142.0, 12.0, 1.0],
    [14.0, -149.0, 19.0, 0.38],
    [40.0, -148.0, 14.0, 0.34],
    [-48.0, -113.0, 10.0, 1.0],
    [55.0, -110.0, 9.0, 1.0],
    [-17.0, -115.0, 13.0, 1.0],
    [22.0, -113.0, 12.0, 1.0],
    [-42.0, -104.0, 11.0, 1.0],
    [-10.0, -104.0, 12.0, 1.0],
    [20.0, -104.0, 11.0, 1.0],
    [48.0, -103.0, 9.0, 1.0],
    [-63.0, -104.0, 7.0, 1.0],
    [66.0, -103.0, 6.0, 1.0],
];
// discharges inside: [frame, billow, strength]
const FLASHES: [(f64, usize, f64); 8] = [(7.0, 2, 0.8), (8.0, 9, 0.55), (29.0, 1, 0.75), (31.0, 10, 1.0), (33.0, 3, 0.5), (70.0, 0, 0.8), (71.0, 4, 0.55), (72.0, 5, 0.35)];
const BOLT: f64 = 52.0;
const BOLT_B: usize = 12;
const BK: [f64; 7] = [1.0, 0.7, 0.3, 0.95, 0.5, 0.75, 0.2];
const W0: f64 = -84.0;
const H0: f64 = TOP - 6.0;
const GW: usize = 168;
const GH: usize = (BASE + 8.0 - H0) as usize;
// a billow wanders this much (sideways, extra sideways for the flat ones, up and down); the top ones boil from
// `BOIL_BASE` (the rest breathe by `BREATH`) and rise as they do (`BOIL_LIFT` past `BOIL_REF`); their light spreads
// `LIGHT_R` (round, flat) times their size
const WOBBLE: [f64; 3] = [3.5, 4.0, 2.0];
const BOIL_BASE: f64 = 0.82;
const BOIL_REF: f64 = 0.97;
const BOIL_LIFT: f64 = 4.0;
const BREATH: f64 = 0.08;
const LIGHT_R: [f64; 2] = [2.2, 1.6];
// the sky glow (y, radius, base and flash strength), scud (spread, drift, length, height under the base, thickness),
// rain (spread, speed, length, how far the tail trails)
const SKY_GLOW: [f64; 4] = [-122.0, 80.0, 0.05, 0.22];
const SCUD_X: f64 = 60.0;
const SCUD_DRIFT: f64 = 16.0;
const SCUD_RX: [f64; 2] = [10.0, 20.0];
const SCUD_Y: [f64; 2] = [3.0, 9.0];
const SCUD_RY: [f64; 2] = [1.3, 2.2];
const RAIN_X: f64 = 62.0;
const RAIN_V: [f64; 2] = [190.0, 240.0];
const RAIN_L: [f64; 2] = [4.0, 6.5];
const RAIN_TAIL: f64 = 0.018;
// the discharge along the belly (how far off the billow it starts and ends, how high), how it strays and forks
const BELLY_DX: [f64; 2] = [12.0, 22.0];
const BELLY_Y0: [f64; 2] = [2.0, 6.0];
const BELLY_Y1: [f64; 2] = [1.0, 5.0];
const BELLY_JAG: f64 = 0.25;
const BELLY_FORKS: f64 = 0.5;
// the bolt: its start's jitter, where it lands, how it strays and forks, its glows (y, radius, strength) and the
// glow at its root (radius, strength); the floor sparks (life, spread, speed)
const BOLT_X0: f64 = 4.0;
const BOLT_X1: f64 = 24.0;
const BOLT_JAG: f64 = 0.22;
const BOLT_FORKS: f64 = 0.7;
const BOLT_GLOWS: [[f64; 3]; 2] = [[-22.0, 78.0, 0.5], [-3.0, 18.0, 0.45]];
const ROOT_GLOW: [f64; 2] = [84.0, 0.3];
const SPARK_LIFE: [f64; 2] = [0.25, 0.6];
const SPARK_SPREAD: f64 = 1.3;
const SPARK_V: [f64; 2] = [60.0, 200.0];

// the cloud's grid (the field is drawn nowhere else), the glows of the billows that flash, the scud and rain (the
// slant moves it sideways), the belly discharge, the bolt with its glows and the floor sparks
fn geometry(o: &Opts) -> Geometry {
    let (boil, slant, glow) = (o.num("boil"), o.num("slant").abs(), o.num("flash_glow"));
    let mut e = Extent::new(-W0, -H0, W0 + GW as f64, 0.0).union(glow_reach(0.0, SKY_GLOW[0], SKY_GLOW[1], SKY_GLOW[2] + SKY_GLOW[3]));
    // billows that flash light the cloud round them
    let swing = BOIL_LIFT * (BOIL_REF - BOIL_BASE).max(BOIL_BASE + boil - BOIL_REF);
    let lit = FLASHES.iter().map(|f| f.1).chain([BOLT_B]);
    for b in lit {
        let [x, y, v, sq] = BILLOWS[b];
        let top = y < -112.0 && sq == 1.0;
        let (wx, wy) = (WOBBLE[0] + if sq < 1.0 { WOBBLE[1] } else { 0.0 }, WOBBLE[2] + if top { swing } else { 0.0 });
        let r = v * if top { BOIL_BASE + boil } else { 1.0 + BREATH } * if sq < 1.0 { LIGHT_R[1] } else { LIGHT_R[0] };
        for (dx, dy) in [(-wx, -wy), (-wx, wy), (wx, -wy), (wx, wy)] {
            e = e.union(glow_reach(x + dx, y + dy, r, glow));
        }
    }
    if o.num("scud") >= 1.0 {
        let (x, up) = (SCUD_X + SCUD_DRIFT / 2.0 + SCUD_RX[1] + 1.0, -(BASE + SCUD_Y[0] - SCUD_RY[1] - 1.0));
        e = e.union(Extent::new(x, up, x, 0.0));
    }
    if o.num("drops") >= 1.0 {
        let x = RAIN_X + slant * -(BASE + 4.0) + RAIN_V[1] * slant * RAIN_TAIL * RAIN_L[1] / 4.0 + 5.0;
        e = e.union(Extent::new(x, -(BASE + 4.0) + RAIN_L[1] + 1.0, x, 1.0));
    }
    // the belly discharge runs from one side of a billow that flashes hard to the other (the longest chord, at either
    // height at each end)
    for &(_, b, k) in &FLASHES {
        if k > 0.6 {
            let [bx, _, _, sq] = BILLOWS[b];
            let w = WOBBLE[0] + if sq < 1.0 { WOBBLE[1] } else { 0.0 } + BELLY_DX[1];
            for y0 in BELLY_Y0 {
                for y1 in BELLY_Y1 {
                    e = e.union(zigzag_reach(bx - w, BASE - y0, bx + w, BASE - y1, BELLY_JAG, true, 0.0).grow(crackle_margin(0.4)));
                }
            }
        }
    }
    for x0 in [BILLOWS[BOLT_B][0] - BOLT_X0, BILLOWS[BOLT_B][0] + BOLT_X0] {
        for x1 in [-BOLT_X1, BOLT_X1] {
            e = e.union(zigzag_reach(x0, BASE - 3.0, x1, 0.0, BOLT_JAG, true, 0.0).grow(stroke_margin(1.15, 0.5, 0.0)));
        }
        e = e.union(glow_reach(x0, BASE, ROOT_GLOW[0], ROOT_GLOW[1]));
    }
    for x1 in [-BOLT_X1, BOLT_X1] {
        e = e.union(reach(x1, -1.0, 4.5 + 1.0));
        for g in BOLT_GLOWS {
            e = e.union(glow_reach(x1, g[0], g[1], g[2]));
        }
    }
    if o.num("floor_sparks") >= 1.0 {
        let f = Fly::at(-BOLT_X1, -1.0, SPARK_LIFE[1]).x(0.0, 2.0 * BOLT_X1).polar([-PI / 2.0 - SPARK_SPREAD, -PI / 2.0 + SPARK_SPREAD], SPARK_V);
        e = e.union(flight_reach(&f, &FLOOR0).grow(SPARK_TRAIL));
    }
    e.slack().geometry()
}

fn vis() -> f64 {
    (1.0 - TH.sqrt()).sqrt()
}

struct Billow {
    sq: f64,
    x: f64,
    y: f64,
    r: f64,
}

// where each billow is this frame
fn billows(seed: f64, ph: f64, boil_amp: f64) -> Vec<Billow> {
    let vis = vis();
    BILLOWS
        .iter()
        .enumerate()
        .map(|(i, &[x, y, v, sq])| {
            let fi = i as f64;
            let top = y < -112.0 && sq == 1.0;
            let boil = BOIL_BASE + boil_amp * js::pow(js::sin(PI * ((ph + fi * 0.37) % 1.0)), 2.0);
            Billow {
                sq,
                x: x + WOBBLE[0] * loop_noise(ph, 0.7, seed + fi) + if sq < 1.0 { WOBBLE[1] * loop_noise(ph, 0.5, seed + fi + 90.0) } else { 0.0 },
                y: y + WOBBLE[2] * loop_noise(ph, 0.7, seed + fi + 30.0) - if top { BOIL_LIFT * (boil - BOIL_REF) } else { 0.0 },
                r: (v * if top { boil } else { 1.0 + BREATH * loop_noise(ph, 0.6, seed + fi + 60.0) }) / vis,
            }
        })
        .collect()
}

fn flash_of(flashes: &[(usize, f64)], b: usize) -> Option<f64> {
    flashes.iter().find(|&&(i, _)| i == b).map(|&(_, k)| k)
}

// the cloud as one field (JS Float32Arrays: every store rounds to f32)
#[allow(clippy::too_many_arguments)]
fn cloud(p: &mut Painter, bs: &[Billow], ph: f64, seed: f64, kr: &[u32], c: &[u32], flashes: &[(usize, f64)]) {
    let mut field = vec![0f32; GW * GH];
    let mut gx = vec![0f32; GW * GH];
    let mut gy = vec![0f32; GW * GH];
    let mut lit = vec![0f32; GW * GH];
    for (i, b) in bs.iter().enumerate() {
        let k = flash_of(flashes, i).unwrap_or(0.0);
        let r2 = b.r * b.r;
        let ry = b.r * b.sq;
        let mut y = js::max(0.0, (b.y - ry - H0).floor());
        let y1 = js::min(GH as f64, (b.y + ry - H0).ceil());
        while y < y1 {
            let mut x = js::max(0.0, (b.x - b.r - W0).floor());
            let x1 = js::min(GW as f64, (b.x + b.r - W0).ceil());
            while x < x1 {
                let dx = x + W0 + 0.5 - b.x;
                let dy = (y + H0 + 0.5 - b.y) / b.sq;
                let d2 = (dx * dx + dy * dy) / r2;
                if d2 < 1.0 {
                    let j = y as usize * GW + x as usize;
                    let u = 1.0 - d2;
                    let cc = u * u;
                    field[j] = (field[j] as f64 + cc) as f32;
                    gx[j] = (gx[j] as f64 + (-4.0 * u * dx) / r2) as f32;
                    gy[j] = (gy[j] as f64 + (-4.0 * u * dy) / (r2 * b.sq)) as f32;
                    if k != 0.0 && !k.is_nan() {
                        lit[j] = (lit[j] as f64 + k * (0.25 + 0.75 * cc) * (if d2 < 1.0 { 1.0 } else { 0.0 })) as f32;
                    }
                }
                x += 1.0;
            }
            y += 1.0;
        }
    }
    let mut rmp = kr.to_vec();
    rmp.extend_from_slice(&[c[3], c[4], c[5], c[6]]);
    let n = kr.len() as f64;
    for y in 0..GH {
        let cy = y as f64 + H0 + 0.5;
        for x in 0..GW {
            let j = y * GW + x;
            let fj = field[j] as f64;
            if fj < TH - 0.06 {
                continue;
            }
            let cx = x as f64 + W0 + 0.5;
            let base = BASE + 1.5 * tile_noise(cx * 0.12 + 9.0 * ph, 3.0, 9.0, 0.0, seed + 5.0);
            let ff = fj * (1.0 - smooth(base - 3.0, base, cy)) + 0.05 * tile_noise(cx * 0.21 + 18.0 * ph, cy * 0.21, 18.0, 0.0, seed);
            if ff < TH {
                continue;
            }
            let (gxj, gyj) = (gx[j] as f64, gy[j] as f64);
            let mut gl = js::hypot(gxj, gyj);
            if gl == 0.0 || gl.is_nan() {
                gl = 1.0;
            }
            let lam = -(gxj * 0.42 + gyj * 0.9) / gl;
            let edge = js::min(1.0, gl * 5.0) * if ff < TH + 0.08 { 1.0 } else { 0.55 };
            let h = 1.0 - 2.0 * clamp01((cy - TOP) / (BASE - TOP));
            let mut i = 2.7 + 2.2 * h + 1.3 * lam * edge + 0.4 * tile_noise(cx * 0.16 + 12.0 * ph, cy * 0.16, 12.0, 0.0, seed + 9.0);
            if ff < TH + 0.05 && lam > 0.3 && h > -0.5 {
                i += 1.0;
            }
            if cy > base - 6.0 {
                i -= 1.0;
            }
            i = clamp(js::round(i), 0.0, n - 1.0);
            let l = lit[j] as f64 * (0.7 + 0.6 * tile_noise(cx * 0.2 - 14.0 * ph, cy * 0.2, 14.0, 0.0, seed + 3.0));
            if l > 0.12 {
                i = js::min(rmp.len() as f64 - 1.0, i + js::round(l * 5.5));
            }
            p.px(cx, cy, rmp[i as usize]);
        }
    }
}

// scud: ragged wisps that form under the base, drift off on the wind and fray away
fn scud(p: &mut Painter, ph: f64, seed: f64, kr: &[u32], n: usize) {
    let r = rng!(seed, 13);
    for w in 0..n {
        let fw = w as f64;
        let x0 = r.range(-SCUD_X, SCUD_X);
        let y0 = BASE + r.range(SCUD_Y[0], SCUD_Y[1]);
        let rx = r.range(SCUD_RX[0], SCUD_RX[1]);
        let ry = r.range(SCUD_RY[0], SCUD_RY[1]);
        let off = r.next();
        let u = (ph + off) % 1.0;
        let a = js::pow(js::sin(PI * u), 0.8);
        let xc = x0 + SCUD_DRIFT * (u - 0.5);
        let mut y = (y0 - ry - 1.0).floor();
        while y <= y0 + ry + 1.0 {
            let mut x = (xc - rx - 1.0).floor();
            while x <= xc + rx + 1.0 {
                let dx = (x + 0.5 - xc) / rx;
                let dy = (y + 0.5 - y0) / ry;
                let nz = tile_noise((x + 0.5) * 0.35 + 10.0 * ph + fw * 7.0, (y + 0.5) * 0.5, 10.0, 0.0, seed + 20.0 + fw);
                let v = (1.0 - dx * dx - dy * dy) * a + 0.6 * nz - 0.25;
                if v > 0.0 {
                    p.blend(x + 0.5, y + 0.5, if v > 0.4 { kr[2] } else { kr[3] }, js::min(0.6, 0.2 + v * 0.7));
                }
                x += 1.0;
            }
            y += 1.0;
        }
    }
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let kr = fit(&o.ramp("cloud"), 7);
    let rn = fit(&o.ramp("rain"), 4);
    let s = o.ramp("sparks");
    let seed = o.num("seed");
    let f = (t * FPS + 1e-6).floor() % N;
    let ph = f / N;
    let bs = billows(seed, ph, o.num("boil"));
    let br = rng!(seed, 5, BOLT);
    let ba = f - BOLT;
    let bx0 = BILLOWS[BOLT_B][0] + br.range(-BOLT_X0, BOLT_X0);
    let bx1 = br.range(-BOLT_X1, BOLT_X1);
    // what's lighting the cloud this frame (a JS Map: insertion order, set keeps the position)
    let mut flashes: Vec<(usize, f64)> = Vec::new();
    for &(ff, b, k) in &FLASHES {
        if ff == f {
            match flashes.iter_mut().find(|e| e.0 == b) {
                Some(e) => e.1 = k,
                None => flashes.push((b, k)),
            }
        }
    }
    let bolt_on = ba >= 0.0 && ba < BK.len() as f64;
    if bolt_on {
        let v = js::max(flash_of(&flashes, BOLT_B).unwrap_or(0.0), BK[ba as usize]);
        match flashes.iter_mut().find(|e| e.0 == BOLT_B) {
            Some(e) => e.1 = v,
            None => flashes.push((BOLT_B, v)),
        }
    }
    let vis = vis();
    let lights: Vec<[f64; 4]> = flashes.iter().map(|&(b, k)| [bs[b].x, bs[b].y, k, bs[b].r * vis * if bs[b].sq < 1.0 { LIGHT_R[1] } else { LIGHT_R[0] }]).collect();
    let flash = lights.iter().fold(0.0, |m, l| js::max(m, l[2]));

    // rain
    let slant = o.num("slant");
    cycle(t, P, o.num("drops") as usize, seed + 11.0, |g: &Rng| g.range(0.5, 0.62), |age, _life, r, _| {
        let x0 = r.range(-RAIN_X, RAIN_X);
        let vy = r.range(RAIN_V[0], RAIN_V[1]);
        let vx = -vy * slant;
        let tf = (0.0 - (BASE + 4.0)) / vy;
        if age < tf {
            let x = x0 + vx * age;
            let y = BASE + 4.0 + vy * age;
            let l = r.range(RAIN_L[0], RAIN_L[1]);
            p.line(
                x - vx * RAIN_TAIL * (l / 4.0),
                y - l,
                x,
                y,
                |u: f64| {
                    if u > 0.7 {
                        if flash > 0.5 {
                            c[5]
                        } else {
                            rn[3]
                        }
                    } else if flash > 0.5 {
                        c[3]
                    } else {
                        rn[if u > 0.35 { 2 } else { 1 }]
                    }
                },
                1.0,
            );
        } else if age < tf + 0.12 {
            let x = x0 + vx * tf;
            let a = (age - tf) / 0.12;
            for sg in [-1.0, 1.0] {
                p.px(x + sg * (1.0 + a * 2.5), -1.0 - js::sin(a * PI) * 2.5, if a < 0.5 { rn[3] } else { rn[2] });
            }
            if a < 0.4 {
                p.px(x, 0.0, rn[3]);
            }
        }
    });
    scud(p, ph, seed, &kr, o.num("scud") as usize);
    cloud(p, &bs, ph, seed, &kr, &c, &flashes);
    for l in &lights {
        p.glow(l[0], l[1], l[3], c[4], o.num("flash_glow") * l[2]);
    }
    p.glow(0.0, SKY_GLOW[0], SKY_GLOW[1], c[2], SKY_GLOW[2] + SKY_GLOW[3] * flash);
    // a discharge crawls along the belly now and then
    for &(ff, b, k) in &FLASHES {
        if ff == f && k > 0.6 {
            let r = rng!(seed, 7, ff);
            let x = bs[b].x;
            let x0 = x - r.range(BELLY_DX[0], BELLY_DX[1]);
            let y0 = BASE - r.range(BELLY_Y0[0], BELLY_Y0[1]);
            let x1 = x + r.range(BELLY_DX[0], BELLY_DX[1]);
            let y1 = BASE - r.range(BELLY_Y1[0], BELLY_Y1[1]);
            let bolt = zigzag(&r, x0, y0, x1, y1, BELLY_JAG, BELLY_FORKS, 1.0, 0.0);
            crackle(p, &bolt, 0.6, &c, 0.4, 1.0);
        }
    }
    // the bolt
    if bolt_on {
        let k = BK[ba as usize];
        let bolt = zigzag(&rng!(seed, 9, BOLT), bx0, BASE - 3.0, bx1, 0.0, BOLT_JAG, BOLT_FORKS, 1.0, 0.0);
        stroke(p, &bolt, k, &c, if ba == 0.0 { 1.15 } else { 1.0 }, &StrokeOpts { hero: ba == 0.0, ..StrokeOpts::default() });
        p.circle(bx1, -1.0, 3.0 * k + 1.5, c[2], 1.0);
        p.circle(bx1, -1.0, 3.0 * k + 0.5, c[5], 1.0);
        p.circle(bx1, -1.0, 2.0 * k, WHITE, 1.0);
        p.glow(bx1, BOLT_GLOWS[0][0], BOLT_GLOWS[0][1], c[3], BOLT_GLOWS[0][2] * k);
        p.glow(bx1, BOLT_GLOWS[1][0], BOLT_GLOWS[1][1], c[5], BOLT_GLOWS[1][2] * k);
        p.glow(bx0, BASE, ROOT_GLOW[0], c[4], ROOT_GLOW[1] * k);
    }
    let sa = (((t - BOLT / FPS) % P) + P) % P;
    for j in 0..o.num("floor_sparks") as usize {
        let q = rng!(seed, 31, j);
        let life = q.range(SPARK_LIFE[0], SPARK_LIFE[1]);
        if sa >= life {
            continue;
        }
        let a = -PI / 2.0 + q.range(-SPARK_SPREAD, SPARK_SPREAD);
        let sp = q.range(SPARK_V[0], SPARK_V[1]);
        let [x, y, vx, vy] = flight(bx1, -1.0, js::cos(a) * sp, js::sin(a) * sp, sa, &FLOOR0);
        spark(p, x, y, vx, vy, 1.0 - sa / life, &s);
    }
}
