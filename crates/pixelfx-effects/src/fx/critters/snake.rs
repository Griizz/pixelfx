use super::lib_::{shadow, shift, Grid, Swarm};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Snake",
        desc: "A snake slithers along the floor, head raised: humps rise and roll back down its patterned body to the tail, dust puffs where it touches down, its forked tongue flicks.",
        tags: &["critter", "snake", "reptile", "ground", "loop"],
        size: [136.0, 56.0],
        origin: [68.0, 48.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#081410", "#123a1e", "#1d5e2a", "#2f8a36", "#5cb848", "#a8e070", "#e8ffc0"],
            "belly": ["#4a3a14", "#b08a34", "#f0d878"],
            "length": 70,
            "hump": 7,
            "tongue": 7,
            "dust": 26,
            "seed": 1
        }"##,
        controls: &[
            Control { key: "length", label: "Body length", group: "Body", help: "How long the snake is behind its head.", kind: ControlKind::Num { min: 40.0, max: 74.0, step: 1.0 } },
            Control { key: "hump", label: "Hump height", group: "Body", help: "How high the humps rise as they roll back.", kind: ControlKind::Num { min: 0.0, max: 12.0, step: 0.5 } },
            Control { key: "tongue", label: "Tongue length", group: "Head", help: "How far the forked tongue flicks out.", kind: ControlKind::Num { min: 0.0, max: 12.0, step: 0.5 } },
            Control { key: "dust", label: "Floor dust", group: "Dust", help: "Dust scuffed up where each hump touches down.", kind: ControlKind::Count { min: 1, max: 60 } },
            Control { key: "palette", label: "Scale palette", group: "Colour", help: "Scale colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "belly", label: "Belly palette", group: "Colour", help: "Belly colours, dark to bright.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const D: f64 = 2.4;
const HEAD: f64 = 30.0;
const K: f64 = TAU / 30.0;
const W: f64 = (TAU * 2.0) / D;

// the body's centre height u px behind the head: humps rolling back toward the tail, the neck raised to the head
fn lift(u: f64, t: f64, amp: f64, len: f64) -> f64 {
    let wave = js::pow(js::max(0.0, js::sin(K * u - W * t)), 0.85);
    let env = smooth(8.0, 18.0, u) * (1.0 - smooth(len - 14.0, len - 2.0, u));
    let neck = if u < 12.0 { 6.0 * js::pow(1.0 - u / 12.0, 2.0) } else { 0.0 };
    amp * wave * env + neck
}
fn radius(u: f64, len: f64) -> f64 {
    if u < 6.0 {
        3.3
    } else {
        lerp(3.4, 0.6, js::pow((u - 6.0) / (len - 6.0), 1.3))
    }
}
// the head's bob with the rhythm, and the tongue's flicks: two bursts of three a loop
fn bob(t: f64) -> f64 {
    0.8 * js::sin(W * t)
}
fn tongue(t: f64) -> f64 {
    for t0 in [0.3, 1.5] {
        let k = (t - t0) / 0.5;
        if (0.0..1.0).contains(&k) {
            return js::pow(js::max(0.0, js::sin(k * PI * 3.0)), 0.6);
        }
    }
    0.0
}

fn snake(g: &mut Grid, c: &[u32], b: &[u32], t: f64, amp: f64, len: f64) {
    g.clear();
    let hb = bob(t);
    // the body, column by column from the tail to the neck
    let mut u = len;
    while u >= 2.0 {
        let x = HEAD - u;
        let r0 = radius(u, len);
        let cy = -r0 - lift(u, t, amp, len) + (if u < 12.0 { hb * (1.0 - u / 12.0) } else { 0.0 });
        let hump = lift(u, t, amp, len);
        // keep the body as thick across its slope as along the floor
        let slope = lift(u + 0.5, t, amp, len) - lift(u - 0.5, t, amp, len);
        let r = r0 * (1.0 + slope * slope).sqrt();
        let mut y = (cy - r).floor();
        let ye = (cy + r).ceil();
        while y <= ye {
            let v = (y + 0.5 - cy) / r;
            if v.abs() <= 1.0 {
                let mut col = if v < -0.5 {
                    c[4]
                } else if v < 0.1 {
                    c[3]
                } else if v < 0.45 {
                    c[2]
                } else if v < 0.8 {
                    b[1]
                } else {
                    b[0]
                };
                let dm = (((u + 2.0) % 7.0) - 3.5).abs() / 3.5 + (v + 0.25).abs() / 0.55;
                if dm < 0.85 && v < 0.35 && u > 4.0 {
                    col = if dm < 0.5 { c[1] } else { c[2] };
                }
                if v < -0.62 && hump > 4.5 && dm >= 0.85 {
                    col = if hump > 6.0 { c[6] } else { c[5] };
                }
                if v > 0.45 && v < 0.8 && u.floor() % 3.0 == 0.0 {
                    col = b[2];
                }
                g.set(x, y, col, 1.0, 0.0);
            }
            y += 1.0;
        }
        u -= 0.5;
    }
    // the head: a blunt wedge raised off the floor, lit on top, an eye with a slit pupil, a nostril, a mouth line
    let hx = HEAD + 2.0;
    let hy = -9.5 + hb;
    g.shade(hx - 5.0, hy - 4.0, hx + 6.0, hy + 4.0, |x, y, _| {
        let dx = (x - hx) / (if x > hx { 5.6 } else { 4.6 });
        let dy = (y - hy) / (3.6 - js::max(0.0, x - hx) * 0.18);
        if dx * dx + dy * dy > 1.0 {
            return 0;
        }
        if dy > 0.55 {
            return b[1];
        }
        if dy < -0.3 {
            if dx < 0.3 {
                c[5]
            } else {
                c[4]
            }
        } else {
            c[3]
        }
    });
    g.line(hx - 1.0, hy + 1.5, hx + 5.0, hy + 1.2, c[1], 1.0);
    g.set(hx + 1.0, hy - 2.0, c[0], 1.0, 0.0);
    g.set(hx + 2.0, hy - 2.0, b[2], 1.0, 0.0);
    g.set(hx + 1.0, hy - 1.0, b[2], 1.0, 0.0);
    g.set(hx + 2.0, hy - 1.0, c[0], 1.0, 0.0);
    g.set(hx + 1.0, hy - 3.0, c[6], 1.0, 0.0);
    g.set(hx + 5.0, hy - 1.0, c[1], 1.0, 0.0);
    g.outline(c[0], 1.0);
}

pub fn draw(p: &mut Painter, time: f64, o: &Opts) {
    let seed = o.num("seed");
    let tongue_c = hex("#e8304a");
    let dust = hex("#8a7f92");
    let t = shift(time, D, seed);
    let c = fit(&o.ramp("palette"), 7);
    let b = fit(&o.ramp("belly"), 3);
    let hb = bob(t);
    // the tongue darts out, forked, and flicks back
    let e = tongue(t);
    let tx = HEAD + 7.5;
    let ty = -8.2 + hb;
    if e > 0.05 {
        let l = o.num("tongue") * e;
        let wig = js::sin(t * 60.0) * 0.6 * e;
        p.line(tx, ty, tx + l, ty + wig, tongue_c, 1.0);
        if l > 3.0 {
            p.px(tx + l + 1.0, ty + wig - 1.0, tongue_c);
            p.px(tx + l + 1.0, ty + wig + 1.0, tongue_c);
        }
    }
    let mut g = Grid::new(-44.0, -24.0, 88, 26);
    let (amp, len) = (o.num("hump"), o.num("length"));
    snake(&mut g, &c, &b, t, amp, len);
    g.draw(p, 1.0, 0.0, 0.0);
    // dust scuffed along the floor where each hump presses back down, drifting off low and thin
    let mut sw = Swarm::new();
    sw.begin(t);
    cycle(t, D, o.num("dust") as usize, seed * 7.0 + 1.0, |r: &Rng| r.range(0.6, 1.1), |age, l, r, _| {
        let born = wrap(t - age, D);
        let m = r.int(0.0, 2.0);
        let u = (PI + W * born + m * TAU) / K;
        if u < 18.0 || u > len - 10.0 {
            return;
        }
        let x = HEAD - u + r.range(-2.0, 2.0) - r.range(6.0, 16.0) * age;
        let y = -0.5 - age * r.range(3.0, 8.0);
        let size = r.range(1.8, 3.4);
        sw.add(P::SMOKE, x, y, 0.0, 0.0, age, l, dust, size, 0, 0.0);
    });
    sw.draw(p, None);
    // a glint in its eye
    p.glow(HEAD + 3.5, -11.0 + hb, 4.0, b[2], 0.35);
}

pub fn draw_back(p: &mut Painter, time: f64, o: &Opts) {
    let t = shift(time, D, o.num("seed"));
    let c = fit(&o.ramp("palette"), 7);
    // a shadow along its length, softer under the humps
    let (amp, len) = (o.num("hump"), o.num("length"));
    let mut u = 2.0;
    while u <= len {
        let h = lift(u, t, amp, len);
        let r = radius(u, len);
        shadow(p, HEAD - u, -0.2, 2.2 + r * 0.4, 1.2, c[0], 0.5 * (1.0 - clamp01(h / 10.0)) + 0.1);
        u += 2.0;
    }
    shadow(p, HEAD + 2.0, -0.2, 5.0, 1.2, c[0], 0.35);
}
