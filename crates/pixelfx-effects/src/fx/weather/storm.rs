// The bolt (a branching path, a stepped leader, strokes that flicker frame by frame, light along the channel) and
// the rain (streaks with lit heads, splashes that throw droplets) are adapted from Sprite Fusion's open-source
// lightning (https://www.spritefusion.com/pixel-art-vfx/lightning), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bayer, box_, clip, field, pass, sample, splash, trips, tree, Branch, Bx, Clip, SplashCol};
use pixelfx::core::fx::Step;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Storm",
        desc: "Driving rain at two depths under a churning cloud deck; a forked bolt strikes in a double flash that lights the sky and the rain, then sheet lightning glows in the clouds.",
        tags: &["weather", "storm", "rain", "lightning", "thunder", "ambient", "loop"],
        size: [320.0, 180.0],
        origin: [160.0, 170.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "sky",
        options: r##"{
            "palette": ["#09080f", "#121120", "#1b1a30", "#262541", "#363a5c", "#4f5d8c", "#7790c6", "#c2d6ff"],
            "bolt": ["#2a1a6e", "#4835c2", "#6a6cff", "#78b8ff", "#c6ebff", "#ffffff"],
            "far": 300,
            "near": 84,
            "slant": 0.42,
            "rolls": 1,
            "flash": 1,
            "sparks": 48,
            "mist": 1,
            "seed": 5
        }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        steps: &[("slant", Step::Num(0.02)), ("rolls", Step::Num(0.05)), ("flash", Step::Num(0.05)), ("mist", Step::Num(0.05))],
        controls: &[
            Control { key: "far", label: "Far rain", group: "Rain", help: "Thin dim drops behind the bolt.", kind: ControlKind::Count { min: 0, max: 800 } },
            Control { key: "near", label: "Near rain", group: "Rain", help: "Long bright drops that splash close up.", kind: ControlKind::Count { min: 0, max: 220 } },
            Control { key: "slant", label: "Wind slant", group: "Rain", help: "How far the wind drives the rain sideways.", kind: ControlKind::Num { min: 0.0, max: 0.9, step: 0.02 } },
            Control { key: "rolls", label: "Cloud rolls", group: "Clouds", help: "How many billowing rolls make up the cloud deck.", kind: ControlKind::Num { min: 0.3, max: 1.6, step: 0.05 } },
            Control { key: "flash", label: "Flash strength", group: "Lightning", help: "How brightly each stroke lights the sky and rain.", kind: ControlKind::Num { min: 0.2, max: 1.5, step: 0.05 } },
            Control { key: "sparks", label: "Impact sparks", group: "Lightning", help: "Sparks thrown up where the bolt strikes.", kind: ControlKind::Count { min: 0, max: 120 } },
            Control { key: "mist", label: "Ground mist", group: "Ground", help: "Low mist kicked up by the rain.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control { key: "palette", label: "Storm colours", group: "Colour", help: "Ramp of the clouds and rain.", kind: ControlKind::Palette },
            Control { key: "bolt", label: "Bolt colours", group: "Colour", help: "Ramp of the lightning.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const D: f64 = 10.0;
const SLANT: f64 = 0.42;
// the strike: a stepped leader feels its way down, the first stroke, a restrike down the same channel
const T_LEAD: f64 = 2.62;
const T1: f64 = 3.0;
const T2: f64 = 3.3;
const T_SHEET: f64 = 6.4;
const T_FAR: f64 = 8.6;
const BX0: f64 = 62.0;
const BY0: f64 = -136.0;
const BX1: f64 = 52.0;
const BY1: f64 = 3.0;
const F1: [f64; 6] = [1.0, 0.62, 0.95, 0.4, 0.7, 0.22];
const F2: [f64; 5] = [0.92, 0.5, 0.8, 0.3, 0.12];
fn env(t: f64, t0: f64, e: &[f64]) -> f64 {
    let i = ((t - t0) * 30.0 + 1e-3).floor();
    if i >= 0.0 && i < e.len() as f64 {
        e[i as usize]
    } else {
        0.0
    }
}
fn flash_at(t: f64) -> f64 {
    js::max(env(t, T1, &F1), env(t, T2, &F2))
}

// sheet lightning: light that swells inside the clouds with no bolt to see, twice; and a far flicker
fn sheet_at(t: f64) -> f64 {
    let a = t - T_SHEET;
    if a < 0.0 || a > 0.9 {
        return 0.0;
    }
    let p1 = js::exp(-js::pow((a - 0.08) / 0.05, 2.0));
    let p2 = js::exp(-js::pow((a - 0.3) / 0.09, 2.0));
    let tail = if a > 0.3 { js::exp(-(a - 0.3) * 6.0) * 0.5 } else { 0.0 };
    js::min(1.0, 0.7 * p1 + p2 + tail) * (if (a * 30.0).floor() % 3.0 == 1.0 { 0.75 } else { 1.0 })
}
fn blink(a: f64, k: f64) -> f64 {
    if a < 0.0 || a > 0.3 {
        0.0
    } else {
        k * (js::exp(-js::pow((a - 0.06) / 0.04, 2.0)) + 0.65 * js::exp(-js::pow((a - 0.18) / 0.05, 2.0)))
    }
}
fn far_at(t: f64) -> f64 {
    blink(t - T_FAR, 0.45)
}
fn far2_at(t: f64) -> f64 {
    blink(t - 0.9, 0.3)
}

// times are snapped so a runtime's accumulated float time (2.9999999) lands on the frame it means
fn snap(t: f64) -> f64 {
    js::round(t * 3e4) / 3e4
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let t = snap(t);
    let b = box_(&EFFECT.meta);
    let s = o.num("seed");
    let c = fit(&o.ramp("palette"), 8);
    let v = fit(&o.ramp("bolt"), 6);
    let f = flash_at(t) * o.num("flash");
    let sh = sheet_at(t);
    let far = far_at(t);
    let lead = if t > T_LEAD && t < T1 { 0.25 + 0.2 * js::sin(t * 70.0) } else { 0.0 };
    let pre = if t > T_LEAD - 0.5 && t < T_LEAD { 0.12 * js::max(0.0, js::sin((t - T_LEAD) * 41.0)) } else { 0.0 };
    // what lights the clouds from inside: the bolt's root, the sheet lightning, the far flicker
    let mut srcs: Vec<[f64; 4]> = Vec::new();
    if f + lead + pre > 0.0 {
        srcs.push([BX0, BY0 - 6.0, 150.0, f + lead * 0.5 + pre]);
    }
    if sh > 0.0 {
        srcs.push([-96.0, -146.0, 120.0, sh]);
    }
    if far > 0.0 {
        srcs.push([128.0, -156.0, 80.0, far]);
    }
    if far2_at(t) > 0.0 {
        srcs.push([-40.0, -160.0, 70.0, far2_at(t)]);
    }
    let lit_at = |x: f64, y: f64| {
        let mut l = 0.0;
        for &[sx, sy, r, k] in &srcs {
            let d = js::hypot(x - sx, (y - sy) * 1.5) / r;
            if d < 1.0 {
                l += k * (1.0 - d) * (1.0 - d);
            }
        }
        js::min(1.0, l)
    };
    sky(p, t, f, &v);
    if sh > 0.05 {
        pass(p, &EFFECT.meta, -170.0, 0.0, |x, y, out| {
            let d = js::hypot(x + 96.0, (y + 150.0) * 1.3) / 170.0;
            if d < 1.0 {
                out.l = v[2];
                out.k = sh * 0.3 * (1.0 - d) * (1.0 - d);
            }
        });
    }
    p.on(Layer::Front);
    veil(p, t, s, &c, &v, f, o.num("slant"));
    let mut q = clip(p, &EFFECT.meta);
    // far rain behind the bolt; the bolt's root disappears up into the cloud
    q.p.on(Layer::Base);
    rain(&mut q, t, s, &c, &v, f, false, o);
    if t > T_LEAD && t < T2 + 0.7 {
        bolt(&mut q, t, s, &v);
    }
    deck(&mut q, b, t, s, &c, &v, &lit_at, !srcs.is_empty(), o.num("rolls"));
    crawler(&mut q, t, s, &v);
    floor(&mut q, t, s, &c, &v, f, o.num("mist"));
    q.p.on(Layer::Base);
    strike(&mut q, t, s, &c, &v, o);
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let t = snap(t);
    let mut q = clip(p, &EFFECT.meta);
    let s = o.num("seed");
    let c = fit(&o.ramp("palette"), 8);
    let v = fit(&o.ramp("bolt"), 6);
    let f = flash_at(t) * o.num("flash");
    rain(&mut q, t, s, &c, &v, f, true, o);
}

// the whole sky lights up with each stroke, most near the bolt
fn sky(p: &mut Painter, _t: f64, f: f64, v: &[u32]) {
    let k = f * 0.36;
    if k <= 0.01 {
        return;
    }
    let c = mix(v[2], v[3], 0.6);
    pass(p, &EFFECT.meta, -170.0, 9.0, |x, _y, out| {
        let d = (x - (BX0 + BX1) / 2.0).abs() / 230.0;
        out.l = c;
        out.k = k * (0.2 + 0.8 * js::pow(js::max(0.0, 1.0 - d), 2.2));
    });
}

// the cloud deck, seen from below in perspective: rows of rolls, the nearest and biggest at the top, each row
// further off hanging a little lower, smaller and hazier.
struct Row {
    base: f64,
    wob: f64,
    n: usize,
    rx: [f64; 2],
    ry: f64,
    drift: f64,
    life: [f64; 2],
    tone: [i32; 4],
    tex: bool,
    haze: bool,
}
const ROWS: [Row; 3] = [
    Row { base: -161.0, wob: 3.0, n: 18, rx: [16.0, 30.0], ry: 0.8, drift: 15.0, life: [4.0, 7.0], tone: [1, 2, 3, 4], tex: true, haze: false },
    Row { base: -150.0, wob: 3.0, n: 22, rx: [10.0, 20.0], ry: 0.85, drift: 10.0, life: [3.5, 6.5], tone: [1, 2, 3, 5], tex: true, haze: false },
    Row { base: -140.0, wob: 3.0, n: 26, rx: [7.0, 14.0], ry: 0.9, drift: 6.0, life: [3.0, 6.0], tone: [2, 2, 3, 5], tex: false, haze: true },
];
// the storm cell hangs lowest over the strike
fn sag(x: f64) -> f64 {
    9.0 * js::exp(-js::pow((x - 40.0) / 95.0, 2.0)) - 3.0
}
struct Roll {
    x: f64,
    h: f64,
    rx: f64,
}
// each roll pushes down out of its row, drifts on the wind and draws back up, on its own clock (born once a loop)
fn rolls(s: f64, t: f64, rm: f64) -> Vec<Vec<Roll>> {
    ROWS.iter()
        .enumerate()
        .map(|(j, rw)| {
            let mut out = Vec::new();
            for i in 0..(rw.n as f64 * rm).round() as usize {
                let l = rw.life[0] + rand!(s, j, i, 1) * (rw.life[1] - rw.life[0]);
                let age = wrap(t - rand!(s, j, i, 2) * D, D);
                if age >= l {
                    continue;
                }
                let u = age / l;
                let g = js::pow(js::sin(PI * u), 0.6);
                let rx = rw.rx[0] + rand!(s, j, i, 3) * (rw.rx[1] - rw.rx[0]);
                let ry = rx * rw.ry;
                let x = -200.0 + rand!(s, j, i, 4) * 400.0 + rw.drift * (age - l / 2.0);
                out.push(Roll { x, h: ry * g * (0.6 + 0.4 * rand!(s, j, i, 5)), rx: rx * (0.8 + 0.2 * g) });
            }
            out
        })
        .collect()
}
// sheets of rain sweeping across on the gusts: a translucent haze, streaked along the rain, that hides the stars
// and catches the flash where it's thickest
fn veil(p: &mut Painter, t: f64, s: f64, c: &[u32], v: &[u32], f: f64, slant: f64) {
    let ff = field(s + 11.0, 256, 128, &[4, 8, 16]);
    let shift = (256.0 * 2.0 * t) / D;
    let glow = mix(c[3], v[3], 0.5);
    pass(p, &EFFECT.meta, -170.0, -0.5, |x, y, out| {
        let n = sample(&ff, (x - y * slant) * 1.9 - shift, y * 0.16 + 7.0);
        let dens = clamp(0.45 + (n - 0.5) * 2.6, 0.0, 1.0);
        out.c = if f > 0.05 { mix(c[1], glow, js::min(1.0, f * dens * 0.7 * js::max(0.25, 1.0 - (x - BX1).abs() / 220.0))) } else { c[1] };
        out.a = 0.4 + 0.38 * dens;
        out.b = true;
    });
}

#[allow(clippy::too_many_arguments)]
fn deck(q: &mut Clip, b: Bx, t: f64, s: f64, c: &[u32], v: &[u32], lit_at: &dyn Fn(f64, f64) -> f64, lit: bool, rm: f64) {
    let rr = rolls(s, t, rm);
    let ff = field(s * 3.0 + 1.0, 256, 128, &[4, 8, 16, 32]);
    let drift = (256.0 * t) / D;
    let n = ROWS.len();
    let mo = js::pow(js::cos((PI * t) / D), 2.0);
    let ramp = [c[0], c[1], c[2], c[3], c[4], c[5], c[6], v[4], WHITE];
    // Float32Array in JS
    let mut top = [0.0f32; 3];
    let mut bot = [0.0f32; 3];
    let mut bulge = [0.0f32; 3];
    let mut x = b.x0;
    while x < b.x1 {
        let cx = x + 0.5;
        let mut low = -170.0;
        // each row hangs as a curtain: a wavy base with rolls bulging out of it
        for j in 0..n {
            let rw = &ROWS[j];
            let jf = j as f64;
            let und = (sample(&ff, cx * 0.55 + jf * 91.0, 3.0) * mo + sample(&ff, cx * 0.55 + jf * 91.0, 60.0) * (1.0 - mo) - 0.5) * 2.0;
            let cc = rw.base + sag(cx) * (0.4 + jf * 0.3) + 7.0 * und + rw.wob * 2.0 * (sample(&ff, cx * 1.8 + jf * 61.0 - drift * (0.5 - jf * 0.1), 20.0 + jf * 17.0) - 0.5);
            let mut bump = 0.0;
            for bb in &rr[j] {
                let dx = (cx - bb.x) / bb.rx;
                if dx * dx < 1.0 {
                    bump = js::max(bump, bb.h * (1.0 - dx * dx).sqrt());
                }
            }
            let y1 = cc + bump;
            top[j] = -999.0;
            bot[j] = y1 as f32;
            bulge[j] = bump as f32;
            low = js::max(low, y1);
        }
        let mut prev: i64 = -1;
        let mut prev_bot = -999.0;
        let mut y = b.y0;
        while y < low {
            let cy = y + 0.5;
            let mut j = 0;
            while j < n && !(cy >= top[j] as f64 && cy < bot[j] as f64) {
                j += 1;
            }
            if j >= n {
                prev = -1;
                y += 1.0;
                continue;
            }
            if j as i64 != prev {
                if prev >= 0 && prev < j as i64 {
                    prev_bot = cy;
                }
                prev = j as i64;
            }
            let rw = &ROWS[j];
            let d = bot[j] as f64 - cy;
            let tone = rw.tone;
            let th = bayer(x, y);
            let bg = bulge[j] as f64;
            // light catches the lower edge of each row, most on the big bulges, and fades up into a dark core
            let mut i: i32 = if d < 1.0 {
                if bg > 3.0 {
                    tone[3]
                } else {
                    tone[3] - 1
                }
            } else if cy - prev_bot < 1.5 && j > 0 {
                0.max(tone[0] - 1) // shadow under the row in front
            } else if d < 2.0 + bg * 0.25 + th * 2.0 {
                tone[2]
            } else if d < 6.0 + bg * 0.4 + th * 3.0 {
                tone[1]
            } else {
                let nn = sample(&ff, cx * 0.9 + j as f64 * 77.0 - drift * (0.6 - j as f64 * 0.12), cy * 1.7 + j as f64 * 31.0);
                tone[0] + (if rw.tex && nn > 0.6 { 1 } else { 0 })
            };
            let mut lk = 0.0;
            if lit {
                let lv = lit_at(cx, cy);
                if lv > 0.02 {
                    i = js::min(8.0, i as f64 + js::round(lv * (if d < 1.0 { 4.4 } else if d < 4.0 { 3.8 } else { 3.1 }))) as i32;
                    lk = lv;
                }
            }
            if rw.haze && lk == 0.0 && d >= 1.0 {
                q.blend(x, y, ramp[i as usize], 0.75);
            } else {
                q.px(x, y, ramp[0.max(i) as usize]);
            }
            if lk > 0.03 {
                q.light(x, y, v[3], lk * (if d < 3.0 { 0.4 } else { 0.22 }));
            }
            y += 1.0;
        }
        x += 1.0;
    }
}

// the rain: far drops thin and dim, near drops long with bright heads; the flash lights every drop
#[allow(clippy::too_many_arguments)]
fn rain(q: &mut Clip, t: f64, s: f64, c: &[u32], v: &[u32], f: f64, near: bool, o: &Opts) {
    let slant = o.num("slant");
    // the rain leans on the wind about its middle, so the sheet keeps covering the sky
    let lean = (slant - SLANT) * 85.0;
    let lit_at = |x: f64| -> usize {
        let l = f * (0.3 + 0.7 * js::max(0.0, 1.0 - (x - BX1).abs() / 170.0));
        if l > 0.45 {
            2
        } else if l > 0.15 {
            1
        } else {
            0
        }
    };
    if !near {
        let body_c = [c[4], c[4], c[5]];
        let head_c = [c[5], c[6], c[6]];
        trips(t, D, o.num("far") as usize, s * 7.0 + 1.0, 22.0, 28.0, |u, k, m, i| {
            let j = wrap(k, m);
            let stop = -14.0 - rand!(s, i, j, 1) * 90.0;
            let y = -176.0 + (stop + 176.0) * u;
            let x = -170.0 + rand!(s, i, j, 2) * 360.0 - (stop - y) * slant + lean;
            let l = 3.0 + rand!(s, i, j, 3) * 2.0;
            let ux = slant / js::hypot(slant, 1.0);
            let uy = 1.0 / js::hypot(slant, 1.0);
            let lit = lit_at(x);
            let body = body_c[lit];
            let head = head_c[lit];
            q.line(x - ux * l, y - uy * l, x - ux * l * 0.4, y - uy * l * 0.4, body, 1.0);
            q.line(x - ux * l * 0.4, y - uy * l * 0.4, x, y, head, 1.0);
        });
        return;
    }
    let body_c = [c[6], c[6], v[4]];
    let head_c = [c[7], WHITE, WHITE];
    let tail_c = [c[4], c[5], v[3]];
    trips(t, D, o.num("near") as usize, s * 7.0 + 2.0, 30.0, 38.0, |u, k, m, i| {
        let j = wrap(k, m);
        let z = 1.0 + rand!(s, i, j, 1) * 4.0;
        let y = -180.0 + (z + 180.0) * u;
        let x = -175.0 + rand!(s, i, j, 2) * 370.0 - (z - y) * slant + lean;
        let l = 9.0 + rand!(s, i, j, 3) * 5.0;
        let ux = slant / js::hypot(slant, 1.0);
        let uy = 1.0 / js::hypot(slant, 1.0);
        let lit = lit_at(x);
        let body = body_c[lit];
        let head = head_c[lit];
        let tail = tail_c[lit];
        q.line(x - ux * l, y - uy * l, x - ux * l * 0.55, y - uy * l * 0.55, tail, 1.0);
        q.line(x - ux * l * 0.55, y - uy * l * 0.55, x - ux, y - uy, body, 1.0);
        q.px(x, y, head);
        // the drop before this one landed: splash
        let dur = D / m;
        let age = u * dur;
        if age < 0.4 {
            let jp = wrap(k - 1.0, m);
            let zp = 1.0 + rand!(s, i, jp, 1) * 4.0;
            let xp = -175.0 + rand!(s, i, jp, 2) * 370.0;
            let lit = lit_at(xp);
            let col = SplashCol { hot: if lit != 0 { WHITE } else { c[7] }, cool: [c[5], c[6], v[4]][lit], white: 0 };
            splash(q, xp, zp, age, 0.25 + (zp - 1.0) / 5.3, col, rand!(s, i, jp, 4));
        }
    });
}

// the channel: a jagged trunk, three long forks peeling off it (alternating sides), each with twigs of its own
fn channel(s: f64) -> Vec<Branch> {
    let r = Rng::new(s * 31.0 + 1.0);
    let mut pp = tree(&r, BX0, BY0, BX1, BY1, 0.26, 0.18, 1.0, 0.0);
    let pts = pp[0].pts.clone();
    let side = r.sign();
    for (i, u) in [0.2, 0.38, 0.55].into_iter().enumerate() {
        let k = (u * (pts.len() as f64 - 1.0)).floor();
        let [ax, ay] = pts[k as usize];
        let [bx, by] = pts[js::min(pts.len() as f64 - 1.0, k + 3.0) as usize];
        let a = js::atan2(by - ay, bx - ax) + (if i % 2 != 0 { -side } else { side }) * r.range(0.6, 1.0);
        let l = r.range(36.0, 56.0) * (1.0 - u * 0.45);
        pp.extend(tree(&r, ax, ay, ax + js::cos(a) * l, ay + js::sin(a) * l, 0.3, 0.5, 0.6, 1.0));
    }
    pp
}

fn bolt(q: &mut Clip, t: f64, s: f64, v: &[u32]) {
    let p1 = channel(s);
    if t < T1 {
        let reach = BY0 + (BY1 - BY0) * js::pow((((t - T_LEAD) / (T1 - T_LEAD)) * 9.0).floor() / 9.0, 1.25);
        for p in &p1 {
            for i in 0..p.pts.len() - 1 {
                let [ax, ay] = p.pts[i];
                let [bx, by] = p.pts[i + 1];
                if by > reach {
                    break;
                }
                q.line(ax, ay, bx, by, if p.w >= 1.0 { v[2] } else { v[1] }, 1.0);
                if i % 4 == 0 {
                    q.glow(ax, ay, 6.0, v[3], 0.22 * p.w);
                }
            }
        }
        return;
    }
    // the restrike runs down the same channel, with fewer, shorter forks
    let mut p2 = vec![p1[0].clone()];
    p2.extend(tree(&Rng::new(s * 31.0 + 2.0), BX0, BY0, BX1, BY1, 0.3, 0.3, 1.0, 0.0).into_iter().skip(1).take(2));
    let second = t >= T2;
    let a = t - (if second { T2 } else { T1 });
    let k = if second { env(t, T2, &F2) } else { env(t, T1, &F1) };
    let paths = if second { &p2 } else { &p1 };
    if k > 0.0 {
        stroke(q, paths, k, v);
    } else if a < 0.5 {
        let g = 1.0 - a / 0.5;
        for p in paths {
            if p.w >= 1.0 {
                for &[x, y] in &p.pts {
                    q.dot(x, y, v[1], g * 0.9);
                }
            }
        }
    }
}

// spider lightning crawling along the cloud base while the sheet lightning glows: drawn a frame at a time, the
// crawl reaching a little further each frame, then gone
fn crawler(q: &mut Clip, t: f64, s: f64, v: &[u32]) {
    let a = t - T_SHEET - 0.22;
    if a < 0.0 || a > 0.17 {
        return;
    }
    let pp = tree(&Rng::new(s * 7.0 + 3.0), -150.0, -138.0, -26.0, -134.0, 0.2, 0.7, 1.0, 0.0);
    let reach = -150.0 + 130.0 * js::min(1.0, ((a * 30.0).floor() + 1.0) / 3.0);
    let k = if a < 0.1 { 1.0 } else { 0.5 };
    for p in &pp {
        for i in 0..p.pts.len() - 1 {
            let [ax, ay] = p.pts[i];
            let [bx, by] = p.pts[i + 1];
            if ax > reach {
                break;
            }
            q.line(ax, ay, bx, by, if p.w >= 1.0 && k > 0.6 { v[4] } else { v[3] }, 1.0);
            if p.w >= 1.0 {
                q.dot(ax, ay + 1.0, v[2], k);
            }
            if i % 3 == 0 {
                q.glow(ax, ay, 10.0, v[3], 0.35 * k * p.w);
            }
        }
    }
}

// a stroke: a violet sheath, a pale blue body, a white-hot core (two pixels wide at the peak), light all along
fn stroke(q: &mut Clip, paths: &[Branch], k: f64, v: &[u32]) {
    for pass in 0..3 {
        for p in paths {
            let trunk = p.w >= 1.0;
            if !trunk && (k < 0.4 || (pass == 0 && p.w < 0.5)) {
                continue;
            }
            for i in 0..p.pts.len() - 1 {
                let [ax, ay] = p.pts[i];
                let [bx, by] = p.pts[i + 1];
                let l = js::max(1.0, js::hypot(bx - ax, by - ay));
                let mut d = 0.0;
                while d <= l {
                    let x = ax + ((bx - ax) * d) / l;
                    let y = ay + ((by - ay) * d) / l;
                    if pass == 0 {
                        q.circle(x, y, if trunk { if k > 0.6 { 2.3 } else { 1.7 } } else { 1.2 }, if k > 0.6 { v[2] } else { v[1] }, 1.0);
                    } else if pass == 1 {
                        q.circle(x, y, if trunk { if k > 0.6 { 1.4 } else { 0.9 } } else { 0.6 }, if trunk { v[4] } else { v[3] }, 1.0);
                    } else if trunk {
                        q.px(x, y, if k > 0.3 { WHITE } else { v[4] });
                        if k > 0.85 {
                            q.px(x + 1.0, y, WHITE);
                        }
                    } else if p.w > 0.4 && k > 0.6 {
                        q.px(x, y, v[4]);
                    }
                    d += 0.5;
                }
                if pass == 0 && i % 3 == 0 {
                    q.glow(ax, ay, if trunk { 18.0 } else { 8.0 }, v[3], (if trunk { 0.5 } else { 0.3 }) * k * p.w);
                }
            }
        }
    }
}

// `ps.draw(q)` through the clipped painter: only the kinds spawned here (SPARK, VAPOUR)
fn draw_ps(q: &mut Clip, ps: &Particles) {
    for pt in &ps.list {
        if pt.delay > 0.0 {
            continue;
        }
        let k = pt.life / pt.max;
        let (x, y) = (pt.x, pt.y);
        let h = js::hypot(pt.vx, pt.vy);
        let sp = if h == 0.0 || h.is_nan() { 1.0 } else { h };
        let ux = pt.vx / sp;
        let uy = pt.vy / sp;
        match pt.k {
            P::SPARK => {
                let ss = &ps.sparks;
                let head = if k > 0.6 { ss[0] } else if k > 0.3 { ss[1] } else { ss[2] };
                let len = js::min(9.0, 1.0 + sp * 0.022);
                q.line(x - ux * len, y - uy * len, x - ux * len * 0.4, y - uy * len * 0.4, if k > 0.5 { head } else { ss[ss.len() - 1] }, 1.0);
                q.line(x - ux * len * 0.45, y - uy * len * 0.45, x, y, head, 1.0);
                q.glow(x, y, 3.0, head, 0.45 * k);
            }
            P::VAPOUR => {
                let r = pt.size * (0.6 + (1.0 - k) * 0.9);
                q.disc(x, y, r, pt.col, js::pow(k, 1.3) * 0.45);
                if let Some(hz) = ps.haze {
                    if hz != 0 {
                        q.glow(x, y, r * 1.8, hz, 0.16 * k);
                    }
                }
            }
            _ => unreachable!("storm spawns only sparks and vapour"),
        }
    }
}

// where the bolt lands: a blinding hit, sparks that skip off the wet floor, steam, a glow that cools
fn strike(q: &mut Clip, t: f64, s: f64, c: &[u32], v: &[u32], o: &Opts) {
    let a = t - T1;
    if a < 0.0 || a > 1.8 {
        return; // the last spray is gone by 1.6 s
    }
    let k = flash_at(t) * o.num("flash");
    if k > 0.0 {
        // arcs skitter out along the wet floor, new ones every frame
        let fr = (t * 30.0 + 1e-3).floor();
        let rc = Rng::new(s * 977.0 + fr);
        for i in 0..4 {
            let side = if i % 2 != 0 { 1.0 } else { -1.0 };
            let l = rc.range(10.0, 30.0) * (0.6 + 0.4 * k);
            let ey = BY1 + rc.range(-2.0, 3.0);
            for p in tree(&rc, BX1 + side, BY1 - 1.0, BX1 + side * l, ey, 0.35, 0.5, 0.6, 1.0) {
                q.polyline(&p.pts, if k > 0.6 && p.w > 0.5 { v[4] } else { v[3] }, 1.0);
                let mid = p.pts[p.pts.len() >> 1];
                q.glow(mid[0], mid[1], 8.0, v[3], 0.3 * k);
            }
        }
        q.circle(BX1, BY1 - 1.0, 2.0 + 3.0 * k, v[4], 1.0);
        q.circle(BX1, BY1 - 1.0, 1.0 + 2.0 * k, WHITE, 1.0);
        q.glow(BX1, BY1 - 12.0, 95.0, v[2], 0.55 * k);
        q.glow(BX1, BY1 - 4.0, 40.0, v[3], 0.5 * k);
        q.glow(BX1, BY1 - 2.0, 14.0, WHITE, 0.6 * k);
    }
    let mut ps = Particles::new(ParticlesOpts {
        rng: Some(Rng::new(s * 13.0 + 5.0)),
        ground: Some(Box::new(|_| 4.0)),
        sparks: Some(vec![WHITE, v[4], v[3], v[2]]),
        haze: Some(v[2]),
        ..Default::default()
    });
    let r = ps.r.clone();
    let steam = mix(c[4], v[3], 0.3);
    let burst = |ps: &mut Particles, n: usize, pow: f64| {
        for _ in 0..n {
            let an = -PI / 2.0 + r.range(-1.35, 1.35);
            let sp = r.range(110.0, 420.0) * pow;
            let life = r.range(0.18, 0.6);
            ps.spawn(P::SPARK, BX1, BY1 - 1.0, js::cos(an) * sp, js::sin(an) * sp, life, WHITE, 1.0, 0.0, 0);
        }
        // a skirt of spray and steam blown out along the floor
        let mut i = 0.0;
        while i < 6.0 * pow {
            let sd = r.sign();
            let x = BX1 + sd * r.range(2.0, 8.0);
            let y = BY1 - r.range(1.0, 3.0);
            let vx = sd * r.range(30.0, 90.0);
            let vy = -r.range(4.0, 16.0);
            let life = r.range(0.6, 1.2);
            let size = r.range(2.5, 4.5);
            let delay = r.range(0.0, 0.08);
            ps.spawn(P::VAPOUR, x, y, vx, vy, life, steam, size, delay, 0);
            i += 1.0;
        }
    };
    let n = o.num("sparks") as usize;
    burst(&mut ps, n, 1.0);
    let mut tt = 0.0;
    let mut second = false;
    let dt = 1.0 / 120.0;
    while tt + dt <= a {
        if !second && tt >= T2 - T1 {
            second = true;
            burst(&mut ps, n / 3, 0.7);
        }
        ps.update(dt);
        tt += dt;
    }
    q.p.on(Layer::Front);
    draw_ps(q, &ps);
    if a < 1.6 {
        q.glow(BX1, BY1, 16.0, v[2], 0.4 * js::pow(1.0 - a / 1.6, 2.0));
    }
}

// the wet floor: a dark sheen, a broken lip of light, pools that reflect the sky and flash with it, mist kicked
// up by the rain drifting along the ground
fn floor(q: &mut Clip, t: f64, s: f64, c: &[u32], v: &[u32], f: f64, mist: f64) {
    let ff = field(s + 3.0, 256, 128, &[4, 8, 16, 32]);
    let mm = field(s + 4.0, 256, 128, &[4, 8, 16]);
    let wind = (256.0 * 3.0 * t) / D;
    q.p.on(Layer::Front);
    pass(q.p, &EFFECT.meta, -14.0, -0.5, |x, y, out| {
        let m = sample(&mm, x * 1.1 - wind, y * 4.0 + 9.0) - 0.4;
        if m <= 0.0 {
            return;
        }
        out.c = if f > 0.1 { mix(c[4], v[3], f) } else { c[4] };
        out.a = js::min(0.3, m * 0.9) * (1.0 + y / 14.0) * mist;
        out.b = true;
    });
    q.p.on(Layer::Back);
    pass(q.p, &EFFECT.meta, 0.0, 9.0, |x, y, out| {
        let pool = |yy: f64| sample(&ff, x * 1.3 + 31.0, yy * 9.0) > 0.6 - yy * 0.006;
        let wet = pool(y);
        let lip = wet && !pool(y - 1.0);
        out.b = true;
        out.c = c[1];
        out.a = 0.5;
        if y < 1.0 {
            out.c = if sample(&ff, x * 2.0, 50.0) > 0.5 { c[4] } else { c[3] };
            out.a = 1.0;
            out.b = false;
        } else if wet {
            let d = (x - BX1).abs() / 150.0;
            if f > 0.06 {
                out.c = if (d < 0.25 && f > 0.5) || lip { v[4] } else { v[3] };
                out.a = clamp(f * (1.35 - d) * (if lip { 1.4 } else { 1.0 }), 0.0, 1.0);
                out.b = false;
            } else {
                out.c = if lip { c[5] } else { c[3] };
                out.a = if lip { 1.0 } else { 0.7 };
            }
            out.l = v[3];
            out.k = f * 0.25 * js::max(0.0, 1.0 - d);
        }
    });
    // the bolt's reflection in the pools, broken by ripples
    if f > 0.2 {
        for y in 1..10 {
            let y = y as f64;
            if rand!(y, (t * 30.0).floor(), 3) < 0.8 {
                q.dot(BX1 + js::sin(y * 1.7 + t * 40.0) * 1.2, y, if y < 4.0 { WHITE } else { v[4] }, f * (1.1 - y / 12.0));
            }
        }
    }
}
