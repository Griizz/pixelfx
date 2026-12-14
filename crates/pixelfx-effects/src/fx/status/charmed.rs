// The shaded, outlined hearts are
// adapted from Sprite Fusion's open-source heal (https://www.spritefusion.com/pixel-art-vfx/heal),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{actor_box, bitmap, eyes, heart_shape, icon, icon_reach, shaped, sparkle_reach};
use pixelfx::core::bounds::{ellipse_reach, glow_reach, halo_reach, rect, sweep};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 2.4;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Charmed",
        desc: "Smitten: a big heart beats over the head, throwing a ring and a flush of light with every beat, little hearts float up, the eyes go pink and the cheeks blush.",
        tags: &["status", "charm", "love", "hearts", "debuff", "loop"],
        canvas: reach!(extent),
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
            "big_heart_glow": 1,
            "floating_hearts_glow": 1,
            "seed": 8
        }"##,
        controls: &[
            Control { key: "size", label: "Heart size", group: "Big heart", help: "Size of the beating heart over the head.", kind: ControlKind::Num { min: 3.0, max: 7.0, step: 0.2 } },
            Control { key: "pulse", label: "Beat pulse", group: "Big heart", help: "How much the heart swells on each beat.", kind: ControlKind::Num { min: 0.0, max: 0.5, step: 0.02 } },
            Control { key: "twinkles", label: "Twinkles", group: "Big heart", help: "Sparkles round the big heart.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control::glow("big_heart_glow", "Big heart"),
            Control { key: "hearts", label: "Little hearts", group: "Floating hearts", help: "Little hearts floating up per cycle.", kind: ControlKind::Count { min: 3, max: 24 } },
            Control { key: "big_hearts", label: "Big hearts share", group: "Floating hearts", help: "Fraction of the little hearts that are the larger kind.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control::glow("floating_hearts_glow", "Floating hearts"),
            Control { key: "palette", label: "Heart colours", group: "Colour", help: "Pink ramp, dark to light.", kind: ControlKind::Palette },
        ],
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
// the heartbeat peaks at 1.00003 (a lub at 0.04); the dub adds nothing there
const THUMP_MAX: f64 = 1.01;
// the light behind the head (no pixels of its own, so the big heart's glow scales it), `BACK_DY` over the feet's top:
// radius `.0 + .1 th`, strength `.2 + .3 th`
const BACK_DY: f64 = 8.0;
const BACK_GLOW: [f64; 4] = [26.0, 8.0, 0.16, 0.22];
// little hearts: life, sideways start and sway, start height and rise speed, icon size
const HEART_LIFE: (f64, f64) = (1.3, 1.9);
const HEART_X: (f64, f64) = (4.0, 15.0);
const HEART_SWAY: f64 = 2.2;
const HEART_Y: (f64, f64) = (8.0, 30.0);
const HEART_RISE: (f64, f64) = (14.0, 22.0);
const HEART_ICON: f64 = 4.0;
// the emitting pixels that size the halo's reach (fitted to `check --extremes`): a little heart, and the big heart with its ring,
// sparkle and twinkles
const HEART_PX: f64 = 5.0;
const BIG_PX: f64 = 75.0;
// a heart pops into a twinkle of this arm
const POP_ARM: f64 = 2.0;
// the big heart `BIG_DY` over the feet's top: its ring grows to `RING.0 + RING.1` sizes, icon size
const BIG_DY: f64 = 10.0;
const RING: (f64, f64) = (1.25, 1.3);
const BIG_ICON: f64 = 9.0;
// the sparkle off its right lobe: offsets (of its size) and arm
const BIG_SPARK: [f64; 3] = [0.9, 0.8, 3.0];
// twinkles round it: life, distance, squash and arm
const TWINKLE_LIFE: (f64, f64) = (0.3, 0.5);
const TWINKLE_D: (f64, f64) = (8.0, 15.0);
const TWINKLE_SQUASH: f64 = 0.8;
const TWINKLE_ARM: f64 = 1.6;

// the body (eyes and cheeks), the light behind the head, the floating hearts, and the big heart with its ring
// and twinkles; a heart is a unit shape out to 1.05 wide and from 0.87 up to 1 down
fn extent(o: &Opts) -> Extent {
    let a = o.actor().unwrap();
    let size = o.num("size");
    let s = size * (1.0 + o.num("pulse") * THUMP_MAX);
    let (hx, hy) = (0.0, a.y - BIG_DY);
    let ring = size * (RING.0 + RING.1);
    let heart = |r: f64| rect([-1.05 * r - 1.5, 1.05 * r + 1.5], [-0.87 * r - 1.5, r + 1.5]);
    let (px, py) = ([-(HEART_X.1 + HEART_SWAY), HEART_X.1 + HEART_SWAY], [a.y + HEART_Y.0 - HEART_RISE.1 * HEART_LIFE.1, a.y + HEART_Y.1]);
    let little = icon_reach(0.0, 0.0, HEART_ICON).union(sparkle_reach(0.0, 0.0, POP_ARM));
    let twinkle = ellipse_reach(hx, hy, TWINKLE_D.1, TWINKLE_D.1 * TWINKLE_SQUASH).plus(sparkle_reach(0.0, 0.0, js::round(TWINKLE_ARM)));
    let hearts = sweep(little, px, py);
    let big = heart(ring)
        .translate(hx, hy)
        .union(icon_reach(hx, hy, BIG_ICON).intersect(heart(s).translate(hx, hy)))
        .union(sparkle_reach(hx + s * BIG_SPARK[0], hy - s * BIG_SPARK[1], BIG_SPARK[2]))
        .union(twinkle);
    let back = o.num("big_heart_glow");
    actor_box(a)
        .union(glow_reach(0.0, a.y - BACK_DY, BACK_GLOW[0] + BACK_GLOW[1] * THUMP_MAX, (BACK_GLOW[2] + BACK_GLOW[3] * THUMP_MAX) * back))
        .union(hearts)
        .union(halo_reach(hearts, HEART_PX * o.num("hearts"), o.num("floating_hearts_glow")))
        .union(big)
        .union(halo_reach(big, BIG_PX, back))
}

// little hearts drifting up (half of them behind the character)
fn hearts(p: &mut Painter, c: &[u32], a: &Actor, t: f64, seed: f64, back: bool, o: &Opts) {
    let (n, big_share) = (o.num("hearts") as usize, o.num("big_hearts"));
    let h5 = bitmap(HEART5, 1.0, false);
    let h7 = bitmap(HEART7, 1.0, false);
    p.glowing(o.num("floating_hearts_glow"), |p| {
        cycle(t, D, n, seed + 4.0, |r: &Rng| r.range(HEART_LIFE.0, HEART_LIFE.1), |age, life, r, i| {
            if (i % 3 == 0) != back {
                return;
            }
            let u = age / life;
            let side = if r.next() < 0.5 { -1.0 } else { 1.0 };
            let ph = r.range(0.0, TAU);
            let big = r.next() < big_share;
            let x = side * r.range(HEART_X.0, HEART_X.1) + js::sin(age * 4.0 + ph) * HEART_SWAY;
            let y0 = a.y + r.range(HEART_Y.0, HEART_Y.1);
            let y = y0 - age * r.range(HEART_RISE.0, HEART_RISE.1);
            let k = js::min(1.0, u * 6.0);
            if u > 0.88 {
                // it pops into a twinkle
                let q = (u - 0.88) / 0.12;
                sparkle(p, x, y, js::round(POP_ARM * (1.0 - q)), c[5], c[4], 0.0);
                return;
            }
            let rr = if back { [c[0], c[1], c[2], c[3]] } else { [c[0], c[2], c[3], c[4]] };
            icon(p, x, y, HEART_ICON, if big { &h7 } else { &h5 }, &rr, k, None);
            if !back {
                p.px(x - if big { 2.0 } else { 1.0 }, y - 1.0, c[6]);
            }
        });
    });
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 7);
    let a = o.actor().unwrap();
    let ph = ((t % BEAT) + BEAT) % BEAT;
    let th = thump(ph);
    p.glow(0.0, a.y - BACK_DY, BACK_GLOW[0] + BACK_GLOW[1] * th, c[3], (BACK_GLOW[2] + BACK_GLOW[3] * th) * o.num("big_heart_glow"));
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
    let hy = a.y - BIG_DY;
    let size = o.num("size");
    let s = size * (1.0 + o.num("pulse") * th);
    p.glowing(o.num("big_heart_glow"), |p| {
        // a heart-shaped ring thrown off with each beat
        for [t0, kk] in [[0.04, 1.0], [0.26, 0.6]] {
            let u = (ph - t0) / 0.5;
            if u < 0.0 || u > 1.0 {
                continue;
            }
            let s1 = size * (RING.0 + RING.1 * u);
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
        icon(p, hx, hy, BIG_ICON, shaped(heart_shape, s, 0.0), &[c[0], c[2], c[3], c[4]], 1.0, None);
        // a glint on the left lobe
        p.px(hx - js::round(s * 0.55), hy - js::round(s * 0.45), c[6]);
        p.px(hx - js::round(s * 0.55) + 1.0, hy - js::round(s * 0.45), c[5]);
        p.px(hx - js::round(s * 0.55), hy - js::round(s * 0.45) + 1.0, c[5]);
        if th > 0.5 {
            sparkle(p, hx + s * BIG_SPARK[0], hy - s * BIG_SPARK[1], js::round(BIG_SPARK[2] * th), c[5], c[4], 0.0);
        }
        // twinkles round the heart
        cycle(t, D, o.num("twinkles") as usize, seed + 2.0, |r: &Rng| r.range(TWINKLE_LIFE.0, TWINKLE_LIFE.1), |age, life, r, _| {
            let an = r.range(0.0, TAU);
            let d = r.range(TWINKLE_D.0, TWINKLE_D.1);
            let u = age / life;
            sparkle(p, hx + js::cos(an) * d, hy + js::sin(an) * d * TWINKLE_SQUASH, js::round(TWINKLE_ARM * js::sin(PI * u)), c[5], c[4], 0.0);
        });
    });
}
