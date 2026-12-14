// The shaded, outlined icons and the twinkles are
// adapted from Sprite Fusion's open-source heal (https://www.spritefusion.com/pixel-art-vfx/heal),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bitmap, icon, icon_reach, shaped, sparkle_reach, star_shape};
use pixelfx::core::bounds::{self, ellipse_reach, glow_reach, halo_reach, sweep};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 2.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Stunned",
        desc: "Seeing stars: three spinning stars and two little birds circle the head on a tilted ring, ducking behind it and sweeping round in front, trailing glitter.",
        tags: &["status", "stun", "dizzy", "daze", "stars", "birds", "debuff", "loop"],
        canvas: reach!(extent),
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
            "stars_glow": 1,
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
            Control::glow("stars_glow", "Stars"),
            Control { key: "palette", label: "Star colours", group: "Colour", help: "Gold ramp, dark to light.", kind: ControlKind::Palette },
            Control { key: "birds", label: "Bird colours", group: "Colour", help: "Bird ramp, dark to light.", kind: ControlKind::Palette },
            Control { key: "beak", label: "Beak colour", group: "Colour", help: "Colour of the beaks.", kind: ControlKind::Color },
        ],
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

// the ring's height over the head's top; stars and glitter sit `LIFT` above the ring, birds `BIRD.1` with a bob of
// `BIRD.2`; a star's icon (near, far) and flare length
const RING_DY: f64 = 2.0;
const LIFT: f64 = 1.0;
const BIRD: (f64, f64, f64) = (7.0, 3.0, 0.7);
const STAR_ICON: (f64, f64) = (7.0, 5.0);
const FLARE_L: f64 = 9.0;
// twinkles: across (parts of the width), height over the head's top, the ring's depth they ride, how far up they start,
// arm; the light round the head (no pixels of its own, so the stars' glow scales it: radius, strength, height)
const TWINKLE_X: (f64, f64) = (0.45, 0.95);
const TWINKLE_Y: (f64, f64, f64) = (1.0, 7.0, 9.0);
const TWINKLE_ARM: (f64, f64) = (1.0, 2.6);
const HEAD_GLOW: (f64, f64, f64) = (26.0, 0.13, 1.0);
// the emitting pixels that size the halo's reach (fitted to `check --extremes`): a star with its glitter and flare, a twinkle
const STAR_PX: f64 = 10.0;
const TWINKLE_PX: f64 = 0.3;

// the ring of stars and birds round the head with its glitter, the twinkles and the light
fn extent(o: &Opts) -> Extent {
    let a = o.actor().unwrap();
    let (rx, ry, cy) = (a.w * o.num("ring_w"), o.num("ring_tilt"), a.y + RING_DY);
    // a star's icon and flare, and a bird's icon, ride the ring
    let star = icon_reach(0.0, 0.0, STAR_ICON.0.max(STAR_ICON.1)).union(bounds::reach(0.0, 0.0, FLARE_L));
    let stars = sweep(star, [-rx, rx], [cy - ry - LIFT, cy + ry - LIFT]);
    let birds = sweep(icon_reach(0.0, 0.0, BIRD.0), [-rx, rx], [cy - ry - BIRD.1 - BIRD.2, cy + ry - BIRD.1 + BIRD.2]);
    let glitter = ellipse_reach(0.0, cy - LIFT, rx, ry).grow(1.0);
    // twinkles
    let arm = js::round(TWINKLE_ARM.1);
    let tx = a.w * TWINKLE_X.1;
    let twinkles = sweep(sparkle_reach(0.0, 0.0, arm), [-tx, tx], [a.y + TWINKLE_Y.0 - TWINKLE_Y.1 - TWINKLE_Y.2, a.y + TWINKLE_Y.0 + TWINKLE_Y.1]);
    let glow = o.num("stars_glow");
    let lit = stars.union(glitter);
    stars
        .union(birds)
        .union(glitter)
        .union(halo_reach(lit, STAR_PX * (o.num("items") / 2.0).ceil(), glow))
        .union(twinkles)
        .union(halo_reach(twinkles, TWINKLE_PX * o.num("twinkles"), glow))
        .union(glow_reach(0.0, a.y + HEAD_GLOW.2, HEAD_GLOW.0, HEAD_GLOW.1 * glow))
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
    let cy = a.y + RING_DY;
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
    // (the stars and their glitter throw light, the birds do not)
    p.glowing(o.num("stars_glow"), |p| {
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
                    let y = it.cy - LIFT + js::sin(th) * it.ry;
                    if (js::sin(th) >= 0.0) == far || rand!(it.i, k, (((t / D) * turns + kf * 0.37) * 9.0).floor()) < 0.25 {
                        continue;
                    }
                    p.dot(x, y, dim(if k < 4 { c[6] } else if k < 8 { c[5] } else { c[4] }), 1.1 - kf / 13.0);
                }
            }
            if it.bird {
                let up = (t * 8.0 + it.i as f64 * 0.5).floor() % 2.0 == 0.0;
                let bob = js::sin((t / D) * TAU * 4.0 + it.i as f64) * BIRD.2;
                let flip = it.near;
                let ins = move |dx: f64, dy: f64| if flip { bird(up, -dx, dy) } else { bird(up, dx, dy) };
                let paint = [('e', bd[0]), ('b', dim(o.color("beak"))), ('w', dim(bd[1]))];
                p.glowing(0.0, |p| icon(p, it.x, it.y - BIRD.1 + bob, BIRD.0, ins, &[bd[0], dim(bd[1]), dim(bd[2]), dim(bd[3])], 1.0, Some(&paint)));
            } else {
                let spin = (t / D) * TAU * 3.0 + it.i as f64;
                let rr = [c[0], dim(c[3]), dim(c[4]), dim(c[5])];
                if it.depth > 0.55 {
                    icon(p, it.x, it.y - LIFT, STAR_ICON.0, shaped(star_shape(0.44), star_size + 0.8 * it.depth, spin), &rr, 1.0, None);
                } else {
                    icon(p, it.x, it.y - LIFT, STAR_ICON.1, bitmap(STAR7, 1.0, false), &rr, 1.0, None);
                }
                p.px(it.x, it.y - LIFT, if far { c[5] } else { c[6] });
                // a flare as it sweeps past the front, nearest the eye
                let fr = js::exp(-js::pow(js::atan2(js::sin(it.th - PI / 2.0), js::cos(it.th - PI / 2.0)) / 0.32, 2.0));
                if !far && fr > 0.08 {
                    flare(p, it.x, it.y - LIFT, FLARE_L * fr, fr, &[c[3], c[4], c[5], c[6]]);
                }
            }
        }
    });
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    draw1(p, t, o, true);
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 7);
    let a = o.actor().unwrap();
    draw1(p, t, o, false);
    // little twinkles popping round the ring
    p.glowing(o.num("stars_glow"), |p| {
        cycle(t, D, o.num("twinkles") as usize, o.num("seed") + 3.0, |r: &Rng| r.range(0.25, 0.5), |age, life, r, _| {
            let th = r.range(0.0, TAU);
            let u = age / life;
            let x = js::cos(th) * a.w * r.range(TWINKLE_X.0, TWINKLE_X.1);
            let y = a.y + TWINKLE_Y.0 + js::sin(th) * TWINKLE_Y.1 - r.range(0.0, TWINKLE_Y.2);
            let arm = js::round(r.range(TWINKLE_ARM.0, TWINKLE_ARM.1) * js::sin(PI * u));
            if arm < 1.0 {
                p.dot(x, y, c[6], js::sin(PI * u) * 1.4);
            }
            sparkle(p, x, y, arm, c[5], c[4], 0.0);
        });
    });
    p.glow(0.0, a.y + HEAD_GLOW.2, HEAD_GLOW.0, c[4], HEAD_GLOW.1 * o.num("stars_glow"));
}
