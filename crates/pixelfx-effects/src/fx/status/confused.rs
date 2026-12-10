// The shaded, outlined question marks are
// adapted from Sprite Fusion's open-source heal (https://www.spritefusion.com/pixel-art-vfx/heal),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bitmap, eyes, icon};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 2.4;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Confused",
        desc: "Head in a spin: a glowing spiral whirls over the head, question marks pop up round it and bob, the eyes dart left and right.",
        tags: &["status", "confused", "confusion", "dizzy", "debuff", "loop"],
        geometry: fixed!(size: [60.0, 78.0], origin: [30.0, 70.0]),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#1e0f2e", "#4b2070", "#8a3ab0", "#c66ae0", "#f0a8ff", "#ffffff"],
            "marks": ["#2a1608", "#b0701a", "#ffd84a", "#fff4b8"],
            "turns": 1.8,
            "spins": 2,
            "size": 6.6,
            "glow": 0.28,
            "glitter": 10,
            "rays": 8,
            "seed": 6
        }"##,
        controls: &[
            Control { key: "turns", label: "Spiral turns", group: "Spiral", help: "How many turns the spiral winds.", kind: ControlKind::Num { min: 1.0, max: 3.0, step: 0.1 } },
            Control { key: "spins", label: "Spins per loop", group: "Spiral", help: "How many times the spiral whirls round each cycle.", kind: ControlKind::Count { min: 1, max: 4 } },
            Control { key: "size", label: "Spiral size", group: "Spiral", help: "How far the spiral winds out, in pixels.", kind: ControlKind::Num { min: 4.0, max: 9.0, step: 0.2 } },
            Control { key: "glow", label: "Spiral glow", group: "Spiral", help: "Glow behind the spiral.", kind: ControlKind::Num { min: 0.0, max: 0.6, step: 0.02 } },
            Control { key: "glitter", label: "Glitter", group: "Sparkles", help: "Glitter flicking off the spiral.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "rays", label: "Pop rays", group: "Question marks", help: "Short rays as each question mark pops up.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "palette", label: "Spiral colours", group: "Colour", help: "Spiral ramp, dark to light.", kind: ControlKind::Palette },
            Control { key: "marks", label: "Mark colours", group: "Colour", help: "Question mark ramp, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let shrug = pose! { turn: 1, fx: -13, fy: -26, bx: 14, by: -26, ffx: -3, fbx: 4 };
    Act {
        on_body: true,
        poses: Some(vec![
            key(0.0, pose! { ..shrug, x: 0, lean: -2 }),
            key(0.6, pose! { ..shrug, x: 1, lean: 1, crouch: 1, fy: -23, by: -29, fbx: 5, fby: -6 }),
            key(1.2, pose! { ..shrug, x: 2, lean: 2 }),
            key(1.8, pose! { ..shrug, x: 1, lean: -1, crouch: 1, fy: -29, by: -23, ffx: -4, ffy: -6 }),
            key(2.4, pose! { ..shrug, x: 0, lean: -2 }),
        ]),
        ..Act::DEFAULT
    }
}

const QS: [&[&str]; 3] = [
    &[".###.", "#...#", "....#", "...#.", "..#..", ".....", "..#.."],
    &[".####.", "##..##", "....##", "...##.", "..##..", "..##..", "......", "..##..", "..##.."],
    &[".#####.", "##...##", "##...##", ".....##", "....##.", "...##..", "...##..", ".......", "...##..", "...##.."],
];
// three marks round the spiral: where they sit, when they pop, how big they get
const MARKS: [[f64; 4]; 3] = [[-12.0, -5.0, 0.0, 2.0], [12.0, -8.0, 0.8, 1.0], [1.0, -17.0, 1.6, 2.0]];

// the spiral, seen from the front: an arm winding out from its heart, spinning
fn spiral(p: &mut Painter, c: &[u32], cx: f64, cy: f64, t: f64, o: &Opts) {
    let rot = (t / D) * TAU * o.num("spins");
    let turns = o.num("turns");
    let size = o.num("size");
    let n = 72;
    let breathe = 1.0 + 0.08 * js::sin((t / D) * TAU * 4.0);
    let at = |u: f64| {
        let th = u * turns * TAU - rot;
        let r = (0.8 + size * u) * breathe;
        [cx + js::cos(th) * r, cy + js::sin(th) * r * 0.9]
    };
    for i in 1..=n {
        let u = i as f64 / n as f64;
        let [x0, y0] = at((i - 1) as f64 / n as f64);
        let [x1, y1] = at(u);
        if u > 0.45 {
            p.line(x0 + 0.5, y0 + 0.7, x1 + 0.5, y1 + 0.7, c[1], 1.0);
        }
    }
    for i in 1..=n {
        let u = i as f64 / n as f64;
        let [x0, y0] = at((i - 1) as f64 / n as f64);
        let [x1, y1] = at(u);
        p.line(x0, y0, x1, y1, if u > 0.88 { c[5] } else if u > 0.62 { c[4] } else if u > 0.3 { c[3] } else { c[2] }, 1.0);
        if i % 6 == 0 {
            p.light(x1, y1, c[3], 0.4 * u);
        }
    }
    let [hx, hy] = at(1.0);
    sparkle(p, hx, hy, 2.0, c[4], c[3], 0.5);
    p.glow(cx, cy, 13.0, c[3], o.num("glow"));
}

pub fn draw_back(p: &mut Painter, _t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 6);
    let a = o.actor().unwrap();
    p.glow(0.0, a.y - 7.0, 16.0, c[3], 0.22);
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 6);
    let m = fit(&o.ramp("marks"), 4);
    let a = o.actor().unwrap();
    // the eyes dart from side to side
    let look = if ((t / D) * 6.0).floor() % 2.0 != 0.0 { 1.0 } else { -1.0 };
    for e in eyes(a) {
        for &[x, y] in &e.px {
            p.px(a.x + x, a.y + y, 0xff17121f);
        }
        p.px(a.x + if look < 0.0 { e.x0 } else { e.x1 }, a.y + e.y0, 0xffffffff);
    }
    spiral(p, &c, 0.0, a.y - 7.0, t, o);
    // the question marks pop up, bob, and shrink away
    for [mx, my, t0, mbig] in MARKS {
        let age = (((t - t0) % D) + D) % D;
        let life = 1.9;
        if age > life {
            continue;
        }
        let u = age / life;
        let pop = ease::out_back_s(clamp(age / 0.16, 0.0, 1.0), 3.0);
        let out = clamp((u - 0.82) / 0.18, 0.0, 1.0);
        let size = js::max(0.0, js::round(mbig * pop * (1.0 - out) + if pop > 1.1 { 1.0 } else { 0.0 }));
        let bob = js::sin(age * 5.0 + t0 * 3.0) * 1.6;
        let tilt = js::sin(age * 3.3 + t0) * 0.8;
        if pop < 0.3 || (out > 0.0 && size == 0.0 && out > 0.6) {
            continue;
        }
        let x = mx + tilt;
        let y = a.y + my + bob - age * 2.0;
        // it pops in with a burst of short rays and a flash
        if age < 0.2 {
            let k = age / 0.2;
            let rays = o.num("rays") as usize;
            for j in 0..rays {
                let an = (j as f64 / rays as f64) * TAU + 0.2;
                let d0 = 4.0 + 7.0 * k;
                let d1 = d0 + 3.0 * (1.0 - k);
                p.line(x + js::cos(an) * d0, y + js::sin(an) * d0, x + js::cos(an) * d1, y + js::sin(an) * d1, if j % 2 != 0 { m[2] } else { m[3] }, 1.0 - k);
            }
            p.glow(x, y, 16.0, m[2], 0.45 * (1.0 - k));
        }
        icon(p, x, y, 7.0, bitmap(QS[js::min(2.0, size) as usize], 1.0, false), &[m[0], m[1], m[2], m[3]], 1.0, None);
        p.glow(x, y, 10.0 + size * 2.0, m[2], 0.28 * (1.0 - out));
    }
    // glitter flicking off the spiral
    cycle(t, D, o.num("glitter") as usize, o.num("seed") + 2.0, |r: &Rng| r.range(0.35, 0.6), |age, life, r, _| {
        let th = r.range(0.0, TAU);
        let u = age / life;
        let d = 6.0 + age * r.range(12.0, 22.0);
        let x = js::cos(th) * d;
        let y = a.y - 7.0 + js::sin(th) * d * 0.8;
        if js::sin(PI * u) > 0.6 && r.next() < 0.5 {
            sparkle(p, x, y, 1.0, c[4], c[3], 0.3);
        } else {
            p.dot(x, y, if u < 0.5 { c[5] } else { c[4] }, 1.2 - u);
        }
    });
}
