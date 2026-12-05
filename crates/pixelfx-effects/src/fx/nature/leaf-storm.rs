// The leaves' tumble (turning as they go, flipping over through edge-on, palettes of autumn and green) is adapted
// from Sprite Fusion's open-source falling leaves (https://www.spritefusion.com/pixel-art-vfx/falling-leaves),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::draw_leaf;
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 2.4;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Leaf storm",
        desc: "Leaves tumble up a rising spiral round the character, passing behind and in front, turning and flipping, wrapped in bright bands of wind; litter swirls at their feet.",
        tags: &["nature", "wind", "leaves", "buff", "aura", "actor", "loop"],
        size: [112.0, 104.0],
        origin: [56.0, 92.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#1a2420", "#2e4038", "#4a6656", "#7a9a84", "#b4d0b8", "#eef8e8"],
            "leaves": ["#123818", "#2f7a2a", "#6cb83a", "#c8f070", "#4a2a08", "#a8701c", "#e8b42e", "#fff09a", "#3a1010", "#9a2e1c", "#e0642a", "#ffb070"],
            "seed": 5
        }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Light],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let up = pose! { turn: 1.1, crouch: 0, fx: -13, fy: -37, bx: 13, by: -37, ffx: -3, fbx: 4 };
    Act {
        poses: Some(vec![
            key(0.0, up.clone()),
            key(0.6, pose! { ..up, lean: 2, fy: -40, by: -33 }),
            key(1.2, pose! { ..up, crouch: -1 }),
            key(1.8, pose! { ..up, lean: -2, fy: -33, by: -40 }),
            key(2.4, up),
        ]),
        ..Act::DEFAULT
    }
}

const SY: f64 = 0.3;
const TOP: f64 = 64.0;
fn ring_r(y: f64) -> f64 {
    15.0 + 9.0 * clamp01(-y / TOP)
}

// leaves riding the spiral: up from the floor, round two turns or so, flung out off the top
fn leaves(p: &mut Painter, l: &[u32], t: f64, seed: f64, back: bool) {
    cycle(t, D, 28, seed, |g: &Rng| g.range(1.5, 2.3), |age, life, r, _| {
        let k = age / life;
        let turns = r.range(1.4, 2.2);
        let th = r.range(0.0, TAU) + turns * TAU * k;
        let sn = js::sin(th);
        if (sn > 0.0) == back {
            return;
        }
        let y = -lerp(1.0, TOP, js::pow(k, 0.9)) - r.range(0.0, 6.0);
        let fling = smooth(0.75, 1.0, k);
        let rr = ring_r(y) * r.range(0.85, 1.15) + fling * 22.0;
        let x = js::cos(th) * rr;
        let yy = y + sn * rr * SY;
        let a = js::min(1.0, k * 7.0) * (1.0 - smooth(0.85, 1.0, k));
        let spin = r.range(-9.0, 9.0) * age + th;
        let fl = age * r.range(5.0, 11.0);
        let o = (r.int(0.0, 2.0) * 4.0) as usize;
        let pal = if back { [l[o], l[o], l[o + 1], l[o + 2]] } else { [l[o], l[o + 1], l[o + 2], l[o + 3]] };
        let len = r.range(6.5, 9.0);
        let wid = r.range(2.4, 3.3);
        draw_leaf(p, x, yy, len, wid, spin, fl, &pal, a);
        // a glint as it turns face on to the light
        if !back && js::cos(fl).abs() > 0.97 {
            p.px(x, yy, WHITE);
            p.glow(x, yy, 5.0, l[o + 3], 0.35 * a);
        }
    });
}

// wind bands: 1 px streaks on tilted rings round the character
fn wind(p: &mut Painter, c: &[u32], t: f64, seed: f64, back: bool) {
    for j in 0..16 {
        let r = rng!(seed, j);
        let y0 = -r.range(4.0, TOP - 4.0);
        let rad = ring_r(y0) * r.range(1.0, 1.25);
        let k_ = r.int(2.0, 3.0);
        let span = r.range(1.1, 2.4);
        let head = r.range(0.0, TAU) + (TAU * k_ * t) / D;
        let rise = r.range(-0.18, 0.18);
        let mut s = 0.0;
        while s <= span {
            let th = head - s;
            let sn = js::sin(th);
            if (sn > 0.0) == back {
                s += 0.45 / rad;
                continue;
            }
            let k = s / span;
            let x = js::cos(th) * rad;
            let y = y0 + sn * rad * SY + (th - head) * rise * 4.0;
            let col = if back {
                if k < 0.3 {
                    c[3]
                } else {
                    c[2]
                }
            } else if k < 0.06 && r.next() < 2.0 {
                WHITE
            } else if k < 0.15 {
                c[5]
            } else if k < 0.4 {
                c[4]
            } else {
                c[3]
            };
            if k < 0.45 {
                p.dot(x, y, col, 1.0);
            } else {
                p.blend(x, y, col, 1.6 * (1.0 - k));
            }
            s += 0.45 / rad;
        }
        if !back && js::sin(head) > 0.0 {
            p.glow(js::cos(head) * rad, y0 + js::sin(head) * rad * SY, 5.0, c[4], 0.25);
        }
    }
}

// at the feet: litter and dust swept round on the floor
fn swirl(p: &mut Painter, c: &[u32], t: f64, seed: f64, back: bool) {
    cycle(t, D, 14, seed, |g: &Rng| g.range(0.6, 1.1), |age, life, r, _| {
        let k = age / life;
        let th = r.range(0.0, TAU) + r.range(6.0, 9.0) * age;
        let sn = js::sin(th);
        if (sn > 0.0) == back {
            return;
        }
        let rr = r.range(10.0, 22.0) + k * 8.0;
        let x = js::cos(th) * rr;
        let y = -1.0 - k * r.range(2.0, 8.0) + sn * rr * 0.25;
        let s = r.range(2.0, 3.5) * (0.6 + k);
        p.disc(x, y, s, if back { c[2] } else { c[3] }, (1.0 - k) * js::min(1.0, k * 6.0) * 0.3);
    });
    for j in 0..6 {
        let r = rng!(seed + 9.0, j);
        let rr = r.range(12.0, 24.0);
        let th0 = r.range(0.0, TAU) + (TAU * 3.0 * t) / D;
        let span = r.range(0.5, 1.0);
        let mut s = 0.0;
        while s < span {
            let th = th0 - s;
            if (js::sin(th) > 0.0) != back {
                p.dot(js::cos(th) * rr, 0.5 + rr * 0.2 * js::sin(th), if s < span * 0.4 { c[3] } else { c[2] }, 1.0 - s / span);
            }
            s += 0.6 / rr;
        }
    }
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 6);
    let l = fit(&o.ramp("leaves"), 12);
    let seed = o.num("seed");
    p.glow(0.0, -30.0, 46.0, c[4], 0.12);
    p.glow(0.0, -2.0, 26.0, l[2], 0.12);
    swirl(p, &c, t, seed * 3.0 + 1.0, true);
    wind(p, &c, t, seed * 5.0 + 2.0, true);
    leaves(p, &l, t, seed * 7.0 + 3.0, true);
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 6);
    let l = fit(&o.ramp("leaves"), 12);
    let seed = o.num("seed");
    swirl(p, &c, t, seed * 3.0 + 1.0, false);
    wind(p, &c, t, seed * 5.0 + 2.0, false);
    leaves(p, &l, t, seed * 7.0 + 3.0, false);
}
