// The rain recipe (depth layers of two-tone streaks, far drops that end in the air, near ones that splash and
// throw droplets, mist low on the ground) is adapted from Sprite Fusion's open-source rain
// (https://www.spritefusion.com/pixel-art-vfx/rain), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bayer, clip, crown, field, pass, sample, trips, Clip, SplashCol};
use pixelfx::core::fx::Step;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Rain",
        desc: "Slanted rain at four depths: far drops fade into the dark, near ones glint and splash, drops ring the puddles and a low mist drifts over the wet floor.",
        tags: &["weather", "rain", "storm", "water", "ambient", "loop"],
        screen: true,
        canvas: fixed!(size: [320.0, 180.0], origin: [160.0, 170.0]),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "sky",
        options: r##"{
            "palette": ["#0e1322", "#1a2440", "#283a5e", "#3a5482", "#5674a8", "#84a6d6", "#c0dcf8", "#f2f8ff"],
            "density": 1,
            "near": 42,
            "length": 1,
            "slant": -0.2,
            "puddles": 5,
            "mist": 1,
            "haze": 1,
            "rain_glow": 1,
            "ground_glow": 1,
            "seed": 4
        }"##,
        steps: &[("density", Step::Num(0.05)), ("length", Step::Num(0.05)), ("slant", Step::Num(0.02)), ("mist", Step::Num(0.05)), ("haze", Step::Num(0.05))],
        controls: &[
            Control { key: "density", label: "Rain density", group: "Rain", help: "How many drops fall at every depth.", kind: ControlKind::Num { min: 0.1, max: 2.5, step: 0.05 } },
            Control { key: "near", label: "Near drops", group: "Rain", help: "Long bright drops that splash close up.", kind: ControlKind::Count { min: 0, max: 120 } },
            Control { key: "length", label: "Streak length", group: "Rain", help: "How long the streaks of the nearer drops are.", kind: ControlKind::Num { min: 0.4, max: 2.0, step: 0.05 } },
            Control::glow("rain_glow", "Rain"),
            Control { key: "slant", label: "Wind slant", group: "Wind", help: "How far the wind blows the rain: negative to the left, positive to the right.", kind: ControlKind::Num { min: -0.5, max: 0.5, step: 0.02 } },
            Control { key: "puddles", label: "Puddles", group: "Ground", help: "Puddles on the wet floor that drops ring.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "mist", label: "Ground mist", group: "Ground", help: "Low mist drifting over the wet floor.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control::glow("ground_glow", "Ground"),
            Control { key: "haze", label: "Overcast haze", group: "Sky", help: "How thick the grey haze hanging in the sky is.", kind: ControlKind::Num { min: 0.0, max: 1.6, step: 0.05 } },
            Control { key: "palette", label: "Colours", group: "Colour", help: "Ramp of the rain and the night, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const D: f64 = 8.0;
const SLANT: f64 = -0.2;
fn ux(slant: f64) -> f64 {
    slant / js::hypot(slant, 1.0)
}
fn uy(slant: f64) -> f64 {
    1.0 / js::hypot(slant, 1.0)
}
// the depths, far to near: how many, falls a loop (speed), streak length, colors (tail, body, head), where
// they end (in the air, or on the floor at depth z), how big their splash
struct Layer_ {
    n: f64,
    m: [f64; 2],
    len: f64,
    col: [usize; 3],
    stop: [f64; 2],
    z: Option<[f64; 2]>,
    size: [f64; 2],
    near: bool,
}
const LAYERS: [Layer_; 4] = [
    Layer_ { n: 200.0, m: [10.0, 13.0], len: 2.0, col: [2, 2, 3], stop: [-80.0, -6.0], z: None, size: [0.0, 0.0], near: false },
    Layer_ { n: 150.0, m: [14.0, 17.0], len: 4.0, col: [2, 3, 4], stop: [-45.0, -2.0], z: None, size: [0.0, 0.0], near: false },
    Layer_ { n: 96.0, m: [19.0, 23.0], len: 7.0, col: [3, 4, 5], stop: [0.0, 0.0], z: Some([0.0, 1.4]), size: [0.15, 0.4], near: false },
    Layer_ { n: 42.0, m: [25.0, 29.0], len: 13.0, col: [3, 5, 7], stop: [0.0, 0.0], z: Some([2.0, 6.5]), size: [0.6, 1.0], near: true },
];

// puddles on the wet floor: long thin strips that hold the sky, at depth y, from x0 to x1
#[derive(Clone, Copy)]
struct Pool {
    x0: f64,
    x1: f64,
    y: f64,
}
fn pools(s: f64, n: usize) -> Vec<Pool> {
    (0..n)
        .map(|i| {
            let x = -150.0 + i as f64 * (330.0 / n as f64) + rand!(s, i, 61) * 30.0;
            let w = 16.0 + rand!(s, i, 63) * 26.0;
            Pool { x0: x, x1: x + w, y: 3.0 + (rand!(s, i, 62) * 3.0).floor() }
        })
        .collect()
}
fn pool_at(pp: &[Pool], x: f64, y: f64) -> Option<Pool> {
    pp.iter().find(|p| x >= p.x0 + 2.0 && x <= p.x1 - 2.0 && (y - p.y).abs() < 1.5).copied()
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let t = js::round(t * 3e4) / 3e4;
    let s = o.num("seed");
    let c = fit(&o.ramp("palette"), 8);
    let pp = pools(s, o.num("puddles") as usize);
    // an overcast haze, thicker toward the ground, that hides the stars
    let haze = mix(c[0], c[1], 0.6);
    let hz = o.num("haze");
    p.on(Layer::Front);
    pass(p, &EFFECT.meta, -170.0, -0.5, |_x, y, out| {
        out.c = haze;
        out.a = (0.3 + 0.26 * smooth(-170.0, 0.0, y)) * hz;
        out.b = true;
    });
    {
        let mut q = clip(p, &EFFECT.meta);
        q.p.on(Layer::Back);
        floor(&mut q, t, s, &c, &pp, o.num("ground_glow"));
        q.p.on(Layer::Base);
        for l in 0..3 {
            layer(&mut q, t, s, &c, &pp, l, o);
        }
    }
    p.on(Layer::Front);
    mist(p, t, s, &c, o.num("mist"));
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let t = js::round(t * 3e4) / 3e4;
    let mut q = clip(p, &EFFECT.meta);
    let s = o.num("seed");
    let c = fit(&o.ramp("palette"), 8);
    let pp = pools(s, o.num("puddles") as usize);
    layer(&mut q, t, s, &c, &pp, 3, o);
}

// one depth of rain: each slot falls a whole number of times a loop, somewhere new each time
#[allow(clippy::too_many_arguments)]
fn layer(q: &mut Clip, t: f64, s: f64, c: &[u32], pp: &[Pool], l: usize, o: &Opts) {
    let (density, slant, lg, rg) = (o.num("density"), o.num("slant"), o.num("length"), o.num("rain_glow"));
    let ly = &LAYERS[l];
    let sd = s * 11.0 + l as f64;
    let [c0, c1, c2] = ly.col.map(|i| c[i]);
    let len = ly.len * (if l >= 2 { lg } else { 1.0 });
    let n = js::round((if l == 3 { o.num("near") } else { ly.n }) * density);
    let g = field(s + 21.0, 256, 128, &[4, 8, 16]);
    let sweep = (256.0 * t) / D;
    let (ux, uy) = (ux(slant), uy(slant));
    q.glowing(rg, |q| trips(t, D, n as usize, sd, ly.m[0], ly.m[1], |u, k, m, i| {
        let j = wrap(k, m);
        // gusts: sheets of heavier and lighter rain sweep across with the wind
        if l < 2 && rand!(sd, i, j, 7) > 0.35 + 1.3 * (sample(&g, (-166.0 + rand!(sd, i, j, 2) * 332.0) * 0.8 + sweep, 9.0 + l as f64 * 40.0) - 0.32) {
            return;
        }
        let end = match ly.z {
            Some(z) => z[0] + rand!(sd, i, j, 1) * (z[1] - z[0]),
            None => ly.stop[0] + rand!(sd, i, j, 1) * (ly.stop[1] - ly.stop[0]),
        };
        let y0 = -172.0 - len;
        let y = y0 + (end - y0) * u;
        let x = -166.0 + rand!(sd, i, j, 2) * 332.0 - (end - y) * slant + (slant - SLANT) * 86.0;
        // far drops thin out before they end; near ones are whole
        let a = if ly.z.is_some() { 1.0 } else { js::min(1.0, (1.0 - u) * 5.0) };
        if ly.len <= 2.0 {
            q.glowing(0.0, |q| {
                q.dot(x, y, c2, a);
                q.dot(x - ux, y - uy, c1, a * 0.8);
            });
        } else {
            q.glowing(0.0, |q| {
                q.line(x - ux * len, y - uy * len, x - ux * len * 0.45, y - uy * len * 0.45, c0, |v: f64| a * (0.35 + 0.65 * v));
                q.line(x - ux * len * 0.45, y - uy * len * 0.45, x - ux, y - uy, c1, a);
            });
            // near drops catch the light
            if ly.near {
                q.dot(x, y, c2, a);
            } else {
                q.glowing(0.0, |q| q.dot(x, y, c2, a));
            }
        }
        let Some(lz) = ly.z else { return };
        // the drops before this one landed: a crown on the ground, or rings sliding apart along a puddle
        let dur = D / m;
        for back in 1..4 {
            let age = u * dur + (back as f64 - 1.0) * dur;
            if age > 0.7 {
                break;
            }
            let jp = wrap(k - back as f64, m);
            let z = lz[0] + rand!(sd, i, jp, 1) * (lz[1] - lz[0]);
            let xp = -166.0 + rand!(sd, i, jp, 2) * 332.0;
            if rand!(sd, i, jp, 5) > (if ly.near { 1.0 } else { 0.7 }) {
                continue;
            }
            let size = ly.size[0] + ((z - lz[0]) / (lz[1] - lz[0])) * (ly.size[1] - ly.size[0]);
            let pool = if ly.near { pool_at(pp, xp, z) } else { None };
            if let Some(pool) = pool {
                q.glowing(0.0, |q| {
                    rings(q, xp, pool, age, c);
                });
            } else if ly.near && age < 0.1 {
                q.glowing(1.0 - age / 0.1, |q| {
                    crown(q, xp, z, age, size, SplashCol { hot: c[6], cool: c[4], white: WHITE }, rand!(sd, i, jp, 4));
                });
            } else {
                q.glowing(0.0, |q| {
                    crown(q, xp, z, age, size, SplashCol { hot: c[6], cool: c[4], white: WHITE }, rand!(sd, i, jp, 4));
                });
            }
        }
    }));
}

// a drop in a puddle: a bright point, then rings seen edge-on, so two short dashes sliding apart, twice
fn rings(q: &mut Clip, x: f64, pool: Pool, age: f64, c: &[u32]) {
    let xx = js::round(x);
    let y = pool.y;
    if age < 0.05 {
        q.px(xx, y, c[7]);
    }
    for r in 0..2 {
        let a = age - r as f64 * 0.16;
        let u = a / 0.5;
        if u <= 0.0 || u >= 1.0 {
            continue;
        }
        let w = js::round(1.0 + 7.0 * u.sqrt());
        let cc = if u < 0.4 && r == 0 { c[6] } else { c[5] };
        for s in [-1.0, 1.0] {
            let nd = if u < 0.6 { 2 } else { 1 };
            for d in 0..nd {
                let px = xx + s * (w - d as f64);
                if px > pool.x0 && px < pool.x1 {
                    q.px(px, y, cc);
                }
            }
        }
    }
}

// the wet floor: a clean wet edge (a lit lip over a dark line), a dark sheen, puddle strips holding the sky
fn floor(q: &mut Clip, t: f64, _s: f64, c: &[u32], pp: &[Pool], gl: f64) {
    pass(q.p, &EFFECT.meta, 0.0, 9.5, |x, y, out| {
        if y < 1.0 {
            out.c = c[4];
            out.l = c[5];
            out.k = 0.08;
            return;
        }
        if y < 2.0 {
            out.c = c[1];
            return;
        }
        out.c = c[0];
        out.a = 0.55;
        out.b = true;
        for p in pp {
            if x >= p.x0 && x < p.x1 && y.floor() == p.y {
                let edge = x < p.x0 + 2.0 || x >= p.x1 - 2.0;
                out.c = if edge { c[3] } else { c[4] };
                out.a = 1.0;
                out.b = false;
                out.l = c[5];
                out.k = 0.06;
            }
        }
    });
    // a glint that slides slowly along each puddle
    for (i, p) in pp.iter().enumerate() {
        let gx = js::round(p.x0 + 3.0 + (p.x1 - p.x0 - 6.0) * (0.5 + 0.5 * js::sin((PI * 2.0 * t) / D + i as f64 * 1.9)));
        q.glowing(gl, |q| q.px(gx, p.y, c[6]));
    }
}

// mist kicked up by the rain, drifting low along the ground: soft bands with lit crests
fn mist(p: &mut Painter, t: f64, s: f64, c: &[u32], amt: f64) {
    let mm = field(s + 9.0, 256, 128, &[4, 8, 16, 32]);
    let drift = (256.0 * t) / D;
    let crest = mix(c[4], c[5], 0.5);
    let dens = |x: f64, y: f64| {
        let prof = smooth(-22.0, -4.0, y) * (1.0 - smooth(7.0, 10.0, y));
        prof * (0.62 + (sample(&mm, x * 0.45 + drift, y * 4.0 + 30.0) - 0.5) * 2.0)
    };
    pass(p, &EFFECT.meta, -20.0, 9.0, |x, y, out| {
        let d = dens(x, y);
        if d < 0.28 {
            return;
        }
        let th = bayer(x, y) * 0.06;
        out.b = true;
        if d > 0.46 + th && dens(x, y - 1.0) < 0.43 {
            out.c = crest;
            out.a = 0.5 * amt;
        } else {
            out.c = if d > 0.58 + th { c[4] } else { c[3] };
            out.a = clamp((d - 0.28) * 1.6, 0.0, 1.0) * 0.5 * amt;
        }
        out.l = c[4];
        out.k = (d - 0.3) * 0.1;
    });
}
