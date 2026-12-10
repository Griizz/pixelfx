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
            "height": 64,
            "radius": 15,
            "leaves_n": 28,
            "wind_bands": 16,
            "litter": 14,
            "seed": 5
        }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Light],
        controls: &[
            Control { key: "height", label: "Storm height", group: "Spiral", help: "How high the spiral climbs.", kind: ControlKind::Num { min: 36.0, max: 72.0, step: 1.0 } },
            Control { key: "radius", label: "Spiral radius", group: "Spiral", help: "How wide the spiral is round the character.", kind: ControlKind::Num { min: 8.0, max: 20.0, step: 1.0 } },
            Control { key: "leaves_n", label: "Leaves", group: "Leaves", help: "Leaves riding the spiral.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "leaves", label: "Leaf colours", group: "Leaves", help: "Three ramps: green, autumn gold and red, four colours each.", kind: ControlKind::Palette },
            Control { key: "wind_bands", label: "Wind bands", group: "Wind", help: "Bright streaks of wind winding round the spiral.", kind: ControlKind::Count { min: 0, max: 32 } },
            Control { key: "palette", label: "Wind colours", group: "Wind", help: "Ramp of the wind and litter.", kind: ControlKind::Palette },
            Control { key: "litter", label: "Floor litter", group: "Litter", help: "Litter and dust swirling at the feet.", kind: ControlKind::Count { min: 0, max: 30 } },
        ],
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
struct Storm {
    top: f64,
    rad: f64,
    leaves: usize,
    wind: usize,
    litter: usize,
}
fn storm(o: &Opts) -> Storm {
    Storm { top: o.num("height"), rad: o.num("radius"), leaves: o.num("leaves_n") as usize, wind: o.num("wind_bands") as usize, litter: o.num("litter") as usize }
}
fn ring_r(y: f64, s: &Storm) -> f64 {
    s.rad + 9.0 * clamp01(-y / s.top)
}

// leaves riding the spiral: up from the floor, round two turns or so, flung out off the top
fn leaves(p: &mut Painter, l: &[u32], t: f64, seed: f64, back: bool, st: &Storm) {
    cycle(t, D, st.leaves, seed, |g: &Rng| g.range(1.5, 2.3), |age, life, r, _| {
        let k = age / life;
        let turns = r.range(1.4, 2.2);
        let th = r.range(0.0, TAU) + turns * TAU * k;
        let sn = js::sin(th);
        if (sn > 0.0) == back {
            return;
        }
        let y = -lerp(1.0, st.top, js::pow(k, 0.9)) - r.range(0.0, 6.0);
        let fling = smooth(0.75, 1.0, k);
        let rr = ring_r(y, st) * r.range(0.85, 1.15) + fling * 22.0;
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
fn wind(p: &mut Painter, c: &[u32], t: f64, seed: f64, back: bool, st: &Storm) {
    for j in 0..st.wind {
        let r = rng!(seed, j);
        let y0 = -r.range(4.0, st.top - 4.0);
        let rad = ring_r(y0, st) * r.range(1.0, 1.25);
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
fn swirl(p: &mut Painter, c: &[u32], t: f64, seed: f64, back: bool, st: &Storm) {
    cycle(t, D, st.litter, seed, |g: &Rng| g.range(0.6, 1.1), |age, life, r, _| {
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
    let st = storm(o);
    p.glow(0.0, -30.0, 46.0, c[4], 0.12);
    p.glow(0.0, -2.0, 26.0, l[2], 0.12);
    swirl(p, &c, t, seed * 3.0 + 1.0, true, &st);
    wind(p, &c, t, seed * 5.0 + 2.0, true, &st);
    leaves(p, &l, t, seed * 7.0 + 3.0, true, &st);
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 6);
    let l = fit(&o.ramp("leaves"), 12);
    let seed = o.num("seed");
    let st = storm(o);
    swirl(p, &c, t, seed * 3.0 + 1.0, false, &st);
    wind(p, &c, t, seed * 5.0 + 2.0, false, &st);
    leaves(p, &l, t, seed * 7.0 + 3.0, false, &st);
}
