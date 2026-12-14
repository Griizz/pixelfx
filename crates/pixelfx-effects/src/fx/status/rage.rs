// The shaded, outlined anger mark and the embers are
// adapted from Sprite Fusion's open-source heal and fire (https://www.spritefusion.com/pixel-art-vfx/heal),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{actor_box, bitmap, color_at, ember, ember_reach, eyes, icon, icon_reach, shape, travel, travel_span};
use pixelfx::core::bounds::{self, ellipse_reach, glow_reach, halo_reach, rect, sweep, trig_range};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 1.2;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Rage",
        desc: "Seething: the body judders on every heartbeat, an anger mark throbs at the temple, eyes burn, steam jets off the head, stress lines flash out and the floor cracks hot underfoot.",
        tags: &["status", "rage", "berserk", "anger", "buff", "loop"],
        canvas: reach!(extent),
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
            "steam_glow": 1,
            "stress_lines_glow": 1,
            "floor_glow": 1,
            "seed": 6
        }"##,
        controls: &[
            Control { key: "jets_big", label: "Steam, first beat", group: "Steam", help: "Steam puffs jetting off each side of the head after the big beat.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "jets_small", label: "Steam, second beat", group: "Steam", help: "Steam puffs jetting off each side of the head after the small beat.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control::glow("steam_glow", "Steam"),
            Control { key: "lines_big", label: "Stress lines, first beat", group: "Stress lines", help: "Jagged lines flashing round the head on the big beat.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "lines_small", label: "Stress lines, second beat", group: "Stress lines", help: "Jagged lines flashing round the head on the small beat.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control::glow("stress_lines_glow", "Stress lines"),
            Control { key: "embers", label: "Floor embers", group: "Floor", help: "Embers spat up out of the floor cracks on each stamp.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "grit", label: "Floor grit", group: "Floor", help: "Grit hopping on each stamp.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "shimmer", label: "Heat shimmer", group: "Floor", help: "Streaks of dark-red heat rising round the body.", kind: ControlKind::Count { min: 0, max: 18 } },
            Control::glow("floor_glow", "Floor"),
            Control { key: "palette", label: "Rage colours", group: "Colour", help: "Red ramp, dark to light.", kind: ControlKind::Palette },
            Control { key: "heat", label: "Heat colours", group: "Colour", help: "Cracks and ember ramp, dark to light.", kind: ControlKind::Palette },
            Control { key: "steam", label: "Steam colour", group: "Colour", help: "Colour of the steam.", kind: ControlKind::Color },
        ],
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

// the judder moves the body this far sideways and up
const SHAKE: (f64, f64) = (1.0, 1.0);
// the anger mark: where on the body (across as a part of its width, down) and its icon
const MARK_AT: (f64, f64) = (0.86, 3.0);
const MARK_ICON: f64 = 5.0;
// the emitting pixels that size the halo's reach (fitted to `check --extremes`): the eyes and the mark, a stress line, the cracks
// with a spat ember each
const HEAD_PX: f64 = 4.0;
const LINE_PX: f64 = 0.8;
const CRACK_PX: f64 = 5.5;
// heat shimmer: life, across, start height down from the head, rise, length, the wave on each streak
const SHIMMER_LIFE: (f64, f64) = (0.7, 1.1);
const SHIMMER_X: f64 = 16.0;
const SHIMMER_Y: (f64, f64) = (10.0, 40.0);
const SHIMMER_RISE: (f64, f64) = (14.0, 22.0);
const SHIMMER_LEN: (f64, f64) = (6.0, 11.0);
const SHIMMER_WAVE: f64 = 0.8;
// the floor's red pool, a light with no pixels of its own (the floor's glow scales it): an ellipse (radii, height)
const FLOOR: (f64, f64, f64) = (28.0, 4.5, 0.5);
// floor cracks: start inset from the feet's left and right, steps in a crack, step length, a branch's step, how far
// down a crack and a branch wander
const CRACK_IN: (f64, f64) = (2.0, 1.0);
const CRACK_STEPS: (f64, f64) = (5.0, 9.0);
const CRACK_STEP: (f64, f64) = (1.2, 2.4);
const BRANCH_STEP: (f64, f64) = (1.0, 2.0);
const CRACK_Y: (f64, f64) = (2.5, 3.0);
// steam jets: out from the head's middle as a part of the width, down from the head, life, the angle off straight up,
// speed, drag, rise, radius, and the power of each beat
const JET_X: f64 = 0.36;
const JET_Y: f64 = 3.0;
const JET_LIFE: (f64, f64) = (0.22, 0.12);
const JET_ANG: (f64, f64) = (0.5, 0.2);
const JET_SP: (f64, f64) = (90.0, 40.0);
const JET_DRAG: f64 = 7.0;
const JET_RISE: f64 = 8.0;
const JET_R: (f64, f64, f64, f64) = (1.0, 3.2, 0.8, 0.4);
const JET_POWER: [f64; 2] = [1.0, 0.75];
// stress lines: fan angle, start radius (and how far it grows), length of each beat's, height over the feet, the
// kink (out, in)
const LINE_ANG: f64 = 4.4;
const LINE_R: (f64, f64) = (15.0, 6.0);
const LINE_LEN: [f64; 2] = [7.0, 5.0];
const LINE_Y: f64 = 12.0;
const LINE_OFF: (f64, f64) = (1.3, -0.4);
// embers: life, across, sway, launch speed, push and drag; grit: across, vx spread, vy, time
const EMBER_LIFE: (f64, f64) = (0.5, 0.5);
const EMBER_X: f64 = 30.0;
const EMBER_SWAY: f64 = 1.5;
const EMBER_V: (f64, f64) = (40.0, 50.0);
const EMBER_G: f64 = -20.0;
const EMBER_DRAG: f64 = 1.6;
const GRIT_X: f64 = 18.0;
const GRIT_VX: f64 = 90.0;
const GRIT_VY: (f64, f64) = (40.0, 70.0);
const GRIT_T: f64 = 0.6;
// the red light at the beat, with no pixels of its own (the stress lines' glow scales it): (height over the feet,
// radius, strength, swell)
const FLARE: [(f64, f64, f64, f64); 2] = [(10.0, 26.0, 0.12, 0.4), (22.0, 34.0, 0.08, 0.18)];

// the juddering body with its eyes and mark, steam off the head, stress lines round it, heat shimmer, the cracks,
// embers and grit on the floor, and the lights
fn extent(o: &Opts) -> Extent {
    let a = o.actor().unwrap();
    let mark = icon_reach(0.0, 0.0, MARK_ICON);
    // jets leave at an angle off straight up, run out at their speed and drag, and rise as they go
    let (cos, sin) = trig_range([-PI / 2.0 + JET_ANG.0, -PI / 2.0 + JET_ANG.0 + JET_ANG.1]);
    let life = JET_LIFE.0 + JET_LIFE.1;
    let run = travel_span([0.0, (JET_SP.0 + JET_SP.1) * JET_POWER[0]], 0.0, JET_DRAG, life)[1];
    let jx = a.w * JET_X + cos[1] * run;
    let jets = sweep(bounds::reach(0.0, 0.0, (JET_R.0 + JET_R.1) * (JET_R.2 + JET_R.3)), [-jx, jx], [a.y + JET_Y + sin[0] * run - JET_RISE * life, a.y + JET_Y]);
    let fan = [-PI / 2.0 - LINE_ANG / 2.0, -PI / 2.0 + LINE_ANG / 2.0];
    let lines = bounds::ray_reach(0.0, a.y + LINE_Y, fan, LINE_R.0 + LINE_R.1 + LINE_LEN[0].max(LINE_LEN[1]), LINE_OFF.0);
    let shimmer_x = SHIMMER_X + SHIMMER_LEN.1 / 2.0;
    let wave = js::round(SHIMMER_WAVE);
    let shimmer = rect([-shimmer_x, shimmer_x], [a.y + SHIMMER_Y.0 - SHIMMER_RISE.1 * SHIMMER_LIFE.1 - wave, a.y + SHIMMER_Y.1 + wave]).grow(1.0);
    let reach = CRACK_STEPS.1 * CRACK_STEP.1 + BRANCH_STEP.1;
    let across = [a.x + CRACK_IN.0 - reach, a.x + a.w - CRACK_IN.1 + reach];
    let cracks = rect(across, [0.0, CRACK_Y.1]).grow(1.0);
    let up = travel_span([-(EMBER_V.0 + EMBER_V.1), -EMBER_V.0], EMBER_G, EMBER_DRAG, EMBER_LIFE.0 + EMBER_LIFE.1);
    let ex = EMBER_X / 2.0 + EMBER_SWAY;
    let embers = sweep(ember_reach(0.0, 0.0), [-ex, ex], [-1.0 + up[0], -1.0 + up[1]]);
    let gy = travel_span([-(GRIT_VY.0 + GRIT_VY.1), -GRIT_VY.0], G, 0.0, GRIT_T);
    let gx = GRIT_X / 2.0 + GRIT_VX / 2.0 * GRIT_T;
    let grit = rect([-gx, gx], [-1.0 + gy[0], 0.0]).grow(1.0);
    let body = sweep(actor_box(a), [-SHAKE.0, SHAKE.0], [-SHAKE.1, 0.0]);
    let (floor, stress) = (o.num("floor_glow"), o.num("stress_lines_glow"));
    body.union(sweep(mark, [a.x + a.w * MARK_AT.0 - SHAKE.0, a.x + a.w * MARK_AT.0 + SHAKE.0], [a.y + MARK_AT.1 - SHAKE.1, a.y + MARK_AT.1]))
        .union(halo_reach(body, HEAD_PX, o.num("steam_glow")))
        .union(jets)
        .union(lines)
        .union(halo_reach(lines, LINE_PX * o.num("lines_big").max(o.num("lines_small")), stress))
        .union(shimmer)
        .union(ellipse_reach(0.0, FLOOR.2, FLOOR.0, FLOOR.1))
        .union(cracks)
        .union(embers)
        .union(halo_reach(cracks.union(embers), CRACK_PX + o.num("embers"), floor))
        .union(grit)
        .union(glow_reach(0.0, a.y + FLARE[0].0, FLARE[0].1, (FLARE[0].2 + FLARE[0].3) * stress))
        .union(glow_reach(0.0, a.y + FLARE[1].0, FLARE[1].1, (FLARE[1].2 + FLARE[1].3) * stress))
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
    for [x0, dir] in [[a.x + fl + CRACK_IN.0, -1.0], [a.x + fr - CRACK_IN.1, 1.0], [a.x + (fl + fr) / 2.0, -1.0], [a.x + (fl + fr) / 2.0 + 1.0, 1.0]] {
        let mut x = x0;
        let mut y = 0.5;
        let mut pts = vec![[x, y]];
        let n = r.int(CRACK_STEPS.0, CRACK_STEPS.1);
        let mut i = 0.0;
        while i < n {
            x += dir * r.range(CRACK_STEP.0, CRACK_STEP.1);
            y = clamp(y + r.range(-0.9, 0.9), 0.0, CRACK_Y.0);
            pts.push([x, y]);
            if i > 1.0 && r.chance(0.3) {
                let x2 = x + dir * r.range(BRANCH_STEP.0, BRANCH_STEP.1);
                let sg = r.sign();
                let y2 = clamp(y + sg * r.range(0.6, 1.4), 0.0, CRACK_Y.1);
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
    cycle(t, D, o.num("shimmer") as usize, seed + 2.0, |r: &Rng| r.range(SHIMMER_LIFE.0, SHIMMER_LIFE.1), |age, life, r, _| {
        let u = age / life;
        let x0 = r.range(-SHIMMER_X, SHIMMER_X);
        let y0 = a.y + r.range(SHIMMER_Y.0, SHIMMER_Y.1);
        let y = y0 - age * r.range(SHIMMER_RISE.0, SHIMMER_RISE.1);
        let len = r.range(SHIMMER_LEN.0, SHIMMER_LEN.1);
        let ph = r.range(0.0, TAU);
        let k = js::sin(PI * u) * 0.55;
        let mut d = 0.0;
        while d < len {
            p.dot(
                x0 - len / 2.0 + d,
                y + js::round(js::sin(d * 0.9 + ph + age * 12.0) * SHIMMER_WAVE),
                if d % 3.0 != 0.0 { c[2] } else { c[1] },
                k * (1.0 - (d / len - 0.5).abs() * 1.4),
            );
            d += 1.0;
        }
    });
    // the floor: red light pooling, cracks under the feet glowing hot on each stamp and cooling between
    p.on(Layer::Back);
    let floor = o.num("floor_glow");
    p.shade(-30.0, -4.0, 30.0, 8.0, |x, y, out| {
        let d = js::hypot(x / FLOOR.0, (y - FLOOR.2) / FLOOR.1);
        if d < 1.0 {
            out.l = c[3];
            out.k = (0.2 + 0.3 * b) * (1.0 - d) * (1.0 - d) * floor;
        }
        0
    });
    let heat = 0.25 + 0.75 * stamp;
    p.glowing(floor, |p| {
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
            }
        }
    });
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
            SHAKE.0
        } else {
            -SHAKE.0
        }
    } else {
        0.0
    };
    let dy = if shake && since(t, LUB - 0.02) < 0.06 { -SHAKE.1 } else { 0.0 };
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
    // (the eyes and the mark throw light, the dark brows do not)
    let glow = o.num("steam_glow");
    p.glowing(glow, |p| {
        for e in eyes(a) {
            for &[x, y] in &e.px {
                p.px(a.x + dx + x, a.y + dy + y, if y == e.y0 { c[7] } else if y == e.y0 + 1.0 { c[6] } else { c[4] });
            }
        }
    });
    for e in eyes(a) {
        let ex = a.x + dx;
        let ey = a.y + dy;
        let inner = if (e.x0 + e.x1) / 2.0 < a.w / 2.0 { 1.0 } else { -1.0 };
        let xi = if inner > 0.0 { e.x1 } else { e.x0 };
        let xo = if inner > 0.0 { e.x0 } else { e.x1 };
        p.px(ex + xo - inner, ey + e.y0 - 2.0, 0xff1f1726);
        p.px(ex + xo, ey + e.y0 - 2.0, 0xff1f1726);
        p.px(ex + xi, ey + e.y0 - 1.0, 0xff1f1726);
    }
    // the anger mark throbbing at the temple: big on the lub, smaller on the dub
    let big = pulse(t, LUB + 0.02, 0.05) > 0.35 || pulse(t, DUB + 0.02, 0.04) > 0.6;
    let mx = a.x + a.w * MARK_AT.0 + dx;
    let my = a.y + MARK_AT.1 + dy;
    p.glowing(glow, |p| {
        icon(p, mx, my, MARK_ICON, bitmap(MARK[if big { 1 } else { 0 }], 1.0, false), &[c[0], c[3], c[4], c[5]], 1.0, None);
        p.px(mx - if big { 3.0 } else { 2.0 }, my - if big { 3.0 } else { 2.0 }, c[6]);
    });
    // steam jetting off the head in short bursts after each beat
    p.on(Layer::Front);
    for (at, n, power) in [(LUB + 0.04, o.num("jets_big") as usize, JET_POWER[0]), (DUB + 0.04, o.num("jets_small") as usize, JET_POWER[1])] {
        for side in [-1.0, 1.0] {
            for i in 0..n {
                let fi = i as f64;
                let age = since(t, at + fi * 0.016);
                let life = JET_LIFE.0 + JET_LIFE.1 * rand!(i, side, 3);
                if age >= life {
                    continue;
                }
                let u = age / life;
                let ang = -PI / 2.0 + side * (JET_ANG.0 + JET_ANG.1 * rand!(i, side, 5));
                let sp = (JET_SP.0 + JET_SP.1 * rand!(i, side, 7)) * power;
                let x = side * a.w * JET_X + js::cos(ang) * travel(sp, 0.0, JET_DRAG, age);
                let y = a.y + JET_Y + js::sin(ang) * travel(sp, 0.0, JET_DRAG, age) - JET_RISE * age;
                let rad = (JET_R.0 + JET_R.1 * u.sqrt()) * (JET_R.2 + JET_R.3 * rand!(i, side, 9));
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
    p.glowing(o.num("stress_lines_glow"), |p| {
        for (at, n, len) in [(LUB, o.num("lines_big") as usize, LINE_LEN[0]), (DUB, o.num("lines_small") as usize, LINE_LEN[1])] {
            let age = since(t, at);
            if age > 0.2 {
                continue;
            }
            let k = age / 0.2;
            for i in 0..n {
                let ang = -PI / 2.0 + ((i as f64 + 0.5) / n as f64 - 0.5) * LINE_ANG;
                let r0 = LINE_R.0 + LINE_R.1 * k;
                let ca = js::cos(ang);
                let sa = js::sin(ang);
                let cx = 0.0;
                let cy = a.y + LINE_Y;
                let mut pts = Vec::with_capacity(4);
                for j in 0..=3 {
                    let r = r0 + (j as f64 / 3.0) * len;
                    let off = if j % 2 != 0 { LINE_OFF.0 } else { LINE_OFF.1 };
                    pts.push([cx + ca * r - sa * off, cy + sa * r + ca * off]);
                }
                let (c4, c5, c7) = (c[4], c[5], c[7]);
                p.polyline(&pts, move |u: f64| if u > 0.66 { c7 } else if u > 0.33 { c5 } else { c4 }, 1.2 - k);
            }
        }
    });
    // the stamp: embers spat up out of the cracks, grit hopping
    let st = since(t, LUB);
    p.glowing(o.num("floor_glow"), |p| {
        for i in 0..o.num("embers") as usize {
            let life = EMBER_LIFE.0 + EMBER_LIFE.1 * rand!(i, 11);
            let age = st - 0.02 * rand!(i, 12);
            if age < 0.0 || age > life {
                continue;
            }
            let x = (rand!(i, 13) - 0.5) * EMBER_X + js::sin(age * 9.0 + i as f64) * EMBER_SWAY * age;
            let y = -1.0 + travel(-(EMBER_V.0 + EMBER_V.1 * rand!(i, 14)), EMBER_G, EMBER_DRAG, age);
            ember(p, x, y, age / life, &[hh[3], hh[2], hh[1]], age + i as f64);
        }
    });
    for i in 0..o.num("grit") as usize {
        let vx = (rand!(i, 21) - 0.5) * GRIT_VX;
        let vy = -(GRIT_VY.0 + GRIT_VY.1 * rand!(i, 22));
        let tt = st;
        let x = (rand!(i, 23) - 0.5) * GRIT_X + vx * tt;
        let y = -1.0 + vy * tt + 0.5 * G * tt * tt;
        if tt > GRIT_T || y > 0.0 {
            continue;
        }
        p.px(x, y, if i % 3 != 0 { c[2] } else { 0xff6a5e72 });
    }
    // the beat flares red light round the head and down onto the floor
    let stress = o.num("stress_lines_glow");
    p.glow(0.0, a.y + FLARE[0].0, FLARE[0].1, c[4], (FLARE[0].2 + FLARE[0].3 * b) * stress);
    p.glow(0.0, a.y + FLARE[1].0, FLARE[1].1, c[3], (FLARE[1].2 + FLARE[1].3 * b) * stress);
}
