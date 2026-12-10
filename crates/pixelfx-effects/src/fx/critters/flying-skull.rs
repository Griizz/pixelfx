// The fire (nested flame tongues with leaps and flicker, licks, flame puffs cooling to smoke, wandering embers,
// layered warm light) is adapted from Sprite Fusion's open-source fire
// (https://www.spritefusion.com/pixel-art-vfx/fire), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bounce, fire_puff, lnoise, shadow, shift, tongue, Grid, Swarm};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Flying skull",
        desc: "A cracked bone skull bobs in the air, jaw chattering, eyes burning, a fire roaring off its crown that sheds flame puffs, embers and smoke and throws warm light.",
        tags: &["critter", "skull", "undead", "fire", "flying", "monster", "loop"],
        size: [96.0, 132.0],
        origin: [48.0, 120.0],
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
            "glow": 1,
            "seed": 1
        }"##,
        controls: &[
            Control { key: "hover", label: "Hover height", group: "Skull", help: "How high the skull floats above the floor.", kind: ControlKind::Num { min: 24.0, max: 60.0, step: 1.0 } },
            Control { key: "floor", label: "Floor shadow", group: "Skull", help: "Draw its shadow and the lit floor below.", kind: ControlKind::Flag },
            Control { key: "puffs", label: "Flame puffs", group: "Fire", help: "Bright puffs shed off the flame tips.", kind: ControlKind::Count { min: 0, max: 100 } },
            Control { key: "licks", label: "Flame licks", group: "Fire", help: "Little blobs of flame breaking away.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "breath", label: "Fire breath", group: "Fire", help: "Puffs of flame breathed out when the jaw gapes.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "smoke", label: "Smoke puffs", group: "Smoke", help: "Smoke rising off the fire.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "embers", label: "Embers", group: "Sparks", help: "Embers wandering up and cooling.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "glow", label: "Glow strength", group: "Light", help: "Strength of the warm light it throws.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "palette", label: "Fire palette", group: "Colour", help: "Fire colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "bone", label: "Bone palette", group: "Colour", help: "Bone colours, dark to bright.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        layers_fn: Some(layers),
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

// Back is the floor: its shadow and warm light
fn layers(o: &Opts) -> &'static [Layer] {
    if o.flag("floor") {
        &[Layer::Back, Layer::Base, Layer::Front, Layer::Light]
    } else {
        &[Layer::Base, Layer::Front, Layer::Light]
    }
}

const D: f64 = 2.4;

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
        x: 3.0 * js::sin(a),
        y: -hover + 3.0 * js::sin(2.0 * a + 0.5),
        vx: (3.0 * TAU * js::cos(a)) / D,
        vy: (6.0 * TAU * js::cos(2.0 * a + 0.5)) / D,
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
    0.74 + 0.16 * lnoise(t, D, 18.0, 0.0, 1.0) + 0.1 * lnoise(t, D, 46.0, 0.0, 2.0)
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
    let leap = js::max(0.0, lnoise(t, D, 6.0, f.n * 3.1, 70.0) - 0.55) * 1.6;
    (f.h + 0.25 * f.h * lnoise(t, D, 8.0, f.n * 1.7, 5.0) + f.h * leap) * (0.9 + 0.1 * k)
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
    let lean = clamp(-s.vx / 60.0, -0.8, 0.8);
    let stretch = clamp(s.vy / 90.0, -0.3, 0.45);
    let mut tongues = crown(seed);
    tongues.sort_by(|a, b| (b.x.abs() - a.x.abs()).partial_cmp(&0.0).unwrap());
    let x = js::round(s.x);
    let y = js::round(s.y);
    let lick = |q: &Tongue| lnoise(t, D, 5.0, q.n, 40.0) * 2.0 + lean * height(q, t, k) * 0.9 - clamp(q.x * 0.25, -2.0, 2.0);
    // the fire behind: tall tongues off the back of the crown
    for li in 0..4 {
        for q in &tongues {
            if !q.front {
                let ty = q.y.unwrap_or_else(|| top_y(q.x) + 3.0);
                tongue(p, x + q.x, y + ty, height(q, t, k) * (1.0 + stretch), q.w * (1.0 - 0.25 * lean.abs()), lick(q), t, D, q.n, &heat, li as f64);
            }
        }
    }
    // embers and flame puffs behind it
    particles(p, t, o, &heat, &f, true);
    let mut g = Grid::new(-14.0, -20.0, 28, 40);
    skull(&mut g, &b, &f, jaw(t));
    g.draw(p, 1.0, x, y);
    // the burning eyes
    for sd in [-1.0, 1.0] {
        let ex = x + sd * 5.1 - 0.5;
        let ey = y - 2.4;
        let fl = 0.75 + 0.25 * lnoise(t, D, 30.0, sd * 9.0, 12.0);
        p.px(ex, ey, heat[0]);
        p.px(ex + 1.0, ey, heat[1]);
        p.px(ex, ey + 1.0, heat[2]);
        p.px(ex + 1.0, ey + 1.0, heat[3]);
        if fl > 0.8 {
            p.px(ex, ey - 1.0, heat[3]);
            p.px(ex + 1.0, ey - 1.0, heat[5]);
        }
        p.glow(ex + 1.0, ey + 1.0, 6.0, f[5], 0.45 * fl);
        p.glow(ex + 1.0, ey + 0.5, 3.0, f[7], 0.5 * fl);
    }
    // fire in the mouth when it gapes, and a gout of flame breathed out
    let open = jaw(t);
    if open > 0.0 {
        p.glow(x, y + 8.0 + open * 0.5, 4.0 + open * 2.0, f[5], 0.25 * open);
    }
    for i in 0..o.num("breath") as usize {
        let r = rng!(seed, i, 21);
        let born = 1.98 + i as f64 * 0.03;
        let age = wrap(t - born, D);
        let l = r.range(0.25, 0.45);
        if age >= l {
            continue;
        }
        let s0 = at(born, hover);
        let fx0 = s0.x + r.range(-3.0, 3.0);
        let fvx = r.range(-22.0, 22.0);
        let fvy = r.range(40.0, 75.0);
        let [px, py] = fly(fx0, s0.y + 11.0, fvx, fvy, age, -70.0, 3.5);
        let size = r.range(1.1, 2.0);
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
    particles(p, t, o, &heat, &f, false);
    // light: a big warm pool, a hot core over the crown, the eyes
    let br = 0.92 + 0.08 * js::sin((t / D) * TAU * 2.0);
    let gl = o.num("glow");
    p.glow(x + lean * 4.0, y - 20.0, 74.0 * br * (0.9 + 0.1 * k), mix(f[4], f[5], 0.5), 0.48 * gl * k);
    p.glow(x, y - 21.0, 24.0, f[6], 0.3 * gl * k);
    p.glow(x, y - 15.0, 9.0, f[8], 0.16 * gl * k);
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
        cycle(t, D, o.num("smoke") as usize, seed * 7.0 + 1.0, |r: &Rng| r.range(1.7, 2.5), |age, l, r, _| {
            let s0 = at(wrap(t - age, D), hover);
            let x0 = s0.x + r.range(-6.0, 6.0);
            let y0 = s0.y - 22.0 - r.range(0.0, 8.0);
            let vx = r.range(-5.0, 5.0);
            let vy = -r.range(16.0, 26.0);
            let [x, y] = fly(x0, y0, vx, vy, age, -12.0, 1.2);
            let xs = x + js::sin(age * 1.3 + r.next() * 6.0) * 3.0 * age;
            let size = r.range(2.8, 4.4);
            sw.add(P::SMOKE, xs, y, 0.0, 0.0, age, l, mix(hex("#5b5566"), f[2], 0.3), size, PF::BIG, 0.0);
        });
        sw.draw(p, None);
        return;
    }
    // flame puffs: bright, fast, cooling down the ramp as they rise
    cycle(t, D, o.num("puffs") as usize, seed * 7.0 + 2.0, |r: &Rng| r.range(0.18, 0.36), |age, l, r, _| {
        let s0 = at(wrap(t - age, D), hover);
        let side = r.chance(0.3);
        let a = if side { r.sign() * r.range(0.9, 1.45) } else { r.range(-0.8, 0.8) };
        let x0 = s0.x + js::sin(a) * 10.5;
        let y0 = s0.y - 6.0 - js::cos(a) * 10.0 - (if side { 0.0 } else { r.range(2.0, 10.0) });
        let vx = r.range(-6.0, 6.0) + js::sin(a) * 6.0;
        let vy = -r.range(18.0, 34.0);
        let [x, y] = fly(x0, y0, vx, vy, age, -95.0, 3.2);
        let xs = x + js::sin(age * 17.0 + r.next() * 6.0) * 0.8;
        let size = r.range(1.0, 2.2);
        let sd = r.next() * 100.0;
        fire_puff(p, xs, y, 1.0 - age / l, size, sd, heat);
    });
    // licks: little blobs of flame breaking off the tips
    cycle(t, D, o.num("licks") as usize, seed * 7.0 + 3.0, 0.26, |age, l, r, _| {
        let s0 = at(wrap(t - age, D), hover);
        let fx = r.range(-10.0, 10.0);
        let x0 = s0.x + fx;
        let y0 = s0.y + top_y(fx) - r.range(4.0, 16.0) * (1.0 - fx.abs() / 14.0);
        let kk = 1.0 - age / l;
        let x = x0 + r.range(-3.0, 3.0) * age;
        let y = y0 - r.range(12.0, 20.0) * age;
        let rr = r.range(0.9, 1.7) * (0.4 + 0.6 * kk);
        p.circle(x, y, rr + 0.6, if kk > 0.5 { heat[5] } else { heat[6] }, 1.0);
        if kk > 0.35 {
            p.circle(x, y - 0.3, rr * 0.6, if kk > 0.7 { heat[2] } else { heat[4] }, 1.0);
        }
    });
    // embers wander up and cool
    cycle(t, D, o.num("embers") as usize, seed * 7.0 + 4.0, |r: &Rng| r.range(1.0, 2.4), |age, l, r, _| {
        let s0 = at(wrap(t - age, D), hover);
        let x0 = s0.x + r.range(-11.0, 11.0);
        let y0 = s0.y - r.range(6.0, 24.0);
        let s = r.next() * 100.0;
        let vx = r.range(-22.0, 22.0);
        let vy = -r.range(25.0, 70.0);
        let [x, y] = fly(x0, y0, vx, vy, age, -20.0, 1.6);
        let size = if r.chance(0.3) { 2.0 } else { 1.0 };
        sw.add(P::EMBER, x + js::sin(age * 2.3 + s) * 4.0 * js::min(1.0, age), y, 0.0, 0.0, age, l, f[4], size, 0, s);
    });
    // sparks pop out of the fire now and then, fall, and skip along the floor
    if o.flag("floor") {
        cycle(t, D, 5, seed * 7.0 + 5.0, |r: &Rng| r.range(0.9, 1.4), |age, l, r, _| {
            let s0 = at(wrap(t - age, D), hover);
            let bx = s0.x + r.range(-6.0, 6.0);
            let by = s0.y - r.range(10.0, 18.0);
            let bvx = r.range(-28.0, 28.0);
            let bvy = -r.range(50.0, 110.0);
            let b = bounce(bx, by, bvx, bvy, age, 430.0, -0.5, 0.42);
            let sd = r.next() * 100.0;
            sw.add(P::SPARK, b.x, b.y, if b.rest { 0.1 } else { b.vx }, if b.rest { 0.0 } else { b.vy }, age, l, 0, 1.0, 0, sd);
        });
    }
    sw.draw(p, None);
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
    let mut x = -30.0;
    while x <= 30.0 {
        p.glow(s.x + x, -1.0, 20.0, mix(f[4], f[5], 0.5), 0.15 * o.num("glow") * k * (1.0 - f64::abs(x) / 40.0));
        x += 6.0;
    }
}
