// The banded after-images, the dotted speed lines with bright heads and the kicked-up dust are
// adapted from Sprite Fusion's open-source movement dash (https://www.spritefusion.com/pixel-art-vfx/movement),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{actor_box, color_at, shape, travel, travel_span};
use pixelfx::core::bounds::{self, glow_reach, halo_reach, rect, sweep};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 1.2;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Haste",
        desc: "Sped up: striped after-images stream out behind, speed lines whip past, dust kicks off the heels and the leading edge catches the wind. Faces right.",
        tags: &["status", "haste", "speed", "fast", "buff", "directional", "loop"],
        canvas: reach!(extent),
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
            "after_images_glow": 1,
            "speed_lines_glow": 1,
            "seed": 4
        }"##,
        controls: &[
            Control { key: "after", label: "After-images", group: "After-images", help: "Striped after-images trailing behind.", kind: ControlKind::Count { min: 1, max: 3 } },
            Control { key: "gap", label: "Image spacing", group: "After-images", help: "Gap between after-images, in pixels.", kind: ControlKind::Num { min: 8.0, max: 20.0, step: 1.0 } },
            Control::glow("after_images_glow", "After-images"),
            Control { key: "lines", label: "Back speed lines", group: "Speed lines", help: "Speed lines whipping past behind.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "lines_front", label: "Front speed lines", group: "Speed lines", help: "Speed lines whipping past in front.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "line_len", label: "Line length", group: "Speed lines", help: "How long the speed lines are.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.1 } },
            Control { key: "speed", label: "Line speed", group: "Speed lines", help: "How fast the speed lines streak.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.1 } },
            Control::glow("speed_lines_glow", "Speed lines"),
            Control { key: "puffs", label: "Dust puffs", group: "Dust", help: "Puffs kicked up off the heels.", kind: ControlKind::Count { min: 1, max: 24 } },
            Control { key: "palette", label: "Speed colours", group: "Colour", help: "Streak and after-image ramp, dark to light.", kind: ControlKind::Palette },
            Control { key: "dust", label: "Dust colour", group: "Colour", help: "Colour of the dust.", kind: ControlKind::Color },
        ],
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

// after-images jitter back by up to `AFTER_JITTER`; the smear off the trailing edge is `SMEAR.0 + floor(r * SMEAR.1)`
// long
const AFTER_JITTER: f64 = 1.6;
const SMEAR: (f64, f64) = (3.0, 6.0);
// dust puffs: life, feet (back, front), kick-back and kick-up speeds, drag and lift off the floor, size, swell as it ages
const PUFF_LIFE: (f64, f64) = (0.45, 0.7);
const PUFF_FOOT: (f64, f64) = (-7.0, 3.0);
const PUFF_V: (f64, f64) = (50.0, 100.0);
const PUFF_UP: (f64, f64) = (6.0, 18.0);
const PUFF_DRAG: f64 = 3.5;
const PUFF_LIFT: f64 = 1.5;
const PUFF_R: (f64, f64) = (2.6, 4.6);
const PUFF_SWELL: (f64, f64) = (0.6, 1.0);
// speed lines: life, margin of their height over the head and feet, length, start across, speed; front ones are shorter
const LINE_LIFE: (f64, f64) = (0.12, 0.26);
const LINE_Y: (f64, f64) = (2.0, 3.0);
const LINE_LEN: (f64, f64) = (10.0, 26.0);
const LINE_X: (f64, f64) = (-14.0, 4.0);
const LINE_V: (f64, f64) = (160.0, 240.0);
const LINE_FRONT: f64 = 0.7;
// the lights that have no pixels of their own, so the speed lines' glow scales them: off the back (offset, radius,
// strength), round the body (radius, strength, height), at the nose
const GLOW_TAIL: (f64, f64, f64) = (-6.0, 22.0, 0.16);
const GLOW_BODY: (f64, f64, f64) = (30.0, 0.16, 0.45);
const GLOW_NOSE: (f64, f64, f64) = (10.0, 0.12, 0.06);
// the emitting pixels that size the halo's reach (fitted to `check --extremes`): an after-image's outline and stripes, and a speed line
const AFTER_PX: f64 = 90.0;
const LINE_PX: f64 = 1.8;

// the body (it faces right), its after-images trailing left, the smear, dust puffs and speed lines, and the lights
fn extent(o: &Opts) -> Extent {
    let a = o.actor().unwrap();
    let back = o.num("after") * o.num("gap") + js::round(AFTER_JITTER);
    let (body, y) = (actor_box(a), [a.y, a.y + a.h]);
    let after = sweep(body, [-back, 0.0], [0.0; 2]);
    let smear = sweep(bounds::reach(0.0, 0.0, 0.0), [a.x - SMEAR.0 - SMEAR.1, a.x + a.w], y);
    // puffs kick back from a foot and up off the floor
    let (px, py) = (travel_span([-PUFF_V.1, -PUFF_V.0], 0.0, PUFF_DRAG, PUFF_LIFE.1), travel_span([PUFF_UP.0, PUFF_UP.1], 0.0, PUFF_DRAG, PUFF_LIFE.1));
    let r = PUFF_R.1 * (PUFF_SWELL.0 + PUFF_SWELL.1);
    let puffs = sweep(bounds::reach(0.0, 0.0, r), [PUFF_FOOT.0 + px[0], PUFF_FOOT.1 + px[1]], [-PUFF_LIFT - py[1], -PUFF_LIFT - py[0]]);
    // lines start over the body's height, stream back at up to `LINE_V` for their life, and run `len` forward
    let len = LINE_LEN.1 * o.num("line_len");
    let reach = LINE_V.1 * LINE_LIFE.1 * o.num("speed");
    let lines = rect([LINE_X.0 - reach - 1.0, LINE_X.1 + len + 1.0], [a.y + LINE_Y.0 - 1.0, a.y + a.h - LINE_Y.1 + 1.0]);
    let k = o.num("speed_lines_glow");
    body.union(after)
        .union(halo_reach(after, AFTER_PX * o.num("after"), o.num("after_images_glow")))
        .union(smear)
        .union(puffs)
        .union(lines)
        .union(halo_reach(lines, LINE_PX * (o.num("lines") + o.num("lines_front")), k))
        .union(glow_reach(GLOW_TAIL.0, a.y + a.h * 0.5, GLOW_TAIL.1, GLOW_TAIL.2 * k))
        .union(glow_reach(0.0, a.y + a.h * GLOW_BODY.2, GLOW_BODY.0, GLOW_BODY.1 * k))
        .union(glow_reach(a.x + a.w, a.y + a.h * 0.5, GLOW_NOSE.0, (GLOW_NOSE.1 + GLOW_NOSE.2) * k))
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
    p.glowing(o.num("after_images_glow"), |p| {
        for g in (1..=o.num("after") as usize).rev() {
            let gf = g as f64;
            let dx = -gf * gap - js::round(rand!(f2, g, 3) * AFTER_JITTER);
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
        }
    });
    // a smear streaming off the trailing edge
    for &[x, y, dir] in &s.side {
        if dir > 0.0 || (y + f2) % 3.0 != 0.0 {
            continue;
        }
        let len = SMEAR.0 + (rand!(y, f2, 5) * SMEAR.1).floor();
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
    cycle(t, D, o.num("puffs") as usize, seed + 5.0, |r: &Rng| r.range(PUFF_LIFE.0, PUFF_LIFE.1), |age, life, r, i| {
        let u = age / life;
        let foot = if i % 2 != 0 { PUFF_FOOT.0 } else { PUFF_FOOT.1 };
        let x = foot + travel(-r.range(PUFF_V.0, PUFF_V.1), 0.0, PUFF_DRAG, age);
        let y = -PUFF_LIFT - travel(r.range(PUFF_UP.0, PUFF_UP.1), 0.0, PUFF_DRAG, age);
        let rad = r.range(PUFF_R.0, PUFF_R.1) * (PUFF_SWELL.0 + PUFF_SWELL.1 * u);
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
    p.glowing(o.num("speed_lines_glow"), |p| {
        cycle(t, D, n, seed + if front { 9.0 } else { 7.0 }, |r: &Rng| r.range(LINE_LIFE.0, LINE_LIFE.1), |age, life, r, _| {
            let u = age / life;
            let y = a.y + r.range(LINE_Y.0, a.h - LINE_Y.1);
            let len = r.range(LINE_LEN.0, LINE_LEN.1) * len_k * (if front { LINE_FRONT } else { 1.0 });
            let x = r.range(LINE_X.0, LINE_X.1) - age * r.range(LINE_V.0, LINE_V.1) * speed;
            let mut d = 0.0;
            while d < len {
                if !(d > len * 0.45 && d % 2.0 != 0.0) {
                    p.dot(x + d, y, if d < 2.0 { c[6] } else if d < len * 0.4 { c[5] } else { c[3] }, (1.0 - d / len) * (1.0 - u) * (if front { 0.7 } else { 1.1 }));
                }
                d += 1.0;
            }
        });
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
    let k = o.num("speed_lines_glow");
    p.glow(GLOW_TAIL.0, a.y + a.h * 0.5, GLOW_TAIL.1, c[3], GLOW_TAIL.2 * k);
    p.glow(0.0, a.y + a.h * GLOW_BODY.2, GLOW_BODY.0, c[3], GLOW_BODY.1 * k);
    p.glow(a.x + a.w, a.y + a.h * 0.5, GLOW_NOSE.0, c[5], (GLOW_NOSE.1 + GLOW_NOSE.2 * js::sin((t / D) * TAU * 3.0)) * k);
}
