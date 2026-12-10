// The bubbles are adapted from Sprite Fusion's open-source bubbles (https://www.spritefusion.com/pixel-art-vfx/bubbles),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bubble, shift, Grid};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Jellyfish",
        desc: "A see-through jellyfish pulses: its bell squeezes to shove it up and relaxes as it sinks, frilled arms and long tentacles trailing, a glow inside, bubbles drifting by.",
        tags: &["critter", "jellyfish", "sea", "underwater", "glow", "swim", "loop"],
        size: [96.0, 120.0],
        origin: [48.0, 38.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "dark",
        options: r##"{
            "palette": ["#140b2b", "#2a1650", "#4b2386", "#7a3cb8", "#b066e0", "#e09cf5", "#ffd6ff", "#ffffff"],
            "glow": ["#0b3550", "#1f7fa8", "#4fd2e8", "#b8fbff"],
            "width": 32,
            "height": 18,
            "tentacles": 9,
            "specks": 16,
            "bubbles": 7,
            "shine": 1,
            "seed": 1
        }"##,
        controls: &[
            Control { key: "width", label: "Bell width", group: "Bell", help: "Width of the bell when relaxed.", kind: ControlKind::Num { min: 22.0, max: 44.0, step: 1.0 } },
            Control { key: "height", label: "Bell height", group: "Bell", help: "Height of the bell when relaxed.", kind: ControlKind::Num { min: 12.0, max: 26.0, step: 1.0 } },
            Control { key: "shine", label: "Inner glow", group: "Bell", help: "Strength of the light inside and round the bell.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "tentacles", label: "Tentacles", group: "Tentacles", help: "Long stinging tentacles hanging below.", kind: ControlKind::Count { min: 2, max: 14 } },
            Control { key: "specks", label: "Water specks", group: "Water", help: "Specks drifting in the water.", kind: ControlKind::Count { min: 1, max: 40 } },
            Control { key: "bubbles", label: "Bubbles", group: "Water", help: "Bubbles wobbling up past it.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "palette", label: "Bell palette", group: "Colour", help: "Bell colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "glow", label: "Glow colours", group: "Colour", help: "Colours of the little lamps, cells and bubbles.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const D: f64 = 3.2;
const BEAT: f64 = D / 2.0;

// the bell's squeeze (1 squeezed, below 0 flared out past rest) and its height through one beat
fn squeeze(u: f64) -> f64 {
    if u < 0.16 {
        return ease::out_cubic(u / 0.16);
    }
    if u < 0.22 {
        return 1.0;
    }
    if u < 0.72 {
        return lerp(1.0, -0.14, ease::in_out_sine((u - 0.22) / 0.5));
    }
    lerp(-0.14, 0.0, ease::in_out_sine((u - 0.72) / 0.28))
}
fn lift(u: f64) -> f64 {
    if u < 0.42 {
        -6.0 * ease::out_cubic(seg(u, 0.04, 0.42))
    } else {
        -6.0 + 6.0 * ease::in_out_sine((u - 0.42) / 0.58)
    }
}
#[derive(Clone, Copy)]
struct Bell {
    x: f64,
    y: f64,
    c: f64,
    w: f64,
    h: f64,
}
// the bell at loop time t: rim center (x, y), width, height, squeeze
fn bell(t: f64, dim: [f64; 2]) -> Bell {
    let t = wrap(t, D);
    let u = (t % BEAT) / BEAT;
    let c = squeeze(u);
    Bell { x: 2.0 * js::sin((t / D) * TAU), y: lift(u), c, w: dim[0] * (1.0 - 0.3 * c), h: dim[1] * (1.0 + 0.24 * c) }
}

// the bell's half-width h px above its rim: a dome whose margin pulls in as it squeezes
fn half_w(h: f64, b: &Bell) -> f64 {
    if h > b.h {
        return -1.0;
    }
    let mut hw = (b.w / 2.0) * js::max(0.0, 1.0 - js::pow(js::max(0.0, h) / b.h, 2.0)).sqrt();
    if h < b.h * 0.3 {
        hw -= b.c * 2.4 * (1.0 - h / (b.h * 0.3));
    }
    hw
}
// the margin hangs in little scallops
fn scallop(dx: f64, b: &Bell) -> f64 {
    1.1 * js::max(0.0, js::sin((dx / (b.w / 2.0)) * PI * 4.0 + PI / 2.0))
}

fn draw_bell(p: &mut Painter, c: &[u32], gc: &[u32], b: &Bell, t: f64, gl: f64) {
    let mut g = Grid::new(-22.0, -28.0, 44, 36);
    let bx = js::round(b.x);
    let by = js::round(b.y);
    let inside = |x: f64, y: f64| {
        let dx = x - b.x;
        let h = b.y - y;
        if h < -scallop(dx, b) {
            return false;
        }
        let hw = half_w(js::max(0.0, h), b);
        hw >= 0.0 && dx.abs() <= hw
    };
    g.shade(-20.0, -26.0, 20.0, 3.0, |x, y, o| {
        let xx = x + bx;
        let yy = y + by;
        if !inside(xx, yy) {
            return 0;
        }
        o.t = 1.0;
        c[3]
    });
    g.depths(4);
    // the subumbrella: the hollow under the bell, seen through it as a fainter inner dome
    let iw = b.w * 0.36;
    let ih = b.h * 0.66;
    let lx = b.x - b.w * 0.22;
    let ly = b.y - b.h * 0.78;
    // g.recolor(...) whose callback also writes g.a[i]
    let w = g.w;
    for i in 0..w * g.h {
        if g.c[i] == 0 {
            continue;
        }
        let x = g.x0 + (i % w) as f64;
        let y = g.y0 + (i / w) as f64;
        if g.tag[i] != 1 {
            continue;
        }
        let xx = x + bx + 0.5;
        let yy = y + by + 0.5;
        let d = g.depth(x, y);
        let dx = xx - b.x;
        let h = b.y - yy;
        let v = h / b.h;
        let mut col = c[3];
        let mut al = 0.26 + 0.2 * clamp01(v);
        let ie = js::pow(dx / iw, 2.0) + js::pow(js::max(0.0, h) / ih, 2.0);
        if ie > 0.8 && ie < 1.12 && h > 0.5 {
            col = c[4];
            al = 0.55;
        }
        if h < 1.0 {
            col = c[5];
            al = 0.85;
        }
        if d == 2 {
            col = if v > 0.5 && dx < 0.0 { c[5] } else { c[4] };
            al = 0.75;
        }
        if d == 1 {
            col = if dx < 0.0 && v > 0.25 { c[6] } else { c[5] };
            al = 0.92;
        }
        // the gloss on the top-left of the dome
        let gx = xx - lx;
        let gy = yy - ly;
        if d == 2 && dx < -1.0 && v > 0.45 && gx * gx + gy * gy < 26.0 {
            col = c[7];
            al = 1.0;
        }
        g.a[i] = al as f32;
        g.c[i] = col;
    }
    // radial canals running down from the crown
    for s in [-0.62, 0.62] {
        let mut h = 2.0;
        while h < b.h - 2.0 {
            let hw = half_w(h, b);
            let x = b.x + s * hw * 0.9;
            let y = b.y - h;
            if g.depth(x - bx, y - by) >= 3 {
                g.set(x - bx, y - by, c[4], 0.5, 0.0);
            }
            h += 1.0;
        }
    }
    // the stomach and gonads: a soft glowing mass hung in the bell, brighter as it squeezes
    let pulse = 0.5 + 0.5 * b.c;
    let cy = b.y - b.h * 0.42;
    let rx = b.w * 0.2;
    let ry = b.h * 0.2;
    let mut y = (cy - ry).floor();
    while y <= cy + ry {
        let mut x = (b.x - rx).floor();
        while x <= b.x + rx {
            let d = js::pow((x + 0.5 - b.x) / rx, 2.0) + js::pow((y + 0.5 - cy) / ry, 2.0);
            if !(d > 1.0 || g.depth(x - bx, y - by) < 2) {
                g.set(
                    x - bx,
                    y - by,
                    if d < 0.3 {
                        c[6]
                    } else if d < 0.65 {
                        c[5]
                    } else {
                        c[4]
                    },
                    if d < 0.3 { 0.9 } else { 0.6 },
                    0.0,
                );
            }
            x += 1.0;
        }
        y += 1.0;
    }
    g.outline(|_: f64, _: f64, _: f64, ny: f64| if ny > 0.0 { 0 } else { c[1] }, 0.9);
    g.draw(p, 1.0, bx, by);
    // the light inside, and the little lamps round the margin
    p.glow(b.x, b.y - b.h * 0.45, 30.0 + 6.0 * b.c, c[4], (0.22 + 0.12 * pulse) * gl);
    p.glow(b.x, b.y - b.h * 0.45, 11.0, c[6], (0.14 + 0.16 * pulse) * gl);
    for s in [-1.0, 1.0] {
        for q in [0.14, 0.42, 0.78] {
            let x = b.x + s * half_w(0.5, b) * q;
            let y = b.y + 1.0;
            let tw = 0.6 + 0.4 * js::sin((t / D) * TAU * 3.0 + q * 9.0 + s);
            p.px(x, y, if tw > 0.85 { gc[3] } else { gc[2] });
            p.glow(x, y, 4.0, gc[2], 0.4 * tw);
        }
    }
}

// a strand hanging from the bell: each point follows where its root was a moment ago
#[allow(clippy::too_many_arguments)]
fn strand(t: f64, dim: [f64; 2], off: impl Fn(&Bell) -> [f64; 2], len: f64, step: f64, lag: f64, sway: f64, ph: f64, pull: f64) -> Vec<[f64; 2]> {
    let mut pts = Vec::new();
    let b1 = bell(t, dim);
    let o1 = off(&b1);
    let mut s = 0.0;
    while s <= len {
        let b = bell(t - s * lag, dim);
        let relax = 1.0 - clamp01(b.c);
        let ox = lerp(o1[0], off(&b)[0], 0.4);
        let w = (0.3 + s * sway) * (0.55 + 0.65 * relax) * js::sin((t / D) * TAU * 2.0 - s * 0.11 + ph);
        pts.push([b.x + ox + w + ox * s * (0.009 * relax - 0.005 * pull * b.c), b.y + o1[1] + s * (0.88 + 0.05 * b.c)]);
        s += step;
    }
    pts
}

#[allow(clippy::too_many_arguments)]
fn draw_tentacle(p: &mut Painter, c: &[u32], gc: &[u32], pts: &[[f64; 2]], back: bool, t: f64, i: usize) {
    let n = pts.len();
    for k in 1..n {
        let u = k as f64 / (n - 1) as f64;
        let [x0, y0] = pts[k - 1];
        let [x1, y1] = pts[k];
        let col = if back {
            if u < 0.3 {
                c[3]
            } else if u < 0.7 {
                c[2]
            } else {
                c[1]
            }
        } else if u < 0.2 {
            c[5]
        } else if u < 0.45 {
            c[4]
        } else if u < 0.78 {
            c[3]
        } else {
            c[2]
        };
        p.line(x0, y0, x1, y1, col, 1.0);
    }
    // stinging cells glinting along it
    if back {
        return;
    }
    let mut k = 3;
    while k < n {
        let tw = js::sin((t / D) * TAU * 2.0 - k as f64 * 0.5 + i as f64 * 1.7);
        if tw >= 0.3 {
            let [x, y] = pts[k];
            p.px(x, y, if tw > 0.8 { gc[3] } else { gc[2] });
            p.glow(x, y, 3.5, gc[2], 0.35 * tw);
        }
        k += 4;
    }
}

struct Strand {
    back: bool,
    i: usize,
    pts: Vec<[f64; 2]>,
}

// a frilled oral arm: a ribbon lit down its left edge, darker on its right, ruffled along both sides
fn draw_arms(p: &mut Painter, c: &[u32], list: &[Strand], back: bool) {
    let mut g = Grid::new(-40.0, -40.0, 80, 100);
    let a = if back { 0.6 } else { 0.88 };
    for arm in list {
        if arm.back != back {
            continue;
        }
        let pts = &arm.pts;
        let n = pts.len();
        let mut last_row = -1e9;
        for k in 1..n {
            let [x0, y0] = pts[k - 1];
            let [x1, y1] = pts[k];
            let m = js::max(1.0, ((y1 - y0).abs() * 2.0).ceil());
            let mut j = 0.0;
            while j < m {
                let q = j / m;
                let x = lerp(x0, x1, q);
                let y = lerp(y0, y1, q);
                let u = ((k - 1) as f64 + q) / (n - 1) as f64;
                let wd = lerp(2.2, 0.6, u);
                let mut i = -wd.ceil();
                while i <= wd.ceil() {
                    if i.abs() <= wd + 0.2 {
                        let col = if i < 0.0 {
                            c[if back { 4 } else { 6 }]
                        } else if i > 0.0 {
                            c[if back { 2 } else { 4 }]
                        } else {
                            c[if back { 3 } else { 5 }]
                        };
                        g.set(x + i, y, col, a, 0.0);
                    }
                    i += 1.0;
                }
                let row = y.floor();
                if row != last_row && row % 3.0 == 0.0 && u < 0.85 {
                    let m3 = (row / 3.0) % 2.0;
                    g.set(x + (if m3 != 0.0 && !m3.is_nan() { -wd - 1.2 } else { wd + 1.2 }), y, c[if back { 4 } else { 6 }], a, 0.0);
                }
                last_row = row;
                j += 1.0;
            }
        }
    }
    g.draw(p, 1.0, 0.0, 0.0);
}

pub fn draw(p: &mut Painter, time: f64, o: &Opts) {
    let seed = o.num("seed");
    let t = shift(time, D, seed);
    let c = fit(&o.ramp("palette"), 8);
    let gc = fit(&o.ramp("glow"), 4);
    let dim = [o.num("width"), o.num("height")];
    let gl = o.num("shine");
    let b = bell(t, dim);
    p.on(Layer::Front);
    // specks drifting in the water
    cycle(t, D, o.num("specks") as usize, seed * 5.0 + 1.0, D, |age, l, r, _| {
        let x = r.range(-42.0, 42.0) + js::sin(age * 0.8 + r.next() * 6.0) * 3.0;
        let y = r.range(-34.0, 66.0) + age * r.range(1.0, 4.0);
        let tw = js::sin(age * 2.2 + r.next() * 6.0);
        let a = js::min_n(&[1.0, age * 2.0, (l - age) * 2.0]) * (0.35 + 0.35 * tw);
        p.dot(x, y, if tw > 0.8 { gc[2] } else { c[3] }, a);
    });
    p.on(Layer::Base);
    let mut tents = Vec::new();
    let mut arms = Vec::new();
    let nt = o.num("tentacles") as usize;
    for i in 0..nt {
        let r = rng!(seed, i, 4);
        let q = -0.88 + (1.76 * i as f64) / (nt - 1) as f64 + r.range(-0.05, 0.05);
        let back = i % 2 == 1;
        let len = r.range(36.0, 50.0);
        let ph = r.range(0.0, TAU);
        tents.push(Strand { back, i, pts: strand(t, dim, |bb: &Bell| [q * half_w(0.5, bb), 0.5], len, 1.5, 0.022, 0.065, ph, 1.0) });
    }
    for i in 0..4 {
        let r = rng!(seed, i, 9);
        let q = [-0.32, -0.1, 0.12, 0.3][i];
        let back = i == 1 || i == 2;
        let len = r.range(20.0, 27.0);
        let ph = r.range(0.0, TAU) + i as f64;
        arms.push(Strand { back, i, pts: strand(t, dim, |bb: &Bell| [q * bb.w * 0.5, -1.0], len, 1.0, 0.03, 0.06, ph, 0.4) });
    }
    // each squeeze shoves a ring of water out under the bell: a soft swirl of light that swells and thins
    for bi in 0..2 {
        let fb = bi as f64;
        let age = wrap(t - fb * BEAT - 0.05, D);
        if age > 0.9 {
            continue;
        }
        let b0 = bell(fb * BEAT + 0.05, dim);
        let e = ease::out_cubic(age / 0.9);
        let k = 1.0 - age / 0.9;
        let cx = b0.x;
        let cy = b0.y + 3.0 + 14.0 * e;
        let rx = b0.w * 0.32 + 9.0 * e;
        let ry = 1.5 + 2.5 * e;
        for j in 0..8 {
            let a = (j as f64 / 8.0) * TAU + e * 0.8;
            p.glow(cx + js::cos(a) * rx, cy + js::sin(a) * ry, 5.0 + 3.0 * e, c[5], 0.14 * k);
        }
        // plankton caught in the swirl, glinting as it spins
        for j in 0..7 {
            let a = (j as f64 / 7.0) * TAU + e * 2.4 + fb;
            let x = cx + js::cos(a) * rx * 1.05;
            let y = cy + js::sin(a) * ry * 1.4 - js::cos(a * 2.0) * 0.6;
            if k < 0.15 && j % 2 != 0 {
                continue;
            }
            p.dot(x, y, if js::sin(a) > 0.0 { gc[3] } else { gc[2] }, js::min(1.0, k * 2.5));
            p.glow(x, y, 3.0, gc[2], 0.3 * k);
        }
        // and a few bubbles squeezed out of the margin
        for i in 0..4 {
            let fi = i as f64;
            let r = rng!(seed, bi, i, 13);
            let l = r.range(1.4, 2.2);
            let ag = wrap(t - fb * BEAT - 0.08 - fi * 0.04, D);
            if ag > l {
                continue;
            }
            let rad = r.range(0.6, 1.5);
            let sx = r.sign();
            let x = b0.x + sx * (b0.w * 0.4 + r.range(0.0, 4.0) + ag * r.range(4.0, 10.0));
            let y = b0.y + 2.0 - (14.0 + 10.0 * rad) * ag + 6.0 * js::exp(-ag * 4.0);
            if y < -33.0 {
                continue;
            }
            bubble(p, x + js::sin(ag * 5.0 + fi) * 0.8, y, rad, [gc[3], gc[3], gc[2], gc[1]], js::min_n(&[1.0, ag * 6.0, (l - ag) * 3.0, (y + 33.0) / 6.0]), 0.0);
        }
    }
    for a in &tents {
        if a.back {
            draw_tentacle(p, &c, &gc, &a.pts, true, t, a.i);
        }
    }
    draw_arms(p, &c, &arms, true);
    draw_bell(p, &c, &gc, &b, t, gl);
    draw_arms(p, &c, &arms, false);
    for a in &tents {
        if !a.back {
            draw_tentacle(p, &c, &gc, &a.pts, false, t, a.i);
        }
    }
    // bubbles wobbling up past it
    cycle(t, D, o.num("bubbles") as usize, seed * 5.0 + 2.0, |r: &Rng| r.range(1.8, 3.0), |age, l, r, _| {
        let rad = if r.chance(0.6) { r.range(0.6, 1.4) } else { r.range(1.6, 2.6) };
        let x0 = r.range(-30.0, 30.0);
        let y0 = r.range(10.0, 70.0);
        let v = 20.0 + 13.0 * rad;
        let end = js::min(l, (y0 + 30.0) / v);
        if age > end {
            return;
        }
        let ph = r.next() * TAU;
        let x = x0 + js::sin(age * (4.0 + 2.0 / rad) + ph) * (0.6 + rad * 0.8);
        let y = y0 - v * age;
        bubble(p, x, y, rad, [gc[3], gc[3], gc[2], gc[1]], js::min_n(&[1.0, age * 3.0, (end - age) * 3.0]), 0.1 * js::sin(age * 9.0 + ph));
    });
    // a soft cool glow all round
    p.glow(b.x, b.y + 6.0, 58.0, c[3], 0.14 * gl);
}
