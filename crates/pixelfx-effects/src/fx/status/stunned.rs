// The shaded, outlined icons and the twinkles are
// adapted from Sprite Fusion's open-source heal (https://www.spritefusion.com/pixel-art-vfx/heal),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bitmap, icon, shaped, star_shape};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 2.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Stunned",
        desc: "Seeing stars: three spinning stars and two little birds circle the head on a tilted ring, ducking behind it and sweeping round in front, trailing glitter.",
        tags: &["status", "stun", "dizzy", "daze", "stars", "birds", "debuff", "loop"],
        size: [60.0, 64.0],
        origin: [30.0, 56.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#3a1e0c", "#8a4a12", "#d88a1c", "#f5c030", "#ffe36e", "#fff6c8", "#ffffff"],
            "birds": ["#1a1422", "#6a7fae", "#b8c8e8", "#f4f8ff"],
            "beak": "#ffae35",
            "items": 5,
            "orbits": 2,
            "ring_w": 0.62,
            "ring_tilt": 4.5,
            "star_size": 4,
            "trail": 12,
            "twinkles": 14,
            "seed": 2
        }"##,
        controls: &[
            Control { key: "items", label: "Stars and birds", group: "Ring", help: "Stars and birds on the ring; they alternate, stars first.", kind: ControlKind::Count { min: 2, max: 7 } },
            Control { key: "orbits", label: "Orbits per loop", group: "Ring", help: "How many times they circle the head per cycle.", kind: ControlKind::Count { min: 1, max: 4 } },
            Control { key: "ring_w", label: "Ring width", group: "Ring", help: "Width of the ring relative to the head.", kind: ControlKind::Num { min: 0.4, max: 0.9, step: 0.02 } },
            Control { key: "ring_tilt", label: "Ring tilt", group: "Ring", help: "How steeply the ring tilts toward the viewer, in pixels.", kind: ControlKind::Num { min: 2.0, max: 8.0, step: 0.5 } },
            Control { key: "star_size", label: "Star size", group: "Stars", help: "Size of the stars.", kind: ControlKind::Num { min: 3.0, max: 5.0, step: 0.2 } },
            Control { key: "trail", label: "Glitter trail", group: "Stars", help: "Length of the glitter trail behind each star.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "twinkles", label: "Twinkles", group: "Stars", help: "Twinkles popping round the ring.", kind: ControlKind::Count { min: 0, max: 28 } },
            Control { key: "palette", label: "Star colours", group: "Colour", help: "Gold ramp, dark to light.", kind: ControlKind::Palette },
            Control { key: "birds", label: "Bird colours", group: "Colour", help: "Bird ramp, dark to light.", kind: ControlKind::Palette },
            Control { key: "beak", label: "Beak colour", group: "Colour", help: "Colour of the beaks.", kind: ControlKind::Color },
        ],
        layers: &[Layer::Back, Layer::Base, Layer::Light],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let daze = pose! { turn: 1, fx: -7, fy: -15, bx: 8, by: -15, ffx: -3, fbx: 4 };
    Act {
        on_body: true,
        poses: Some(vec![
            key(0.0, pose! { ..daze, x: -1, lean: -3, hx: -1 }),
            key(0.5, pose! { ..daze, x: 0, lean: 0, crouch: 2, hy: 1, ffx: -2 }),
            key(1.0, pose! { ..daze, x: 1, lean: 3, hx: 1 }),
            key(1.5, pose! { ..daze, x: 0, lean: 0, crouch: 2, hy: 1, fbx: 3 }),
            key(2.0, pose! { ..daze, x: -1, lean: -3, hx: -1 }),
        ]),
        ..Act::DEFAULT
    }
}

const STAR7: &[&str] = &["...#...", "..###..", "#######", ".#####.", "..###..", ".##.##.", ".#...#."];

// a little bird facing right: body, head, eye, beak, tail, a wing that beats
fn bird(up: bool, dx: f64, dy: f64) -> char {
    let x = dx + 0.5;
    let y = dy + 0.5;
    if dx == 3.0 && dy == -2.0 {
        return 'e';
    }
    if (dx == 5.0 || dx == 4.0) && dy == -1.0 {
        return if dx == 5.0 { 'b' } else { '#' };
    }
    let wing: &[[f64; 2]] = if up {
        &[[-1.0, -1.0], [-1.0, -2.0], [-2.0, -2.0], [-2.0, -3.0], [-3.0, -3.0], [-3.0, -4.0]]
    } else {
        &[[-1.0, 1.0], [-1.0, 2.0], [-2.0, 2.0], [-2.0, 3.0], [0.0, 1.0]]
    };
    if wing.iter().any(|&[a, b]| a == dx && b == dy) {
        return 'w';
    }
    if js::pow(x / 3.3, 2.0) + js::pow((y - 0.6) / 1.9, 2.0) <= 1.0 || js::pow(x - 2.8, 2.0) + js::pow(y + 1.2, 2.0) <= js::pow(1.7, 2.0) {
        return '#';
    }
    if (dx == -4.0 && (dy == -1.0 || dy == 0.0)) || (dx == -5.0 && dy == -1.0) {
        return '#';
    }
    '\0'
}

struct Item {
    i: usize,
    th: f64,
    x: f64,
    y: f64,
    near: bool,
    depth: f64,
    bird: bool,
    rx: f64,
    ry: f64,
    cy: f64,
}

// the ring round the head: stars at 0, 2, 4, birds between
fn ring(t: f64, a: &Actor, o: &Opts) -> Vec<Item> {
    let cy = a.y + 2.0;
    let rx = a.w * o.num("ring_w");
    let ry = o.num("ring_tilt");
    let (n, turns) = (o.num("items") as usize, o.num("orbits"));
    (0..n)
        .map(|i| {
            let th = TAU * ((turns * t) / D + i as f64 / n as f64);
            let s = js::sin(th);
            Item { i, th, x: js::cos(th) * rx, y: cy + s * ry, near: s >= 0.0, depth: 0.5 + 0.5 * s, bird: i % 2 == 1, rx, ry, cy }
        })
        .collect()
}

fn draw1(p: &mut Painter, t: f64, o: &Opts, far: bool) {
    let c = fit(&o.ramp("palette"), 7);
    let bd = fit(&o.ramp("birds"), 4);
    let a = o.actor().unwrap();
    let (turns, trail, star_size) = (o.num("orbits"), o.num("trail") as i32, o.num("star_size"));
    let dim = |col: u32| if far { mix(col, bd[0], 0.3) } else { col };
    for it in ring(t, a, o) {
        if it.near == far {
            continue;
        }
        // glitter left along the ring behind each star
        if !it.bird {
            for k in 1..=trail {
                let kf = k as f64;
                let th = it.th - kf * 0.085;
                let x = js::cos(th) * it.rx;
                let y = it.cy - 1.0 + js::sin(th) * it.ry;
                if (js::sin(th) >= 0.0) == far || rand!(it.i, k, (((t / D) * turns + kf * 0.37) * 9.0).floor()) < 0.25 {
                    continue;
                }
                p.dot(x, y, dim(if k < 4 { c[6] } else if k < 8 { c[5] } else { c[4] }), 1.1 - kf / 13.0);
                if k < 6 {
                    p.light(x, y, c[4], 0.3 * (1.0 - kf / 6.0));
                }
            }
        }
        if it.bird {
            let up = (t * 8.0 + it.i as f64 * 0.5).floor() % 2.0 == 0.0;
            let bob = js::sin((t / D) * TAU * 4.0 + it.i as f64) * 0.7;
            let flip = it.near;
            let ins = move |dx: f64, dy: f64| if flip { bird(up, -dx, dy) } else { bird(up, dx, dy) };
            let paint = [('e', bd[0]), ('b', dim(o.color("beak"))), ('w', dim(bd[1]))];
            icon(p, it.x, it.y - 3.0 + bob, 7.0, ins, &[bd[0], dim(bd[1]), dim(bd[2]), dim(bd[3])], 1.0, Some(&paint));
        } else {
            let spin = (t / D) * TAU * 3.0 + it.i as f64;
            let rr = [c[0], dim(c[3]), dim(c[4]), dim(c[5])];
            if it.depth > 0.55 {
                icon(p, it.x, it.y - 1.0, 7.0, shaped(star_shape(0.44), star_size + 0.8 * it.depth, spin), &rr, 1.0, None);
            } else {
                icon(p, it.x, it.y - 1.0, 5.0, bitmap(STAR7, 1.0, false), &rr, 1.0, None);
            }
            p.px(it.x, it.y - 1.0, if far { c[5] } else { c[6] });
            p.glow(it.x, it.y - 1.0, 11.0, c[4], 0.24 + 0.3 * it.depth);
            p.glow(it.x, it.y - 1.0, 4.0, c[6], 0.3 * it.depth);
            // a flare as it sweeps past the front, nearest the eye
            let fr = js::exp(-js::pow(js::atan2(js::sin(it.th - PI / 2.0), js::cos(it.th - PI / 2.0)) / 0.32, 2.0));
            if !far && fr > 0.08 {
                flare(p, it.x, it.y - 1.0, 9.0 * fr, fr, &[c[3], c[4], c[5], c[6]]);
            }
        }
    }
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    draw1(p, t, o, true);
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 7);
    let a = o.actor().unwrap();
    draw1(p, t, o, false);
    // little twinkles popping round the ring
    cycle(t, D, o.num("twinkles") as usize, o.num("seed") + 3.0, |r: &Rng| r.range(0.25, 0.5), |age, life, r, _| {
        let th = r.range(0.0, TAU);
        let u = age / life;
        let x = js::cos(th) * a.w * r.range(0.45, 0.95);
        let y = a.y + 1.0 + js::sin(th) * 7.0 - r.range(0.0, 9.0);
        let arm = js::round(r.range(1.0, 2.6) * js::sin(PI * u));
        if arm < 1.0 {
            p.dot(x, y, c[6], js::sin(PI * u) * 1.4);
        }
        sparkle(p, x, y, arm, c[5], c[4], 0.35 * js::sin(PI * u));
    });
    p.glow(0.0, a.y + 1.0, 26.0, c[4], 0.13);
}
