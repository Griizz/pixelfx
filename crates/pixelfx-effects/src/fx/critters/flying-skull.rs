// The fire (nested flame tongues with leaps and flicker, licks, flame puffs cooling to smoke, wandering embers,
// layered warm light) is adapted from Sprite Fusion's open-source fire
// (https://www.spritefusion.com/pixel-art-vfx/fire), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bounce, fire_puff, lnoise, shadow, shift, tongue, tongue_reach, Cells, Grid, Swarm};
use pixelfx::core::bounds::{flown, halo_reach, rect, sweep};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Flying skull",
        desc: "A cracked bone skull bobs in the air, jaw chattering, eyes burning, a fire roaring off its crown that sheds flame puffs, embers and smoke and throws warm light.",
        tags: &["critter", "skull", "undead", "fire", "flying", "monster", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "bone": ["#1a1114", "#3e2b2a", "#6b5144", "#9e8467", "#cdb892", "#efe2bf", "#fffaea"],
            "hover": 40,
            "floor": true,
            "puffs": 40,
            "licks": 18,
            "embers": 24,
            "smoke": 15,
            "breath": 9,
            "skull_glow": 1,
            "fire_glow": 1,
            "sparks_glow": 1,
            "seed": 1
        }"##,
        controls: &[
            Control { key: "hover", label: "Hover height", group: "Skull", help: "How high the skull floats above the floor.", kind: ControlKind::Num { min: 24.0, max: 60.0, step: 1.0 } },
            Control { key: "floor", label: "Floor shadow", group: "Skull", help: "Draw its shadow and the lit floor below.", kind: ControlKind::Flag },
            Control::glow("skull_glow", "Skull"),
            Control { key: "puffs", label: "Flame puffs", group: "Fire", help: "Bright puffs shed off the flame tips.", kind: ControlKind::Count { min: 0, max: 100 } },
            Control { key: "licks", label: "Flame licks", group: "Fire", help: "Little blobs of flame breaking away.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "breath", label: "Fire breath", group: "Fire", help: "Puffs of flame breathed out when the jaw gapes.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control::glow("fire_glow", "Fire"),
            Control { key: "smoke", label: "Smoke puffs", group: "Smoke", help: "Smoke rising off the fire.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "embers", label: "Embers", group: "Sparks", help: "Embers wandering up and cooling.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control::glow("sparks_glow", "Sparks"),
            Control { key: "palette", label: "Fire palette", group: "Colour", help: "Fire colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "bone", label: "Bone palette", group: "Colour", help: "Bone colours, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const D: f64 = 2.4;
const CELLS: Cells = Cells::new(-14.0, -20.0, 28, 40);
// the skull sways SWAY (x, y) round its hover, and the fire leans and stretches with its speed over LEAN_PER and
// STRETCH_PER; a tongue flickers FLICK, leaps over LEAP.0 by LEAP.1 and wobbles WOBBLE of its height; a lick bends it
// LICK.0 (noise) + LICK.1 of its height + up to LICK.2 off its root
const SWAY: [f64; 2] = [3.0, 3.0];
const LEAN_PER: f64 = 60.0;
const STRETCH_PER: f64 = 90.0;
const FLICK: [f64; 3] = [0.74, 0.16, 0.1];
const LEAP: [f64; 2] = [0.55, 1.6];
const WOBBLE: f64 = 0.25;
const LICK: [f64; 3] = [2.0, 0.9, 2.0];
// the emitting pixels that can sit in one block of the halo's cells: the eyes', the flames' (tongues, puffs, licks), an
// ember's and a skipping spark's; the glows on the floor span FLOOR_SPAN, FLOOR_GLOW wide
const EYES_PX: f64 = 12.0;
const FIRE_PX: f64 = 350.0;
const EMBER_PX: f64 = 1.4;
const SPARK_PX: f64 = 9.0;
const FLOOR_SPAN: f64 = 30.0;
const FLOOR_GLOW: f64 = 20.0;
// the breath: x spread, drop below the skull, speed, life, gravity, drag, size
const BREATH_X: f64 = 3.0;
const BREATH_DROP: f64 = 11.0;
const BREATH_VX: f64 = 22.0;
const BREATH_VY: [f64; 2] = [40.0, 75.0];
const BREATH_LIFE: [f64; 2] = [0.25, 0.45];
const BREATH_G: f64 = -70.0;
const BREATH_DRAG: f64 = 3.5;
const BREATH_SIZE: [f64; 2] = [1.1, 2.0];
// smoke: x spread, height above the skull and spread of it, speed, life, gravity, drag, sway, size
const SMOKE_X: f64 = 6.0;
const SMOKE_UP: [f64; 2] = [22.0, 8.0];
const SMOKE_VX: f64 = 5.0;
const SMOKE_VY: [f64; 2] = [16.0, 26.0];
const SMOKE_LIFE: [f64; 2] = [1.7, 2.5];
const SMOKE_G: f64 = -12.0;
const SMOKE_DRAG: f64 = 1.2;
const SMOKE_SWAY: f64 = 3.0;
const SMOKE_SIZE: [f64; 2] = [2.8, 4.4];
// flame puffs: they leave an ellipse of (x, y) PUFF_R round PUFF_UP above the skull, at an angle off the top of
// PUFF_FWD or off the side in PUFF_SIDE, lifted PUFF_LIFT; speed, life, gravity, drag, wiggle, size
const PUFF_R: [f64; 2] = [10.5, 10.0];
const PUFF_UP: f64 = 6.0;
const PUFF_SIDE: [f64; 2] = [0.9, 1.45];
const PUFF_FWD: f64 = 0.8;
const PUFF_LIFT: [f64; 2] = [2.0, 10.0];
const PUFF_VX: [f64; 2] = [6.0, 6.0];
const PUFF_VY: [f64; 2] = [18.0, 34.0];
const PUFF_LIFE: [f64; 2] = [0.18, 0.36];
const PUFF_G: f64 = -95.0;
const PUFF_DRAG: f64 = 3.2;
const PUFF_WIGGLE: f64 = 0.8;
const PUFF_SIZE: [f64; 2] = [1.0, 2.2];
// licks: x spread, rise above the crown (and of the spread), x drift and rise a second, life, size
const LICK_X: f64 = 10.0;
const LICK_UP: [f64; 2] = [4.0, 16.0];
const LICK_DRIFT: f64 = 3.0;
const LICK_RISE: [f64; 2] = [12.0, 20.0];
const LICK_LIFE: f64 = 0.26;
const LICK_R: [f64; 2] = [0.9, 1.7];
// embers: x spread, height above the skull, speed, life, gravity, drag, sway
const EMBER_X: f64 = 11.0;
const EMBER_UP: [f64; 2] = [6.0, 24.0];
const EMBER_VX: f64 = 22.0;
const EMBER_VY: [f64; 2] = [25.0, 70.0];
const EMBER_LIFE: [f64; 2] = [1.0, 2.4];
const EMBER_G: f64 = -20.0;
const EMBER_DRAG: f64 = 1.6;
const EMBER_SWAY: f64 = 4.0;
// sparks that skip along the floor: x spread, height above the skull, speed, life, gravity, floor
const SPARK_X: f64 = 6.0;
const SPARK_UP: [f64; 2] = [10.0, 18.0];
const SPARK_VX: f64 = 28.0;
const SPARK_VY: [f64; 2] = [50.0, 110.0];
const SPARK_LIFE: [f64; 2] = [0.9, 1.4];
const SPARK_G: f64 = 430.0;
const SPARK_FLOOR: f64 = -0.5;

// the skull with the fire on its crown where its sway takes them, and the light of its eyes and flames; the particles it
// sheds from anywhere on that sway; the floor glows
fn extent(o: &Opts) -> Extent {
    let (hover, seed) = (o.num("hover"), o.num("seed"));
    let (px, py) = ([-SWAY[0], SWAY[0]], [-hover - SWAY[1], -hover + SWAY[1]]);
    let (rx, ry) = ([js::round(px[0]), js::round(px[1])], [js::round(py[0]), js::round(py[1])]);
    // the fastest it moves, and what that makes of the lean and stretch
    let lean = clamp(SWAY[0] * TAU / D / LEAN_PER, 0.0, 0.8);
    let stretch = clamp(2.0 * SWAY[1] * TAU / D / STRETCH_PER, 0.0, 0.45);
    let tall = (1.0 + WOBBLE + (1.0 - LEAP[0]) * LEAP[1]) * (0.9 + 0.1 * (FLICK[0] + FLICK[1] + FLICK[2]));
    let skull = CELLS.extent();
    let mut flames = Extent::ZERO;
    for q in crown(seed) {
        let h = q.h * tall;
        // back tongues sit on the crown, front ones a little lower; the lick bends the tip (front ones by 0.6)
        let (base, bend) = if q.front { (top_y(q.x) + 1.5, 0.6) } else { (q.y.unwrap_or_else(|| top_y(q.x) + 3.0), 1.0) };
        let sx = (LICK[0] + lean * h * LICK[1] + LICK[2]) * bend;
        flames = flames.union(tongue_reach(q.x, base, h * (1.0 + stretch), q.w, sx));
    }
    let (sg, fg, kg) = (o.num("skull_glow"), o.num("fire_glow"), o.num("sparks_glow"));
    let mut e = sweep(skull, rx, ry).union(halo_reach(sweep(skull, rx, ry), EYES_PX, sg));
    flames = sweep(flames, rx, ry);
    if o.flag("floor") {
        e = e.union(rect([-FLOOR_SPAN - SWAY[0], FLOOR_SPAN + SWAY[0]], [-1.0, -1.0]).grow(FLOOR_GLOW + 0.5));
        let sparks = flown([px[0] - SPARK_X, px[1] + SPARK_X], [py[0] - SPARK_UP[1], py[1] - SPARK_UP[0]], [-SPARK_VX, SPARK_VX], [-SPARK_VY[1], -SPARK_VY[0]], SPARK_G, 0.0, SPARK_LIFE[1]);
        // they stop at the floor; a spark's line trails 9 behind its head
        let skip = Extent { b: sparks.b.min(SPARK_FLOOR), ..sparks }.grow(9.5);
        e = e.union(skip).union(halo_reach(skip, SPARK_PX * 5.0, kg));
    }
    let smoke = flown([px[0] - SMOKE_X, px[1] + SMOKE_X], [py[0] - SMOKE_UP[0] - SMOKE_UP[1], py[1] - SMOKE_UP[0]], [-SMOKE_VX, SMOKE_VX], [-SMOKE_VY[1], -SMOKE_VY[0]], SMOKE_G, SMOKE_DRAG, SMOKE_LIFE[1]);
    e = e.union(smoke.grow(SMOKE_SWAY * SMOKE_LIFE[1] + SMOKE_SIZE[1] * 1.6 * 1.05 + 0.5));
    let (side, fwd) = (js::sin(PUFF_SIDE[1]), js::cos(PUFF_SIDE[1]));
    let vx = PUFF_VX[0] + PUFF_VX[1] * side;
    let puffs = flown([px[0] - side * PUFF_R[0], px[1] + side * PUFF_R[0]], [py[0] - PUFF_UP - PUFF_R[1] - PUFF_LIFT[1], py[1] - PUFF_UP - fwd * PUFF_R[1]], [-vx, vx], [-PUFF_VY[1], -PUFF_VY[0]], PUFF_G, PUFF_DRAG, PUFF_LIFE[1]);
    // a puff's discs reach about twice its size
    flames = flames.union(puffs.grow(PUFF_WIGGLE + PUFF_SIZE[1] * 1.9 + 1.5));
    let licks = rect(
        [px[0] - LICK_X - LICK_DRIFT * LICK_LIFE, px[1] + LICK_X + LICK_DRIFT * LICK_LIFE],
        [py[0] + top_y(0.0) - LICK_UP[1] - LICK_RISE[1] * LICK_LIFE, py[1] + top_y(LICK_X)],
    );
    flames = flames.union(licks.grow(LICK_R[1] + 1.1));
    let embers = flown([px[0] - EMBER_X, px[1] + EMBER_X], [py[0] - EMBER_UP[1], py[1] - EMBER_UP[0]], [-EMBER_VX, EMBER_VX], [-EMBER_VY[1], -EMBER_VY[0]], EMBER_G, EMBER_DRAG, EMBER_LIFE[1]);
    // an ember is a pixel (or two)
    let embers = embers.grow(EMBER_SWAY + 2.5);
    e = e.union(embers).union(halo_reach(embers, EMBER_PX * o.num("embers"), kg));
    if o.num("breath") >= 1.0 {
        let breath = flown([px[0] - BREATH_X, px[1] + BREATH_X], [py[0] + BREATH_DROP, py[1] + BREATH_DROP], [-BREATH_VX, BREATH_VX], BREATH_VY, BREATH_G, BREATH_DRAG, BREATH_LIFE[1]);
        flames = flames.union(breath.grow(BREATH_SIZE[1] * 1.9 + 1.5));
    }
    e.union(flames).union(halo_reach(flames, FIRE_PX, fg))
}

struct At {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
}
// where the skull is at loop time t: a slow figure-eight bob, and its velocity (for the flames to trail)
fn at(t: f64, hover: f64) -> At {
    let a = (t / D) * TAU;
    At {
        x: SWAY[0] * js::sin(a),
        y: -hover + SWAY[1] * js::sin(2.0 * a + 0.5),
        vx: (SWAY[0] * TAU * js::cos(a)) / D,
        vy: (2.0 * SWAY[1] * TAU * js::cos(2.0 * a + 0.5)) / D,
    }
}
// the jaw: two bursts of chatter a loop, a wide gape at the end of the second
fn jaw(t: f64) -> f64 {
    let ch = js::max(0.0, js::sin((t / D) * TAU * 22.0));
    let b1 = burst(t, 0.15, 0.75);
    let b2 = burst(t, 1.3, 1.95);
    let gape = burst(t, 1.95, 2.3);
    js::round(js::max(ch * 2.4 * js::max(b1, b2), gape * 3.4))
}
fn burst(t: f64, a: f64, b: f64) -> f64 {
    if t <= a || t >= b {
        0.0
    } else {
        js::pow(js::sin(PI * ((t - a) / (b - a))), 0.5)
    }
}
fn flick(t: f64) -> f64 {
    FLICK[0] + FLICK[1] * lnoise(t, D, 18.0, 0.0, 1.0) + FLICK[2] * lnoise(t, D, 46.0, 0.0, 2.0)
}

// the skull's shape, centered on (0, 0): a cranium, cheekbones narrowing to the upper jaw
fn in_cranium(x: f64, y: f64) -> bool {
    js::pow(x / 11.0, 2.0) + js::pow((y + 6.0) / 10.5, 2.0) <= 1.0
}
fn in_face(x: f64, y: f64) -> bool {
    (-3.0..=6.5).contains(&y) && x.abs() <= lerp(10.2, 7.2, (y + 3.0) / 9.5)
}
fn in_skull(x: f64, y: f64) -> bool {
    in_cranium(x, y) || in_face(x, y)
}
fn brow_y(x: f64) -> f64 {
    -6.6 + (8.5 - x.abs()) * 0.3
}
fn in_socket(x: f64, y: f64) -> bool {
    js::pow((x.abs() - 5.1) / 3.3, 2.0) + js::pow((y + 2.9) / 3.3, 2.0) <= 1.0 && y > brow_y(x)
}
const NOSE: [[f64; 2]; 8] = [[-1.0, 1.0], [0.0, 1.0], [-2.0, 2.0], [-1.0, 2.0], [0.0, 2.0], [1.0, 2.0], [-2.0, 3.0], [1.0, 3.0]];
const CRACK: [[f64; 2]; 8] = [[4.0, -16.0], [4.0, -15.0], [5.0, -14.0], [5.0, -13.0], [4.0, -12.0], [5.0, -11.0], [6.0, -10.0], [6.0, -9.0]];
fn top_y(x: f64) -> f64 {
    -6.0 - 10.5 * js::max(0.0, 1.0 - js::pow(x / 11.0, 2.0)).sqrt()
}

fn skull(g: &mut Grid, b: &[u32], f: &[u32], open: f64) {
    let socket = hex("#120a0c");
    let warm = mix(b[6], f[6], 0.45);
    let rim = mix(b[5], f[5], 0.3);
    let lx = -4.0;
    let ly = -15.0;
    let lit = |x: f64, y: f64, k: f64| in_skull(lx + (x - lx) / k, ly + (y - ly) / k);
    g.clear();
    g.shade(-12.0, -17.0, 12.0, 8.0, |x, y, _| {
        if !in_skull(x, y) {
            return 0;
        }
        let mut c = if lit(x, y, 0.45) {
            b[5]
        } else if lit(x, y, 0.74) {
            b[4]
        } else {
            b[3]
        };
        // temples pinch in behind the sockets
        if x.abs() > 8.2 && y > -7.0 && y < -1.0 {
            c = if x < 0.0 { b[3] } else { b[2] };
        }
        if !in_skull(x + 2.0, y + 2.2) || (x > 0.0 && !in_skull(x + 2.6, y)) {
            c = b[2];
        }
        if !in_skull(x + 1.0, y + 1.2) && y > 2.0 {
            c = b[1];
        }
        // the crown catches the fire
        if !in_skull(x, y - 1.5) {
            c = if x.abs() < 7.0 { warm } else { rim };
        } else if !in_skull(x, y - 2.5) && x.abs() < 6.0 {
            c = rim;
        }
        // under the brow, the bone drops into shadow
        if y > brow_y(x) - 1.2 && y < brow_y(x) + 0.4 && x.abs() > 1.6 && x.abs() < 8.6 {
            c = if x < 0.0 { b[4] } else { b[3] };
        }
        // cheekbones
        if x.abs() > 6.2 && x.abs() < 9.2 && y > 0.0 && y < 2.0 {
            c = if x < 0.0 { b[5] } else { b[3] };
        }
        // the upper teeth
        if y > 6.0 {
            if x.abs() > 6.4 {
                return 0;
            }
            let cx = x.floor();
            let gap = cx == -6.0 || cx == -3.0 || cx == 2.0 || cx == 5.0;
            c = if gap {
                b[1]
            } else if y < 7.0 {
                if x < 0.0 {
                    b[5]
                } else {
                    b[4]
                }
            } else if cx == -1.0 || cx == 0.0 {
                b[3]
            } else {
                b[4]
            };
        }
        c
    });
    // sockets: dark hollows with an ember glow catching their lower rim
    g.shade(-9.0, -7.0, 9.0, 1.0, |x, y, _| {
        if !in_socket(x, y) {
            return 0;
        }
        if !in_socket(x, y + 1.3) {
            return mix(b[2], f[4], 0.55);
        }
        socket
    });
    for [x, y] in NOSE {
        g.set(x, y, if y == 3.0 { b[1] } else { socket }, 1.0, 0.0);
    }
    g.set(-1.0, 3.0, b[2], 1.0, 0.0);
    g.set(0.0, 3.0, b[2], 1.0, 0.0);
    for [x, y] in CRACK {
        g.set(x, y, b[1], 1.0, 0.0);
        g.set(x - 1.0, y, b[5], 1.0, 0.0);
    }
    g.set(7.0, -7.0, b[1], 1.0, 0.0);
    g.set(8.0, -6.0, b[1], 1.0, 0.0);
    // the jaw hangs below: rami up the sides, a row of teeth, the chin
    let jy = 8.0 + open;
    g.shade(-8.0, 4.0, 8.0, jy + 6.0, |x, y, _| {
        let ax = x.abs();
        if ax > 6.6 && ax < 8.1 && y > 4.0 && y < jy + 2.0 {
            return if x < 0.0 { b[3] } else { b[2] };
        }
        if y < jy || y > jy + 5.5 {
            return 0;
        }
        let v = y - jy;
        let hw = 7.4 - v * 0.45 - (if v > 4.0 { (v - 4.0) * 1.2 } else { 0.0 });
        if ax > hw {
            return 0;
        }
        if v < 1.5 {
            if ax > 6.0 {
                return if x < 0.0 { b[4] } else { b[3] };
            }
            let cx = x.floor();
            let gap = cx == -5.0 || cx == -2.0 || cx == 1.0 || cx == 4.0;
            return if gap {
                b[1]
            } else if v < 1.0 {
                b[5]
            } else {
                b[4]
            };
        }
        if !in_jaw(x + 1.6, y + 1.6, jy) {
            b[1]
        } else if v < 2.5 {
            if x < 0.0 {
                b[4]
            } else {
                b[3]
            }
        } else {
            b[3]
        }
    });
    if open > 0.0 {
        let mut y = 8.0;
        while y < jy {
            for x in -6..=5 {
                g.set(x as f64, y, if y == jy - 1.0 { mix(socket, f[3], 0.5) } else { socket }, 1.0, 0.0);
            }
            y += 1.0;
        }
    }
    let edge = mix(b[0], f[1], 0.75);
    g.outline(|_: f64, _: f64, _: f64, ny: f64| if ny < 0.0 { edge } else { b[0] }, 1.0);
}
fn in_jaw(x: f64, y: f64, jy: f64) -> bool {
    let v = y - jy;
    let hw = 7.4 - v * 0.45 - (if v > 4.0 { (v - 4.0) * 1.2 } else { 0.0 });
    (0.0..=5.5).contains(&v) && x.abs() <= hw
}

struct Tongue {
    x: f64,
    y: Option<f64>,
    h: f64,
    w: f64,
    n: f64,
    front: bool,
}
// the tongues of fire on the crown: one every 2 px, tallest in the middle, leaping now and then
fn crown(seed: f64) -> Vec<Tongue> {
    let mut out = Vec::new();
    let mut x = -10.0;
    while x <= 10.0 {
        out.push(Tongue { x, y: None, h: 13.0 + 13.0 * (1.0 - js::pow(x / 11.0, 2.0)), w: 2.3 + rand!(x + 20.0, seed, 3) * 0.8, n: 37.0 + x * 3.0 + seed * 11.0, front: false });
        x += 2.0;
    }
    // and up the temples
    for s in [-1.0, 1.0] {
        out.push(Tongue { x: s * 11.0, y: Some(-5.0), h: 10.0, w: 1.8, n: 61.0 + s * 13.0 + seed * 5.0, front: false });
    }
    let mut x = -5.0;
    while x <= 5.0 {
        out.push(Tongue { x, y: None, h: 5.0 + 3.0 * rand!(x * 4.0 + 20.0, seed, 5), w: 1.6, n: 91.0 + x * 5.0 + seed * 7.0, front: true });
        x += 2.5;
    }
    out
}
fn height(f: &Tongue, t: f64, k: f64) -> f64 {
    let leap = js::max(0.0, lnoise(t, D, 6.0, f.n * 3.1, 70.0) - LEAP[0]) * LEAP[1];
    (f.h + WOBBLE * f.h * lnoise(t, D, 8.0, f.n * 1.7, 5.0) + f.h * leap) * (0.9 + 0.1 * k)
}

pub fn draw(p: &mut Painter, time: f64, o: &Opts) {
    let seed = o.num("seed");
    let hover = o.num("hover");
    let t = shift(time, D, seed);
    let f = fit(&o.ramp("palette"), 9);
    let heat: Vec<u32> = f.iter().rev().copied().collect();
    let b = fit(&o.ramp("bone"), 7);
    let s = at(t, hover);
    let k = flick(t);
    let lean = clamp(-s.vx / LEAN_PER, -0.8, 0.8);
    let stretch = clamp(s.vy / STRETCH_PER, -0.3, 0.45);
    let mut tongues = crown(seed);
    tongues.sort_by(|a, b| (b.x.abs() - a.x.abs()).partial_cmp(&0.0).unwrap());
    let x = js::round(s.x);
    let y = js::round(s.y);
    let lick = |q: &Tongue| lnoise(t, D, 5.0, q.n, 40.0) * LICK[0] + lean * height(q, t, k) * LICK[1] - clamp(q.x * 0.25, -LICK[2], LICK[2]);
    let (sg, fg) = (o.num("skull_glow"), o.num("fire_glow"));
    // the fire behind: tall tongues off the back of the crown
    p.glowing(fg, |p| {
    for li in 0..4 {
        for q in &tongues {
            if !q.front {
                let ty = q.y.unwrap_or_else(|| top_y(q.x) + 3.0);
                tongue(p, x + q.x, y + ty, height(q, t, k) * (1.0 + stretch), q.w * (1.0 - 0.25 * lean.abs()), lick(q), t, D, q.n, &heat, li as f64);
            }
        }
    }
    });
    // embers and flame puffs behind it
    particles(p, t, o, &heat, &f, true);
    let mut g = CELLS.grid();
    skull(&mut g, &b, &f, jaw(t));
    g.draw(p, 1.0, x, y);
    // the burning eyes
    for sd in [-1.0, 1.0] {
        let ex = x + sd * 5.1 - 0.5;
        let ey = y - 2.4;
        let fl = 0.75 + 0.25 * lnoise(t, D, 30.0, sd * 9.0, 12.0);
        p.glowing(sg * fl, |p| {
            p.px(ex, ey, heat[0]);
            p.px(ex + 1.0, ey, heat[1]);
            p.px(ex, ey + 1.0, heat[2]);
            p.px(ex + 1.0, ey + 1.0, heat[3]);
            if fl > 0.8 {
                p.px(ex, ey - 1.0, heat[3]);
                p.px(ex + 1.0, ey - 1.0, heat[5]);
            }
        });
    }
    // fire in the mouth when it gapes, and a gout of flame breathed out
    let open = jaw(t);
    if open > 0.0 {
        p.glow(x, y + 8.0 + open * 0.5, 4.0 + open * 2.0, f[5], 0.25 * open * fg);
    }
    p.glowing(fg, |p| {
    for i in 0..o.num("breath") as usize {
        let r = rng!(seed, i, 21);
        let born = 1.98 + i as f64 * 0.03;
        let age = wrap(t - born, D);
        let l = r.range(BREATH_LIFE[0], BREATH_LIFE[1]);
        if age >= l {
            continue;
        }
        let s0 = at(born, hover);
        let fx0 = s0.x + r.range(-BREATH_X, BREATH_X);
        let fvx = r.range(-BREATH_VX, BREATH_VX);
        let fvy = r.range(BREATH_VY[0], BREATH_VY[1]);
        let [px, py] = fly(fx0, s0.y + BREATH_DROP, fvx, fvy, age, BREATH_G, BREATH_DRAG);
        let size = r.range(BREATH_SIZE[0], BREATH_SIZE[1]);
        let sd = r.next() * 100.0;
        fire_puff(p, px, py, 1.0 - age / l, size, sd, &heat);
    }
    // the front flames, over the crown
    for li in 0..4 {
        for q in &tongues {
            if q.front {
                tongue(p, x + q.x, y + top_y(q.x) + 1.5, height(q, t, k) * (1.0 + stretch), q.w, lick(q) * 0.6, t, D, q.n, &heat, li as f64);
            }
        }
    }
    });
    particles(p, t, o, &heat, &f, false);
}

// flame puffs off the tongue tips that cool into smoke, licks of flame breaking away, embers wandering up
fn particles(p: &mut Painter, t: f64, o: &Opts, heat: &[u32], f: &[u32], back: bool) {
    let seed = o.num("seed");
    let hover = o.num("hover");
    let mut sw = Swarm::new();
    sw.begin(t);
    sw.ps.sparks = vec![f[7], f[6], f[4], f[2]];
    if back {
        // smoke from the tips, born where the skull was
        cycle(t, D, o.num("smoke") as usize, seed * 7.0 + 1.0, |r: &Rng| r.range(SMOKE_LIFE[0], SMOKE_LIFE[1]), |age, l, r, _| {
            let s0 = at(wrap(t - age, D), hover);
            let x0 = s0.x + r.range(-SMOKE_X, SMOKE_X);
            let y0 = s0.y - SMOKE_UP[0] - r.range(0.0, SMOKE_UP[1]);
            let vx = r.range(-SMOKE_VX, SMOKE_VX);
            let vy = -r.range(SMOKE_VY[0], SMOKE_VY[1]);
            let [x, y] = fly(x0, y0, vx, vy, age, SMOKE_G, SMOKE_DRAG);
            let xs = x + js::sin(age * 1.3 + r.next() * 6.0) * SMOKE_SWAY * age;
            let size = r.range(SMOKE_SIZE[0], SMOKE_SIZE[1]);
            sw.add(P::SMOKE, xs, y, 0.0, 0.0, age, l, mix(hex("#5b5566"), f[2], 0.3), size, PF::BIG, 0.0);
        });
        sw.draw(p, None);
        return;
    }
    let fg = o.num("fire_glow");
    sw.ps.glow[P::EMBER as usize] = o.num("sparks_glow");
    sw.ps.glow[P::SPARK as usize] = o.num("sparks_glow");
    // flame puffs: bright, fast, cooling down the ramp as they rise
    p.glowing(fg, |p| cycle(t, D, o.num("puffs") as usize, seed * 7.0 + 2.0, |r: &Rng| r.range(PUFF_LIFE[0], PUFF_LIFE[1]), |age, l, r, _| {
        let s0 = at(wrap(t - age, D), hover);
        let side = r.chance(0.3);
        let a = if side { r.sign() * r.range(PUFF_SIDE[0], PUFF_SIDE[1]) } else { r.range(-PUFF_FWD, PUFF_FWD) };
        let x0 = s0.x + js::sin(a) * PUFF_R[0];
        let y0 = s0.y - PUFF_UP - js::cos(a) * PUFF_R[1] - (if side { 0.0 } else { r.range(PUFF_LIFT[0], PUFF_LIFT[1]) });
        let vx = r.range(-PUFF_VX[0], PUFF_VX[0]) + js::sin(a) * PUFF_VX[1];
        let vy = -r.range(PUFF_VY[0], PUFF_VY[1]);
        let [x, y] = fly(x0, y0, vx, vy, age, PUFF_G, PUFF_DRAG);
        let xs = x + js::sin(age * 17.0 + r.next() * 6.0) * PUFF_WIGGLE;
        let size = r.range(PUFF_SIZE[0], PUFF_SIZE[1]);
        let sd = r.next() * 100.0;
        fire_puff(p, xs, y, 1.0 - age / l, size, sd, heat);
    }));
    // licks: little blobs of flame breaking off the tips
    p.glowing(fg, |p| cycle(t, D, o.num("licks") as usize, seed * 7.0 + 3.0, LICK_LIFE, |age, l, r, _| {
        let s0 = at(wrap(t - age, D), hover);
        let fx = r.range(-LICK_X, LICK_X);
        let x0 = s0.x + fx;
        let y0 = s0.y + top_y(fx) - r.range(LICK_UP[0], LICK_UP[1]) * (1.0 - fx.abs() / 14.0);
        let kk = 1.0 - age / l;
        let x = x0 + r.range(-LICK_DRIFT, LICK_DRIFT) * age;
        let y = y0 - r.range(LICK_RISE[0], LICK_RISE[1]) * age;
        let rr = r.range(LICK_R[0], LICK_R[1]) * (0.4 + 0.6 * kk);
        p.circle(x, y, rr + 0.6, if kk > 0.5 { heat[5] } else { heat[6] }, 1.0);
        if kk > 0.35 {
            p.circle(x, y - 0.3, rr * 0.6, if kk > 0.7 { heat[2] } else { heat[4] }, 1.0);
        }
    }));
    // embers wander up and cool
    cycle(t, D, o.num("embers") as usize, seed * 7.0 + 4.0, |r: &Rng| r.range(EMBER_LIFE[0], EMBER_LIFE[1]), |age, l, r, _| {
        let s0 = at(wrap(t - age, D), hover);
        let x0 = s0.x + r.range(-EMBER_X, EMBER_X);
        let y0 = s0.y - r.range(EMBER_UP[0], EMBER_UP[1]);
        let s = r.next() * 100.0;
        let vx = r.range(-EMBER_VX, EMBER_VX);
        let vy = -r.range(EMBER_VY[0], EMBER_VY[1]);
        let [x, y] = fly(x0, y0, vx, vy, age, EMBER_G, EMBER_DRAG);
        let size = if r.chance(0.3) { 2.0 } else { 1.0 };
        sw.add(P::EMBER, x + js::sin(age * 2.3 + s) * EMBER_SWAY * js::min(1.0, age), y, 0.0, 0.0, age, l, f[4], size, 0, s);
    });
    // sparks pop out of the fire now and then, fall, and skip along the floor
    if o.flag("floor") {
        cycle(t, D, 5, seed * 7.0 + 5.0, |r: &Rng| r.range(SPARK_LIFE[0], SPARK_LIFE[1]), |age, l, r, _| {
            let s0 = at(wrap(t - age, D), hover);
            let bx = s0.x + r.range(-SPARK_X, SPARK_X);
            let by = s0.y - r.range(SPARK_UP[0], SPARK_UP[1]);
            let bvx = r.range(-SPARK_VX, SPARK_VX);
            let bvy = -r.range(SPARK_VY[0], SPARK_VY[1]);
            let b = bounce(bx, by, bvx, bvy, age, SPARK_G, SPARK_FLOOR, 0.42);
            let sd = r.next() * 100.0;
            sw.add(P::SPARK, b.x, b.y, if b.rest { 0.1 } else { b.vx }, if b.rest { 0.0 } else { b.vy }, age, l, 0, 1.0, 0, sd);
        });
    }
    p.glowing(1.0, |p| sw.draw(p, None));
}

pub fn draw_back(p: &mut Painter, time: f64, o: &Opts) {
    if !o.flag("floor") {
        return;
    }
    let t = shift(time, D, o.num("seed"));
    let f = fit(&o.ramp("palette"), 9);
    let s = at(t, o.num("hover"));
    let k = flick(t);
    // its shadow on the floor, and the floor lit warm around it
    shadow(p, s.x, 0.0, 9.0, 1.6, hex("#0d0a12"), 0.6);
    let mut x = -FLOOR_SPAN;
    while x <= FLOOR_SPAN {
        p.glow(s.x + x, -1.0, FLOOR_GLOW, mix(f[4], f[5], 0.5), 0.15 * o.num("fire_glow") * k * (1.0 - f64::abs(x) / 40.0));
        x += 6.0;
    }
}
