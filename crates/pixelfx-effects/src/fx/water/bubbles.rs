// The bubble shading (a lit rim top-left, a shaded rim bottom-right, a see-through body, a highlight and a
// refraction fleck, 2x2 and 1 px forms when small) and the surface line are adapted from Sprite Fusion's
// open-source bubbles (https://www.spritefusion.com/pixel-art-vfx/bubbles), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::rock;
use pixelfx::core::bounds::{halo_reach, reach, rect, sweep};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Bubbles",
        desc: "Bubbles stream up from a vent of pebbles, wobbling and swelling as they rise, flare as they cross shafts of light from the surface, then dome up and pop there.",
        tags: &["water", "bubbles", "underwater", "vent", "ambient", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        // palette: WATER
        options: r##"{
            "palette": ["#0a1630", "#123063", "#1b5596", "#2a7fc4", "#45a9e3", "#86d3f5", "#cdf1ff", "#ffffff"],
            "bubbles": 46,
            "small": 0.7,
            "size": 1,
            "speed": 1,
            "specks": 26,
            "shafts": 1,
            "tint": 1,
            "bubbles_glow": 1,
            "water_glow": 1,
            "seed": 4
        }"##,
        steps: &[("small", Step::Num(0.05)), ("size", Step::Num(0.05)), ("speed", Step::Num(0.05)), ("shafts", Step::Num(0.1)), ("tint", Step::Num(0.05)), ("bubbles_glow", Step::Num(0.1))],
        controls: &[
            Control { key: "bubbles", label: "Bubbles", group: "Bubbles", help: "How many bubbles stream up from the vent.", kind: ControlKind::Count { min: 4, max: 100 } },
            Control { key: "small", label: "Fine bubbles", group: "Bubbles", help: "Share of the bubbles that are tiny; the rest are bigger.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "size", label: "Bubble size", group: "Bubbles", help: "How big the bubbles are.", kind: ControlKind::Num { min: 0.6, max: 1.6, step: 0.05 } },
            Control { key: "speed", label: "Rise speed", group: "Bubbles", help: "How fast the bubbles rise.", kind: ControlKind::Num { min: 0.5, max: 1.6, step: 0.05 } },
            Control::glow("bubbles_glow", "Bubbles"),
            Control { key: "specks", label: "Specks", group: "Water", help: "Specks drifting in the water.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "tint", label: "Water tint", group: "Water", help: "How deep the colour of the water is.", kind: ControlKind::Num { min: 0.0, max: 1.6, step: 0.05 } },
            Control { key: "shafts", label: "Light shafts", group: "Water", help: "Strength of the shafts of light from the surface.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control::glow("water_glow", "Water"),
            Control { key: "palette", label: "Water colours", group: "Colour", help: "Ramp of the water, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const D: f64 = 4.0;
const TOP: f64 = -92.0;
const HALF: f64 = 48.0;
/// the surface's two waves (amplitudes) and the pixels its line can put inside one block of the halo's cells
const SURF_WAVE: [f64; 2] = [1.1, 1.3];
const SURF_PX: f64 = 160.0;
/// the specks: the margin of the water they keep to, their sway, and the y they start from and the depth they drift
/// over
const SPECK_EDGE: f64 = 6.0;
const SPECK_SWAY: f64 = 3.0;
const SPECK_Y: [f64; 2] = [6.0, 86.0];
/// the bubbles: radius of the fine and the bigger ones, sideways drift and wobble (base, per radius), the swell on the
/// way up, the squash, the strength of their light (base, lit) and the pixels one puts in a block of the halo's cells
const SMALL: [f64; 2] = [0.5, 1.4];
const BIG: [f64; 2] = [1.6, 2.6];
const DRIFT: f64 = 4.0;
const WOBBLE: [f64; 2] = [0.8, 1.2];
const SWELL: f64 = 0.45;
const SQUASH: f64 = 0.12;
const BUB_K: [f64; 2] = [0.5, 1.0];
const BUB_PX: f64 = 10.0;
/// the pop: the ring's radius past the bubble's (base, growth) and the second fleck's rise (base, per k)
const POP_RING: [f64; 2] = [1.0, 4.0];
const POP_FLECK: [f64; 2] = [3.0, 5.0];

// the surface: a wavy lit line, a darker band under it
fn surface_y(x: f64, ph: f64) -> f64 {
    TOP + js::sin(x * 0.13 + ph * TAU * 2.0) * SURF_WAVE[0] + js::sin(x * 0.051 - ph * TAU) * SURF_WAVE[1]
}
// light shafts slanting down from the surface, drifting: how much of one a point is in
fn shaft(x: f64, y: f64, ph: f64) -> f64 {
    let u = x + (y - TOP) * 0.32;
    let s = js::sin(u * 0.16 + ph * TAU) * 0.6 + js::sin(u * 0.07 - ph * TAU + 1.0) * 0.4;
    js::max(0.0, s - 0.35) / 0.65
}

// one bubble at (x, y), radius r, squash q, which flares in a shaft of light (`lit`)
#[allow(clippy::too_many_arguments)]
fn bubble(p: &mut Painter, c: &[u32], x: f64, y: f64, r: f64, q: f64, lit: f64) {
    p.glowing(BUB_K[0] + BUB_K[1] * lit, |p| bubble_px(p, c, x, y, r, q, lit));
}
#[allow(clippy::too_many_arguments)]
fn bubble_px(p: &mut Painter, c: &[u32], x: f64, y: f64, r: f64, q: f64, lit: f64) {
    if r < 0.9 {
        return p.px(
            x,
            y,
            if lit > 0.3 {
                WHITE
            } else if r < 0.7 {
                c[5]
            } else {
                c[6]
            },
        );
    }
    if r < 1.5 {
        let bx = x.floor();
        let by = y.floor();
        p.px(bx, by, WHITE);
        p.px(bx + 1.0, by, c[6]);
        p.px(bx, by + 1.0, c[5]);
        p.px(bx + 1.0, by + 1.0, c[4]);
        return;
    }
    let rx = r * (1.0 + q);
    let ry = r * (1.0 - q);
    // p.shade whose callback also blends: shade's per-pixel logic with each
    p.each(x - rx - 1.0, y - ry - 1.0, x + rx + 1.0, y + ry + 1.0, |p, px, py, sx, sy| {
        let dx = (px - x) / rx;
        let dy = (py - y) / ry;
        let d = js::hypot(dx, dy) * r;
        if d > r + 0.5 {
            return;
        }
        let l = (-dx - dy) / std::f64::consts::SQRT_2 / js::max(0.01, d / r);
        if d > r - 0.6 {
            let col = if l > 0.45 {
                c[6]
            } else if l < -0.55 {
                c[3]
            } else {
                c[4]
            };
            p.put(sx, sy, col, 1.0);
        } else {
            p.glowing(0.0, |p| p.blend(px, py, c[5], 0.16 + 0.2 * lit));
        }
    });
    p.px(js::round(x - rx * 0.45), js::round(y - ry * 0.45), WHITE);
    if r >= 2.5 {
        p.px(js::round(x - rx * 0.45) + 1.0, js::round(y - ry * 0.45), c[6]);
    }
    if r >= 2.0 {
        p.px(js::round(x + rx * 0.5), js::round(y + ry * 0.5), c[6]);
    }
}

// the bubbles, from the vent's three mouths
const MOUTHS: [f64; 3] = [-5.0, 1.0, 6.0];
struct Bub {
    x: f64,
    y: f64,
    r: f64,
    q: f64,
    vy: f64,
}
fn each(t: f64, s: f64, n: usize, size: f64, speed: f64, small: f64, mut f: impl FnMut(Bub)) {
    cycle(t, D, n, s, |g: &Rng| g.range(2.2, 3.4), |age, _, r, i| {
        let m = MOUTHS[i % 3];
        let r0 = if r.next() < small { r.range(SMALL[0], SMALL[1]) } else { r.range(BIG[0], BIG[1]) } * size;
        let vy = (30.0 + 9.0 * r0 + r.range(-4.0, 4.0)) * speed;
        let wf = r.range(3.0, 6.0);
        let wa = WOBBLE[0] + r0 * WOBBLE[1];
        let ph0 = r.range(0.0, TAU);
        let drift = r.range(-DRIFT, DRIFT);
        let y = -2.0 - vy * age;
        let k = clamp01(-y / -TOP);
        let x = m + drift * k + js::sin(age * wf + ph0) * wa * k;
        f(Bub { x, y, r: r0 * (1.0 + SWELL * k), q: SQUASH * js::sin(age * wf * 2.0 + ph0) * js::min(1.0, r0 / 2.0), vy });
    });
}

// the water and the surface along it (its wave and its light); the specks; the bubbles, rising from the mouths and
// swelling as they go, and where each pops (a ring of up to `POP_RING` past its radius and flecks), with their light
fn extent(o: &Opts) -> Extent {
    let (size, small) = (o.num("size"), o.num("small"));
    let (bg, wg) = (o.num("bubbles_glow"), o.num("water_glow"));
    let wave = SURF_WAVE[0] + SURF_WAVE[1];
    // the water down to the caustics' last row, and the surface's dots (a cell more under it)
    let mut e = rect([-HALF, HALF], [TOP - wave - 1.0, 1.0]);
    e = e.union(halo_reach(rect([-HALF, HALF], [TOP - wave, TOP + wave + 1.0]).grow(0.5), SURF_PX, wg));
    if o.num("specks") > 0.0 {
        let span = HALF - SPECK_EDGE + SPECK_SWAY;
        let specks = rect([-span, span], [TOP + SPECK_Y[0], TOP + SPECK_Y[0] + SPECK_Y[1]]);
        e = e.union(specks).union(halo_reach(specks, 1.0 + 0.2 * o.num("specks"), wg));
    }
    let r0 = size * if small >= 1.0 { SMALL[1] } else { BIG[1] };
    let r = r0 * (1.0 + SWELL);
    let x = MOUTHS.iter().fold(0.0_f64, |m, v| m.max(v.abs())) + DRIFT + WOBBLE[0] + r0 * WOBBLE[1];
    // a bubble's centre is under the surface by its radius
    let bubbles = sweep(reach(0.0, 0.0, r), [-x, x], [TOP - wave + r, -2.0]);
    e = e.union(bubbles).union(halo_reach(bubbles, BUB_PX * o.num("bubbles"), bg));
    // the pop at the surface: the ring and its flecks (the dome rises 0.9 r, the second fleck POP_FLECK)
    let w = r + POP_RING[0] + POP_RING[1];
    let up = js::max(0.9 * r, POP_FLECK[0] + 0.6 * POP_FLECK[1]);
    e.union(rect([-x - w, x + w], [TOP - wave - up, TOP + wave + 0.3 * w]).grow(0.5))
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ph = t / D;
    // the shafts have no pixels of their own: they are the surface's light, so they follow its glow
    let (tint, shafts) = (o.num("tint"), o.num("shafts") * o.num("water_glow"));
    // the water: deeper toward the floor, light falling through it in shafts
    let mut yy = TOP - 2.0;
    while yy < 0.0 {
        let mut xx = -HALF;
        while xx < HALF {
            let x = xx + 0.5;
            let y = yy + 0.5;
            let sy = surface_y(x, ph);
            if y >= sy {
                let e = 1.0 - smooth(HALF - 14.0, HALF, x.abs());
                let depth = (y - TOP) / -TOP;
                p.blend(x, y, c[1], (0.22 + 0.22 * depth) * e * tint);
                let s = shaft(x, y, ph) * (1.0 - depth * 0.7) * e;
                if s > 0.05 {
                    p.light(x, y, c[4], 0.2 * s * shafts);
                }
            }
            xx += 1.0;
        }
        yy += 1.0;
    }
    // where the shafts reach the floor, caustic light dances on it
    let mut xx = -HALF;
    while xx < HALF {
        let x = xx + 0.5;
        let e = 1.0 - smooth(HALF - 14.0, HALF, x.abs());
        let s = shaft(x, -2.0, ph);
        let cc = js::max(0.0, 1.0 - js::sin(x * 0.42 + js::sin(x * 0.11 + ph * TAU * 2.0) * 2.2).abs() * 2.4);
        if s * cc * e > 0.05 {
            p.light(x, -1.0, c[5], 0.5 * s * cc * e * shafts);
            p.light(x, -2.0, c[4], 0.25 * s * cc * e * shafts);
            p.light(x, 0.0, c[4], 0.3 * s * cc * e * shafts);
        }
        xx += 1.0;
    }
    // the vent: a little heap of pebbles round a dark mouth
    let st = rock();
    for [x, y, rr] in [[-9.0, -1.5, 2.4], [-4.0, -1.0, 1.8], [3.5, -1.2, 2.2], [9.0, -1.4, 2.6], [0.0, -0.6, 1.4], [-12.5, -0.8, 1.6]] {
        p.shade(x - rr - 1.0, y - rr - 1.0, x + rr + 1.0, y + rr + 1.0, |px, py, out| {
            let dx = px - x;
            let dy = py - y;
            let d = js::hypot(dx * 1.1, dy);
            if d > rr + 0.7 || py > 0.0 {
                return 0;
            }
            out.c = if d > rr {
                st[0]
            } else if dx + dy < -rr * 0.6 {
                st[5]
            } else if dx + dy < rr * 0.3 {
                st[3]
            } else {
                st[2]
            };
            0
        });
    }
    for m in MOUTHS {
        p.px(m, -1.0, st[0]);
    }
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ph = t / D;
    let (s, bg, wg) = (o.num("seed"), o.num("bubbles_glow"), o.num("water_glow"));
    // specks drifting in the water, flaring in the light
    p.glowing(1.0, |p| cycle(t, D, o.num("specks") as usize, s + 7.0, D, |age, _, r, _| {
        let x = r.range(-HALF + SPECK_EDGE, HALF - SPECK_EDGE) + js::sin((age / D) * TAU + r.range(0.0, TAU)) * SPECK_SWAY;
        let y = TOP + SPECK_Y[0] + ((r.range(0.0, SPECK_Y[1]) + age * 4.0) % SPECK_Y[1]);
        let sh = shaft(x, y, ph);
        let tw = js::sin((age / D) * TAU * 3.0 + r.range(0.0, TAU));
        if tw < -0.3 && sh < 0.2 {
            return;
        }
        p.glowing(if sh > 0.4 { wg * sh } else { 0.0 }, |p| {
            p.px(
                x,
                y,
                if sh > 0.4 {
                    WHITE
                } else if tw > 0.6 {
                    c[5]
                } else {
                    c[4]
                },
            )
        });
    }));
    // the bubbles; when one reaches the surface it domes up, then pops with a ring and a couple of flecks
    p.glowing(bg, |p| each(t, s, o.num("bubbles") as usize, o.num("size"), o.num("speed"), o.num("small"), |b| {
        let sy = surface_y(b.x, ph);
        if b.y > sy + b.r {
            bubble(p, &c, b.x, b.y, b.r, b.q, shaft(b.x, b.y, ph));
        } else {
            let since = (sy + b.r - b.y) / b.vy;
            if since < 0.12 && b.r >= 1.4 {
                let mut a = PI;
                while a <= TAU + 0.01 {
                    p.px(b.x + js::cos(a) * b.r, sy + js::sin(a) * b.r * 0.9, c[6]);
                    a += 0.4 / b.r;
                }
                p.px(b.x - b.r * 0.4, sy - b.r * 0.6, WHITE);
            } else if since < (if b.r >= 1.4 { 0.32 } else { 0.2 }) {
                let k = clamp01((since - (if b.r >= 1.4 { 0.12 } else { 0.0 })) / 0.2);
                let w = js::max(1.0, b.r + POP_RING[0] + k * POP_RING[1]);
                let mut a = 0.0;
                while a < PI {
                    if js::sin(a) > 0.15 {
                        p.dot(b.x + js::cos(a) * w, sy + js::sin(a) * w * 0.3, if k < 0.4 { WHITE } else { c[5] }, 1.2 - k);
                    }
                    a += 0.5 / w;
                }
                if b.r >= 1.4 && k < 0.6 {
                    p.px(b.x - 2.0, sy - 2.0 - k * 4.0, c[6]);
                    p.px(b.x + 2.0, sy - POP_FLECK[0] - k * POP_FLECK[1], c[6]);
                }
            }
        }
    }));
    // the surface: a lit line with glints running along it, a darker band under it
    p.glowing(wg, |p| {
        for xi in -48..48 {
            let xx = xi as f64;
            let x = xx + 0.5;
            let y = surface_y(x, ph);
            let e = 1.0 - smooth(HALF - 12.0, HALF, x.abs());
            let glint = js::sin(x * 0.37 - ph * TAU * 3.0) * js::sin(x * 0.13 + ph * TAU) > 0.55;
            p.dot(xx, y, if glint { WHITE } else { c[5] }, e * 1.3);
            p.dot(xx, y + 1.0, c[3], e * 1.3);
        }
    });
}
