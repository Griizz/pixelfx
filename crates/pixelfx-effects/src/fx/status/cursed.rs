// The soft lit smoke puffs and the shaded, outlined skull are
// adapted from Sprite Fusion's open-source poison (https://www.spritefusion.com/pixel-art-vfx/poison),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{actor_box, bitmap, color_at, eyes, icon, icon_reach, shape, Shape};
use pixelfx::core::bounds::{self, box_reach, glow_reach, rect, sweep};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 2.4;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Cursed",
        desc: "Hexed: violet smoke rises off the body in winding trails, a dark stain creeps up from the feet with a glowing edge, the eyes burn, a skull glitches in overhead.",
        tags: &["status", "curse", "hex", "dark", "debuff", "shadow", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#0c0612", "#1f0f2e", "#3a1a55", "#5e2a85", "#8a3fc0", "#b86ef0", "#e0b0ff", "#ffffff"],
            "puffs": 18,
            "rise": 19,
            "sway": 4,
            "stain": 0.3,
            "skull": true,
            "eye_glow": 0.4,
            "seed": 9
        }"##,
        controls: &[
            Control { key: "puffs", label: "Smoke puffs", group: "Smoke", help: "Puffs in each smoke trail.", kind: ControlKind::Count { min: 6, max: 30 } },
            Control { key: "rise", label: "Smoke rise", group: "Smoke", help: "How fast the smoke climbs.", kind: ControlKind::Num { min: 10.0, max: 28.0, step: 1.0 } },
            Control { key: "sway", label: "Smoke sway", group: "Smoke", help: "How far the trails wind from side to side.", kind: ControlKind::Num { min: 0.0, max: 8.0, step: 0.5 } },
            Control { key: "stain", label: "Stain height", group: "Stain", help: "How far up the body the stain creeps.", kind: ControlKind::Num { min: 0.1, max: 0.6, step: 0.02 } },
            Control { key: "eye_glow", label: "Eye glow", group: "Eyes", help: "Glow of the burning eyes.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "skull", label: "Skull", group: "Skull", help: "Show the skull glitching in overhead.", kind: ControlKind::Flag },
            Control { key: "palette", label: "Curse colours", group: "Colour", help: "Violet ramp, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let hunch = pose! { turn: 1, crouch: 4, lean: 3, hy: 1, fx: -7, fy: -33, bx: 8, by: -33, ffx: -3, fbx: 4 };
    Act {
        on_body: true,
        poses: Some(vec![
            key(0.0, hunch.clone()),
            key(0.6, pose! { ..hunch, crouch: 5 }),
            key(1.2, pose! { ..hunch, lean: 2 }),
            key(1.8, pose! { ..hunch, crouch: 5 }),
            key(2.4, hunch),
        ]),
        ..Act::DEFAULT
    }
}

const SKULL: &[&str] = &[
    "...#####...",
    ".#########.",
    "###########",
    "##eee#eee##",
    "##eEe#eEe##",
    "##eee#eee##",
    "#####.#####",
    ".####.####.",
    "..#######..",
    "..#.#.#.#..",
    "...#####...",
];
// the skull's life in the loop: hidden, glitching in, hanging there, glitching out
const IN: f64 = 0.5;
const HOLD: f64 = 0.75;
const OUT: f64 = 1.85;
const GONE: f64 = 2.1;
// the stain's tide sways `TIDE_SWAY` about its height
const TIDE_SWAY: f64 = 0.12;
// the pool round the feet: wider than the feet by `POOL_PAD`, swaying `POOL_SWAY`, its shade `POOL_SHADE` further and
// `POOL_H` high; the stain's edge glow and the eyes' glow radius
const POOL_PAD: f64 = 7.0;
const POOL_SWAY: f64 = 2.0;
const POOL_SHADE: f64 = 6.0;
const POOL_H: f64 = 4.0;
const EDGE_GLOW: (f64, f64) = (4.0, 0.14);
const EYE_GLOW: f64 = 5.0;
// smoke trails: a puff lives `TRAIL_LIFE`, drifts `TRAIL_SIDE` out and `TRAIL_JITTER` about, lifts `TRAIL_LIFT` more as
// it ages; its radius `(.0 + .1 swell) * (.2 + .3 r)`, its disc `TRAIL_DISC` of it, its glow `TRAIL_GLOW`, fade (front, back)
const TRAIL_LIFE: f64 = 1.6;
const TRAIL_SIDE: f64 = 7.0;
const TRAIL_JITTER: f64 = 2.5;
const TRAIL_LIFT: f64 = 5.0;
const TRAIL_RAD: [f64; 4] = [1.3, 3.6, 0.7, 0.6];
const TRAIL_DISC: f64 = 1.08;
const TRAIL_GLOW: f64 = 1.6;
const TRAIL_K: (f64, f64) = (0.5, 0.62);
// the skull hangs `SKULL_DY` over the feet's top bobbing `SKULL_BOB`; its icon (ghosts, main) and glows: eyes (radius,
// strength, sideways), halo (radius, strength, glitch)
const SKULL_DY: f64 = 12.0;
const SKULL_BOB: f64 = 1.2;
const GHOST_DX: f64 = 2.0;
const SKULL_ICON: (f64, f64) = (7.0, 8.0);
const SKULL_EYES: (f64, f64, f64) = (5.0, 0.6, 3.0);
const SKULL_HALO: (f64, f64, f64) = (16.0, 0.24, 0.3);
// the glow at the stain's line, and the cold light round the body (radius, strength)
const TIDE_GLOW: (f64, f64) = (24.0, 0.2);
const BODY_GLOW: (f64, f64, f64) = (30.0, 0.12, 0.45);

// the body (stain, eyes), the pool round the feet, the smoke trails off the arms and chest, the skull overhead and the
// glows
fn extent(o: &Opts) -> Extent {
    let a = o.actor().unwrap();
    let (x, y) = ([a.x, a.x + a.w], [a.y, a.y + a.h]);
    // the pool sits on the feet's row, wider than it by `POOL_PAD` and a sway
    let [fl, fr] = shape(a).rows[shape(a).rows.len() - 1];
    let (cx, rx) = (a.x + (fl + fr + 1.0) / 2.0, (fr - fl) / 2.0 + POOL_PAD + POOL_SWAY);
    let mut e = actor_box(a).union(box_reach(cx - rx - POOL_SHADE, -POOL_H, cx + rx + POOL_SHADE, POOL_H + 1.0)).union(rect([cx - rx - 1.0, cx + rx + 2.0], [-1.0, 3.0]));
    // trails start at the body's edges down to its middle, and rise `rise` a second
    let swell = TRAIL_RAD[0] + TRAIL_RAD[1];
    let rad = swell * (TRAIL_RAD[2] + TRAIL_RAD[3]);
    let puff = bounds::reach(0.0, 0.0, rad * TRAIL_DISC).union(glow_reach(0.0, 0.0, rad * TRAIL_GLOW, 0.08 * TRAIL_K.1));
    let drift = TRAIL_SIDE + o.num("sway") + TRAIL_JITTER / 2.0;
    e = e.union(sweep(puff, [a.x - drift, a.x + a.w + 1.0 + drift], [a.y - o.num("rise") * TRAIL_LIFE - TRAIL_LIFT, a.y + 0.5 * a.h + 1.0]));
    e = e.union(sweep(glow_reach(0.0, 0.0, EDGE_GLOW.0, EDGE_GLOW.1), x, y));
    e = e.union(sweep(glow_reach(0.0, 0.0, EYE_GLOW, o.num("eye_glow")), x, y));
    if o.flag("skull") {
        let (sy, halo) = (a.y - SKULL_DY, SKULL_HALO.1 + SKULL_HALO.2);
        e = e.union(sweep(icon_reach(0.0, 0.0, SKULL_ICON.1).union(icon_reach(0.0, 0.0, SKULL_ICON.0).grow(GHOST_DX)), [0.0; 2], [sy - SKULL_BOB, sy + SKULL_BOB]));
        e = e.union(sweep(glow_reach(0.0, 0.0, SKULL_HALO.0, halo).union(glow_reach(SKULL_EYES.2, -1.0, SKULL_EYES.0, SKULL_EYES.1)).union(glow_reach(-SKULL_EYES.2, -1.0, SKULL_EYES.0, SKULL_EYES.1)), [0.0; 2], [sy - SKULL_BOB, sy + SKULL_BOB]));
    }
    let tide = [o.num("stain") - TIDE_SWAY, o.num("stain") + TIDE_SWAY];
    e = e.union(sweep(glow_reach(0.0, 0.0, TIDE_GLOW.0, TIDE_GLOW.1), [0.0; 2], [a.y + a.h * (1.0 - tide[1]), a.y + a.h * (1.0 - tide[0])]));
    e.union(glow_reach(0.0, a.y + a.h * 0.45, BODY_GLOW.0, BODY_GLOW.1))
}

// how high the stain has crept at column x (0 at the feet, 1 at the head)
fn tide(t: f64, base: f64) -> f64 {
    base + TIDE_SWAY * js::sin((t / D) * TAU)
}
fn reach(x: f64, t: f64, seed: f64, base: f64) -> f64 {
    tide(t, base) + 0.13 * tile_fbm(x * 0.35, (t / D) * 4.0, 0.0, 4.0, seed, 2.0)
}

// smoke trails: each rises from a spot on the body as a ribbon of soft puffs
#[allow(clippy::too_many_arguments)]
fn trails(p: &mut Painter, c: &[u32], a: &Actor, s: &Shape, t: f64, _seed: f64, front: bool, o: &Opts) {
    let spots = [[0.12, -1.0], [0.1, 1.0], [0.5, -1.0], [0.48, 1.0]];
    for (j, &[q, side]) in spots.iter().enumerate() {
        if (j % 2 == 0) != front {
            continue;
        }
        let my = js::round(s.h * q);
        let [l, r] = s.row(my).unwrap_or([0.0, 0.0]);
        let x0 = a.x + if side < 0.0 { l } else { r + 1.0 };
        let y0 = a.y + my;
        let life = TRAIL_LIFE;
        let n = o.num("puffs") as i32;
        let (rise, sway_amp) = (o.num("rise"), o.num("sway"));
        let jf = j as f64;
        for i in (0..n).rev() {
            let age = (((t - (i as f64 / n as f64) * D - jf * 0.37) % D) + D) % D;
            let tb = t - age;
            let u = age / life;
            if u >= 1.0 {
                continue;
            }
            let sway = js::sin((tb / D) * TAU * 2.0 + jf * 1.7) * sway_amp * js::min(1.0, u * 1.6);
            let x = x0 + side * u * TRAIL_SIDE + sway + (rand!(i, j, 71) - 0.5) * TRAIL_JITTER * u;
            let y = y0 - age * rise - TRAIL_LIFT * u * u;
            let rad = (TRAIL_RAD[0] + TRAIL_RAD[1] * (1.0 - js::pow(1.0 - u, 3.0))) * (TRAIL_RAD[2] + TRAIL_RAD[3] * rand!(i, j, 72));
            let k = smooth(0.0, 0.12, u) * (1.0 - smooth(0.45, 1.0, u)) * (if front { TRAIL_K.0 } else { TRAIL_K.1 });
            let col = mix(if rand!(i, j, 70) < 0.5 { c[4] } else { mix(c[4], c[3], 0.4) }, c[1], u * 0.85);
            p.disc(x, y, rad * TRAIL_DISC, col, k * 0.4);
            p.disc(x + rad * 0.05, y + rad * 0.08, rad * 0.76, col, k * 0.55);
            p.disc(x - rad * 0.22, y - rad * 0.3, rad * 0.48, mix(col, c[6], 0.25), k * 0.38 * (1.0 - u * 0.6));
            if i % 3 == 0 {
                p.glow(x, y, rad * TRAIL_GLOW, c[4], 0.08 * k);
            }
        }
    }
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let a = o.actor().unwrap();
    let s = shape(a);
    // the stain pooling round the feet, its rim glowing
    let [fl, fr] = s.rows[s.rows.len() - 1];
    let cx = a.x + (fl + fr + 1.0) / 2.0;
    let rx = (fr - fl) / 2.0 + POOL_PAD + POOL_SWAY * js::sin((t / D) * TAU);
    let mut x = (cx - rx - 1.0).floor();
    while x <= cx + rx + 1.0 {
        let q = (x + 0.5 - cx).abs() / rx;
        let n = rand!(x, 31);
        if q <= 1.0 + n * 0.12 {
            p.px(x, 0.0, if q > 0.8 { c[4] } else if n < 0.2 { c[3] } else { c[2] });
            if q < 0.85 {
                p.px(x, 1.0, c[1]);
            }
            if q < 0.55 && n < 0.7 {
                p.px(x, 2.0, c[1]);
            }
        }
        x += 1.0;
    }
    p.shade(cx - rx - POOL_SHADE, -4.0, cx + rx + POOL_SHADE, 5.0, |x, y, out| {
        let d = js::hypot((x - cx) / (rx + POOL_SHADE), y / POOL_H);
        if d < 1.0 {
            out.l = c[4];
            out.k = 0.2 * (1.0 - d) * (1.0 - d);
        }
        0
    });
    p.on(Layer::Front);
    trails(p, &c, a, &s, t, o.num("seed"), false, o);
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let a = o.actor().unwrap();
    let s = shape(a);
    let h = s.h;
    let seed = o.num("seed");
    let base = o.num("stain");
    // the stain on the body: everything below the creeping line drowned in violet, the line itself burning
    for &[mx, my] in &s.body {
        let col = color_at(a, mx, my);
        let up = 1.0 - (my + 0.5) / h;
        let lv = reach(mx, t, seed, base);
        if up > lv + 0.035 {
            continue;
        }
        let x = a.x + mx;
        let y = a.y + my;
        if up > lv - 0.02 {
            p.px(x, y, c[6]);
        } else if up > lv - 0.06 {
            p.px(x, y, c[4]);
        } else {
            p.px(x, y, mix(c[1], c[3], clamp(luma(col) * 1.6, 0.0, 1.0)));
        }
    }
    let mut mx = 0.0;
    while mx < s.w {
        let lv = reach(mx, t, seed, base);
        let my = ((1.0 - lv) * h).floor();
        if s.on(mx, my) {
            p.glow(a.x + mx, a.y + my, EDGE_GLOW.0, c[5], EDGE_GLOW.1);
        }
        mx += 1.0;
    }
    // the eyes burn
    for e in eyes(a) {
        for &[x, y] in &e.px {
            p.px(a.x + x, a.y + y, if y == e.y0 { c[7] } else { c[5] });
        }
        p.glow(a.x + (e.x0 + e.x1 + 1.0) / 2.0, a.y + (e.y0 + e.y1 + 1.0) / 2.0, EYE_GLOW, c[5], o.num("eye_glow"));
    }
    p.on(Layer::Front);
    trails(p, &c, a, &s, t, seed, true, o);
    // the skull glitches in, hangs there bobbing, and glitches out
    p.on(Layer::Base);
    if o.flag("skull") && (IN..GONE).contains(&t) {
        let glitch = if t < HOLD {
            1.0 - (t - IN) / (HOLD - IN)
        } else if t > OUT {
            (t - OUT) / (GONE - OUT)
        } else {
            0.0
        };
        let f = (t * 30.0).floor();
        let on = glitch < 0.15 || rand!(f, 3) > glitch * 0.6;
        let x = 0.0;
        let y = a.y - SKULL_DY + js::sin((t / D) * TAU * 2.0) * SKULL_BOB;
        if on {
            let skull = bitmap(SKULL, 1.0, false);
            let tear = |dx: f64, dy: f64| {
                let row = dy + 6.0;
                let shift = if glitch > 0.0 && rand!(f, js::i32(row) >> 1, 7) < glitch * 0.8 {
                    js::round((rand!(f, row, 9) - 0.5) * 6.0 * glitch)
                } else {
                    0.0
                };
                skull(dx - shift, dy)
            };
            if glitch > 0.0 {
                icon(p, x - GHOST_DX, y, SKULL_ICON.0, tear, &[0, c[2], c[2], c[3]], 0.7 * glitch, None);
                icon(p, x + GHOST_DX, y, SKULL_ICON.0, tear, &[0, c[6], c[6], c[6]], 0.5 * glitch, None);
            }
            icon(p, x, y, SKULL_ICON.1, tear, &[c[0], c[4], c[6], c[7]], 1.0, Some(&[('e', c[0]), ('E', c[7])]));
            p.glow(x - SKULL_EYES.2, y - 1.0, SKULL_EYES.0, c[5], SKULL_EYES.1);
            p.glow(x + SKULL_EYES.2, y - 1.0, SKULL_EYES.0, c[5], SKULL_EYES.1);
            p.glow(x, y, SKULL_HALO.0, c[4], SKULL_HALO.1 + SKULL_HALO.2 * glitch);
        }
        // scanlines fizzing as it comes and goes
        if glitch > 0.1 {
            for k in 0..3 {
                let ly = y - 5.0 + (rand!(f, k, 11) * 11.0).floor();
                let lx = js::round((rand!(f, k, 12) - 0.5) * 10.0);
                let len = 3.0 + (rand!(f, k, 13) * 8.0).floor();
                p.line(lx - len / 2.0, ly, lx + len / 2.0, ly, if k % 2 != 0 { c[6] } else { c[4] }, glitch);
            }
        }
    }
    p.glow(0.0, a.y + h * (1.0 - tide(t, base)), TIDE_GLOW.0, c[4], TIDE_GLOW.1);
    p.glow(0.0, a.y + h * BODY_GLOW.2, BODY_GLOW.0, c[3], BODY_GLOW.1);
}
