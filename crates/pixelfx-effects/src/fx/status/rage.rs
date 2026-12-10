// The shaded, outlined anger mark and the embers are
// adapted from Sprite Fusion's open-source heal and fire (https://www.spritefusion.com/pixel-art-vfx/heal),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bitmap, color_at, ember, eyes, icon, shape, travel};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 1.2;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Rage",
        desc: "Seething: the body judders on every heartbeat, an anger mark throbs at the temple, eyes burn, steam jets off the head, stress lines flash out and the floor cracks hot underfoot.",
        tags: &["status", "rage", "berserk", "anger", "buff", "loop"],
        size: [80.0, 80.0],
        origin: [40.0, 70.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#1a0208", "#4a0612", "#8a0c1c", "#c81828", "#ff3040", "#ff7a7a", "#ffc8c8", "#ffffff"],
            "heat": ["#5a0a0a", "#c8281a", "#ff7a2a", "#ffd27a"],
            "steam": "#f2e8ee",
            "jets_big": 7,
            "jets_small": 4,
            "lines_big": 8,
            "lines_small": 6,
            "embers": 10,
            "grit": 12,
            "shimmer": 9,
            "seed": 6
        }"##,
        controls: &[
            Control { key: "jets_big", label: "Steam, first beat", group: "Steam", help: "Steam puffs jetting off each side of the head after the big beat.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "jets_small", label: "Steam, second beat", group: "Steam", help: "Steam puffs jetting off each side of the head after the small beat.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "lines_big", label: "Stress lines, first beat", group: "Stress lines", help: "Jagged lines flashing round the head on the big beat.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "lines_small", label: "Stress lines, second beat", group: "Stress lines", help: "Jagged lines flashing round the head on the small beat.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "embers", label: "Floor embers", group: "Floor", help: "Embers spat up out of the floor cracks on each stamp.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "grit", label: "Floor grit", group: "Floor", help: "Grit hopping on each stamp.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "shimmer", label: "Heat shimmer", group: "Floor", help: "Streaks of dark-red heat rising round the body.", kind: ControlKind::Count { min: 0, max: 18 } },
            Control { key: "palette", label: "Rage colours", group: "Colour", help: "Red ramp, dark to light.", kind: ControlKind::Palette },
            Control { key: "heat", label: "Heat colours", group: "Colour", help: "Cracks and ember ramp, dark to light.", kind: ControlKind::Palette },
            Control { key: "steam", label: "Steam colour", group: "Colour", help: "Colour of the steam.", kind: ControlKind::Color },
        ],
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    act: Some(act),
    actor_alpha: Some(actor_alpha),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let seethe = pose! { turn: 1, crouch: 4, fx: -13, fy: -19, bx: 13, by: -19, ffx: -8, fbx: 9 };
    let thud = pose! { ..seethe, crouch: 6, fy: -23, by: -23 };
    Act {
        on_body: true,
        poses: Some(vec![
            key(0.0, seethe.clone()),
            key_how(0.05, thud.clone(), "snap"),
            key_how(0.17, seethe.clone(), "snap"),
            key_how(0.29, pose! { ..thud, crouch: 5 }, "snap"),
            key_how(0.4, seethe.clone(), "snap"),
            key(1.2, seethe),
        ]),
        ..Act::DEFAULT
    }
}

const LUB: f64 = 0.05;
const DUB: f64 = 0.29;
const G: f64 = 760.0;
/// (JS default w = 0.06)
fn pulse(t: f64, at: f64, w: f64) -> f64 {
    js::exp(-js::pow((((((t - at) % D) + D + D / 2.0) % D) - D / 2.0) / w, 2.0))
}
fn beat(t: f64) -> f64 {
    pulse(t, LUB, 0.06) + 0.65 * pulse(t, DUB, 0.06)
}
// how long after the last lub or dub it is
fn since(t: f64, at: f64) -> f64 {
    (((t - at) % D) + D) % D
}
// the body judders for a moment on each beat
fn shaking(t: f64) -> bool {
    since(t, LUB - 0.02) < 0.13 || since(t, DUB - 0.02) < 0.09
}

/// The stand-in is hidden while the body judders: the effect draws it, shaken.
pub fn actor_alpha(t: f64, _o: &Opts) -> f64 {
    if shaking(t) {
        0.0
    } else {
        1.0
    }
}

// the anger mark: four curves round a cross-shaped gap, at two sizes for the throb
const MARK: [&[&str]; 2] = [
    &["..#.#..", "..#.#..", "##...##", ".......", "##...##", "..#.#..", "..#.#.."],
    &["...#.#...", "...#.#...", "..##.##..", "###...###", ".........", "###...###", "..##.##..", "...#.#...", "...#.#..."],
];

// cracks in the floor round the feet (JS caches them per seed)
fn cracks(a: &Actor, seed: f64) -> Vec<Vec<[f64; 2]>> {
    let s = shape(a);
    let [fl, fr] = s.rows[s.rows.len() - 1];
    let r = Rng::new(seed * 31.0 + 7.0);
    let mut out = Vec::new();
    for [x0, dir] in [[a.x + fl + 2.0, -1.0], [a.x + fr - 1.0, 1.0], [a.x + (fl + fr) / 2.0, -1.0], [a.x + (fl + fr) / 2.0 + 1.0, 1.0]] {
        let mut x = x0;
        let mut y = 0.5;
        let mut pts = vec![[x, y]];
        let n = r.int(5.0, 9.0);
        let mut i = 0.0;
        while i < n {
            x += dir * r.range(1.2, 2.4);
            y = clamp(y + r.range(-0.9, 0.9), 0.0, 2.5);
            pts.push([x, y]);
            if i > 1.0 && r.chance(0.3) {
                let x2 = x + dir * r.range(1.0, 2.0);
                let sg = r.sign();
                let y2 = clamp(y + sg * r.range(0.6, 1.4), 0.0, 3.0);
                out.push(vec![[x, y], [x2, y2]]);
            }
            i += 1.0;
        }
        out.push(pts);
    }
    out
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let hh = fit(&o.ramp("heat"), 4);
    let a = o.actor().unwrap();
    let b = beat(t);
    let stamp = js::exp(-since(t, LUB) / 0.18);
    let seed = o.num("seed");
    // dark-red heat shimmering up round the body
    p.on(Layer::Front);
    cycle(t, D, o.num("shimmer") as usize, seed + 2.0, |r: &Rng| r.range(0.7, 1.1), |age, life, r, _| {
        let u = age / life;
        let x0 = r.range(-16.0, 16.0);
        let y0 = a.y + r.range(10.0, 40.0);
        let y = y0 - age * r.range(14.0, 22.0);
        let len = r.range(6.0, 11.0);
        let ph = r.range(0.0, TAU);
        let k = js::sin(PI * u) * 0.55;
        let mut d = 0.0;
        while d < len {
            p.dot(
                x0 - len / 2.0 + d,
                y + js::round(js::sin(d * 0.9 + ph + age * 12.0) * 0.8),
                if d % 3.0 != 0.0 { c[2] } else { c[1] },
                k * (1.0 - (d / len - 0.5).abs() * 1.4),
            );
            d += 1.0;
        }
    });
    // the floor: red light pooling, cracks under the feet glowing hot on each stamp and cooling between
    p.on(Layer::Back);
    p.shade(-30.0, -4.0, 30.0, 8.0, |x, y, out| {
        let d = js::hypot(x / 28.0, (y - 0.5) / 4.5);
        if d < 1.0 {
            out.l = c[3];
            out.k = (0.2 + 0.3 * b) * (1.0 - d) * (1.0 - d);
        }
        0
    });
    let heat = 0.25 + 0.75 * stamp;
    for pts in cracks(a, seed) {
        for i in 1..pts.len() {
            let [x0, y0] = pts[i - 1];
            let [x1, y1] = pts[i];
            let far = i as f64 / pts.len() as f64;
            p.line(
                x0,
                y0,
                x1,
                y1,
                if heat * (1.0 - far * 0.6) > 0.6 {
                    hh[3]
                } else if heat * (1.0 - far * 0.5) > 0.35 {
                    hh[2]
                } else {
                    hh[1]
                },
                1.0,
            );
            if i % 2 != 0 {
                p.glow(x1, y1, 4.0, hh[2], 0.25 * heat * (1.0 - far * 0.5));
            }
        }
    }
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let hh = fit(&o.ramp("heat"), 4);
    let a = o.actor().unwrap();
    let s = shape(a);
    let b = beat(t);
    let steam = o.color("steam");
    let shake = shaking(t);
    let dx = if shake {
        if (t * 60.0).floor() % 2.0 != 0.0 {
            1.0
        } else {
            -1.0
        }
    } else {
        0.0
    };
    let dy = if shake && since(t, LUB - 0.02) < 0.06 { -1.0 } else { 0.0 };
    // the body: shaken while the beat lands, the face flushing red with it
    for &[mx, my] in &s.body {
        let col = color_at(a, mx, my);
        let l = luma(col);
        let skin = l > 0.55 && (col & 255) as f64 > ((col >> 16) & 255) as f64 + 30.0;
        if skin {
            p.px(a.x + mx + dx, a.y + my + dy, mix(col, c[4], 0.22 + 0.3 * b));
        } else if shake {
            p.px(a.x + mx + dx, a.y + my + dy, col);
        }
    }
    // burning eyes under angry brows
    for e in eyes(a) {
        let ex = a.x + dx;
        let ey = a.y + dy;
        let inner = if (e.x0 + e.x1) / 2.0 < a.w / 2.0 { 1.0 } else { -1.0 };
        for &[x, y] in &e.px {
            p.px(ex + x, ey + y, if y == e.y0 { c[7] } else if y == e.y0 + 1.0 { c[6] } else { c[4] });
        }
        let xi = if inner > 0.0 { e.x1 } else { e.x0 };
        let xo = if inner > 0.0 { e.x0 } else { e.x1 };
        p.px(ex + xo - inner, ey + e.y0 - 2.0, 0xff1f1726);
        p.px(ex + xo, ey + e.y0 - 2.0, 0xff1f1726);
        p.px(ex + xi, ey + e.y0 - 1.0, 0xff1f1726);
        p.glow(ex + (e.x0 + e.x1 + 1.0) / 2.0, ey + e.y0 + 1.0, 5.0, c[5], 0.35 + 0.35 * b);
    }
    // the anger mark throbbing at the temple: big on the lub, smaller on the dub
    let big = pulse(t, LUB + 0.02, 0.05) > 0.35 || pulse(t, DUB + 0.02, 0.04) > 0.6;
    let mx = a.x + a.w * 0.86 + dx;
    let my = a.y + 3.0 + dy;
    icon(p, mx, my, 5.0, bitmap(MARK[if big { 1 } else { 0 }], 1.0, false), &[c[0], c[3], c[4], c[5]], 1.0, None);
    p.px(mx - if big { 3.0 } else { 2.0 }, my - if big { 3.0 } else { 2.0 }, c[6]);
    p.glow(mx, my, 8.0, c[4], 0.25 + 0.4 * b);
    // steam jetting off the head in short bursts after each beat
    p.on(Layer::Front);
    for (at, n, power) in [(LUB + 0.04, o.num("jets_big") as usize, 1.0), (DUB + 0.04, o.num("jets_small") as usize, 0.75)] {
        for side in [-1.0, 1.0] {
            for i in 0..n {
                let fi = i as f64;
                let age = since(t, at + fi * 0.016);
                let life = 0.22 + 0.12 * rand!(i, side, 3);
                if age >= life {
                    continue;
                }
                let u = age / life;
                let ang = -PI / 2.0 + side * (0.5 + 0.2 * rand!(i, side, 5));
                let sp = (90.0 + 40.0 * rand!(i, side, 7)) * power;
                let x = side * a.w * 0.36 + js::cos(ang) * travel(sp, 0.0, 7.0, age);
                let y = a.y + 3.0 + js::sin(ang) * travel(sp, 0.0, 7.0, age) - 8.0 * age;
                let rad = (1.0 + 3.2 * u.sqrt()) * (0.8 + 0.4 * rand!(i, side, 9));
                let k = js::min(1.0, u * 12.0) * js::pow(1.0 - u, 2.0);
                p.disc(x, y, rad, steam, 0.7 * k);
                p.disc(x - rad * 0.2, y - rad * 0.25, rad * 0.6, 0xffffffff, 0.6 * k);
                if u < 0.3 {
                    p.dot(x, y, 0xffffffff, 1.0 - u / 0.3);
                }
            }
        }
    }
    // jagged stress lines flashing out round the head on the beat
    p.on(Layer::Base);
    for (at, n, len) in [(LUB, o.num("lines_big") as usize, 7.0), (DUB, o.num("lines_small") as usize, 5.0)] {
        let age = since(t, at);
        if age > 0.2 {
            continue;
        }
        let k = age / 0.2;
        for i in 0..n {
            let ang = -PI / 2.0 + ((i as f64 + 0.5) / n as f64 - 0.5) * 4.4;
            let r0 = 15.0 + 6.0 * k;
            let ca = js::cos(ang);
            let sa = js::sin(ang);
            let cx = 0.0;
            let cy = a.y + 12.0;
            let mut pts = Vec::with_capacity(4);
            for j in 0..=3 {
                let r = r0 + (j as f64 / 3.0) * len;
                let off = if j % 2 != 0 { 1.3 } else { -0.4 };
                pts.push([cx + ca * r - sa * off, cy + sa * r + ca * off]);
            }
            let (c4, c5, c7) = (c[4], c[5], c[7]);
            p.polyline(&pts, move |u: f64| if u > 0.66 { c7 } else if u > 0.33 { c5 } else { c4 }, 1.2 - k);
            p.glow_line(pts[0][0], pts[0][1], pts[3][0], pts[3][1], 3.0, c[4], 0.3 * (1.0 - k));
        }
    }
    // the stamp: embers spat up out of the cracks, grit hopping
    let st = since(t, LUB);
    for i in 0..o.num("embers") as usize {
        let life = 0.5 + 0.5 * rand!(i, 11);
        let age = st - 0.02 * rand!(i, 12);
        if age < 0.0 || age > life {
            continue;
        }
        let x = (rand!(i, 13) - 0.5) * 30.0 + js::sin(age * 9.0 + i as f64) * 1.5 * age;
        let y = -1.0 + travel(-(40.0 + 50.0 * rand!(i, 14)), -20.0, 1.6, age);
        ember(p, x, y, age / life, &[hh[3], hh[2], hh[1]], age + i as f64, 1.0);
    }
    for i in 0..o.num("grit") as usize {
        let vx = (rand!(i, 21) - 0.5) * 90.0;
        let vy = -(40.0 + 70.0 * rand!(i, 22));
        let tt = st;
        let x = (rand!(i, 23) - 0.5) * 18.0 + vx * tt;
        let y = -1.0 + vy * tt + 0.5 * G * tt * tt;
        if tt > 0.6 || y > 0.0 {
            continue;
        }
        p.px(x, y, if i % 3 != 0 { c[2] } else { 0xff6a5e72 });
    }
    // the beat flares red light round the head and down onto the floor
    p.glow(0.0, a.y + 10.0, 26.0, c[4], 0.12 + 0.4 * b);
    p.glow(0.0, a.y + 22.0, 34.0, c[3], 0.08 + 0.18 * b);
}
