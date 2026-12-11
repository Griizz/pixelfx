// The beam's build (the ramp across it, a hot core, light along it) is adapted from Sprite Fusion's open-source
// energy beam (https://www.spritefusion.com/pixel-art-vfx/energy), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{Ghosts, GhostsOpts};
use pixelfx::core::bounds::{glow_radius, rect, smoke, spark, Fly};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;
use std::sync::Arc;

const D: f64 = 3.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Laser grid",
        desc: "Security lasers between two steel posts: red beams slide and scissor across, dust and haze light up only where they cut through, and the floor sweepers scorch and spark.",
        tags: &["scifi", "laser", "security", "trap", "hazard", "beam", "ground", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#1a0408", "#4a0a12", "#8a1020", "#d01c2a", "#ff4a4a", "#ff9a90", "#ffe4e0", "#ffffff"],
            "metal": ["#0e0d14", "#1e1c27", "#312e3e", "#4b4759", "#6f6a82", "#9d98b0"],
            "slides": 3,
            "swing": 1,
            "reach": 34,
            "trail": 14,
            "sparks": 36,
            "dust": 90,
            "glow": 1,
            "seed": 31
        }"##,
        steps: &[("swing", Step::Num(0.05)), ("glow", Step::Num(0.05))],
        controls: &[
            Control { key: "slides", label: "Sliding beams", group: "Beams", help: "Beams sliding up and down between the posts.", kind: ControlKind::Count { min: 0, max: 3 } },
            Control { key: "swing", label: "Beam swing", group: "Beams", help: "How far the sliding beams swing.", kind: ControlKind::Num { min: 0.3, max: 1.6, step: 0.05 } },
            Control { key: "glow", label: "Beam glow", group: "Beams", help: "Strength of the haze light along the beams.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control { key: "reach", label: "Sweeper reach", group: "Sweepers", help: "How far the floor sweepers run to and fro.", kind: ControlKind::Num { min: 10.0, max: 44.0, step: 1.0 } },
            Control { key: "trail", label: "Scorch trail", group: "Sweepers", help: "Length of the cooling scorch the sweepers leave.", kind: ControlKind::Count { min: 3, max: 28 } },
            Control { key: "sparks", label: "Floor sparks", group: "Sweepers", help: "Sparks and smoke kicked up where the sweepers burn.", kind: ControlKind::Count { min: 0, max: 100 } },
            Control { key: "dust", label: "Dust motes", group: "Haze", help: "Dust that only shows where a beam catches it.", kind: ControlKind::Count { min: 0, max: 200 } },
            Control { key: "palette", label: "Beam colours", group: "Colour", help: "Ramp of the laser light.", kind: ControlKind::Palette },
            Control { key: "metal", label: "Post steel", group: "Colour", help: "Ramp of the steel posts.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const PX: f64 = 48.0;
const TOP: f64 = -64.0;
const POST_IN: f64 = 4.0;
const IN: f64 = PX - POST_IN; // posts at ±PX, TOP high; beams leave their inner faces
// the sliding beams: [middle height, swing, sweeps a loop, phase]
const SLIDE: [[f64; 4]; 3] = [[-14.0, 8.0, 1.0, 0.0], [-31.0, 12.0, 2.0, 1.3], [-48.0, 9.0, 1.0, 3.6]];
// the foot plate's columns past a post's left edge, the haze's light along a beam (radius, spread, strength, spread),
// at a carriage and at a post's head (radius, strength), where beams cross, the pool under it all (radius, strength,
// half width), the sweepers' hot spots, the dust (sway, height, drift, hit distance, light), the haze (top, reach)
const FOOT: [i32; 2] = [-3, 11];
const HAZE_GLOW: [f64; 4] = [6.0, 4.0, 0.14, 0.3];
const CARRIAGE_GLOW: [f64; 2] = [7.0, 0.55];
const HEAD_GLOW: [f64; 2] = [8.0, 0.55];
const CROSS_GLOW: [f64; 2] = [9.0, 0.4];
const SPARKLE: f64 = 2.0;
const POOL: [f64; 3] = [20.0, 0.12, 40.0];
const HOT_GLOW: [[f64; 2]; 2] = [[10.0, 0.55], [4.0, 0.35]];
const DUST: [f64; 3] = [4.0, 62.0, 3.0];
const DUST_HIT: f64 = 1.6;
const DUST_GLOW: [f64; 2] = [3.0, 0.45];
const HAZE: [f64; 2] = [-60.0, 11.0];
// the sparks' box (a spark trails `TRAIL` behind its head), their spread (angle off straight up, speed, life) and the
// wisps' (vx, vy, life, size)
const GHOST_BOX: [f64; 4] = [-62.0, -80.0, 62.0, 7.0];
const TRAIL: f64 = 9.5;
const SPARK: ([f64; 2], [f64; 2], [f64; 2]) = ([0.2, 1.1], [50.0, 140.0], [0.2, 0.45]);
const WISP: (f64, [f64; 2], [f64; 2], [f64; 2]) = (4.0, [6.0, 14.0], [0.8, 1.2], [1.6, 2.4]);

// the beams' hull, the posts, the lights and haze about them, and the sparks and wisps the sweepers kick up
fn extent(o: &Opts) -> Extent {
    let k = knobs(o);
    let rx = IN.max(k.reach);
    let mut hull = rect([-rx, rx], [TOP + 6.0, 0.0]);
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for b in SLIDE.iter().take(k.slides) {
        lo = lo.min(b[0] - b[1] * k.swing);
        hi = hi.max(b[0] + b[1] * k.swing);
    }
    let post = rect([-PX - POST_IN + FOOT[0] as f64, PX - POST_IN + FOOT[1] as f64], [TOP, 1.0]);
    let mut e = post.union(hull.grow(2.0));
    let lit = glow_radius(HAZE_GLOW[0] + HAZE_GLOW[1], (HAZE_GLOW[2] + HAZE_GLOW[3]) * k.glow) + 0.5;
    e = e.union(rect([-IN, IN], [TOP + 6.0, TOP + 6.0]).grow(glow_radius(HEAD_GLOW[0], HEAD_GLOW[1]) + 0.5));
    if k.slides > 0 {
        let slides = rect([-IN, IN], [lo, hi]);
        hull = hull.union(slides);
        e = e.union(slides.grow(2.0)).union(rect([-PX - POST_IN + FOOT[0] as f64, PX - POST_IN + FOOT[1] as f64], [lo - 3.0, hi + 3.0]));
        e = e.union(rect([-IN, IN], [lo - 1.0, hi + 1.0]).grow(glow_radius(CARRIAGE_GLOW[0], CARRIAGE_GLOW[1]) + 0.5));
    }
    e = e.union(hull.grow(lit));
    // the haze is seen only near a beam, the dust only where it is hit
    e = e.union(rect([-IN, IN], [HAZE[0], 1.0]).intersect(hull.grow(HAZE[1] + 1.0)));
    let dust = rect([-IN - DUST[0], IN + DUST[0]], [-2.0 - DUST[1] - DUST[2], -2.0 + DUST[2]]);
    e = e.union(dust.grow(1.0 + glow_radius(DUST_GLOW[0], DUST_GLOW[1]) + 0.5).intersect(hull.grow(DUST_HIT + 1.0 + glow_radius(DUST_GLOW[0], DUST_GLOW[1]) + 0.5)));
    e = e.union(hull.grow((glow_radius(CROSS_GLOW[0], CROSS_GLOW[1]) + 0.5).max(SPARKLE + 1.0)));
    // the scorch and its pool, the hot spots
    e = e.union(rect([-k.reach, k.reach], [0.0, 1.0]).grow(1.0));
    e = e.union(rect([-POOL[2], POOL[2]], [-2.0, -2.0]).grow(glow_radius(POOL[0], POOL[1]) + 0.5));
    let hot = glow_radius(HOT_GLOW[0][0], HOT_GLOW[0][1] * k.glow).max(glow_radius(HOT_GLOW[1][0], HOT_GLOW[1][1] * k.glow)) + 0.5;
    e = e.union(rect([-k.reach - 1.0, k.reach + 2.0], [-1.0, 1.0])).union(rect([-k.reach, k.reach], [-1.0, -1.0]).grow(hot));
    // sparks fly up off the floor at the sweepers, wisps of smoke rise
    let ghost = Extent::new(-GHOST_BOX[0], -GHOST_BOX[1], GHOST_BOX[2], GHOST_BOX[3]).grow(TRAIL);
    let mut ex = Extent::ZERO;
    if o.num("sparks") > 0.0 {
        let sx = js::sin(SPARK.0[1]) * SPARK.1[1];
        let vy = [-js::cos(SPARK.0[0]) * SPARK.1[1], -js::cos(SPARK.0[1]) * SPARK.1[0]];
        let f = Fly::over([-k.reach, k.reach], [-1.0, -1.0], [-sx, sx], vy, SPARK.2[1]);
        ex = ex.union(spark(&f, 0.0));
        let f = Fly::over([-k.reach, k.reach], [-2.0, -2.0], [-WISP.0, WISP.0], [-WISP.1[1], -WISP.1[0]], WISP.2[1]);
        ex = ex.union(smoke(&f, WISP.3[1], false));
    }
    e.union(ex.intersect(ghost))
}

// the knobs: sliding beams, their swing, how far the sweepers run, the beams' glow
struct K {
    slides: usize,
    swing: f64,
    reach: f64,
    glow: f64,
}
fn knobs(o: &Opts) -> K {
    K { slides: o.num("slides") as usize, swing: o.num("swing"), reach: o.num("reach"), glow: o.num("glow") }
}
// the sweepers: from each post's head down to a spot on the floor that runs to and fro
fn sweep_x(t: f64, s: f64, reach: f64) -> f64 {
    s * (reach - 2.0 * reach * (0.5 - 0.5 * js::cos(TAU * (t / D) + if s > 0.0 { 0.0 } else { 1.9 })))
}
fn slide_y(t: f64, b: &[f64; 4], swing: f64) -> f64 {
    let [y, a, n, f] = *b;
    y + a * swing * js::sin(TAU * n * (t / D) + f)
}

fn beams(t: f64, k: &K) -> Vec<[f64; 4]> {
    let mut out: Vec<[f64; 4]> = SLIDE.iter().take(k.slides).map(|b| [-IN, slide_y(t, b, k.swing), IN, slide_y(t, b, k.swing)]).collect();
    for s in [-1.0, 1.0] {
        out.push([s * IN, TOP + 6.0, sweep_x(t, s, k.reach), 0.0]);
    }
    out
}

// a laser: a white-hot core, a red body either side, a dithered fringe, haze lighting up along it
fn laser(p: &mut Painter, b: &[f64; 4], c: &[u32], t: f64, seed: f64, gl: f64) {
    let [x0, y0, x1, y1] = *b;
    let steep = (y1 - y0).abs() > (x1 - x0).abs();
    let ox = if steep { 1.0 } else { 0.0 };
    let oy = if steep { 0.0 } else { 1.0 };
    for s in [-1.0, 1.0] {
        p.line(x0 + s * ox, y0 + s * oy, x1 + s * ox, y1 + s * oy, if s < 0.0 { c[4] } else { c[3] }, 1.0);
    }
    p.line(x0, y0, x1, y1, |u: f64| if (((u * 5.0 - t * 3.0) % 1.0) + 1.0) % 1.0 < 0.12 { c[6] } else { WHITE }, 1.0);
    // the haze it passes through scatters its light, so its glow is uneven and drifts
    let l = js::hypot(x1 - x0, y1 - y0);
    let mut d = 0.0;
    while d <= l {
        let x = lerp(x0, x1, d / l);
        let y = lerp(y0, y1, d / l);
        let h = 0.5 + 0.5 * tile_fbm(x / 14.0 + (t / D) * 4.0, y / 10.0, 4.0, 0.0, seed, 3.0);
        p.glow(x, y, HAZE_GLOW[0] + HAZE_GLOW[1] * h, c[3], (HAZE_GLOW[2] + HAZE_GLOW[3] * h * h) * gl);
        d += 5.0;
    }
}

// where two beams cross, if they do
fn cross(a: &[f64; 4], b: &[f64; 4]) -> Option<[f64; 2]> {
    let [x1, y1, x2, y2] = *a;
    let [x3, y3, x4, y4] = *b;
    let d = (x1 - x2) * (y3 - y4) - (y1 - y2) * (x3 - x4);
    if d.abs() < 1e-6 {
        return None;
    }
    let u = ((x1 - x3) * (y3 - y4) - (y1 - y3) * (x3 - x4)) / d;
    let v = -((x1 - x2) * (y1 - y3) - (y1 - y2) * (x1 - x3)) / d;
    if (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v) {
        Some([x1 + u * (x2 - x1), y1 + u * (y2 - y1)])
    } else {
        None
    }
}
fn near(b: &[f64; 4], x: f64, y: f64) -> f64 {
    let [x0, y0, x1, y1] = *b;
    let dx = x1 - x0;
    let dy = y1 - y0;
    let u = clamp01(((x - x0) * dx + (y - y0) * dy) / (dx * dx + dy * dy));
    let ex = x0 + dx * u - x;
    let ey = y0 + dy * u - y;
    (ex * ex + ey * ey).sqrt()
}

// a steel post: a lit edge, a shaded side, a groove the emitters ride in, red light where the beams meet it
fn post(p: &mut Painter, s: f64, h: &[u32], c: &[u32], t: f64, k: &K) {
    let x0 = s * PX - POST_IN;
    let bs: Vec<f64> = SLIDE.iter().take(k.slides).map(|b| slide_y(t, b, k.swing)).collect();
    let mut y = TOP + 4.0;
    while y < 0.0 {
        let glint = js::max_n(&bs.iter().map(|&by| js::exp(-js::pow((y - by) / 2.5, 2.0))).collect::<Vec<f64>>());
        for i in 0..8 {
            let x = x0 + i as f64;
            let inner = if s < 0.0 { i >= 6 } else { i <= 1 };
            let mut col = if i == 0 || i == 7 {
                h[0]
            } else if i == 1 {
                h[4]
            } else if i == 2 {
                h[3]
            } else if i == 4 {
                h[1]
            } else if i == 6 {
                h[2]
            } else {
                h[3]
            };
            if inner && i != 0 && i != 7 && glint > 0.35 {
                col = if glint > 0.75 { c[5] } else { c[3] };
            }
            p.px(x, y, col);
        }
        y += 1.0;
    }
    // bolts down the post, the head with its lens, the foot plate
    let mut y = TOP + 12.0;
    while y < -4.0 {
        p.px(x0 + 3.0, y, h[5]);
        y += 9.0;
    }
    let mut y = TOP;
    while y < TOP + 10.0 {
        for i in -1..9 {
            let col = if i == -1 || i == 8 || y == TOP || y == TOP + 9.0 {
                h[0]
            } else if y == TOP + 1.0 {
                h[5]
            } else if i < 3 {
                h[4]
            } else {
                h[2]
            };
            p.px(x0 + i as f64, y, col);
        }
        y += 1.0;
    }
    p.px(s * IN, TOP + 6.0, WHITE);
    p.px(s * IN, TOP + 5.0, c[5]);
    p.px(s * IN, TOP + 7.0, c[4]);
    for i in FOOT[0]..FOOT[1] {
        let fi = i as f64;
        p.px(x0 + fi, -2.0, if i == -3 || i == 10 { h[0] } else { h[4] });
        p.px(x0 + fi, -1.0, if i == -3 || i == 10 { h[0] } else { h[2] });
        p.px(x0 + fi, 0.0, h[1]);
    }
    // a carriage for each sliding beam, riding the groove
    for &by in &bs {
        let y = js::round(by);
        for j in -2..=2 {
            for i in 0..4 {
                let fi = i as f64;
                p.px(
                    if s < 0.0 { x0 + 5.0 + fi } else { x0 - 1.0 + fi },
                    y + j as f64,
                    if j == 2 || j == -2 || i == (if s < 0.0 { 3 } else { 0 }) {
                        h[0]
                    } else if j < 0 {
                        h[5]
                    } else {
                        h[3]
                    },
                );
            }
        }
        p.px(s * IN, y, WHITE);
        p.glow(s * IN, y, CARRIAGE_GLOW[0], c[4], CARRIAGE_GLOW[1]);
    }
    p.glow(s * IN, TOP + 6.0, HEAD_GLOW[0], c[4], HEAD_GLOW[1]);
}

// the sweepers kick up sparks and wisps of smoke where they burn the floor (JS caches them per seed and palette)
fn ghosts(o: &Opts, c: &[u32], k: &K) -> Ghosts {
    let rn = Rng::new(o.num("seed"));
    let mut g = Ghosts::new(D, GhostsOpts { ground: Some(Arc::new(|_| 0.0)), sparks: Some(vec![WHITE, c[6], c[4], c[3]]), box_: Some(GHOST_BOX), ..Default::default() });
    let n = o.num("sparks");
    for i in 0..n as usize {
        let tb = (i as f64 / n) * D + rn.range(0.0, 0.05);
        let s = if i % 2 != 0 { 1.0 } else { -1.0 };
        let x = sweep_x(tb, s, k.reach);
        let sg = js::sign(sweep_x(tb + 0.02, s, k.reach) - x);
        let dir = if sg == 0.0 || sg.is_nan() { 1.0 } else { sg };
        let a = -PI / 2.0 - dir * rn.range(SPARK.0[0], SPARK.0[1]);
        let vx = js::cos(a) * rn.range(SPARK.1[0], SPARK.1[1]);
        let vy = js::sin(a) * rn.range(SPARK.1[0], SPARK.1[1]);
        let life = rn.range(SPARK.2[0], SPARK.2[1]);
        g.add(tb, P::SPARK, x, -1.0, vx, vy, life, WHITE, 1.0, 0);
        if i % 4 == 0 {
            let vx = rn.range(-WISP.0, WISP.0);
            let vy = -rn.range(WISP.1[0], WISP.1[1]);
            let life = rn.range(WISP.2[0], WISP.2[1]);
            let size = rn.range(WISP.3[0], WISP.3[1]);
            g.add(tb, P::SMOKE, x, -2.0, vx, vy, life, hex("#3a2a30"), size, 0);
        }
    }
    g
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let h = fit(&o.ramp("metal"), 6);
    let kn = knobs(o);
    let bs = beams(t, &kn);
    let s0 = o.num("seed");
    p.on(Layer::Back);
    // the floor where the sweepers have just been: a scorch that cools from white to deep red
    for s in [-1.0, 1.0] {
        for k in 0..o.num("trail") as usize {
            let kf = k as f64;
            let ago = kf * 0.025;
            let x = sweep_x(t - ago, s, kn.reach);
            let col = if k < 2 {
                WHITE
            } else if k < 5 {
                c[6]
            } else if k < 9 {
                c[4]
            } else {
                c[3]
            };
            p.dot(x, 0.0, col, 1.0 - kf / o.num("trail"));
            p.dot(x, 1.0, c[3], 0.6 - kf / 24.0);
        }
    }
    // a low red pool on the floor under it all
    let mut x = -POOL[2];
    while x <= POOL[2] {
        p.glow(x, -2.0, POOL[0], c[3], POOL[1]);
        x += 20.0;
    }
    p.on(Layer::Front);
    // haze hanging in the air, thickest low down, seen only where a beam passes through it and lights it red
    let ph = t / D;
    let mut y = HAZE[0];
    while y < 0.0 {
        let mut x = -IN + 1.0;
        while x < IN {
            let mut d = 99.0;
            for b in &bs {
                d = js::min(d, near(b, x + 0.5, y + 0.5));
            }
            if d <= HAZE[1] {
                let low = 0.35 + 0.65 * clamp01((y + 60.0) / 50.0);
                let n = 0.5 + 0.5 * tile_fbm((x + 0.5) / 18.0 + ph * 3.0, (y + 0.5) / 7.0 + 0.4 * js::sin(TAU * ph), 3.0, 0.0, s0 + 7.0, 2.0);
                let dens = clamp01((n - 0.42) * 2.2) * low;
                if dens > 0.02 {
                    let lit = js::exp(-d / 4.5);
                    p.blend(x + 0.5, y + 0.5, if lit > 0.5 { c[4] } else if lit > 0.15 { c[3] } else { c[1] }, dens * 0.8 * lit);
                }
            }
            x += 1.0;
        }
        y += 1.0;
    }
    p.on(Layer::Base);
    for s in [-1.0, 1.0] {
        post(p, s, &h, &c, t, &kn);
    }
    for b in &bs {
        laser(p, b, &c, t, s0, kn.glow);
    }
    // dust and haze motes, invisible until a beam catches them
    for i in 0..o.num("dust") as usize {
        let fi = i as f64;
        let x = (rand!(s0, fi) * 2.0 - 1.0) * (IN - 3.0) + DUST[0] * js::sin(TAU * (t / D) + fi);
        let y = -2.0 - rand!(s0, fi, 1) * DUST[1] + DUST[2] * js::sin(TAU * 2.0 * (t / D) + fi * 1.7);
        let mut d = 9.0;
        for b in &bs {
            d = js::min(d, near(b, x, y));
        }
        if d < DUST_HIT {
            p.px(x, y, if d < 0.9 { WHITE } else { c[6] });
            p.glow(x, y, DUST_GLOW[0], c[5], DUST_GLOW[1]);
        }
    }
    // where beams cross, the haze between them flares
    for i in 0..bs.len() {
        for j in i + 1..bs.len() {
            let Some(cc) = cross(&bs[i], &bs[j]) else { continue };
            p.glow(cc[0], cc[1], CROSS_GLOW[0], c[5], CROSS_GLOW[1]);
            sparkle(p, cc[0], cc[1], SPARKLE, c[6], c[5], 0.3);
        }
    }
    p.on(Layer::Back);
    // the sweepers' hot spots on the floor
    for s in [-1.0, 1.0] {
        let x = sweep_x(t, s, kn.reach);
        p.px(x, -1.0, WHITE);
        p.px(x - 1.0, 0.0, c[6]);
        p.px(x + 1.0, 0.0, c[6]);
        p.glow(x, -1.0, HOT_GLOW[0][0], c[4], HOT_GLOW[0][1] * kn.glow);
        p.glow(x, -1.0, HOT_GLOW[1][0], WHITE, HOT_GLOW[1][1] * kn.glow);
    }
    p.on(Layer::Base);
    ghosts(o, &c, &kn).at(t).draw(p, None);
}
