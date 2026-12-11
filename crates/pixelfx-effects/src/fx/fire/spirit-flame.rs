// The layered tongue, its noise-torn edges and the shed puffs are adapted from Sprite Fusion's open-source fire
// (https://www.spritefusion.com/pixel-art-vfx/fire), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{between, drift, hot_first, looped, neg, soft, Layers, NoiseFor, Span};
use pixelfx::core::bounds::{self, glow_radius, reach, Fly};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Spirit flame",
        desc: "A cold blue-teal ghost fire floating in the air: a bright rim round a hollow dark heart, a wave climbing its wispy tail, curls breaking off, cold sparks rising.",
        tags: &["fire", "spirit", "ghost", "magic", "cold", "ambient", "loop"],
        geometry,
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
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const D: f64 = 3.0;
const NL: NoiseFor = NoiseFor(D);
// inverted layers: the rim burns brightest, a teal band inside it, a dark hollow heart, a pale core low down
const GHOST: Layers = &[[1.0, 1.0, 1.0], [0.8, 0.92, 3.0], [0.6, 0.78, 6.0], [0.3, 0.42, 2.0], [0.14, 0.22, 0.0]];
// the whole flame bobs by `BOB`, its height shimmers by `HEIGHT.1`, its wave climbs at strengths `RIPPLE` and the sway
// leans it by `LEAN`; the main tongue and the side wisps (half-width, tear, root, how long they are at most, how far
// they bend, where they root across)
const BOB: f64 = 1.5;
const HEIGHT: (f64, f64) = (0.92, 0.08);
const RIPPLE: (f64, f64) = (2.2, 3.2);
const LEAN: f64 = 3.0;
const MAIN_W: f64 = 8.6;
const MAIN_JIT: f64 = 0.6;
const WISP_W: f64 = 2.4;
const WISP_JIT: f64 = 0.5;
const WISP_Y: f64 = 4.0;
const WISP_X: (f64, f64) = (-4.0, 4.2);
const WISP_LEN: (f64, f64) = (0.25, 0.55);
const WISP_LEAN: (f64, f64) = (6.0, 3.0);
// glows: wide and mid (rise, radius, strength), along the body (heights as shares, radius, strength), the heart
// (rise, radius, strength and its flicker)
const GLOWS: ((f64, f64, f64), (f64, f64, f64)) = ((16.0, 60.0, 0.36), (20.0, 26.0, 0.2));
const BODY_AT: [f64; 3] = [0.2, 0.45, 0.7];
const BODY_GLOW: (f64, f64) = (12.0, 0.16);
const HEART: (f64, f64, f64, f64) = (4.0, 9.0, 0.22, 0.06);
// curls: across, height share, sideways speed, rise, life, size, turn rate; drift (up, drag x, drag y), swing, how fast
// they grow, glow (radius, strength)
const CURL_X: f64 = 4.0;
const CURL_Y: Span = [0.55, 0.95];
const CURL_VX: f64 = 7.0;
const CURL_VY: Span = [10.0, 22.0];
const CURL_LIFE: Span = [1.0, 1.9];
const CURL_SIZE: Span = [1.4, 2.8];
const CURL_W: Span = [2.0, 3.5];
const CURL_PULL: (f64, f64, f64) = (-6.0, 1.2, 0.6);
const CURL_SWING: f64 = 3.0;
const CURL_GROW: (f64, f64) = (0.8, 0.8);
const CURL_GLOW: (f64, f64) = (6.0, 0.15);
// sparks: across, height, sideways speed, rise, life; drift, swing, glow (radius, strength)
const SPK_X: f64 = 7.0;
const SPK_Y: Span = [4.0, 28.0];
const SPK_VX: f64 = 12.0;
const SPK_VY: Span = [14.0, 34.0];
const SPK_LIFE: Span = [0.9, 1.8];
const SPK_PULL: (f64, f64, f64) = (-10.0, 1.2, 1.2);
const SPK_SWING: f64 = 3.0;
const SPK_GLOW: (f64, f64) = (4.0, 0.3);

// the main tongue and its two wisps, swayed by the wave, the curls and sparks rising off it and the cold light; sizes follow
// `height`, `ripple` and `sway`
fn geometry(o: &Opts) -> Geometry {
    let (hmax, rip, sway, gl) = (o.num("height"), o.num("ripple"), o.num("sway"), o.num("glow"));
    let h0 = hmax * (HEIGHT.0 + HEIGHT.1);
    // the wave bends the tongue out by this at the tip
    let wave = (RIPPLE.0 + RIPPLE.1) * rip + LEAN * sway;
    let wide = |b: Extent, d: f64| Extent { l: b.l + d, r: b.r + d, ..b };
    let mut e = Extent::new(wave + MAIN_W + MAIN_JIT + 1.0, BOB + h0 + 1.0, wave + MAIN_W + MAIN_JIT + 1.0, BOB + 1.0);
    let wisp = wave + WISP_LEAN.0 + WISP_LEAN.1 + WISP_X.1 + WISP_W + WISP_JIT + 1.0;
    e = e.union(Extent::new(wisp, BOB + WISP_Y + (WISP_LEN.0 + WISP_LEN.1) * h0 + 1.0, wisp, 0.0));
    // the curls
    let drift = bounds::drift(&Fly::over([-CURL_X - 0.5 * wave, CURL_X + 0.5 * wave], [-h0 * CURL_Y[1] - BOB, -h0 * CURL_Y[0] + BOB], [-CURL_VX, CURL_VX], neg(CURL_VY), CURL_LIFE[1]), [0.0; 2], [CURL_PULL.0; 2], CURL_PULL.1, CURL_PULL.2);
    let disc = CURL_SIZE[1] * (CURL_GROW.0 + CURL_LIFE[1] * CURL_GROW.1) + 1.0;
    e = e.union(wide(drift, CURL_SWING * (CURL_LIFE[1] + 0.2)).grow(disc));
    // the sparks
    let spark = bounds::drift(&Fly::over([-SPK_X, SPK_X], [-SPK_Y[1] - BOB, -SPK_Y[0] + BOB], [-SPK_VX, SPK_VX], neg(SPK_VY), SPK_LIFE[1]), [0.0; 2], [SPK_PULL.0; 2], SPK_PULL.1, SPK_PULL.2);
    e = e.union(wide(spark, SPK_SWING + 1.0).grow(glow_radius(SPK_GLOW.0, SPK_GLOW.1).max(1.0) + 1.0));
    // the light
    let lit = |y: f64, r: f64, k: f64| wide(reach(0.0, -y, glow_radius(r, k * gl)).grow(BOB), wave);
    e = e.union(lit(GLOWS.0 .0, GLOWS.0 .1, GLOWS.0 .2)).union(lit(GLOWS.1 .0, GLOWS.1 .1, GLOWS.1 .2));
    for v in BODY_AT {
        e = e.union(lit(h0 * v, BODY_GLOW.0, BODY_GLOW.1));
    }
    e = e.union(lit(HEART.0, HEART.1, HEART.2 + HEART.3));
    e.slack().geometry()
}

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
    let bob = js::sin(ph * TAU) * BOB;
    // the wave: it climbs the flame twice a loop, growing toward the tip, and the whole flame leans with a slow drift
    let lean = nf(0.67, s + 2.0, 0.0) * LEAN * o.num("sway");
    let rip = o.num("ripple");
    let wave = |v: f64, r: f64, k: f64| (js::sin(r * 0.24 - ph * TAU * 2.0 + k) * RIPPLE.0 + js::sin(r * 0.11 - ph * TAU + k * 0.5) * RIPPLE.1) * rip * v * v + lean * v * v;
    let h0 = o.num("height") * (HEIGHT.0 + HEIGHT.1 * nf(1.3, s + 3.0, 0.0));
    let y0 = bob;

    // the glow it casts, cold and slow
    let gl = o.num("glow");
    let br = (0.9 + 0.1 * nf(2.0, s + 4.0, 0.0)) * gl;
    p.glow(0.0, y0 - GLOWS.0 .0, GLOWS.0 .1, cold, GLOWS.0 .2 * br);
    p.glow(wave(0.5, 20.0, 0.0) * 0.5, y0 - GLOWS.1 .0, GLOWS.1 .1, h[2], GLOWS.1 .2 * br);
    // curls breaking off the tips and drifting up, thinning out
    p.on(Layer::Front);
    looped(
        t,
        D,
        o.num("curls") as usize,
        s + 300.0,
        |r, _| {
            let x = r.range(-CURL_X, CURL_X);
            let y = -h0 * between(r, CURL_Y);
            let vx = r.range(-CURL_VX, CURL_VX);
            let vy = -between(r, CURL_VY);
            let life = between(r, CURL_LIFE);
            let sz = between(r, CURL_SIZE);
            let a = r.range(0.0, TAU);
            let w = between(r, CURL_W);
            Curl { x, y, vx, vy, life, s: sz, a, w }
        },
        |q| q.life,
        |q, age, _| {
            let [x, y, _, _] = drift(q.x + wave(0.9, 26.0, 0.0) * 0.5, q.y + y0, q.vx, q.vy, age, 0.0, CURL_PULL.0, CURL_PULL.1, CURL_PULL.2);
            let k = 1.0 - age / q.life;
            let cx = x + js::sin(age * q.w + q.a) * CURL_SWING * (age + 0.2);
            let a = js::min(1.0, age * 5.0) * k;
            soft(p, cx, y, q.s * (CURL_GROW.0 + age * CURL_GROW.1), h[4], 0.35 * a);
            soft(p, cx - 0.4, y - 0.6, q.s * 0.5 * (0.8 + age * 0.5), h[2], 0.4 * a * k);
            p.glow(cx, y, CURL_GLOW.0, h[3], CURL_GLOW.1 * a);
        },
    );
    // side wisps that flicker out and curl, now long, now gone
    p.on(Layer::Base);
    let wl = js::max(0.0, WISP_LEN.0 + WISP_LEN.1 * nf(1.7, s + 6.0, 0.0));
    let wr = js::max(0.0, WISP_LEN.0 + WISP_LEN.1 * nf(1.7, s + 7.0, 0.0));
    if wl > 0.12 {
        let centre = |v: f64, r: f64| wave(v, r, 2.1) - WISP_LEAN.0 * v * v + WISP_LEAN.1 * js::sin(v * 5.0 - ph * TAU * 2.0) * v;
        ghost_tongue(p, WISP_X.0, y0 - WISP_Y, h0 * wl, WISP_W, &centre, &nf, s * 11.0 + 1.0, &h, GHOST, WISP_JIT);
    }
    if wr > 0.12 {
        let centre = |v: f64, r: f64| wave(v, r, -1.8) + WISP_LEAN.0 * v * v - WISP_LEAN.1 * js::sin(v * 5.0 - ph * TAU * 2.0 + 1.0) * v;
        ghost_tongue(p, WISP_X.1, y0 - WISP_Y, h0 * wr, WISP_W, &centre, &nf, s * 11.0 + 2.0, &h, GHOST, WISP_JIT);
    }
    let centre = |v: f64, r: f64| wave(v, r, 0.0);
    ghost_tongue(p, 0.0, y0, h0, MAIN_W, &centre, &nf, s * 11.0, &h, GHOST, MAIN_JIT);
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
    for v in BODY_AT {
        p.glow(wave(v, h0 * v, 0.0), y0 - h0 * v, BODY_GLOW.0, h[2], BODY_GLOW.1 * br);
    }
    // the pale heart breathing low in the flame
    p.glow(0.0, y0 - HEART.0, HEART.1, h[1], (HEART.2 + HEART.3 * nf(3.0, s + 5.0, 0.0)) * gl);
    // cold sparks rising off it, twinkling
    p.on(Layer::Front);
    looped(
        t,
        D,
        o.num("sparks") as usize,
        s + 400.0,
        |r, _| {
            let x = r.range(-SPK_X, SPK_X);
            let y = -between(r, SPK_Y);
            let vx = r.range(-SPK_VX, SPK_VX);
            let vy = -between(r, SPK_VY);
            let life = between(r, SPK_LIFE);
            let a = r.range(0.0, TAU);
            Spk { x, y, vx, vy, life, a }
        },
        |q| q.life,
        |q, age, _| {
            let [x, y, _, _] = drift(q.x, q.y + y0, q.vx, q.vy, age, 0.0, SPK_PULL.0, SPK_PULL.1, SPK_PULL.2);
            let k = 1.0 - age / q.life;
            let tw = 0.5 + 0.5 * js::sin(age * 14.0 + q.a);
            let sx = x + js::sin(age * 3.0 + q.a) * SPK_SWING;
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
            p.glow(sx, y, SPK_GLOW.0, h[2], SPK_GLOW.1 * k);
        },
    );
}
