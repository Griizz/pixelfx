// The caustic light and the bubbles are adapted from Sprite Fusion's open-source bubbles
// (https://www.spritefusion.com/pixel-art-vfx/bubbles), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bubble, shift, Cells, Grid};
use pixelfx::core::bounds::{glow_radius, halo_reach, reach, rect, sweep};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Fish school",
        desc: "A school of fish holds station in two depth rows: bodies wag into swinging tails, one darts ahead now and then, bubbles rise and caustic light ripples over them.",
        tags: &["critter", "fish", "school", "sea", "underwater", "swim", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "dark",
        options: r##"{
            "palette": ["#0a1a2a", "#123552", "#1d5a7e", "#2f8aa8", "#62bccc", "#bfe8e6", "#f4fff8"],
            "stripe": ["#5a1e14", "#d8582a", "#ffa04a"],
            "beats": 12,
            "sway": 3,
            "dart": 8,
            "bubbles": 9,
            "caustics": 1,
            "rays": 1,
            "water_glow": 1,
            "seed": 1
        }"##,
        controls: &[
            Control { key: "beats", label: "Tail beats", group: "Fish", help: "Tail beats per loop; more is a faster wag.", kind: ControlKind::Count { min: 4, max: 24 } },
            Control { key: "sway", label: "Drift", group: "Fish", help: "How far each fish sways in the current.", kind: ControlKind::Num { min: 0.0, max: 8.0, step: 0.5 } },
            Control { key: "dart", label: "Dart distance", group: "Fish", help: "How far the one fish darts ahead.", kind: ControlKind::Num { min: 0.0, max: 24.0, step: 1.0 } },
            Control { key: "bubbles", label: "Bubbles", group: "Water", help: "Bubbles let go from their mouths.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "caustics", label: "Caustic light", group: "Water", help: "Strength of the rippling light lines.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "rays", label: "Light shafts", group: "Water", help: "Strength of the shafts slanting through the water.", kind: ControlKind::Num { min: 0.0, max: 4.0, step: 0.1 } },
            Control::glow("water_glow", "Water"),
            Control { key: "palette", label: "Fish palette", group: "Colour", help: "Body and water colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "stripe", label: "Stripe colours", group: "Colour", help: "Colours of the stripe down each side.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const D: f64 = 4.8;
const CELLS: Cells = Cells::new(-28.0, -12.0, 34, 24);
// the caustics cover this many cells either side of the origin in x and y; the shafts of light [x, width, phase]
// slant from -SHAFT_Y to SHAFT_Y in y and lean SHAFT_LEAN in x, swaying SHAFT_SWAY
const CAUSTIC: [i32; 2] = [66, 38];
const SHAFTS: [[f64; 3]; 3] = [[-30.0, 10.0, 0.0], [14.0, 7.0, 2.1], [44.0, 12.0, 4.0]];
const SHAFT_Y: f64 = 40.0;
const SHAFT_LEAN: [f64; 2] = [-12.0, 8.0];
const SHAFT_SWAY: f64 = 4.0;
// the glows over the water: (x, y, radius, strength)
const GLOWS: [[f64; 4]; 2] = [[0.0, -8.0, 74.0, 0.2], [-6.0, -18.0, 40.0, 0.1]];
// the emitting pixels one bubble adds to a block of the halo's cells, and the share of them alive at once
const BUBBLE_PX: f64 = 4.0;
const BUBBLE_ALIVE: f64 = 0.45;
// a fish bobs FISH_BOB in y; bubbles leave a mouth (1, -1) away, as big as BUBBLE_R times the fish, wobble to
// `BUBBLE_WOBBLE.0 + r * .1`, and are gone above BUBBLE_TOP
const FISH_BOB: f64 = 1.8;
const BUBBLE_R: [f64; 2] = [0.6, 1.6];
const BUBBLE_WOBBLE: [f64; 2] = [0.5, 0.7];
const BUBBLE_TOP: f64 = -38.0;

// the caustics, shafts and glows over the water; the school with its sway and the lunge, and the bubbles that rise
// from it with the light they throw
fn extent(o: &Opts) -> Extent {
    let (sway, lunge) = (o.num("sway"), o.num("dart"));
    let mut e = rect([-CAUSTIC[0] as f64, CAUSTIC[0] as f64], [-CAUSTIC[1] as f64, CAUSTIC[1] as f64]);
    for [x, y, r, k] in GLOWS {
        e = e.union(reach(x, y, glow_radius(r, k)));
    }
    let (mut x, mut y) = ([f64::MAX, f64::MIN], [f64::MAX, f64::MIN]);
    let mut size: f64 = 0.0;
    for f in &SCHOOL {
        x = [x[0].min(f.x - sway), x[1].max(f.x + sway + lunge)];
        y = [y[0].min(f.y - FISH_BOB), y[1].max(f.y + FISH_BOB)];
        size = size.max(f.s);
    }
    e = e.union(sweep(CELLS.extent(), [x[0], x[1]], [y[0], y[1]]).grow(0.5));
    // a bubble sways `BUBBLE_WOBBLE` of its radius round the mouth
    let r = BUBBLE_R[1] * size;
    let sway = BUBBLE_WOBBLE[0] + r * BUBBLE_WOBBLE[1];
    let bubbles = rect([x[0] + 1.0 - sway, x[1] + 1.0 + sway], [BUBBLE_TOP, y[1] - 1.0]).grow(r + 1.5);
    e = e.union(bubbles).union(halo_reach(bubbles, BUBBLE_PX * BUBBLE_ALIVE * o.num("bubbles"), o.num("water_glow")));
    for [x0, w, _] in SHAFTS {
        let sw = x0 + SHAFT_SWAY;
        e = e.union(rect([x0 - SHAFT_SWAY + SHAFT_LEAN[0], sw + SHAFT_LEAN[1]], [-SHAFT_Y, SHAFT_Y]).grow(w + 0.5));
    }
    e
}
// the school: [x, y, size, back row?, phase]
struct Fish {
    x: f64,
    y: f64,
    s: f64,
    back: bool,
    ph: f64,
}
const SCHOOL: [Fish; 7] = [
    Fish { x: -34.0, y: -16.0, s: 0.72, back: true, ph: 0.1 },
    Fish { x: 2.0, y: -20.0, s: 0.68, back: true, ph: 0.55 },
    Fish { x: 30.0, y: -10.0, s: 0.7, back: true, ph: 0.3 },
    Fish { x: -22.0, y: 4.0, s: 1.0, back: false, ph: 0.8 },
    Fish { x: 12.0, y: -4.0, s: 1.0, back: false, ph: 0.2 },
    Fish { x: -40.0, y: -2.0, s: 0.95, back: false, ph: 0.45 },
    Fish { x: 26.0, y: 14.0, s: 0.96, back: false, ph: 0.65 },
];

// one fish, its nose at (0, 0), facing right, its body trailing back to the left
#[allow(clippy::too_many_arguments)]
fn fish(g: &mut Grid, c: &[u32], sp: &[u32], s: f64, t: f64, ph: f64, dart: f64, base: f64) {
    g.clear();
    let l = 15.0 * s;
    let h = 8.0 * s;
    let beats = base + (if dart > 0.0 { 6.0 } else { 0.0 });
    let w = (t / D) * TAU * beats + ph * TAU;
    let amp = (1.3 + 1.2 * dart) * s;
    let bend = |u: f64| amp * js::pow(u, 1.8) * js::sin(w - 4.0 * u);
    let prof = |u: f64| if u < 0.3 { (u / 0.3).sqrt() } else { 1.0 - js::pow((u - 0.3) / 0.7, 1.5) * 0.72 };
    let hh = |u: f64| (h / 2.0) * prof(u);
    // body: dark back, lighter flank, silver belly; a stripe down the side; light rippling on its back
    g.shade(-l, -h, 0.0, h, |x, y, _| {
        let u = -x / l;
        let dy = y - bend(u);
        let hu = hh(u);
        if u < 0.0 || u > 1.0 || dy.abs() > hu {
            return 0;
        }
        let v = dy / hu;
        if v > -0.12 && v < 0.12 && u > 0.22 && u < 0.92 {
            return if u < 0.3 { sp[1] } else { sp[if v < 0.0 { 2 } else { 1 }] };
        }
        if v < -0.6 {
            return if u < 0.5 && v < -0.8 { c[3] } else { c[2] };
        }
        if v < -0.12 {
            return c[3];
        }
        if v < 0.5 {
            return c[4];
        }
        if v > 0.86 {
            c[4]
        } else {
            c[5]
        }
    });
    // the tail: a forked fin swinging off the end of the wave, lit along its upper lobe
    let tb = bend(1.0);
    let ta = js::atan(amp * 1.8 * 0.9 * js::cos(w - 4.0)) * 0.8;
    let tl = 6.0 * s;
    let hb = hh(1.0);
    let rot = |dx: f64, dy: f64| [-(l + dx * js::cos(ta) - dy * js::sin(ta)), tb + dx * js::sin(ta) + dy * js::cos(ta)];
    g.poly(
        &[rot(-0.5, -hb), rot(tl, -hb - 3.4 * s), rot(tl * 0.62, 0.0), rot(tl, hb + 3.4 * s), rot(-0.5, hb)],
        |_: f64, y: f64| if y < tb - 1.0 { c[4] } else { c[3] },
        0.88,
    );
    // the dorsal fin: swept back, ribbed; a pectoral fin paddling, the gill, the eye
    let d0 = 0.34;
    let d1 = 0.66;
    g.poly(
        &[[-d0 * l, bend(d0) - hh(d0) + 0.5], [-(d0 + 0.08) * l, bend(d0) - hh(d0) - 3.6 * s], [-d1 * l, bend(d1) - hh(d1) + 0.5]],
        |x: f64, _: f64| if js::round(x) % 2.0 != 0.0 { c[3] } else { c[4] },
        0.85,
    );
    let pf = js::sin(w * 0.5) * 1.2;
    g.set(-0.34 * l, bend(0.34) + 1.5 * s + pf * 0.3, c[4], 0.85, 0.0);
    g.set(-0.34 * l - 1.0, bend(0.34) + 2.0 * s + pf * 0.6, c[4], 0.85, 0.0);
    for y in -2..=1 {
        g.set(-0.26 * l, bend(0.26) + y as f64 * s, c[2], 1.0, 0.0);
    }
    let ex = -0.13 * l - 1.0;
    let ey = bend(0.13) - 0.25 * h;
    g.set(ex, ey, c[0], 1.0, 0.0);
    g.set(ex + 1.0, ey, c[0], 1.0, 0.0);
    g.set(ex, ey + 1.0, c[1], 1.0, 0.0);
    g.set(ex + 1.0, ey + 1.0, c[0], 1.0, 0.0);
    g.set(ex + 1.0, ey, c[6], 1.0, 0.0);
    g.outline(c[0], 1.0);
}

struct Place {
    x: f64,
    y: f64,
    dart: f64,
}
// where a fish is: holding station in the current, swaying; one darts ahead and drifts back once a loop
fn place(f: &Fish, i: usize, t: f64, sway: f64, lunge: f64) -> Place {
    let a = (t / D) * TAU;
    let dt = wrap(t - (i as f64 * 0.71 * D) % D, D);
    let dart = if i == 4 {
        if dt < 0.25 {
            ease::out_cubic(dt / 0.25)
        } else if dt < 1.6 {
            1.0 - ease::in_out_sine((dt - 0.25) / 1.35)
        } else {
            0.0
        }
    } else {
        0.0
    };
    Place {
        x: f.x + sway * js::sin(a + f.ph * TAU) + lunge * dart,
        y: f.y + FISH_BOB * js::sin(2.0 * a + f.ph * 5.0),
        dart: if i == 4 && dt < 0.6 { 1.0 - dt / 0.6 } else { 0.0 },
    }
}

// caustics: the light that comes down through rippling water, as bright crossing lines
fn caustics(p: &mut Painter, c: &[u32], t: f64, k: f64) {
    let a = (t / D) * TAU;
    for yi in -CAUSTIC[1]..CAUSTIC[1] {
        let y = yi as f64;
        for xi in -CAUSTIC[0]..CAUSTIC[0] {
            let x = xi as f64;
            let fall = clamp01(1.0 - (js::pow(x / 64.0, 2.0) + js::pow(y / 40.0, 2.0))) * (0.6 + 0.4 * clamp01(-y / 40.0 + 0.6));
            if fall <= 0.0 {
                continue;
            }
            let u = x * 0.16 + 1.9 * js::sin(y * 0.12 + a);
            let v = y * 0.19 + 1.9 * js::sin(x * 0.1 - a);
            let n1 = js::sin(u) + js::sin(v);
            let sh = 0.75 + 0.25 * js::sin(x * 0.05 - y * 0.04 + 2.0 * a);
            let f = js::max(0.0, 1.0 - n1.abs() * 5.0) * fall * sh;
            if f > 0.55 {
                p.light(x, y, c[4], 0.3 * k);
            } else if f > 0.25 {
                p.light(x, y, c[3], 0.14 * k);
            }
        }
    }
}

pub fn draw(p: &mut Painter, time: f64, o: &Opts) {
    let seed = o.num("seed");
    let t = shift(time, D, seed);
    let c = fit(&o.ramp("palette"), 7);
    let sp = fit(&o.ramp("stripe"), 3);
    let mut g = CELLS.grid();
    let (base, sway, lunge) = (o.num("beats"), o.num("sway"), o.num("dart"));
    // shafts of light slanting down through the water
    for [x0, w, ph] in SHAFTS {
        let sw = js::sin((t / D) * TAU + ph) * SHAFT_SWAY;
        p.glow_line(x0 + sw + SHAFT_LEAN[0], -SHAFT_Y, x0 + sw + SHAFT_LEAN[1], SHAFT_Y, w, c[4], 0.05 * o.num("rays"));
    }
    // the back row first, dimmed into the water; then the front row
    for back in [true, false] {
        for (i, f) in SCHOOL.iter().enumerate() {
            if f.back != back {
                continue;
            }
            let pl = place(f, i, t, sway, lunge);
            fish(&mut g, &c, &sp, f.s, t, f.ph, pl.dart, base);
            if back {
                g.recolor(|_, _, col, _, _| mix(col, c[1], 0.42));
            }
            g.draw(p, 1.0, pl.x, pl.y);
        }
    }
    // bubbles let go from their mouths now and then
    cycle(t, D, o.num("bubbles") as usize, seed * 13.0 + 1.0, |r: &Rng| r.range(1.6, 2.6), |age, l, r, i| {
        let f = &SCHOOL[i % SCHOOL.len()];
        let pl = place(f, i % SCHOOL.len(), wrap(t - age, D), sway, lunge);
        let rad = r.range(BUBBLE_R[0], BUBBLE_R[1]) * f.s;
        let ph = r.next() * TAU;
        let x = pl.x + 1.0 + js::sin(age * (4.0 + 2.0 / rad) + ph) * (BUBBLE_WOBBLE[0] + rad * BUBBLE_WOBBLE[1]);
        let y = pl.y - 1.0 - (16.0 + 12.0 * rad) * age;
        if y < BUBBLE_TOP {
            return;
        }
        p.glowing(o.num("water_glow"), |p| bubble(p, x, y, rad, [c[6], c[5], c[4], c[3]], js::min_n(&[1.0, age * 4.0, (l - age) * 3.0, (y - BUBBLE_TOP) / 4.0]), 0.0));
    });
    caustics(p, &c, t, o.num("caustics"));
    p.glow(GLOWS[0][0], GLOWS[0][1], GLOWS[0][2], c[2], GLOWS[0][3]);
    p.glow(GLOWS[1][0], GLOWS[1][1], GLOWS[1][2], c[3], GLOWS[1][3]);
}
