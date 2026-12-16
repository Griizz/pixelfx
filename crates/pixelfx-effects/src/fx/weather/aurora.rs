// The banded light (posterized steps from a white-hot core out to deep color, fine strands running through it,
// pulses travelling along, light laid over the top) is adapted from Sprite Fusion's open-source holy light
// (https://www.spritefusion.com/pixel-art-vfx/holy-light), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{box_, clip, field, rows, sample, sparkle_q, Clip, Field};
use pixelfx::core::fx::Step;
use pixelfx::core::*;
use std::sync::LazyLock;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Aurora",
        desc: "Rippling curtains of green-to-violet light over a starfield: folding hems burn bright, rays shimmer up into violet, and the whole sky slowly breathes.",
        tags: &["weather", "aurora", "northern lights", "sky", "night", "ambient", "loop"],
        screen: true,
        canvas: fixed!(size: [320.0, 180.0], origin: [160.0, 180.0]),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "sky",
        options: r##"{
            "palette": ["#081a1e", "#0d3a36", "#13664e", "#1fa06a", "#3fd88e", "#9af7bf", "#e6fff0"],
            "upper": ["#120b2a", "#26164f", "#41208a", "#6a34c0", "#9c62e8", "#d2b4ff", "#f6eeff"],
            "curtains": 3,
            "brightness": 1,
            "rays": 1,
            "folds": 1,
            "waves": 1,
            "stars": 150,
            "stars_glow": 1,
            "seed": 3
        }"##,
        steps: &[("brightness", Step::Num(0.05)), ("rays", Step::Num(0.05)), ("folds", Step::Num(0.05)), ("waves", Step::Num(0.05))],
        controls: &[
            Control { key: "curtains", label: "Curtains", group: "Curtains", help: "How many layers of curtain hang in the sky.", kind: ControlKind::Count { min: 1, max: 3 } },
            Control { key: "brightness", label: "Brightness", group: "Curtains", help: "How strongly the curtains burn.", kind: ControlKind::Num { min: 0.3, max: 1.8, step: 0.05 } },
            Control { key: "rays", label: "Ray height", group: "Curtains", help: "How tall the rays shimmer up from the hem.", kind: ControlKind::Num { min: 0.4, max: 1.6, step: 0.05 } },
            Control { key: "folds", label: "Folding", group: "Curtains", help: "How deeply the curtains fold back on themselves.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control { key: "waves", label: "Hem waves", group: "Curtains", help: "How much the hems ripple up and down.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control { key: "stars", label: "Stars", group: "Sky", help: "Stars in the night sky.", kind: ControlKind::Count { min: 0, max: 400 } },
            Control::glow("stars_glow", "Sky"),
            Control { key: "palette", label: "Lower colours", group: "Colour", help: "Ramp of the green light at the hem.", kind: ControlKind::Palette },
            Control { key: "upper", label: "Upper colours", group: "Colour", help: "Ramp of the violet light up the rays.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const D: f64 = 12.0;
const W: usize = 320;
const H: usize = 180;
const BAY: [f64; 16] = {
    let v = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
    let mut out = [0.0; 16];
    let mut i = 0;
    while i < 16 {
        out[i] = (v[i] as f64 + 0.5) / 16.0;
        i += 1;
    }
    out
};

// a curtain's light from its hem (v = 0) up its rays (v = 1): a bright hem, a body that holds, rays fading up
// into the dark. Tabled in steps of 1/200 (Float32Array).
static PROF: LazyLock<Vec<f32>> = LazyLock::new(|| {
    (0..201)
        .map(|i| {
            let v = i as f64 / 200.0;
            (if v < 0.035 {
                2.6
            } else if v < 0.22 {
                1.15 - v
            } else {
                js::pow(1.0 - v, 1.5) * 0.9
            }) as f32
        })
        .collect()
});

// a soft bloom of the light: a box blur of radius r, across then down, by running sums
fn blur(src: &[f32], dst: &mut [f32], r: i64) {
    let mut tmp = vec![0.0f32; W * H];
    let (w, h) = (W as i64, H as i64);
    let n = (2 * r + 1) as f64;
    for y in 0..h {
        let mut acc = 0.0;
        let o = y * w;
        for x in -r..w + r {
            if x + r < w {
                acc += src[(o + (w - 1).min(x + r)) as usize] as f64;
            }
            if x - r > 0 {
                acc -= src[(o + x - r - 1) as usize] as f64;
            }
            if x >= 0 && x < w {
                tmp[(o + x) as usize] = (acc / n) as f32;
            }
        }
    }
    for x in 0..w {
        let mut acc = 0.0;
        for y in -r..h + r {
            if y + r < h {
                acc += tmp[((h - 1).min(y + r) * w + x) as usize] as f64;
            }
            if y - r > 0 {
                acc -= tmp[((y - r - 1) * w + x) as usize] as f64;
            }
            if y >= 0 && y < h {
                dst[(y * w + x) as usize] = (acc / n) as f32;
            }
        }
    }
}
fn cyc(t: f64, c: f64, ph: f64) -> f64 {
    (TAU * c * t) / D + ph
}

// the curtains, back to front: where each hangs, how it folds and ripples, how tall its rays reach
#[derive(Clone, Copy)]
struct Curtain {
    y: f64,
    slope: f64,
    amp: f64,
    lam: f64,
    fold: f64,
    flam: f64,
    height: f64,
    k: f64,
    s0: f64,
    s1: f64,
    rip: f64,
    c: [f64; 3],
    hue: f64,
}
const CURTAINS: [Curtain; 3] = [
    Curtain { y: -132.0, slope: -0.08, amp: 8.0, lam: 210.0, fold: 14.0, flam: 150.0, height: 40.0, k: 0.6, s0: -210.0, s1: 210.0, rip: 1.6, c: [1.0, 1.0, 2.0], hue: 0.35 },
    Curtain { y: -88.0, slope: 0.22, amp: 13.0, lam: 250.0, fold: 19.0, flam: 165.0, height: 82.0, k: 1.5, s0: -195.0, s1: 180.0, rip: 2.4, c: [1.0, 2.0, 3.0], hue: 0.0 },
    Curtain { y: -38.0, slope: -0.05, amp: 5.0, lam: 150.0, fold: 10.0, flam: 110.0, height: 20.0, k: 0.45, s0: -210.0, s1: 210.0, rip: 1.4, c: [2.0, 1.0, 3.0], hue: 0.0 },
];

struct Ray {
    x: f64,
    hem: f64,
    h: f64,
    k: f64,
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let b = box_(&EFFECT.meta);
    let s = o.num("seed");
    let g = fit(&o.ramp("palette"), 7);
    let u = fit(&o.ramp("upper"), 7);
    let mut ii = vec![0.0f32; W * H];
    let mut hv = vec![0.0f32; W * H];
    let mut bl = vec![0.0f32; W * H];
    let mut rays = Vec::new();
    {
        let mut q = clip(p, &EFFECT.meta);
        q.glowing(o.num("stars_glow"), |q| stars(q, t, s, &g, &u, o.num("stars") as usize));
        let f = field(s * 5.0 + 1.0, 256, 128, &[8, 16, 32]);
        let breath = 0.75 + 0.25 * js::sin(cyc(t, 1.0, -1.2));
        let (kk, hh, ff, aa) = (o.num("brightness"), o.num("rays"), o.num("folds"), o.num("waves"));
        for (n, c) in CURTAINS.iter().take(o.num("curtains") as usize).enumerate() {
            let c = Curtain { k: c.k * kk, height: c.height * hh, fold: c.fold * ff, amp: c.amp * aa, ..*c };
            curtain(&c, n as f64, t, &f, breath, &mut rays, &mut ii, &mut hv);
        }
    }
    blur(&ii, &mut bl, 5);
    // shade: hue by height (green at the hem, violet up the rays), brightness by intensity in posterized steps.
    // Faint light is only light, so the stars shine through it; the bright parts get crisp color too.
    let gm: Vec<u32> = g.iter().enumerate().map(|(i, &gg)| mix(gg, u[i], 0.5)).collect();
    rows(p, &EFFECT.meta, b.y0, -12.0, |y, r| {
        let base = (y.floor() - b.y0) as usize * W;
        let by = ((js::i32(y.floor()) & 3) << 2) as usize;
        for xi in 0..W {
            let i = base + xi;
            let raw = ii[i] as f64;
            let blv = bl[i] as f64;
            let mut k = if blv > 0.015 { js::min(0.4, blv * 0.6) } else { 0.0 };
            if raw >= 0.03 {
                let e = (raw * 1.5) / (1.0 + raw * 1.5);
                let v = hv[i] as f64 / raw;
                let th = if e > 0.45 { BAY[by | (xi & 3)] * 0.06 } else { 0.0 };
                let mut lv = if e > 0.86 + th {
                    6
                } else if e > 0.72 + th {
                    5
                } else if e > 0.56 + th {
                    4
                } else if e > 0.4 + th {
                    3
                } else if e > 0.24 {
                    2
                } else {
                    1
                };
                if v > 0.35 {
                    lv = lv.min(5);
                }
                let c = if v < 0.3 { g[lv] } else if v < 0.5 { gm[lv] } else { u[lv] };
                if lv >= 3 {
                    r.c[xi] = c;
                    r.a[xi] = clamp((e - 0.3) * 2.2, 0.0, 1.0) as f32;
                    r.b[xi] = if lv < 5 { 1 } else { 0 };
                }
                r.l[xi] = if lv >= 3 {
                    if v < 0.4 {
                        g[4]
                    } else {
                        u[4]
                    }
                } else if c == g[lv] {
                    g[4]
                } else if c == u[lv] {
                    u[4]
                } else {
                    gm[4]
                };
                k += e * (if lv >= 3 { 0.28 } else { 0.72 });
            } else {
                r.l[xi] = g[4];
            }
            r.k[xi] = k as f32;
        }
    });
    // the brightest rays as fine strands of light, fading up into violet
    let mut q = clip(p, &EFFECT.meta);
    for r in &rays {
        let n = js::round(r.h);
        let mut j = 1.0;
        while j < n {
            let uu = j / n;
            q.blend(r.x, r.hem - j, if uu < 0.35 { g[5] } else if uu < 0.6 { mix(g[5], u[5], 0.5) } else { u[5] }, r.k * js::pow(1.0 - uu, 1.3));
            j += 1.0;
        }
        q.px(r.x, r.hem, g[6]);
    }
}

// one curtain: walk along it, drop each ray's light into the columns it covers; where it folds back on itself
// along the line of sight the light piles up, so folds burn brightest
#[allow(clippy::too_many_arguments)]
fn curtain(c: &Curtain, n: f64, t: f64, f: &Field, breath: f64, rays: &mut Vec<Ray>, ii: &mut [f32], hv: &mut [f32]) {
    let (x0, y0) = (-160.0, -180.0);
    let fast = (256.0 * 2.0 * t) / D;
    let slow = (256.0 * t) / D;
    let wf = W as f64;
    let mut p1 = 0.0;
    let mut p2 = 0.0;
    let mut last_x = -999.0;
    let mut s = c.s0;
    while s < c.s1 {
        let cur = s;
        s += 0.5;
        let s = cur;
        let x = s + c.fold * js::sin((TAU * s) / c.flam + cyc(t, c.c[0], n * 2.0)) + 5.0 * js::sin((TAU * s) / 64.0 + cyc(t, c.c[2], n));
        if x < x0 - 2.0 || x >= x0 + wf + 1.0 {
            continue;
        }
        let hem = c.y + c.slope * s + c.amp * js::sin((TAU * s) / c.lam + cyc(t, c.c[1], n * 1.7)) + c.rip * js::sin((TAU * s) / 23.0 - cyc(t, 7.0, n));
        let env = smooth(c.s0, c.s0 + 60.0, s) * (1.0 - smooth(c.s1 - 70.0, c.s1, s));
        // rays: fine strands drifting along the curtain, each with its own height; bright patches running along it
        let r1 = clamp((sample(f, s * 5.0 - fast + n * 40.0, 10.0 + n * 30.0) - 0.38) * 3.2, 0.0, 1.0);
        let r2 = clamp((sample(f, s * 4.3 + fast * 0.7 + n * 90.0, 50.0 + n * 13.0) - 0.35) * 3.0, 0.0, 1.0);
        let patch = sample(f, s * 0.7 + slow + n * 17.0, 80.0 + n * 9.0);
        let k = c.k * env * breath * (0.2 + 0.8 * r1) * (0.3 + 1.4 * js::max(0.0, patch - 0.3));
        if k < 0.01 {
            continue;
        }
        let h = c.height * (0.45 + 0.75 * r2) * (0.75 + 0.5 * patch);
        let xi = (x - x0).floor();
        let fr = x - x0 - xi;
        // a ray peaks here: keep it as a strand; and a soft bloom along the bright hem
        if p1 > 0.75 && p1 >= p2 && p1 >= r1 && (x - last_x).abs() > 2.0 && k > 0.25 {
            rays.push(Ray { x, hem: hem - 1.0, h: h * 0.9, k: js::min(0.85, k * 0.9) });
            last_x = x;
        }
        p2 = p1;
        p1 = r1;
        if xi < -1.0 || xi >= wf {
            continue;
        }
        let top = js::max(0.0, (hem - h - y0).floor());
        let bot = js::min(H as f64 - 1.0, (hem - y0).floor() + 3.0);
        let inv = 1.0 / h;
        let k0 = k * 0.5 * (1.0 - fr);
        let k1 = k * 0.5 * fr;
        let mut v = (hem - y0 - 0.5 - top) * inv;
        let mut yi = top;
        while yi <= bot {
            // above the hem: the ray; below it: a skirt of glow gone within three pixels
            let pr = if v >= 0.0 { PROF[js::min(200.0, js::i32(v * 200.0) as f64) as usize] as f64 } else { js::max(0.0, 0.45 + v * h * 0.16) };
            let o = yi * wf + xi;
            let hh = (v + c.hue).clamp(0.0, 1.0);
            if pr > 0.0 {
                if xi >= 0.0 {
                    let o = o as usize;
                    ii[o] = (ii[o] as f64 + k0 * pr) as f32;
                    hv[o] = (hv[o] as f64 + k0 * pr * hh) as f32;
                }
                if xi + 1.0 < wf {
                    let o1 = (o + 1.0) as usize;
                    ii[o1] = (ii[o1] as f64 + k1 * pr) as f32;
                    hv[o1] = (hv[o1] as f64 + k1 * pr * hh) as f32;
                }
            }
            yi += 1.0;
            v -= inv;
        }
    }
}

// the starfield: dim specks, steady stars, a few bright ones that twinkle with a glint
fn stars(q: &mut Clip, t: f64, s: f64, _g: &[u32], u: &[u32], n: usize) {
    for i in 0..n {
        let x = -160.0 + rand!(s, i, 1) * 320.0;
        let y = -180.0 + rand!(s, i, 2) * 175.0;
        let r = rand!(s, i, 3);
        let c = 1.0 + (rand!(s, i, 4) * 4.0).floor();
        let tw = 0.5 + 0.5 * js::sin(cyc(t, c, rand!(s, i, 5) * TAU));
        let col = if r < 0.6 { mix(u[3], WHITE, 0.2) } else if r < 0.9 { mix(u[5], WHITE, 0.5) } else { WHITE };
        if r < 0.6 {
            q.glowing(0.0, |q| q.dot(x, y, col, 0.35 + 0.5 * tw));
        } else if r < 0.95 {
            q.glowing(tw, |q| q.px(x, y, col));
        } else {
            q.glowing(tw, |q| sparkle_q(q, x, y, 1.0 + js::round(tw * 2.0), mix(u[5], WHITE, 0.6), u[4]));
        }
    }
}
