// The layered tongue, its noise-torn edges and the shed puffs are adapted from Sprite Fusion's open-source fire
// (https://www.spritefusion.com/pixel-art-vfx/fire), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{drift, hot_first, looped, soft, Layers, NoiseFor};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Spirit flame",
        desc: "A cold blue-teal ghost fire floating in the air: a bright rim round a hollow dark heart, a wave climbing its wispy tail, curls breaking off, cold sparks rising.",
        tags: &["fire", "spirit", "ghost", "magic", "cold", "ambient", "loop"],
        size: [80.0, 124.0],
        origin: [40.0, 94.0],
        duration: 3.0,
        loop_: true,
        fps: 30.0,
        bg: "dark",
        options: r##"{
            "palette": ["#040a16", "#08203a", "#0b3a52", "#0f5e6e", "#16908e", "#2cc4b4", "#7ef0dc", "#c8fff2", "#ffffff"],
            "height": 44,
            "ripple": 1,
            "sway": 1,
            "curls": 40,
            "sparks": 34,
            "glow": 1,
            "seed": 7
        }"##,
        controls: &[
            Control { key: "height", label: "Flame height", group: "Flame", help: "How tall the ghost flame stands.", kind: ControlKind::Num { min: 24.0, max: 64.0, step: 2.0 } },
            Control { key: "ripple", label: "Wave strength", group: "Flame", help: "How hard the wave climbing the tail bends it.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "sway", label: "Sway", group: "Flame", help: "How far the whole flame leans and drifts.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "curls", label: "Curls", group: "Wisps", help: "Curls breaking off the tips.", kind: ControlKind::Count { min: 0, max: 100 } },
            Control { key: "sparks", label: "Cold sparks", group: "Sparks", help: "Twinkling sparks rising off the flame.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "glow", label: "Glow strength", group: "Light", help: "Strength of the cold light it casts.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "palette", label: "Flame palette", group: "Colour", help: "Ghost-fire colours, dark to bright.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const D: f64 = 3.0;
const NL: NoiseFor = NoiseFor(D);
// inverted layers: the rim burns brightest, a teal band inside it, a dark hollow heart, a pale core low down
const GHOST: Layers = &[[1.0, 1.0, 1.0], [0.8, 0.92, 3.0], [0.6, 0.78, 6.0], [0.3, 0.42, 2.0], [0.14, 0.22, 0.0]];

// a tongue whose centre line carries a wave climbing it: drawn row by row in layers like a fire tongue.
// JS default jit 0.5.
#[allow(clippy::too_many_arguments)]
fn ghost_tongue(p: &mut Painter, x: f64, y: f64, h: f64, w: f64, centre: &dyn Fn(f64, f64) -> f64, nf: &dyn Fn(f64, f64, f64) -> f64, n: f64, hh: &[u32], layers: Layers, jit: f64) {
    for &[lw, lh, ri] in layers {
        let l = h * lh;
        let c = hh[ri as usize];
        let mut r = 0.0;
        while r <= l {
            let u = r / js::max(1.0, l);
            let v = r / h;
            // a teardrop: round at the bottom, swelling, then drawn out thin
            let half = w * lw * js::pow(1.0 - u, 0.75) * js::min(1.0, (r + 1.5) / 4.0) + nf(6.0, n, r * 0.4) * jit * u;
            if half >= 0.3 {
                let cx = x + centre(v, r);
                let yy = js::round(y - r);
                let mut px = js::round(cx - half);
                let x1 = js::round(cx + half);
                while px <= x1 {
                    p.px(px, yy, c);
                    px += 1.0;
                }
            }
            r += 1.0;
        }
    }
}

struct Curl {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    life: f64,
    s: f64,
    a: f64,
    w: f64,
}
struct Spk {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    life: f64,
    a: f64,
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let f = fit(&o.ramp("palette"), 9);
    let h = hot_first(&f);
    let s = o.num("seed");
    let ph = t / D;
    let nf = |rate: f64, seed: f64, off: f64| NL.at(t, rate, seed, off);
    let cold = mix(h[3], WHITE, 0.15);
    let bob = js::sin(ph * TAU) * 1.5;
    // the wave: it climbs the flame twice a loop, growing toward the tip, and the whole flame leans with a slow drift
    let lean = nf(0.67, s + 2.0, 0.0) * 3.0 * o.num("sway");
    let rip = o.num("ripple");
    let wave = |v: f64, r: f64, k: f64| (js::sin(r * 0.24 - ph * TAU * 2.0 + k) * 2.2 + js::sin(r * 0.11 - ph * TAU + k * 0.5) * 3.2) * rip * v * v + lean * v * v;
    let h0 = o.num("height") * (0.92 + 0.08 * nf(1.3, s + 3.0, 0.0));
    let y0 = bob;

    // the glow it casts, cold and slow
    let gl = o.num("glow");
    let br = (0.9 + 0.1 * nf(2.0, s + 4.0, 0.0)) * gl;
    p.glow(0.0, y0 - 16.0, 60.0, cold, 0.36 * br);
    p.glow(wave(0.5, 20.0, 0.0) * 0.5, y0 - 20.0, 26.0, h[2], 0.2 * br);
    // curls breaking off the tips and drifting up, thinning out
    p.on(Layer::Front);
    looped(
        t,
        D,
        o.num("curls") as usize,
        s + 300.0,
        |r, _| {
            let x = r.range(-4.0, 4.0);
            let y = -h0 * r.range(0.55, 0.95);
            let vx = r.range(-7.0, 7.0);
            let vy = -r.range(10.0, 22.0);
            let life = r.range(1.0, 1.9);
            let sz = r.range(1.4, 2.8);
            let a = r.range(0.0, TAU);
            let w = r.range(2.0, 3.5);
            Curl { x, y, vx, vy, life, s: sz, a, w }
        },
        |q| q.life,
        |q, age, _| {
            let [x, y, _, _] = drift(q.x + wave(0.9, 26.0, 0.0) * 0.5, q.y + y0, q.vx, q.vy, age, 0.0, -6.0, 1.2, 0.6);
            let k = 1.0 - age / q.life;
            let cx = x + js::sin(age * q.w + q.a) * 3.0 * (age + 0.2);
            let a = js::min(1.0, age * 5.0) * k;
            soft(p, cx, y, q.s * (0.8 + age * 0.8), h[4], 0.35 * a);
            soft(p, cx - 0.4, y - 0.6, q.s * 0.5 * (0.8 + age * 0.5), h[2], 0.4 * a * k);
            p.glow(cx, y, 6.0, h[3], 0.15 * a);
        },
    );
    // side wisps that flicker out and curl, now long, now gone
    p.on(Layer::Base);
    let wl = js::max(0.0, 0.25 + 0.55 * nf(1.7, s + 6.0, 0.0));
    let wr = js::max(0.0, 0.25 + 0.55 * nf(1.7, s + 7.0, 0.0));
    if wl > 0.12 {
        let centre = |v: f64, r: f64| wave(v, r, 2.1) - 6.0 * v * v + 3.0 * js::sin(v * 5.0 - ph * TAU * 2.0) * v;
        ghost_tongue(p, -4.0, y0 - 4.0, h0 * wl, 2.4, &centre, &nf, s * 11.0 + 1.0, &h, GHOST, 0.5);
    }
    if wr > 0.12 {
        let centre = |v: f64, r: f64| wave(v, r, -1.8) + 6.0 * v * v - 3.0 * js::sin(v * 5.0 - ph * TAU * 2.0 + 1.0) * v;
        ghost_tongue(p, 4.2, y0 - 4.0, h0 * wr, 2.4, &centre, &nf, s * 11.0 + 2.0, &h, GHOST, 0.5);
    }
    let centre = |v: f64, r: f64| wave(v, r, 0.0);
    ghost_tongue(p, 0.0, y0, h0, 8.6, &centre, &nf, s * 11.0, &h, GHOST, 0.6);
    // bright strands drifting up through the hollow heart
    for k in [0.0, 1.0] {
        let mut r = 4.0;
        while r < h0 * 0.72 {
            let v = r / h0;
            let x = wave(v, r, 0.0) + js::sin(r * 0.35 - ph * TAU * 3.0 + k * PI) * 2.2 * (1.0 - v);
            let on = js::sin(r * 0.2 - ph * TAU * 4.0 + k * 2.0) > 0.2;
            if on {
                p.px(x, y0 - r, if k != 0.0 { h[2] } else { h[1] });
            }
            r += 1.0;
        }
    }
    // light along the body
    for v in [0.2, 0.45, 0.7] {
        p.glow(wave(v, h0 * v, 0.0), y0 - h0 * v, 12.0, h[2], 0.16 * br);
    }
    // the pale heart breathing low in the flame
    p.glow(0.0, y0 - 4.0, 9.0, h[1], (0.22 + 0.06 * nf(3.0, s + 5.0, 0.0)) * gl);
    // cold sparks rising off it, twinkling
    p.on(Layer::Front);
    looped(
        t,
        D,
        o.num("sparks") as usize,
        s + 400.0,
        |r, _| {
            let x = r.range(-7.0, 7.0);
            let y = -r.range(4.0, 28.0);
            let vx = r.range(-12.0, 12.0);
            let vy = -r.range(14.0, 34.0);
            let life = r.range(0.9, 1.8);
            let a = r.range(0.0, TAU);
            Spk { x, y, vx, vy, life, a }
        },
        |q| q.life,
        |q, age, _| {
            let [x, y, _, _] = drift(q.x, q.y + y0, q.vx, q.vy, age, 0.0, -10.0, 1.2, 1.2);
            let k = 1.0 - age / q.life;
            let tw = 0.5 + 0.5 * js::sin(age * 14.0 + q.a);
            let sx = x + js::sin(age * 3.0 + q.a) * 3.0;
            if k * (0.4 + 0.6 * tw) < 0.2 {
                return;
            }
            p.px(
                sx,
                y,
                if tw > 0.7 && k > 0.5 {
                    h[0]
                } else if k > 0.5 {
                    h[1]
                } else {
                    h[3]
                },
            );
            if tw > 0.85 && k > 0.6 {
                p.px(sx - 1.0, y, h[3]);
                p.px(sx + 1.0, y, h[3]);
                p.px(sx, y - 1.0, h[3]);
                p.px(sx, y + 1.0, h[3]);
            }
            p.glow(sx, y, 4.0, h[2], 0.3 * k);
        },
    );
}
