// Snow driven near-flat by the wind (depth layers of streaks, a gusty wind) after Sprite Fusion's open-source snow
// (https://www.spritefusion.com/pixel-art-vfx/snow), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{clip, field, rows, sample, trips, Clip};
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Blizzard",
        desc: "Snow driven almost flat by a gale: streaks at three depths race past, gusts throw translucent sheets of snow across the sky and spindrift streams off the drifts.",
        tags: &["weather", "blizzard", "snow", "wind", "storm", "winter", "ambient", "loop"],
        size: [320.0, 180.0],
        origin: [160.0, 170.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "sky",
        options: r##"{
            "palette": ["#0d111f", "#182035", "#27324d", "#3e4d6e", "#64779c", "#9cb0d0", "#d8e4f6", "#ffffff"],
            "seed": 9
        }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const D: f64 = 8.0;
// gusts: waves of wind rolling left to right, a whole number a loop
fn gust_at(x: f64, t: f64) -> f64 {
    0.5 + 0.5 * js::sin(TAU * ((x + 160.0) / 400.0 - (2.0 * t) / D) + 0.8)
}
fn bank(x: f64) -> f64 {
    -2.0 + 1.2 * js::sin(x * 0.05 + 2.0) + 0.8 * js::sin(x * 0.15 + 1.0)
}
// far to near: how many, crossings a loop, streak length, fall while crossing, colors (tail, body, head)
struct Layer_ {
    n: usize,
    m: [f64; 2],
    len: [f64; 2],
    drop: [f64; 2],
    col: [usize; 3],
    near: bool,
}
const LAYERS: [Layer_; 3] = [
    Layer_ { n: 240, m: [3.0, 4.0], len: [2.0, 4.0], drop: [10.0, 40.0], col: [3, 4, 5], near: false },
    Layer_ { n: 130, m: [4.0, 5.0], len: [5.0, 8.0], drop: [20.0, 60.0], col: [4, 5, 6], near: false },
    Layer_ { n: 34, m: [6.0, 7.0], len: [10.0, 16.0], drop: [30.0, 70.0], col: [4, 6, 7], near: true },
];

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let s = o.num("seed");
    let c = fit(&o.ramp("palette"), 8);
    p.on(Layer::Front);
    sheets(p, t, s, &c, false);
    p.on(Layer::Base);
    {
        let mut q = clip(p, &EFFECT.meta);
        streaks(&mut q, t, s, &c, 0);
        streaks(&mut q, t, s, &c, 1);
    }
    ground(p, t, s, &c);
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let s = o.num("seed");
    let c = fit(&o.ramp("palette"), 8);
    p.on(Layer::Front);
    sheets(p, t, s, &c, true);
    p.on(Layer::Base);
    let mut q = clip(p, &EFFECT.meta);
    streaks(&mut q, t, s, &c, 2);
}

// streaks: each slot crosses the canvas a whole number of times a loop at its own height, dipping as it goes;
// the gusts stretch and brighten it
fn streaks(q: &mut Clip, t: f64, s: f64, c: &[u32], l: usize) {
    let ly = &LAYERS[l];
    let sd = s * 17.0 + l as f64;
    let [c0, c1, c2] = ly.col.map(|i| c[i]);
    trips(t, D, ly.n, sd, ly.m[0], ly.m[1], |u, k, m, i| {
        let j = wrap(k, m);
        let r = |n: f64| rand!(sd, i, j, n);
        let drop = ly.drop[0] + r(3.0) * (ly.drop[1] - ly.drop[0]);
        let x = -190.0 + 380.0 * u;
        let y = -178.0 + r(1.0) * 182.0 + drop * u + 3.0 * js::sin(u * TAU * (1.0 + r(5.0)) + r(6.0) * 6.0);
        if y > bank(x) - 1.0 {
            return;
        }
        let g = gust_at(x, t);
        // between gusts the far snow thins out; in a gust it's everywhere
        if !ly.near && r(7.0) > 0.45 + 0.75 * g {
            return;
        }
        let ll = (ly.len[0] + r(2.0) * (ly.len[1] - ly.len[0])) * (0.7 + 0.6 * g);
        let dx = 380.0 / (D / m);
        let dy = drop / (D / m);
        let len = js::hypot(dx, dy);
        let ux = dx / len;
        let uy = dy / len;
        q.line(x - ux * ll, y - uy * ll, x - ux * ll * 0.45, y - uy * ll * 0.45, c0, |v: f64| 0.3 + 0.7 * v);
        q.line(x - ux * ll * 0.45, y - uy * ll * 0.45, x - ux, y - uy, c1, 1.0);
        q.px(x, y, if g > 0.6 && ly.near { WHITE } else { c2 });
        if ly.near {
            q.glow(x, y, 5.0, c[5], 0.12 + 0.12 * g);
        }
    });
}

// sheets of blown snow: long thin translucent bands racing with the wind, thick in a gust and thin between
fn sheets(p: &mut Painter, t: f64, s: f64, c: &[u32], near: bool) {
    let nf = if near { 1.0 } else { 0.0 };
    let f = field(s * 3.0 + 7.0 + nf, 256, 128, &[4, 8, 16, 32]);
    let shift = (256.0 * (if near { 3.0 } else { 2.0 }) * t) / D;
    let col = if near { c[6] } else { c[5] };
    let y0 = if near { -110.0 } else { -170.0 };
    let haze = mix(c[2], c[3], 0.5);
    let sy = if near { 4.5 } else { 3.2 };
    let th = if near { 0.58 } else { 0.54 };
    // Float32Arrays in JS
    let mut gx = [0.0f32; 320];
    let mut wv = [0.0f32; 320];
    for i in 0..320 {
        gx[i] = gust_at(i as f64 - 160.0 + 0.5, t) as f32;
        wv[i] = (5.0 * js::sin((i as f64 - 160.0) * 0.021 - (TAU * t) / D + nf * 2.0)) as f32;
    }
    rows(p, &EFFECT.meta, y0, 4.0, |y, r| {
        let fade = if near { smooth(-110.0, -40.0, y) } else { 1.0 };
        for i in 0..320 {
            let g = gx[i] as f64;
            let n = sample(&f, (i as f64 - 160.0) * 0.16 - shift, (y + wv[i] as f64) * sy + 40.0);
            let d = (n - th) * 2.2 * (0.35 + g) * fade;
            // the far pass is also the whiteout haze behind everything, thicker in a gust
            if near {
                if d <= 0.02 {
                    continue;
                }
                r.c[i] = col;
                r.a[i] = js::min(0.5, d) as f32;
            } else {
                r.c[i] = if d > 0.08 { col } else { haze };
                r.a[i] = (0.3 + 0.12 * g + js::min(0.42, js::max(0.0, d))) as f32;
            }
            r.b[i] = 1;
            if d > 0.05 {
                r.l[i] = c[5];
                r.k[i] = (d * 0.08) as f32;
            }
        }
    });
}

// the ground: a low drift with a white crest, spindrift streaming low along it, plumes blown off the crest
fn ground(p: &mut Painter, t: f64, s: f64, c: &[u32]) {
    let f = field(s * 5.0 + 1.0, 256, 128, &[4, 8, 16, 32]);
    let shift = (256.0 * 4.0 * t) / D;
    let mut gx = [0.0f32; 320];
    let mut wv = [0.0f32; 320];
    for i in 0..320 {
        gx[i] = gust_at(i as f64 - 160.0 + 0.5, t) as f32;
        wv[i] = bank(i as f64 - 160.0 + 0.5) as f32;
    }
    p.on(Layer::Back);
    rows(p, &EFFECT.meta, -16.0, 9.0, |y, r| {
        for i in 0..320 {
            let x = i as f64 - 160.0 + 0.5;
            let top = wv[i] as f64;
            let d = y - top;
            if d >= 0.0 {
                r.c[i] = if d < 1.0 { WHITE } else if d < 2.0 { c[6] } else if d < 4.0 { c[5] } else { c[4] };
                if d < 1.0 {
                    r.l[i] = c[6];
                    r.k[i] = 0.1;
                }
                continue;
            }
            // spindrift: a low, fast, streaky haze hugging the drift
            if y < -14.0 {
                continue;
            }
            let n = sample(&f, x * 0.5 - shift, y * 3.0 + 9.0);
            let sv = (n - 0.5) * 3.0 * smooth(-14.0, -1.0, y) * (0.4 + gx[i] as f64);
            if sv > 0.02 {
                r.c[i] = c[6];
                r.a[i] = js::min(0.55, sv) as f32;
                r.b[i] = 1;
            }
        }
    });
    // grains skipping along the crest
    p.on(Layer::Base);
    let mut q = clip(p, &EFFECT.meta);
    trips(t, D, 40, s * 23.0, 8.0, 10.0, |u, k, m, i| {
        let j = wrap(k, m);
        let x = -175.0 + 350.0 * u;
        let y = bank(x) - 1.0 - rand!(s, i, j, 1) * 6.0 * js::sin(u * 9.0 + i as f64).abs();
        q.px(x, y, if rand!(s, i, j, 2) < 0.5 { WHITE } else { c[6] });
        q.px(x - 1.0, y, c[5]);
    });
}
