// The glowing line (a white core, a pale fringe, an outer fringe while it's fresh, light along it) follows
// Sprite Fusion's open-source lightning strike (https://www.spritefusion.com/pixel-art-vfx/lightning),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{glint, rect, screen_meta, Clip, H, W};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: screen_meta! {
        name: "CRT off",
        desc: "The picture squeezes into a white-hot glowing line, the line into a dot that lingers as a fading afterglow; then it switches back on, dot to line to picture, with a warm-up glow.",
        tags: ["crt", "tv", "retro", "switch", "wipe"],
        duration: 2.0,
        options: r##"{ "color": "#0b0a10", "seed": 1, "palette": ["#060a14", "#0e1a33", "#1a3360", "#2a5a9a", "#4a8fd0", "#8cc4f0", "#d4ecff", "#ffffff"], "glow": 1, "flicker": 0.15, "waver": 1, "static": 0.06, "scanlines": 1, "afterglow": 9, "warmup": 1 }"##,
        controls: &[
            Control { key: "glow", label: "Glow strength", group: "Line", help: "Strength of the glow round the line and dot.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "flicker", label: "Flicker", group: "Line", help: "How much the light flickers frame to frame.", kind: ControlKind::Num { min: 0.0, max: 0.5, step: 0.01 } },
            Control { key: "waver", label: "Waver", group: "Line", help: "How much the glowing line hums up and down.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "static", label: "Static", group: "Line", help: "Chance of a fleck of static on each column.", kind: ControlKind::Num { min: 0.0, max: 0.3, step: 0.01 } },
            Control { key: "scanlines", label: "Scanlines", group: "Picture", help: "Strength of the scanlines on the squeezed picture.", kind: ControlKind::Num { min: 0.0, max: 4.0, step: 0.1 } },
            Control { key: "afterglow", label: "Afterglow smear", group: "Dot", help: "How far the cooling dot smears sideways.", kind: ControlKind::Num { min: 0.0, max: 20.0, step: 1.0 } },
            Control { key: "warmup", label: "Warm-up glow", group: "Switch on", help: "Strength of the glow and refresh band when it switches back on.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "color", label: "Dark colour", group: "Colour", help: "Colour of the dark closing in over the screen.", kind: ControlKind::Color },
            Control { key: "palette", label: "Phosphor palette", group: "Colour", help: "Glow colours, dark to bright.", kind: ControlKind::Palette },
        ],
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const YC: f64 = H / 2.0;
const XC: f64 = W / 2.0;
// off: squeeze to a line, the line to a dot, the dot fades; on: a dot, a line, the picture
const SQ0: f64 = 0.06;
const SQ1: f64 = 0.34;
const LN1: f64 = 0.56;
const DOT1: f64 = 0.86;
const ON0: f64 = 1.06;
const ON1: f64 = 1.16;
const OPEN1: f64 = 1.42;

// the visible strip's height and the line's half-length at time t
fn shape(t: f64) -> (f64, f64) {
    if t < SQ0 {
        return (H, XC);
    }
    if t < SQ1 {
        return (js::max(1.0, H * (1.0 - ease::in_cubic((t - SQ0) / (SQ1 - SQ0)))), XC);
    }
    if t < LN1 {
        return (1.0, XC * (1.0 - ease::in_quad((t - SQ1) / (LN1 - SQ1))));
    }
    if t < ON0 {
        return (0.0, 0.0);
    }
    if t < ON1 {
        return (1.0, XC * ease::out_expo((t - ON0) / (ON1 - ON0)));
    }
    (js::max(1.0, H * ease::out_cubic(clamp01((t - ON1) / (OPEN1 - ON1)))), XC)
}

pub fn draw(p0: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ink = o.color("color");
    let clip = Clip::to(p0);
    let (h, w) = shape(t);
    let seed = o.num("seed");
    let (gl, fk, wu, scan) = (o.num("glow"), o.num("flicker"), o.num("warmup"), o.num("scanlines"));
    let (wv, stat, smear) = (o.num("waver"), o.num("static"), o.num("afterglow"));
    let fl = (1.0 - fk) + fk * rand!((t * 30.0).floor(), 7, seed);
    if (OPEN1 + 0.02..OPEN1 + 0.6).contains(&t) {
        // switched on: a warm-up glow over the picture, a bright refresh band rolling down it once, scanlines
        let u = (t - OPEN1) / 0.6;
        let band = -20.0 + u * (H + 40.0);
        let mut y = 0.0;
        while y < H {
            let k = (0.22 * js::pow(1.0 - u, 2.0)
                + 0.3 * js::pow(js::max(0.0, 1.0 - (y - band).abs() / 10.0), 2.0) * (1.0 - u)
                + (if js::i32(y) & 1 != 0 { 0.05 * scan * (1.0 - u) } else { 0.0 }))
                * wu;
            if k > 0.01 {
                let mut x = 0.0;
                while x < W {
                    p0.light(x, y, c[5], k);
                    x += 1.0;
                }
            }
            y += 1.0;
        }
        return;
    }
    if h >= H {
        return;
    }
    let top = js::round(YC - h / 2.0);
    let bot = js::round(YC + h / 2.0);
    // the dark closing in from above and below
    if top > 0.0 {
        rect(p0, 0.0, 0.0, W, top, ink);
    }
    if bot < H {
        rect(p0, 0.0, bot, W, H - bot, ink);
    }
    if h > 2.0 {
        // the squeezed picture: brighter as it narrows, with scanlines, its edges glowing where the dark meets it
        let sq = 1.0 - h / H;
        let mut y = top;
        while y < bot {
            let e = js::min(y - top, bot - 1.0 - y);
            let k = 0.55 * sq * sq + (if js::i32(y) & 1 != 0 { 0.08 * scan * sq } else { 0.0 }) + 0.35 * js::pow(js::max(0.0, 1.0 - e / 6.0), 2.0);
            let mut x = 0.0;
            while x < W {
                p0.light(x, y, c[5], k * fl);
                x += 1.0;
            }
            y += 1.0;
        }
        for y in [top - 1.0, bot] {
            if (0.0..H).contains(&y) {
                rect(p0, 0.0, y, W, 1.0, if sq > 0.6 { c[6] } else { c[5] });
            }
        }
        return;
    }
    // the line (and the dot it shrinks to): white-hot core, a pale fringe, an outer fringe while it's fresh, light
    let dot_phase = (LN1..ON0).contains(&t);
    let x0 = (XC - w).floor();
    let x1 = (XC + w).ceil();
    let fresh = t < SQ1 + 0.08 || (t > ON0 && t < ON1 + 0.04);
    if h > 0.0 && w >= 1.0 {
        let fr = (t * 30.0).floor();
        let mut x = js::max(0.0, x0);
        while x < js::min(W, x1) {
            // it hums: the line wavers a pixel here and there, and crackles with flecks of static
            let u = (x + 0.5 - XC).abs() / w;
            let y = YC + js::round(noise(x / 23.0 + t * 9.0, seed) * (0.7 + 0.5 * u) * wv); // 0 middle .. 1 ends
            p0.px(x, y, if u < 0.85 { WHITE } else { c[6] });
            if u < 0.92 {
                p0.px(x, y - 1.0, c[6]);
                p0.px(x, y + 1.0, if u < 0.6 { c[6] } else { c[5] });
            }
            if fresh && u < 0.8 {
                p0.dot(x, y - 2.0, c[4], 0.5);
                p0.dot(x, y + 2.0, c[4], 0.5);
            }
            if rand!(x, fr, seed + 3.0) < stat {
                let yy = y + (if rand!(x, fr, seed + 4.0) < 0.5 { -1.0 } else { 1.0 }) * (2.0 + (rand!(x, fr, seed + 5.0) * 4.0).floor());
                let col = if rand!(x, fr, 6) < 0.5 { WHITE } else { c[5] };
                clip.run(p0, |p| p.px(x, yy, col));
            }
            p0.light(x, y, c[6], 0.5 * gl * fl * (1.0 - u * 0.6));
            x += 1.0;
        }
        clip.run(p0, |p| {
            let mut x = x0;
            while x <= x1 {
                p.glow(x, YC, 10.0, c[5], 0.35 * gl * fl);
                x += 9.0;
            }
            p.glow(XC, YC, js::min(70.0, 16.0 + w * 0.4), c[5], 0.4 * gl * fl);
        });
    }
    clip.run(p0, |p| {
        // the dot: a glint that holds a moment, then an afterglow cooling to nothing
        if dot_phase {
            let u = (t - LN1) / (DOT1 - LN1);
            if u < 0.35 {
                glint(p, XC, YC, 10.0 * (1.0 - u / 0.35) + 3.0, 0.2 + u * 2.0, c[6], c[5], 1.0);
            }
            if u < 1.0 {
                p.px(XC, YC, if u < 0.5 { WHITE } else if u < 0.75 { c[6] } else { c[4] });
                p.px(XC - 1.0, YC, if u < 0.4 { c[6] } else { c[4] });
                // the phosphor smears the dot sideways as it cools
                let sm = js::round(smear * (1.0 - u));
                let mut k = 2.0;
                while k <= sm {
                    p.dot(XC - k, YC, c[4], 1.0 - k / (sm + 1.0));
                    p.dot(XC + k - 1.0, YC, c[4], 1.0 - k / (sm + 1.0));
                    k += 1.0;
                }
                p.glow(XC, YC, 22.0 * (1.0 - u * 0.5), c[5], 0.55 * gl * js::pow(1.0 - u, 1.5));
            }
        }
        // switching on: a pop of light at the heart before the line runs out
        let s = t - ON0;
        if (0.0..0.14).contains(&s) {
            glint(p, XC, YC, 12.0 * (1.0 - s / 0.14) + 2.0, 0.4 + s * 6.0, c[6], c[5], 1.0);
            p.glow(XC, YC, 40.0, WHITE, 0.5 * (1.0 - s / 0.14));
        }
    });
}
