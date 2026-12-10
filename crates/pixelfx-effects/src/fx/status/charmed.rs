// The shaded, outlined hearts are
// adapted from Sprite Fusion's open-source heal (https://www.spritefusion.com/pixel-art-vfx/heal),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bitmap, eyes, heart_shape, icon, shaped};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 2.4;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Charmed",
        desc: "Smitten: a big heart beats over the head, throwing a ring and a flush of light with every beat, little hearts float up, the eyes go pink and the cheeks blush.",
        tags: &["status", "charm", "love", "hearts", "debuff", "loop"],
        size: [60.0, 76.0],
        origin: [30.0, 68.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#3a0a1e", "#7a1238", "#c4245a", "#f04e86", "#ff8ab0", "#ffc8da", "#ffffff"],
            "size": 5.6,
            "pulse": 0.24,
            "hearts": 12,
            "big_hearts": 0.3,
            "twinkles": 8,
            "seed": 8
        }"##,
        controls: &[
            Control { key: "size", label: "Heart size", group: "Big heart", help: "Size of the beating heart over the head.", kind: ControlKind::Num { min: 3.0, max: 7.0, step: 0.2 } },
            Control { key: "pulse", label: "Beat pulse", group: "Big heart", help: "How much the heart swells on each beat.", kind: ControlKind::Num { min: 0.0, max: 0.5, step: 0.02 } },
            Control { key: "twinkles", label: "Twinkles", group: "Big heart", help: "Sparkles round the big heart.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "hearts", label: "Little hearts", group: "Floating hearts", help: "Little hearts floating up per cycle.", kind: ControlKind::Count { min: 3, max: 24 } },
            Control { key: "big_hearts", label: "Big hearts share", group: "Floating hearts", help: "Fraction of the little hearts that are the larger kind.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "palette", label: "Heart colours", group: "Colour", help: "Pink ramp, dark to light.", kind: ControlKind::Palette },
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
    let swoon = pose! { turn: 1.1, fx: -2, fy: -28, bx: 2, by: -28, armsFront: true, ffx: -3, fbx: 4 };
    Act {
        on_body: true,
        poses: Some(vec![
            key(0.0, pose! { ..swoon, lean: -2 }),
            key(0.6, pose! { ..swoon, lean: 0, crouch: 1 }),
            key(1.2, pose! { ..swoon, lean: 2 }),
            key(1.8, pose! { ..swoon, lean: 0, crouch: 1 }),
            key(2.4, pose! { ..swoon, lean: -2 }),
        ]),
        ..Act::DEFAULT
    }
}

const BEAT: f64 = D / 2.0;
const HEART5: &[&str] = &[".#.#.", "#####", "#####", ".###.", "..#.."];
const HEART7: &[&str] = &[".##.##.", "#######", "#######", ".#####.", "..###..", "...#..."];
// a heartbeat: a strong lub and a softer dub
fn thump(ph: f64) -> f64 {
    js::exp(-js::pow((ph - 0.04) / 0.07, 2.0)) + 0.6 * js::exp(-js::pow((ph - 0.26) / 0.07, 2.0))
}

// little hearts drifting up (half of them behind the character)
fn hearts(p: &mut Painter, c: &[u32], a: &Actor, t: f64, seed: f64, back: bool, o: &Opts) {
    let (n, big_share) = (o.num("hearts") as usize, o.num("big_hearts"));
    let h5 = bitmap(HEART5, 1.0, false);
    let h7 = bitmap(HEART7, 1.0, false);
    cycle(t, D, n, seed + 4.0, |r: &Rng| r.range(1.3, 1.9), |age, life, r, i| {
        if (i % 3 == 0) != back {
            return;
        }
        let u = age / life;
        let side = if r.next() < 0.5 { -1.0 } else { 1.0 };
        let ph = r.range(0.0, TAU);
        let big = r.next() < big_share;
        let x = side * r.range(4.0, 15.0) + js::sin(age * 4.0 + ph) * 2.2;
        let y0 = a.y + r.range(8.0, 30.0);
        let y = y0 - age * r.range(14.0, 22.0);
        let k = js::min(1.0, u * 6.0);
        if u > 0.88 {
            // it pops into a twinkle
            let q = (u - 0.88) / 0.12;
            sparkle(p, x, y, js::round(2.0 * (1.0 - q)), c[5], c[4], 0.4 * (1.0 - q));
            return;
        }
        let rr = if back { [c[0], c[1], c[2], c[3]] } else { [c[0], c[2], c[3], c[4]] };
        icon(p, x, y, 4.0, if big { &h7 } else { &h5 }, &rr, k, None);
        if !back {
            p.px(x - if big { 2.0 } else { 1.0 }, y - 1.0, c[6]);
        }
        p.glow(x, y, 6.0, c[3], (if back { 0.12 } else { 0.22 }) * k);
    });
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 7);
    let a = o.actor().unwrap();
    let ph = ((t % BEAT) + BEAT) % BEAT;
    let th = thump(ph);
    p.glow(0.0, a.y - 8.0, 26.0 + 8.0 * th, c[3], 0.16 + 0.22 * th);
    hearts(p, &c, a, t, o.num("seed"), true, o);
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 7);
    let a = o.actor().unwrap();
    let ph = ((t % BEAT) + BEAT) % BEAT;
    let th = thump(ph);
    // lovestruck: pink eyes with a bright catchlight, flushed cheeks
    for e in eyes(a) {
        for &[x, y] in &e.px {
            p.px(a.x + x, a.y + y, if y == e.y0 { c[3] } else { c[2] });
        }
        p.px(a.x + e.x0, a.y + e.y0 + 1.0, c[6]);
        let blush = mix(e.skin, c[3], 0.55);
        let out = if e.x0 < a.w / 2.0 { -1.0 } else { 1.0 };
        let bx = if out < 0.0 { e.x0 - 1.0 } else { e.x1 };
        p.px(a.x + bx, a.y + e.y1 + 1.0, blush);
        p.px(a.x + bx + 1.0, a.y + e.y1 + 1.0, blush);
    }
    let seed = o.num("seed");
    hearts(p, &c, a, t, seed, false, o);
    // the big heart, beating
    let hx = 0.0;
    let hy = a.y - 10.0;
    let size = o.num("size");
    let s = size * (1.0 + o.num("pulse") * th);
    // a heart-shaped ring thrown off with each beat
    for [t0, kk] in [[0.04, 1.0], [0.26, 0.6]] {
        let u = (ph - t0) / 0.5;
        if u < 0.0 || u > 1.0 {
            continue;
        }
        let s1 = size * (1.25 + 1.3 * u);
        let outer = shaped(heart_shape, s1, 0.0);
        let inner = shaped(heart_shape, s1 - 1.3, 0.0);
        let e = (s1 * 1.2).ceil() + 1.0;
        let mut dy = -e;
        while dy <= e {
            let mut dx = -e;
            while dx <= e {
                if outer(dx, dy) != '\0' && inner(dx, dy) == '\0' {
                    p.dot(hx + dx, hy + dy, if u < 0.3 { c[5] } else { c[4] }, (1.0 - u) * kk * 1.3);
                }
                dx += 1.0;
            }
            dy += 1.0;
        }
    }
    icon(p, hx, hy, 9.0, shaped(heart_shape, s, 0.0), &[c[0], c[2], c[3], c[4]], 1.0, None);
    // a glint on the left lobe
    p.px(hx - js::round(s * 0.55), hy - js::round(s * 0.45), c[6]);
    p.px(hx - js::round(s * 0.55) + 1.0, hy - js::round(s * 0.45), c[5]);
    p.px(hx - js::round(s * 0.55), hy - js::round(s * 0.45) + 1.0, c[5]);
    p.glow(hx, hy, 12.0 + 6.0 * th, c[4], 0.3 + 0.4 * th);
    if th > 0.5 {
        sparkle(p, hx + s * 0.9, hy - s * 0.8, js::round(3.0 * th), c[5], c[4], 0.4 * th);
    }
    // twinkles round the heart
    cycle(t, D, o.num("twinkles") as usize, seed + 2.0, |r: &Rng| r.range(0.3, 0.5), |age, life, r, _| {
        let an = r.range(0.0, TAU);
        let d = r.range(8.0, 15.0);
        let u = age / life;
        sparkle(p, hx + js::cos(an) * d, hy + js::sin(an) * d * 0.8, js::round(1.6 * js::sin(PI * u)), c[5], c[4], 0.3 * js::sin(PI * u));
    });
}
