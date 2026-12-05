// The hover, floor shadow and star glints follow Sprite Fusion's open-source pickup and sparkle
// (https://www.spritefusion.com/pixel-art-vfx/pickup), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{blob_shadow, glint, Offscreen};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 2.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Key glint",
        desc: "An ornate silver key hovering and rocking; a glint runs from its bow down the shaft to the teeth and bursts off the tip as falling sparks.",
        tags: &["pickup", "key", "unlock", "item", "loop"],
        size: [72.0, 60.0],
        origin: [36.0, 54.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#0e1018", "#222838", "#3c4660", "#5e6d8e", "#8c9cbc", "#bccae2", "#e6eeff", "#ffffff"], "seed": 7 }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const HOVER: f64 = 19.0;
const MID: f64 = 8.0;
const TIP: f64 = 17.5;
const G0: f64 = 0.18; // the glint's run, as loop phase
const G1: f64 = 0.5;

// where the key hangs: bobbing and rocking, bow up to the left, teeth down to the right
fn pose(ph: f64) -> (f64, f64) {
    (-HOVER - 1.6 * js::sin(ph * TAU), 0.42 + 0.11 * js::sin(ph * TAU + 0.9))
}
fn to_world(u: f64, v: f64, cx: f64, cy: f64, a: f64) -> [f64; 2] {
    [cx + (u - MID) * js::cos(a) - v * js::sin(a), cy + (u - MID) * js::sin(a) + v * js::cos(a)]
}

// the key in its own frame: u along the shaft (bow at 0, tip at 17.5), v across it
fn part(u: f64, v: f64) -> u8 {
    let rb = js::hypot(u, v);
    if (2.1..=4.6).contains(&rb) {
        return 1; // the bow's ring
    }
    if (4.3..=6.0).contains(&u) && v.abs() <= 1.9 {
        return 2; // the collar
    }
    if (6.0..=TIP).contains(&u) && v.abs() <= 1.0 {
        return 3; // the shaft
    }
    if (12.6..=TIP - 0.3).contains(&u) && v > 1.0 && v <= 4.6 && !(u > 14.3 && u < 15.4 && v > 2.7) {
        return 4; // the bit
    }
    0
}

fn key(p: &mut Painter, c: &[u32], cx: f64, cy: f64, a: f64, gu: f64) {
    let ca = js::cos(a);
    let sa = js::sin(a);
    let mut l = Offscreen::new(48, 40);
    l.begin(cx.floor() - 24.0, cy.floor() - 20.0);
    l.fill(cx.floor() - 24.0, cy.floor() - 20.0, cx.floor() + 23.0, cy.floor() + 19.0, |px, py| {
        let dx = px - cx;
        let dy = py - cy;
        let u = dx * ca + dy * sa + MID;
        let v = -dx * sa + dy * ca;
        let k = part(u, v);
        if k == 0 {
            return 0;
        }
        // light from the top left of the screen: work out which way this bit of metal faces
        let ny = if k == 1 {
            let rb = js::hypot(u, v);
            let out = if rb > 3.4 { 1.0 } else { -1.0 };
            let wx = (u / rb) * out;
            let wy = (v / rb) * out;
            -(((wx * ca - wy * sa) * -0.6) + (wx * sa + wy * ca) * -0.8)
        } else if v < -0.35 {
            0.8
        } else if v > 0.35 && k != 4 {
            -0.6
        } else if k == 4 {
            if v > 3.6 {
                -0.5
            } else {
                0.1
            }
        } else {
            0.2
        };
        let mut ci = if ny > 0.55 {
            6
        } else if ny > 0.15 {
            4
        } else if ny > -0.3 {
            3
        } else {
            2
        };
        if k == 2 {
            ci = (ci + 1).min(7);
        }
        // the glint: a slanted band of white running down the key
        let g = (u + v * 0.45 - gu).abs();
        if g < 0.8 {
            return WHITE;
        }
        if g < 2.0 {
            ci = (ci + 2).min(7);
        }
        c[ci]
    });
    l.outline(c[0], false).draw(p, 0.0, 0.0, 1.0, None);
}

pub fn draw_back(p: &mut Painter, t: f64, _o: &Opts) {
    let (y, _) = pose(t / D);
    blob_shadow(p, 0.0, 10.0, 0.8 - (-y - HOVER + 1.6) * 0.06, 0.0);
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let seed = o.num("seed");
    let ph = t / D;
    let (y, a) = pose(ph);
    let q = (ph - G0) / (G1 - G0);
    let gu = if q > 0.0 && q < 1.0 { -5.0 + (TIP + 7.0) * ease::in_out_sine(q) } else { -100.0 };
    // cool light round it and all along it
    let [bx, by] = to_world(0.0, 0.0, 0.0, y, a);
    let [ex, ey] = to_world(TIP, 0.0, 0.0, y, a);
    p.glow(0.0, y, 24.0, c[4], 0.3);
    p.glow_line(bx, by, ex, ey, 7.0, c[5], 0.16);
    key(p, &c, 0.0, y, a, gu);
    // a few idle twinkles round it, one after another
    for i in 0..4 {
        let fi = i as f64;
        let life = 0.4;
        let age = (((t - ((fi + 0.6) / 4.0) * D) % D) + D) % D;
        if age > life {
            continue;
        }
        let an = rand!(i, seed, 8) * TAU;
        let d = 9.0 + rand!(i, seed, 9) * 6.0;
        let k = js::sin((age / life) * PI);
        let col = if i % 2 != 0 { c[6] } else { WHITE };
        glint(p, js::cos(an) * d, y + js::sin(an) * d * 0.8 - age * 6.0, js::round(1.8 * k), col, 0.35 * k, scale(col, 0.8));
    }
    // light rides with the glint
    if gu > -6.0 {
        let [gx, gy] = to_world(clamp(gu, 0.0, TIP), 0.0, 0.0, y, a);
        p.glow(gx, gy, 10.0, c[6], 0.45 * js::sin(q * PI));
    }
    // as it leaves the tip: a star, and sparks that arc away and fall
    let [tx, ty] = to_world(TIP, 0.0, 0.0, y, a);
    let at = (ph - G1 + 0.02) * D;
    if at > 0.0 && at < 0.3 {
        glint(p, tx, ty, 4.5 * (1.0 - at / 0.3), c[6], 0.6 * (1.0 - at / 0.3), scale(c[6], 0.8));
    }
    p.on(Layer::Front);
    for i in 0..9 {
        let life = 0.32 + rand!(i, seed, 4) * 0.3;
        let age = at - rand!(i, seed, 5) * 0.05;
        if age < 0.0 || age > life {
            continue;
        }
        let sp = 25.0 + rand!(i, seed, 1) * 45.0;
        let an = a + (rand!(i, seed, 2) - 0.5) * 2.2;
        let [x, yy] = fly(tx, ty, js::cos(an) * sp, js::sin(an) * sp - 25.0, age, 380.0, 2.5);
        let [vx, vy] = fly_v(js::cos(an) * sp, js::sin(an) * sp - 25.0, age, 380.0, 2.5);
        if yy > -0.5 {
            continue; // it has reached the floor
        }
        let h = js::hypot(vx, vy);
        let s = if h == 0.0 || h.is_nan() { 1.0 } else { h };
        let l2 = js::min(4.0, 1.0 + s * 0.03);
        let k = 1.0 - age / life;
        p.line(x - (vx / s) * l2, yy - (vy / s) * l2, x, yy, |u: f64| if u > 0.6 { WHITE } else { c[5] }, k * 1.6);
        p.glow(x, yy, 3.0, c[5], 0.4 * k);
    }
}
