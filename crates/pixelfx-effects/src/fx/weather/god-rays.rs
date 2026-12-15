// The banded light (posterized steps from a hot core to the edges, fine strands through it, light laid over the top)
// is adapted from Sprite Fusion's open-source holy light (https://www.spritefusion.com/pixel-art-vfx/holy-light),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{clip, rows, Clip};
use pixelfx::core::fx::Step;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "God rays",
        desc: "Shafts of light slant down from high on the left, breathing and swaying, pooling on the floor, as drifting dust motes light up whenever they cross a beam.",
        tags: &["weather", "god rays", "light", "sunbeam", "dust", "ambient", "loop"],
        screen: true,
        canvas: fixed!(size: [320.0, 180.0], origin: [160.0, 170.0]),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "sky",
        options: r##"{
            "palette": ["#1a1208", "#3a2810", "#7a5a24", "#c89a44", "#f2d27a", "#fff2c4", "#ffffff"],
            "beams": 6,
            "brightness": 1,
            "width": 1,
            "sway": 1,
            "dust": 50,
            "dust_back": 110,
            "glare": 1,
            "dust_glow": 1,
            "seed": 3
        }"##,
        steps: &[("brightness", Step::Num(0.05)), ("width", Step::Num(0.05)), ("sway", Step::Num(0.1)), ("glare", Step::Num(0.05))],
        controls: &[
            Control { key: "beams", label: "Beams", group: "Beams", help: "How many shafts of light slant down.", kind: ControlKind::Count { min: 1, max: 6 } },
            Control { key: "brightness", label: "Brightness", group: "Beams", help: "How strongly the beams shine.", kind: ControlKind::Num { min: 0.3, max: 1.6, step: 0.05 } },
            Control { key: "width", label: "Beam width", group: "Beams", help: "How wide each shaft is.", kind: ControlKind::Num { min: 0.5, max: 1.8, step: 0.05 } },
            Control { key: "sway", label: "Sway", group: "Beams", help: "How much the beams sway side to side.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "dust", label: "Foreground dust", group: "Dust", help: "Dust motes drifting in front of the beams.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control { key: "dust_back", label: "Background dust", group: "Dust", help: "Dust motes drifting behind the beams.", kind: ControlKind::Count { min: 0, max: 300 } },
            Control::glow("dust_glow", "Dust"),
            Control { key: "glare", label: "Sun glare", group: "Light", help: "Strength of the glare where the beams come in.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control { key: "palette", label: "Colours", group: "Colour", help: "Ramp of the light, dark to white-hot.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const D: f64 = 10.0;
const W: usize = 320;
const SX: f64 = -230.0;
const SY: f64 = -300.0;
// the fan's axis (down and to the right) and its normal; a pixel's place across the fan is its angle from it
fn axes() -> (f64, f64, f64, f64) {
    let ax = js::cos(0.94);
    let ay = js::sin(0.94);
    (ax, ay, -ay, ax)
}
// the shafts: angle off the axis, half width (radians), strength, breathing (cycles a loop), sway
struct ShaftDef {
    c: f64,
    h: f64,
    k: f64,
    b: f64,
    sw: f64,
}
const SHAFTS: [ShaftDef; 6] = [
    ShaftDef { c: -0.27, h: 0.03, k: 0.65, b: 1.0, sw: 0.006 },
    ShaftDef { c: -0.17, h: 0.022, k: 0.55, b: 2.0, sw: 0.005 },
    ShaftDef { c: -0.07, h: 0.05, k: 1.0, b: 1.0, sw: 0.008 },
    ShaftDef { c: 0.03, h: 0.018, k: 0.6, b: 3.0, sw: 0.004 },
    ShaftDef { c: 0.12, h: 0.042, k: 0.85, b: 2.0, sw: 0.007 },
    ShaftDef { c: 0.23, h: 0.026, k: 0.6, b: 1.0, sw: 0.005 },
];
struct Shaft {
    c: f64,
    h: f64,
    k: f64,
}

// light at a point: the shafts it's in, softened at their edges, fading with distance, threaded with strands
fn light_at(x: f64, y: f64, sh: &[Shaft], strs: &[f32]) -> f64 {
    let (ax, ay, nx, ny) = axes();
    let dx = x - SX;
    let dy = y - SY;
    let r = dx * ax + dy * ay;
    let ang = (dx * nx + dy * ny) / r;
    let mut e = 0.0;
    for s in sh {
        let q = (ang - s.c).abs() / s.h;
        if q < 1.0 {
            e += s.k * js::pow(1.0 - q * q, 1.5);
        }
    }
    if e <= 0.0 {
        return 0.0;
    }
    let strand = strs[clamp(((ang + 0.36) * 700.0).floor(), 0.0, 511.0) as usize] as f64;
    let fall = clamp(1.25 - (r - 230.0) / 420.0, 0.0, 1.0);
    e * fall * (0.7 + 0.45 * strand)
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let s = o.num("seed");
    let c = fit(&o.ramp("palette"), 7);
    let (sh, strs) = shafts(t, s, o);
    let (ax, ay, nx, ny) = axes();
    // dark air the light falls through, a dark floor it lands on; each beam posterized into a white-hot core, a
    // gold body and a soft translucent edge, brightest near the sun and fading as it falls
    let l: Vec<u32> = c.iter().map(|&cc| mix(c[0], cc, 0.75)).collect();
    let n = sh.len();
    // Float32Arrays in JS
    let sc: Vec<f32> = sh.iter().map(|s| s.c as f32).collect();
    let si: Vec<f32> = sh.iter().map(|s| (1.0 / s.h) as f32).collect();
    let sk: Vec<f32> = sh.iter().map(|s| s.k as f32).collect();
    p.on(Layer::Front);
    rows(p, &EFFECT.meta, -170.0, 9.0, |y, rb| {
        let floor = y > 0.0;
        let dy = y - SY;
        let air = if floor { 0.8 } else { 0.66 };
        let boost = if floor { 1.6 } else { 1.0 };
        let mut r = (-160.0 + 0.5 - SX) * ax + dy * ay;
        let mut nn = (-160.0 + 0.5 - SX) * nx + dy * ny;
        rb.a.fill(air as f32);
        rb.b.fill(1);
        rb.c.fill(c[0]);
        for i in 0..W {
            let (rc, nc) = (r, nn);
            r += ax;
            nn += nx;
            let ang = nc / rc;
            let mut e = 0.0;
            for j in 0..n {
                let q2 = (ang - sc[j] as f64) * si[j] as f64;
                if q2 > -1.0 && q2 < 1.0 {
                    let w = 1.0 - q2 * q2;
                    e += sk[j] as f64 * w * w.sqrt();
                }
            }
            if e <= 0.0 {
                continue;
            }
            let fall = 1.35 - (rc - 200.0) / 330.0;
            let sii = js::i32((ang + 0.36) * 700.0);
            e *= fall.clamp(0.0, 1.0) * (0.7 + 0.45 * strs[sii.clamp(0, 511) as usize] as f64) * boost;
            if e < 0.06 {
                continue;
            }
            let lv = if e > 1.05 {
                6
            } else if e > 0.78 {
                5
            } else if e > 0.52 {
                4
            } else if e > 0.3 {
                3
            } else {
                2
            };
            rb.c[i] = if floor { c[lv] } else { l[lv] };
            rb.a[i] = (if floor { 0.85 } else { js::min(0.78, 0.12 + e * 0.5) }) as f32;
            rb.l[i] = c[4];
            rb.k[i] = (e * (if floor { 0.32 } else { 0.26 })) as f32;
        }
    });
    let mut q = clip(p, &EFFECT.meta);
    // the sun's glare where the beams come in
    let gl = o.num("glare");
    q.glow(-168.0, -178.0, 130.0, c[3], 0.3 * gl);
    q.glow(-168.0, -178.0, 50.0, c[5], 0.35 * gl);
    motes(&mut q, t, s, &c, &sh, &strs, false, o);
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let mut q = clip(p, &EFFECT.meta);
    q.p.on(Layer::Front);
    let s = o.num("seed");
    let c = fit(&o.ramp("palette"), 7);
    let (sh, strs) = shafts(t, s, o);
    motes(&mut q, t, s, &c, &sh, &strs, true, o);
}

// each shaft breathes and sways on whole cycles; the strands (Float32Array STR) drift slowly across the beams
fn shafts(t: f64, s: f64, o: &Opts) -> (Vec<Shaft>, Vec<f32>) {
    let (n, kb, wd, sw) = (o.num("beams") as usize, o.num("brightness"), o.num("width"), o.num("sway"));
    // the shafts in order of how bright they are, so fewer beams keep the strongest
    const RANK: [usize; 6] = [2, 5, 0, 3, 1, 4];
    let strs: Vec<f32> = (0..512)
        .map(|i| {
            let a = i as f64 / 512.0;
            (0.5 + 0.5 * js::sin(a * 190.0 + js::sin((TAU * t) / D) * 2.0 + s) * js::sin(a * 77.0 - (TAU * t) / D + s * 2.0)) as f32
        })
        .collect();
    let sh = SHAFTS
        .iter()
        .enumerate()
        .filter(|(i, _)| RANK[*i] < n)
        .map(|(i, sd)| {
            let i = i as f64;
            Shaft {
                c: sd.c + sd.sw * sw * js::sin((TAU * t) / D + i * 1.3),
                h: sd.h * (1.0 + 0.15 * js::sin((TAU * sd.b * t) / D + i)) * wd,
                k: sd.k * (0.72 + 0.28 * js::sin((TAU * sd.b * t) / D + i * 2.1)) * kb,
            }
        })
        .collect();
    (sh, strs)
}

// dust motes drifting slowly, invisible in the dark, catching the light as they cross a beam
#[allow(clippy::too_many_arguments)]
fn motes(q: &mut Clip, t: f64, s: f64, c: &[u32], sh: &[Shaft], strs: &[f32], front: bool, o: &Opts) {
    let (i0, i1) = if front { (0, o.num("dust") as usize) } else { (50, 50 + o.num("dust_back") as usize) };
    q.glowing(o.num("dust_glow"), |q| {
    for i in i0..i1 {
        let r = |k: f64| rand!(s, i, k);
        let n1 = 1.0 + (r(1.0) * 2.0).floor();
        let n2 = 1.0 + (r(2.0) * 2.0).floor();
        let x = -170.0 + r(3.0) * 340.0 + (8.0 + r(4.0) * 14.0) * js::sin((TAU * n1 * t) / D + r(5.0) * TAU);
        let y = -170.0 + r(6.0) * 172.0 + (6.0 + r(7.0) * 10.0) * js::sin((TAU * n2 * t) / D + r(8.0) * TAU) + 4.0 * js::sin((TAU * 3.0 * t) / D + i as f64);
        let e = light_at(x, y, sh, strs);
        if e < 0.12 {
            continue;
        }
        let big = front && r(9.0) < 0.5;
        let k = js::min(1.0, e);
        q.glowing(k, |q| {
            q.px(x, y, if k > 0.6 { WHITE } else if k > 0.3 { c[5] } else { c[4] });
            if big && k > 0.5 {
                q.px(x + 1.0, y, c[4]);
                q.px(x, y + 1.0, c[4]);
            }
        });
    }
    });
}
