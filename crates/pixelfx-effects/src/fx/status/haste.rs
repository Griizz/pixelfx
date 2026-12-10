// The banded after-images, the dotted speed lines with bright heads and the kicked-up dust are
// adapted from Sprite Fusion's open-source movement dash (https://www.spritefusion.com/pixel-art-vfx/movement),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{color_at, shape, travel};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 1.2;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Haste",
        desc: "Sped up: striped after-images stream out behind, speed lines whip past, dust kicks off the heels and the leading edge catches the wind. Faces right.",
        tags: &["status", "haste", "speed", "fast", "buff", "directional", "loop"],
        size: [100.0, 56.0],
        origin: [64.0, 48.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#4c25ab", "#773ae4", "#5b6cff", "#5eb0ff", "#a3dcff", "#ccf6ff", "#ffffff"],
            "dust": "#8a8090",
            "after": 3,
            "gap": 14,
            "lines": 11,
            "lines_front": 5,
            "line_len": 1,
            "speed": 1,
            "puffs": 12,
            "seed": 4
        }"##,
        controls: &[
            Control { key: "after", label: "After-images", group: "After-images", help: "Striped after-images trailing behind.", kind: ControlKind::Count { min: 1, max: 3 } },
            Control { key: "gap", label: "Image spacing", group: "After-images", help: "Gap between after-images, in pixels.", kind: ControlKind::Num { min: 8.0, max: 20.0, step: 1.0 } },
            Control { key: "lines", label: "Back speed lines", group: "Speed lines", help: "Speed lines whipping past behind.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "lines_front", label: "Front speed lines", group: "Speed lines", help: "Speed lines whipping past in front.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "line_len", label: "Line length", group: "Speed lines", help: "How long the speed lines are.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.1 } },
            Control { key: "speed", label: "Line speed", group: "Speed lines", help: "How fast the speed lines streak.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.1 } },
            Control { key: "puffs", label: "Dust puffs", group: "Dust", help: "Puffs kicked up off the heels.", kind: ControlKind::Count { min: 1, max: 24 } },
            Control { key: "palette", label: "Speed colours", group: "Colour", help: "Streak and after-image ramp, dark to light.", kind: ControlKind::Palette },
            Control { key: "dust", label: "Dust colour", group: "Colour", help: "Colour of the dust.", kind: ControlKind::Color },
        ],
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let run = pose! { turn: 0.25, lean: 4 };
    let r1 = pose! { ..run, crouch: 3, ffx: 12, ffy: -5, fbx: -10, fby: -8, toeB: true, fx: -7, fy: -19, bx: 12, by: -27 };
    let r2 = pose! { ..run, crouch: 1, ffx: 4, ffy: -8, fbx: -1, fby: -5, fx: 3, fy: -18, bx: 5, by: -19 };
    let r3 = pose! { ..run, crouch: 3, ffx: -10, ffy: -8, toeF: true, fbx: 12, fby: -5, fx: 14, fy: -27, bx: -5, by: -19 };
    let r4 = pose! { ..run, crouch: 1, ffx: -1, ffy: -5, fbx: 4, fby: -8, fx: 5, fy: -19, bx: 3, by: -18 };
    let cyc = [&r1, &r2, &r3, &r4];
    let mut poses = vec![key(0.0, r1.clone())];
    for i in 1..=12 {
        poses.push(key_how([0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0, 1.1, 1.2][i - 1], cyc[i % 4].clone(), "snap"));
    }
    Act { on_body: true, follow: Some(0.0), poses: Some(poses), ..Act::DEFAULT }
}

// the character's shading in three levels (dark outline, mid, light), for the after-images
fn levels(a: &Actor) -> Vec<[f64; 3]> {
    shape(a)
        .body
        .iter()
        .map(|&[x, y]| {
            let v = luma(color_at(a, x, y));
            [x, y, if v < 0.24 { 1.0 } else if v < 0.66 { 2.0 } else { 3.0 }]
        })
        .collect()
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 7);
    let a = o.actor().unwrap();
    let l = levels(a);
    let s = shape(a);
    let f = (t * 30.0).floor();
    let f2 = (js::i32(f) >> 1) as f64;
    let seed = o.num("seed");
    p.on(Layer::Base);
    // three after-images trailing back, each a step colder and cut into thinner stripes that scroll, jittering
    let gap = o.num("gap");
    for g in (1..=o.num("after") as usize).rev() {
        let gf = g as f64;
        let dx = -gf * gap - js::round(rand!(f2, g, 3) * 1.6);
        let every = [0.0, 3.0, 4.0, 0.0][g];
        // its outline, solid near, broken further back, and a few scrolling stripes across it
        let oc = c[5 - g];
        p.outline(&a.mask, a.x + dx, a.y, |mx: f64, my: f64| if g == 3 && (mx + my) % 2.0 != 0.0 { 0 } else { oc }, 1.0);
        if every != 0.0 {
            for &[x, y, v] in &l {
                if (((y + f) % every) + every) % every != 0.0 {
                    continue;
                }
                p.px(a.x + x + dx, a.y + y, c[js::max(0.0, js::min(6.0, 5.0 - gf + v - 2.0)) as usize]);
            }
        }
        p.glow(a.x + a.w / 2.0 + dx, a.y + a.h * 0.45, 16.0, c[3], 0.12 * (1.0 - gf * 0.25));
    }
    // a smear streaming off the trailing edge
    for &[x, y, dir] in &s.side {
        if dir > 0.0 || (y + f2) % 3.0 != 0.0 {
            continue;
        }
        let len = 3.0 + (rand!(y, f2, 5) * 6.0).floor();
        let mut d = 1.0;
        while d <= len {
            p.dot(a.x + x - d, a.y + y, if d < 3.0 { c[5] } else { c[4] }, 1.0 - d / (len + 1.0));
            d += 1.0;
        }
    }
    // speed lines whipping past behind
    lines(p, &c, a, t, seed, false, o);
    // dust kicked off the heels, rolling away behind
    let dust = o.color("dust");
    p.on(Layer::Front);
    cycle(t, D, o.num("puffs") as usize, seed + 5.0, |r: &Rng| r.range(0.45, 0.7), |age, life, r, i| {
        let u = age / life;
        let foot = if i % 2 != 0 { -7.0 } else { 3.0 };
        let x = foot + travel(-r.range(50.0, 100.0), 0.0, 3.5, age);
        let y = -1.5 - travel(r.range(6.0, 18.0), 0.0, 3.5, age);
        let rad = r.range(2.6, 4.6) * (0.6 + 1.0 * u);
        let k = js::pow(1.0 - u, 1.2) * js::min(1.0, u * 10.0);
        p.disc(x, y, rad, dust, k * 0.5);
        p.disc(x + rad * 0.05, y + rad * 0.08, rad * 0.74, dust, k * 0.62);
        p.disc(x - rad * 0.22, y - rad * 0.3, rad * 0.5, c[5], k * 0.25);
    });
}

// streaks: a bright head, a coloured body, a dotted tail thinning out behind
fn lines(p: &mut Painter, c: &[u32], a: &Actor, t: f64, seed: f64, front: bool, o: &Opts) {
    let (len_k, speed) = (o.num("line_len"), o.num("speed"));
    let n = o.num(if front { "lines_front" } else { "lines" }) as usize;
    cycle(t, D, n, seed + if front { 9.0 } else { 7.0 }, |r: &Rng| r.range(0.12, 0.26), |age, life, r, _| {
        let u = age / life;
        let y = a.y + r.range(2.0, a.h - 3.0);
        let len = r.range(10.0, 26.0) * len_k * (if front { 0.7 } else { 1.0 });
        let x = r.range(-14.0, 4.0) - age * r.range(160.0, 240.0) * speed;
        let mut d = 0.0;
        while d < len {
            if !(d > len * 0.45 && d % 2.0 != 0.0) {
                p.dot(x + d, y, if d < 2.0 { c[6] } else if d < len * 0.4 { c[5] } else { c[3] }, (1.0 - d / len) * (1.0 - u) * (if front { 0.7 } else { 1.1 }));
            }
            d += 1.0;
        }
        p.light(x, y, c[4], 0.4 * (1.0 - u));
    });
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 7);
    let a = o.actor().unwrap();
    let s = shape(a);
    let f15 = (t * 15.0).floor();
    // the leading edge catches the wind: a bright rim, flickering
    for &[x, y, dir] in &s.side {
        if dir > 0.0 && rand!(x, y, f15) < 0.85 {
            p.px(a.x + x, a.y + y, if rand!(y, f15, 2) < 0.3 { c[6] } else { c[5] });
        }
    }
    lines(p, &c, a, t, o.num("seed"), true, o);
    // a cool glow streaming off the back
    p.glow(-6.0, a.y + a.h * 0.5, 22.0, c[3], 0.16);
    p.glow(0.0, a.y + a.h * 0.45, 30.0, c[3], 0.16);
    p.glow(a.x + a.w, a.y + a.h * 0.5, 10.0, c[5], 0.12 + 0.06 * js::sin((t / D) * TAU * 3.0));
}
