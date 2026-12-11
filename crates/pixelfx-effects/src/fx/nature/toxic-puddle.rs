use pixelfx::core::bounds::{box_reach, glow_radius, glow_reach, reach, rect};
use pixelfx::core::fx::{Geometry, Step};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 4.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Toxic puddle",
        desc: "Black tar lit from inside by chartreuse veins and a glowing rim, an oily sheen drifting on it; glossy bubbles dome, stretch and pop, vapour curls up in fraying ribbons.",
        tags: &["nature", "poison", "toxic", "sludge", "tar", "puddle", "hazard", "ground", "loop"],
        geometry,
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#06070a", "#0c100c", "#141a10", "#1e2814", "#2e3c18", "#5a7a1c", "#a6d42a", "#ecff86"],
            "sheen": ["#2a1648", "#5a2e8e", "#1e7a86", "#6adccc"],
            "width": 42,
            "bubbles": 8,
            "bubble_size": 1,
            "spatter": 7,
            "vapour": 9,
            "glow": 1,
            "seed": 2
        }"##,
        steps: &[("bubble_size", Step::Num(0.05)), ("glow", Step::Num(0.1))],
        controls: &[
            Control { key: "width", label: "Puddle radius", group: "Puddle", help: "Half the width of the pool of tar.", kind: ControlKind::Num { min: 20.0, max: 78.0, step: 1.0 } },
            Control { key: "palette", label: "Tar colours", group: "Puddle", help: "Ramp of the tar and its glowing veins, dark to bright.", kind: ControlKind::Palette },
            Control { key: "sheen", label: "Sheen colours", group: "Puddle", help: "Ramp of the oily sheen on the surface.", kind: ControlKind::Palette },
            Control { key: "glow", label: "Glow", group: "Puddle", help: "Strength of the light from the rim and the pool.", kind: ControlKind::Num { min: 0.0, max: 1.5, step: 0.1 } },
            Control { key: "bubbles", label: "Bubbles", group: "Bubbles", help: "Glossy bubbles that dome, stretch and pop.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "bubble_size", label: "Bubble size", group: "Bubbles", help: "How big the bubbles swell before they pop.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "spatter", label: "Spatter", group: "Bubbles", help: "Flecks of tar flung out by each pop.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "vapour", label: "Vapour ribbons", group: "Vapour", help: "Ribbons of vapour curling off the tar.", kind: ControlKind::Count { min: 0, max: 24 } },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

// the surface: how high the lens of tar stands, how much more at the rim (from d = 0.8), how high the two swells rise
const LENS: [f64; 2] = [6.6, 1.6];
const SWELL: [f64; 2] = [1.2, 0.9];
// how far past its radius the pool is drawn, how far its glow bleeds out on the floor
const EDGE: f64 = 1.03;
const LIP: f64 = 6.0;
// the glows: under the pool (height, radius per px of width, strength) and on its rims (radius, strength)
const GLOW_LOW: [f64; 3] = [-3.0, 1.25, 0.22];
const GLOW_HIGH: [f64; 3] = [-10.0, 1.1, 0.1];
const RIM_GLOW: [f64; 2] = [12.0, 0.35];
// a bubble: its life, how far it lies from the middle, its radius, how much it stretches before it pops, its glow
const BUBBLE_LIFE: [f64; 2] = [2.4, 3.2];
const BUBBLE_SWELL: [f64; 2] = [1.0, 1.6];
const BUBBLE_X: f64 = 0.7;
const BUBBLE_R: [f64; 2] = [4.5, 8.0];
const STRETCH: f64 = 1.5;
const BUBBLE_GLOW: [f64; 4] = [7.0, 1.4, 0.2, 0.35];
// its pop: the ring's radius (start, growth) and flatness, the glow ring's width and strength, the flash; the spatter
const POP_R: [f64; 2] = [2.0, 14.0];
const POP_FLAT: f64 = 0.22;
const RING: [f64; 2] = [3.0, 0.35];
const FLASH: [f64; 3] = [-2.0, 18.0, 0.7];
const SPATTER_VX: f64 = 80.0;
const SPATTER_VY: [f64; 2] = [45.0, 70.0];
const SPATTER_G: f64 = 420.0;
const SPATTER_LIFE: f64 = 0.6;
// a vapour ribbon: how fast it rises, how it sways and how far it frays, and how long the steady ones live
const RISE: [f64; 2] = [9.0, 14.0];
const AMP: [f64; 2] = [2.0, 4.5];
const SWAY: f64 = 0.3;
const FRAY: [f64; 2] = [3.0, 2.5];
const VAPOUR_X: f64 = 0.85;
const VAPOUR_LIFE: [f64; 2] = [2.4, 3.4];

// the pool and its glow, the bubbles' domes, pops and spatter, and the vapour above it all
fn geometry(o: &Opts) -> Geometry {
    let (w, gl, size) = (o.num("width"), o.num("glow"), o.num("bubble_size"));
    // the surface sits between this far up and the floor, to half a cell
    let up = LENS[0] + SWELL[0] + SWELL[1] + 0.5;
    let xs = (EDGE * w + 1.5).max(w + LIP + 0.5);
    let mut e = box_reach(-xs, -up, xs, 2.0);
    e = e.union(glow_reach(0.0, GLOW_LOW[0], w * GLOW_LOW[1], GLOW_LOW[2] * gl)).union(glow_reach(0.0, GLOW_HIGH[0], w * GLOW_HIGH[1], GLOW_HIGH[2] * gl));
    e = e.union(glow_reach(-w, -1.0, RIM_GLOW[0], RIM_GLOW[1] * gl)).union(glow_reach(w, -1.0, RIM_GLOW[0], RIM_GLOW[1] * gl));
    // where a bubble sits on the surface
    let (sy0, sy1) = (-up + 0.5, 0.5);
    let bx = BUBBLE_X * w;
    if o.num("bubbles") > 0.0 {
        let rmax = BUBBLE_R[1] * size;
        let dome = rect([-bx, bx], [sy0 - STRETCH * rmax - 2.0, 1.0]).plus(reach(0.0, 0.0, rmax + 2.5));
        e = e.union(dome);
        let lit = rect([-bx, bx], [sy0 - 0.5 * STRETCH * rmax, sy1]).plus(glow_reach(0.0, 0.0, BUBBLE_GLOW[0] + BUBBLE_GLOW[1] * rmax, BUBBLE_GLOW[2] + BUBBLE_GLOW[3]));
        e = e.union(lit);
        let ring = rect([-bx, bx], [sy0, sy1]).plus(reach(0.0, 0.0, POP_R[0] + POP_R[1] + glow_radius(RING[0], RING[1]) + 0.5));
        e = e.union(ring);
        e = e.union(rect([-bx, bx], [sy0 + FLASH[0], sy1 + FLASH[0]]).plus(glow_reach(0.0, 0.0, FLASH[1], FLASH[2])));
        if o.num("spatter") > 0.0 {
            // a fleck is only drawn above where it left the tar: it reaches its apex, never falls past the surface
            let (v, apex) = (SPATTER_VX / 2.0 * SPATTER_LIFE, js::pow(SPATTER_VY[0] + SPATTER_VY[1], 2.0) / (2.0 * SPATTER_G));
            e = e.union(rect([-bx - v, bx + v], [sy0 + FLASH[0] - apex, sy1]).grow(1.5));
        }
        e = e.union(ribbons([-bx, bx], [sy0 + FLASH[0], sy1 + FLASH[0]], RISE[1] * (BUBBLE_LIFE[1] - BUBBLE_SWELL[0])));
    }
    if o.num("vapour") > 0.0 {
        let vx = VAPOUR_X * w;
        e = e.union(ribbons([-vx, vx], [-up - 1.0, -1.0], RISE[1] * VAPOUR_LIFE[1]));
    }
    e.slack().geometry()
}

// ribbons that start anywhere in `x` and `y` and climb as far as `head`
fn ribbons(x: [f64; 2], y: [f64; 2], head: f64) -> Extent {
    let sway = AMP[1] * (SWAY + 1.0) + FRAY[0] + FRAY[1];
    rect([x[0] - sway, x[1] + sway], [y[0] - head, y[1]]).plus(reach(0.0, 0.0, 0.5))
}
// the surface height above the floor at x: a heavy lens of tar, slow swells rolling through it
fn surf(x: f64, w: f64, t: f64) -> f64 {
    let d = js::min(1.0, x.abs() / w);
    let ph = (TAU * t) / D;
    let lens = (1.0 - d * d).sqrt() * LENS[0] + if d > 0.8 { LENS[1] * smooth(0.8, 0.9, d) } else { 0.0 };
    let swell = js::pow(js::max(0.0, js::sin(x * 0.09 - ph)), 6.0) * SWELL[0] + js::pow(js::max(0.0, js::sin(x * 0.06 + ph * 2.0 + 1.0)), 8.0) * SWELL[1];
    -js::round(lens + swell * (1.0 - d))
}

// the pool
fn pool(p: &mut Painter, c: &[u32], sh: &[u32], w: f64, t: f64, seed: f64) {
    let ph = t / D;
    let mut x = (-w - 1.0).floor();
    while x <= (w + 1.0).ceil() {
        let d = (x + 0.5).abs() / w;
        if d > EDGE {
            x += 1.0;
            continue;
        }
        let top = surf(x + 0.5, w, t);
        let oil = 0.6 * tile_noise(x * 0.08, ph * 4.0, 0.0, 4.0, seed) + 0.6 * tile_noise(x * 0.11 - ph * 4.0, 1.0, 4.0, 0.0, seed + 1.0);
        let hue = tile_noise(x * 0.05, ph * 2.0 + 7.0, 0.0, 2.0, seed + 3.0);
        let mut y = top;
        while y <= 2.0 {
            if (y == 2.0 && d > 0.75) || (y == 1.0 && d > 0.9) {
                y += 1.0;
                continue;
            }
            let col;
            if d > 0.93 && y <= 0.0 {
                col = if y == top { c[7] } else { c[6] };
            } else if y == top {
                // the skin catches light along its top
                let glint = ((((x * 0.07 - ph * 3.0) % 1.0 + 1.0) % 1.0) - 0.5).abs() < 0.012 || rand!(x, (t * 10.0).floor()) < 0.015;
                col = if glint {
                    WHITE
                } else if oil > 0.55 {
                    if hue > 0.0 {
                        sh[3]
                    } else {
                        sh[2]
                    }
                } else if oil > 0.15 {
                    if hue > 0.0 {
                        sh[1]
                    } else {
                        c[5]
                    }
                } else {
                    c[5]
                };
                if glint {
                    p.light(x, y, c[7], 0.5);
                }
            } else if y == top + 1.0 {
                col = if oil > 0.4 { sh[0] } else { c[3] };
            } else if y >= 1.0 {
                col = c[0];
            } else {
                // cracks of light under the crust
                let pulse = 0.5 + 0.5 * js::sin((TAU * t) / D + x * 0.03);
                let v = (tile_noise(x * 0.09, y * 0.75 + ph * 4.0, 0.0, 4.0, seed + 7.0) + 0.2 * js::sin((TAU * t * 2.0) / D + x * 0.15)).abs();
                let ww = 0.6 + 0.6 * pulse;
                col = if v < 0.035 * ww {
                    c[7]
                } else if v < 0.08 * ww {
                    c[6]
                } else if v < 0.14 * ww {
                    c[4]
                } else {
                    c[1]
                };
                if v < 0.08 * ww {
                    p.light(x, y, c[6], 0.25 + 0.3 * pulse);
                }
            }
            p.px(x, y, col);
            y += 1.0;
        }
        if d > 0.9 && d <= EDGE {
            p.px(x, top - 1.0, c[1]);
        }
        x += 1.0;
    }
    // the glow bleeding out onto the floor at both lips
    for s in [-1.0, 1.0] {
        for k in 1..=LIP as usize {
            let k = k as f64;
            p.dot(s * (w + k), 0.0, if k < 3.0 { c[6] } else { c[5] }, 1.0 - k / 7.0);
        }
    }
}

// fat bubbles
#[allow(clippy::too_many_arguments)]
fn bubbles(p: &mut Painter, c: &[u32], sh: &[u32], w: f64, t: f64, seed: f64, n: usize, size: f64, spatter: usize) {
    cycle(t, D, n, seed, |g: &Rng| g.range(BUBBLE_LIFE[0], BUBBLE_LIFE[1]), |age, l, r, _| {
        let swell = r.range(BUBBLE_SWELL[0], BUBBLE_SWELL[1]);
        let x = r.range(-BUBBLE_X, BUBBLE_X) * w;
        let rmax = r.range(BUBBLE_R[0], BUBBLE_R[1]) * size;
        let sy = surf(x, w, t) + 0.5;
        if age < swell {
            let k = age / swell;
            let st = smooth(0.65, 1.0, k);
            let gr = ease::out_cubic(js::min(1.0, k * 1.3));
            let rx = rmax * gr * (1.0 - 0.18 * st);
            let ry = rmax * gr * (1.0 + (STRETCH - 1.0) * st);
            let xx = js::round(x);
            let yy = js::round(sy);
            let inner = 0.35 + 0.65 * k;
            let mut j = -ry.ceil() - 1.0;
            while j <= 0.0 {
                let mut i = -rx.ceil() - 1.0;
                while i <= rx.ceil() + 1.0 {
                    let dd = js::hypot(i / js::max(0.6, rx), j / js::max(0.6, ry));
                    if dd <= 1.1 {
                        let col = if dd > 0.9 {
                            c[0]
                        } else if dd < 0.55 * inner && j > -ry * 0.75 {
                            if dd < 0.3 * inner {
                                c[6]
                            } else {
                                c[5]
                            }
                        } else if dd < 0.8 * inner {
                            c[4]
                        } else if j < -ry * 0.5 {
                            c[2]
                        } else {
                            c[3]
                        };
                        p.px(xx + i, yy + j, col);
                    }
                    i += 1.0;
                }
                j += 1.0;
            }
            // the gloss: a curved band of sheen on its upper left, a bright highlight
            if rx > 1.8 {
                let mut a = 3.5;
                while a < 4.7 {
                    p.px(xx + js::cos(a) * rx * 0.68, yy + js::sin(a) * ry * 0.68, if a < 3.9 { sh[3] } else if a < 4.3 { c[7] } else { sh[1] });
                    a += 0.16;
                }
            }
            if rx > 1.2 {
                p.px(xx - js::round(rx * 0.35), yy - js::round(ry * 0.62), WHITE);
                p.px(xx - js::round(rx * 0.35) + 1.0, yy - js::round(ry * 0.62), c[7]);
            }
            p.glow(x, sy - ry * 0.5, BUBBLE_GLOW[0] + rx * BUBBLE_GLOW[1], c[6], (BUBBLE_GLOW[2] + BUBBLE_GLOW[3] * st) * gr);
            return;
        }
        let e = age - swell;
        // the pop: a ring rippling out flat across the tar, a flash of the light inside, spatter
        if e < 0.3 {
            let k = e / 0.3;
            let rr = POP_R[0] + POP_R[1] * ease::out_cubic(k);
            let mut a = 0.0;
            while a < TAU {
                let rx2 = x + js::cos(a) * rr;
                let ry2 = sy + js::sin(a) * rr * POP_FLAT;
                if rx2.abs() < w * 0.95 {
                    p.dot(rx2, ry2, if k < 0.4 { WHITE } else if k < 0.7 { c[7] } else { c[6] }, (1.0 - k) * 1.4);
                }
                a += 0.5 / rr;
            }
            p.glow_ring(x, sy, rr, RING[0], c[6], RING[1] * (1.0 - k));
            if e < 0.1 {
                p.glow(x, sy + FLASH[0], FLASH[1], c[6], FLASH[2] * (1.0 - e / 0.1));
            }
        }
        for j in 0..spatter {
            let vx = (rand!(j, seed, js::round(x * 10.0)) - 0.5) * SPATTER_VX;
            let vy = -SPATTER_VY[0] - rand!(j, seed + 3.0, js::round(x * 10.0)) * SPATTER_VY[1];
            let [dx, dy] = fly(x, sy + FLASH[0], vx, vy, e, SPATTER_G, 0.0);
            if dy < sy && e < SPATTER_LIFE {
                p.px(dx, dy, c[1]);
                p.px(dx, dy - 1.0, if j & 1 != 0 { sh[3] } else { c[6] });
            }
        }
        ribbon(p, c, x, sy - 2.0, e, l - swell, r, 0.9);
    });
}

// vapour: a thin ribbon that curls up off the tar, then frays into wisps that wander apart and fade
#[allow(clippy::too_many_arguments)]
fn ribbon(p: &mut Painter, c: &[u32], x0: f64, y0: f64, age: f64, life: f64, r: &Rng, k: f64) {
    let u = age / life;
    let len = r.range(16.0, 26.0);
    let rise = r.range(RISE[0], RISE[1]);
    let amp = r.range(AMP[0], AMP[1]);
    let w = r.range(0.18, 0.3);
    let ph = r.range(0.0, TAU);
    let head = rise * age;
    let tail = js::max(0.0, head - len);
    let fray = smooth(0.35, 0.85, u);
    let fade = smooth(0.0, 0.12, u) * (1.0 - smooth(0.5, 1.0, u)) * k;
    if fade < 0.02 {
        return;
    }
    let was = p.layer();
    p.on(Layer::Front);
    let grey = hex("#b4b8ae");
    let n = if fray > 0.05 { 3 } else { 1 };
    let mut h = tail;
    while h <= head {
        let s = (h - tail) / js::max(1.0, head - tail);
        let cx = x0 + amp * js::sin(h * w + ph + age * 1.6) * (0.3 + s);
        let y = y0 - h;
        let a = fade * js::sin(PI * s) * 0.45;
        // lit from below by the pool: green and bright low down, greying as it climbs and frays
        let lit = js::max(0.0, 1.0 - h / 22.0) * (1.0 - 0.6 * fray);
        let vap = mix(grey, c[6], 0.75 * lit);
        for q in 0..n {
            let qf = q as f64;
            let off = if n == 1 { 0.0 } else { fray * s * (qf - 1.0) * FRAY[0] + fray * FRAY[1] * js::sin(h * (0.35 + qf * 0.17) + ph * (qf + 1.0) + age * 2.0) };
            p.blend(cx + off, y, vap, a * (if n == 1 { 1.0 } else { 0.65 - 0.25 * fray }) * (0.8 + 0.4 * lit));
        }
        h += 0.5;
    }
    p.on(was);
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let sh = fit(&o.ramp("sheen"), 4);
    let w = o.num("width");
    let gl = o.num("glow");
    let pulse = 0.85 + 0.15 * js::sin((TAU * t * 2.0) / D);
    // the light comes from inside the pool and its rim
    p.glow(0.0, GLOW_LOW[0], w * GLOW_LOW[1], c[5], GLOW_LOW[2] * pulse * gl);
    p.glow(0.0, GLOW_HIGH[0], w * GLOW_HIGH[1], c[6], GLOW_HIGH[2] * pulse * gl);
    for s in [-1.0, 1.0] {
        p.glow(s * w, -1.0, RIM_GLOW[0], c[6], RIM_GLOW[1] * pulse * gl);
    }
    pool(p, &c, &sh, w, t, o.num("seed"));
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let sh = fit(&o.ramp("sheen"), 4);
    let w = o.num("width");
    let seed = o.num("seed");
    bubbles(p, &c, &sh, w, t, seed * 7.0 + 1.0, o.num("bubbles") as usize, o.num("bubble_size"), o.num("spatter") as usize);
    // a steady breath of vapour ribbons off the whole pool
    cycle(t, D, o.num("vapour") as usize, seed * 13.0 + 4.0, |g: &Rng| g.range(VAPOUR_LIFE[0], VAPOUR_LIFE[1]), |age, l, r, _| {
        let x = r.range(-VAPOUR_X, VAPOUR_X) * w;
        ribbon(p, &c, x, surf(x, w, t) - 1.0, age, l, r, 0.75);
    });
}

