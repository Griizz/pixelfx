// The glints (a cross of rays with a white heart and soft light, little twinkling stars around it) are adapted from
// Sprite Fusion's open-source sparkle (https://www.spritefusion.com/pixel-art-vfx/sparkle), MIT License,
// Copyright (c) 2026 Hugo Duprez.
use super::lib_::{clip, rows, sparkle_q, Clip};
use pixelfx::core::fx::Step;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Shooting stars",
        desc: "Meteors burn across a starry sky, white heads trailing gold and rose; the big ones flare and break up, and each leaves a glowing train that twists and fades.",
        tags: &["weather", "meteor", "shooting star", "night", "sky", "stars", "ambient", "loop"],
        screen: true,
        geometry: fixed!(size: [320.0, 180.0], origin: [160.0, 180.0]),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "sky",
        options: r##"{
            "palette": ["#3a1e5a", "#7a3a8a", "#e0607a", "#ffa86a", "#ffe6a8", "#ffffff"],
            "sky": ["#141428", "#2a2a4a", "#4c4c7c", "#8e8ec4", "#dcdcff"],
            "meteors": 7,
            "speed": 1,
            "size": 1,
            "train": 1.6,
            "tilt": 0,
            "stars": 130,
            "milky_way": 1,
            "seed": 4
        }"##,
        steps: &[("speed", Step::Num(0.05)), ("size", Step::Num(0.05)), ("train", Step::Num(0.1)), ("tilt", Step::Num(0.02)), ("milky_way", Step::Num(0.05))],
        controls: &[
            Control { key: "meteors", label: "Meteors", group: "Meteors", help: "How many meteors streak across the loop.", kind: ControlKind::Count { min: 0, max: 7 } },
            Control { key: "speed", label: "Speed", group: "Meteors", help: "How fast the meteors fly.", kind: ControlKind::Num { min: 0.5, max: 1.6, step: 0.05 } },
            Control { key: "size", label: "Size", group: "Meteors", help: "How long and bright the meteors burn.", kind: ControlKind::Num { min: 0.4, max: 1.8, step: 0.05 } },
            Control { key: "tilt", label: "Angle", group: "Meteors", help: "Turns the direction the meteors fall in.", kind: ControlKind::Num { min: -0.4, max: 0.4, step: 0.02 } },
            Control { key: "train", label: "Glowing train", group: "Meteors", help: "Seconds each meteor's trail glows and fades.", kind: ControlKind::Num { min: 0.3, max: 3.0, step: 0.1 } },
            Control { key: "stars", label: "Stars", group: "Sky", help: "Stars in the night sky.", kind: ControlKind::Count { min: 0, max: 400 } },
            Control { key: "milky_way", label: "Milky Way", group: "Sky", help: "How bright the faint band of stars is.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.05 } },
            Control { key: "palette", label: "Meteor colours", group: "Colour", help: "Ramp of the meteor head and trail.", kind: ControlKind::Palette },
            Control { key: "sky", label: "Sky colours", group: "Colour", help: "Ramp of the starry sky.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const D: f64 = 10.0;
// the meteors: when, where they start, which way, how fast, how long they burn, how big; the last flares
#[derive(Clone, Copy)]
struct Meteor {
    t0: f64,
    x: f64,
    y: f64,
    a: f64,
    v: f64,
    life: f64,
    s: f64,
    flare: bool,
}
const METEORS: [Meteor; 7] = [
    Meteor { t0: 0.5, x: 60.0, y: -170.0, a: 2.45, v: 260.0, life: 0.55, s: 0.6, flare: false },
    Meteor { t0: 1.9, x: -40.0, y: -176.0, a: 2.2, v: 220.0, life: 0.7, s: 0.8, flare: false },
    Meteor { t0: 3.4, x: 150.0, y: -150.0, a: 2.62, v: 300.0, life: 0.45, s: 0.5, flare: false },
    Meteor { t0: 4.6, x: 130.0, y: -178.0, a: 2.35, v: 240.0, life: 1.05, s: 1.4, flare: true },
    Meteor { t0: 6.7, x: -90.0, y: -168.0, a: 2.05, v: 200.0, life: 0.6, s: 0.7, flare: false },
    Meteor { t0: 7.9, x: 20.0, y: -160.0, a: 2.5, v: 280.0, life: 0.5, s: 0.6, flare: false },
    Meteor { t0: 9.2, x: -10.0, y: -176.0, a: 2.28, v: 230.0, life: 0.8, s: 1.0, flare: true },
];

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let s = o.num("seed");
    let c = fit(&o.ramp("palette"), 6);
    let k = fit(&o.ramp("sky"), 5);
    sky(p, t, s, &k, o.num("stars") as usize, o.num("milky_way"));
    let mut q = clip(p, &EFFECT.meta);
    let (spd, sz, tilt, train) = (o.num("speed"), o.num("size"), o.num("tilt"), o.num("train"));
    for (i, m) in METEORS.iter().enumerate().take(o.num("meteors") as usize) {
        let m = Meteor { v: m.v * spd, s: m.s * sz, a: m.a + tilt, ..*m };
        meteor(&mut q, wrap(t - m.t0, D), &m, i, s, &c, train);
    }
}

// the starfield: a faint milky band across the sky, dim specks, steady stars, a few that twinkle with a glint
fn sky(p: &mut Painter, t: f64, s: f64, k: &[u32], n: usize, mw: f64) {
    rows(p, &EFFECT.meta, -180.0, -1.0, |y, r| {
        for i in 0..320 {
            let x = i as f64 - 160.0 + 0.5;
            let d = ((y + 110.0) - (x * -0.32)).abs() / 36.0;
            if d >= 1.0 {
                continue;
            }
            let kk = (1.0 - d) * (1.0 - d);
            r.l[i] = k[2];
            r.k[i] = (0.1 * kk * mw) as f32;
            if rand!(i, y.floor(), s, 5) < 0.05 * kk * mw {
                r.c[i] = k[2];
                r.a[i] = 0.7;
            }
        }
    });
    let mut q = clip(p, &EFFECT.meta);
    for i in 0..n {
        let x = -160.0 + rand!(s, i, 1) * 320.0;
        let y = -180.0 + rand!(s, i, 2) * 178.0;
        let r = rand!(s, i, 3);
        let c = 1.0 + (rand!(s, i, 4) * 4.0).floor();
        let tw = 0.5 + 0.5 * js::sin((TAU * c * t) / D + rand!(s, i, 5) * TAU);
        if r < 0.6 {
            q.dot(x, y, k[3], 0.35 + 0.5 * tw);
        } else if r < 0.94 {
            q.px(x, y, if r < 0.8 { k[4] } else { WHITE });
            q.glow(x + 0.5, y + 0.5, 3.0, k[3], 0.22 * tw);
        } else {
            sparkle_q(&mut q, x, y, 1.0 + js::round(tw * 2.0), k[4], k[3], 0.3 * tw);
        }
    }
}

// one meteor, age seconds after it lights: a head that brightens and burns out, a trail cooling down the ramp
// behind it, a flare and fragments for the big ones, and the train it leaves glowing and twisting as it fades
fn meteor(q: &mut Clip, age: f64, m: &Meteor, i: usize, s: f64, c: &[u32], train: f64) {
    let ca = js::cos(m.a);
    let sa = js::sin(m.a);
    let fl = if m.flare { 0.5 } else { 0.0 };
    let end = m.life + fl + train;
    if age > end {
        return;
    }
    let pos = |tt: f64| [m.x + ca * m.v * tt, m.y + sa * m.v * tt];
    let burn = js::min(age, m.life);
    let [hx, hy] = pos(burn);
    // the train: the whole path it has burned, lingering, widening, drifting and twisting
    let train_k = if age < m.life { 1.0 } else { 1.0 - (age - m.life) / (train + fl) };
    if train_k > 0.0 {
        let len = m.v * burn;
        let nx = -sa;
        let ny = ca;
        let mut d = 0.0;
        while d < len {
            let passed = age - d / m.v;
            if passed >= 0.08 {
                let g = train_k * js::min(1.0, (passed - 0.08) * 4.0) * (0.35 + 0.65 * js::sin((PI * d) / len)) * m.s;
                let tw = js::sin(d * 0.09 + passed * 1.7) * js::min(4.0, passed * 3.0);
                let x = m.x + ca * d + nx * tw + passed * 4.0;
                let y = m.y + sa * d + ny * tw;
                q.dot(x, y, if passed < 0.6 { c[2] } else { c[1] }, g * 0.75);
                if d % 6.0 == 0.0 {
                    q.glow(x, y, 6.0 + passed * 4.0, c[1], 0.12 * g);
                }
            }
            d += 1.0;
        }
    }
    if age > m.life + fl {
        return;
    }
    // the head brightens fast, holds, and burns out; the big ones flare as they go
    let u = age / m.life;
    let k = if age < m.life { js::min(1.0, u * 6.0) * (if u > 0.75 { 1.0 - (u - 0.75) / 0.25 } else { 1.0 }) } else { 0.0 };
    if k > 0.0 {
        let l = (24.0 + 40.0 * m.s) * js::min(1.0, u * 3.0);
        let rev: Vec<u32> = c[1..].iter().rev().copied().collect();
        let mut d = 0.0;
        while d <= l {
            let v = d / l;
            let x = hx - ca * d;
            let y = hy - sa * d;
            q.dot(x, y, if v < 0.08 { WHITE } else { at(&rev, v * 0.95) }, k * (if v < 0.6 { 1.0 } else { (1.0 - v) / 0.4 }));
            if m.s > 0.9 && v < 0.4 {
                q.dot(x - sa * 0.9, y + ca * 0.9, if v < 0.15 { c[4] } else { c[3] }, k * (1.0 - v / 0.4));
            }
            d += 0.5;
        }
        q.px(hx, hy, WHITE);
        if m.s > 0.9 {
            q.px(hx + 1.0, hy, WHITE);
            q.px(hx, hy + 1.0, c[4]);
        }
        q.glow(hx, hy, 8.0 + 10.0 * m.s, c[4], 0.45 * k);
        q.glow(hx - ca * l * 0.3, hy - sa * l * 0.3, 10.0 + 8.0 * m.s, c[3], 0.2 * k);
    }
    if !m.flare || age < m.life * 0.82 {
        return;
    }
    // the flare: a burst of light and rays, fragments carrying on and fading
    let f = (age - m.life * 0.82) / (m.life * 0.18 + 0.5);
    let [fx, fy] = pos(m.life * 0.86);
    if f < 0.35 {
        sparkle_q(q, fx, fy, 9.0 * js::sin((PI * f) / 0.35) + 2.0, c[4], c[3], 0.6);
        q.glow(fx, fy, 40.0, c[3], 0.5 * (1.0 - f / 0.35));
    }
    // little stars scattered round the burst, each twinkling once and gone
    for j in 0..7 {
        let ang = rand!(s, i, j, 5) * TAU;
        let r = 5.0 + rand!(s, i, j, 6) * 16.0;
        let d0 = rand!(s, i, j, 7) * 0.3;
        let g = (f - d0) / 0.45;
        if g <= 0.0 || g >= 1.0 {
            continue;
        }
        let sx = fx + js::cos(ang) * r * (0.6 + g * 0.5);
        let sy = fy + js::sin(ang) * r * (0.6 + g * 0.5) - g * 3.0;
        let arm = js::round(2.5 * js::sin(PI * g));
        if arm >= 1.0 {
            sparkle_q(q, sx, sy, arm, if j % 3 != 0 { c[4] } else { WHITE }, c[3], 0.3 * (1.0 - g));
        } else {
            q.px(sx, sy, c[4]);
        }
    }
    for j in 0..4 {
        let da = (rand!(s, i, j, 1) - 0.5) * 0.5;
        let sp = m.v * (0.5 + rand!(s, i, j, 2) * 0.4);
        let tt = f * (m.life * 0.18 + 0.5);
        let g = 1.0 - f;
        let x = fx + js::cos(m.a + da) * sp * tt;
        let y = fy + js::sin(m.a + da) * sp * tt;
        if g <= 0.0 {
            continue;
        }
        q.line(x - js::cos(m.a + da) * 5.0 * g, y - js::sin(m.a + da) * 5.0 * g, x, y, c[3], g);
        q.px(x, y, if g > 0.5 { WHITE } else { c[4] });
        q.glow(x, y, 5.0, c[3], 0.35 * g);
    }
}
