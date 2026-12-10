// The orb's build (a see-through body with a lit rim, an inner current drawn as streaks on a tilted plane, motes
// on tilted orbits split behind and in front, a pulsing light) follows Sprite Fusion's open-source energy orb
// (https://www.spritefusion.com/pixel-art-vfx/energy), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bead, ring, RingOpts};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Water orb",
        desc: "A sphere of water floats and wobbles: a current circles inside it, the floor shows upside down through it, it shines, light gathers on the floor under it, and drips fall and plink.",
        tags: &["water", "orb", "sphere", "magic", "float", "ambient", "loop"],
        size: [100.0, 108.0],
        origin: [50.0, 100.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        // palette: WATER
        options: r##"{
            "palette": ["#0a1630", "#123063", "#1b5596", "#2a7fc4", "#45a9e3", "#86d3f5", "#cdf1ff", "#ffffff"],
            "radius": 19,
            "wobble": 1,
            "currents": 3,
            "bubbles": 8,
            "motes": 7,
            "drips": 2,
            "glow": 1,
            "seed": 2
        }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Light],
        steps: &[("wobble", Step::Num(0.1)), ("glow", Step::Num(0.1))],
        controls: &[
            Control { key: "radius", label: "Radius", group: "Orb", help: "How big the sphere of water is.", kind: ControlKind::Num { min: 10.0, max: 30.0, step: 1.0 } },
            Control { key: "wobble", label: "Wobble", group: "Orb", help: "How much the skin of the orb ripples and sags.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "currents", label: "Currents", group: "Orb", help: "Streaks of current circling inside the orb.", kind: ControlKind::Count { min: 0, max: 4 } },
            Control { key: "bubbles", label: "Bubbles", group: "Orb", help: "Bubbles drifting up inside.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "motes", label: "Spray motes", group: "Spray", help: "Motes of spray orbiting the orb.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "drips", label: "Drips per loop", group: "Spray", help: "How many drips fall from the orb each loop.", kind: ControlKind::Count { min: 1, max: 5 } },
            Control { key: "glow", label: "Glow", group: "Light", help: "Strength of the light round the orb and on the floor.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "palette", label: "Water colours", group: "Light", help: "Ramp of the water, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const D: f64 = 3.0;
const SY: f64 = 0.3;
const G: f64 = 700.0;
const LET: f64 = 0.5;

fn center(ph: f64) -> [f64; 2] {
    [0.0, -52.0 + js::sin(ph * TAU) * 2.0]
}
// the skin wobbles: radius at angle a, and the belly sags into a drip before each one falls
fn skin(a: f64, r: f64, ph: f64, wob: f64, drip: f64) -> f64 {
    let dp = ((ph * D) % drip) / drip;
    let sag = js::pow(js::max(0.0, js::sin(a)), 6.0) * 2.2 * smooth(0.1, LET, dp) * (if dp < LET { 1.0 } else { 0.0 }) * wob;
    r + js::sin(a * 3.0 + ph * TAU * 2.0) * 0.6 * wob + js::sin(a * 5.0 - ph * TAU * 3.0) * 0.35 * wob + sag
}

struct Mote {
    x: f64,
    y: f64,
    z: f64,
    i: usize,
}
// motes of spray on tilted orbits round it: position, and whether it's in front
fn motes(ph: f64, r0: f64, n: usize) -> Vec<Mote> {
    (0..n)
        .map(|i| {
            let fi = i as f64;
            let a = (fi / n as f64) * TAU + ph * TAU * (if i % 2 != 0 { 1.0 } else { -1.0 });
            let r = r0 + 5.0 + (i % 3) as f64 * 3.0;
            let tilt = (fi - (n as f64 - 1.0) / 2.0) * 0.22;
            let x = js::cos(a) * r;
            let z = js::sin(a);
            Mote { x: x * js::cos(tilt), y: x * js::sin(tilt) + z * r * 0.28, z, i }
        })
        .collect()
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ph = t / D;
    let r = o.num("radius");
    let (gl, nm) = (o.num("glow"), o.num("motes") as usize);
    let [cx, cy] = center(ph);
    // light gathers on the floor under it, the orb's caustic
    p.glow(cx, 0.0, 22.0, c[5], 0.32 * gl);
    p.shade(cx - 9.0, -2.0, cx + 9.0, 2.0, |x, y, out| {
        let d = js::pow(x - cx, 2.0) / 64.0 + js::pow(y * 2.5, 2.0) / 9.0;
        if d > 1.0 {
            return 0;
        }
        out.c = if d < 0.25 {
            WHITE
        } else if d < 0.6 {
            c[6]
        } else {
            c[5]
        };
        out.a = 1.2 - d;
        0
    });
    for m in motes(ph, r, nm) {
        if m.z < 0.0 {
            p.px(cx + m.x, cy + m.y, c[4]);
        }
    }
    p.glow(cx, cy, r * 3.2, c[4], (0.3 + 0.05 * js::sin(ph * TAU * 2.0)) * gl);
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ph = t / D;
    let r = o.num("radius");
    let (gl, nm, wob, drip) = (o.num("glow"), o.num("motes") as usize, o.num("wobble"), D / o.num("drips"));
    let [cx, cy] = center(ph);
    let tt = ph * TAU;
    // the body: see-through water, deeper toward the bottom (p.shade whose callback also blends)
    p.each(cx - r - 4.0, cy - r - 4.0, cx + r + 4.0, cy + r + 6.0, |p, x, y, sx, sy| {
        let dx = x - cx;
        let dy = y - cy;
        let d = js::hypot(dx, dy);
        let a = js::atan2(dy, dx);
        let rs = skin(a, r, ph, wob, drip);
        if d > rs {
            return;
        }
        let q = d / rs;
        let lit = (-dx - dy) / std::f64::consts::SQRT_2 / js::max(0.5, d);
        if q > 0.9 {
            let col = if lit > 0.35 {
                WHITE
            } else if lit > -0.2 {
                c[5]
            } else {
                c[3]
            };
            p.put(sx, sy, col, 1.0);
            return;
        }
        // a lens of water: dark on the side the light comes from, the light gathering low on the far side inside
        let gather = js::max(0.0, (dx + dy) / std::f64::consts::SQRT_2 / rs) * q;
        let col = if gather > 0.45 {
            c[4]
        } else if gather > 0.25 {
            c[3]
        } else if q > 0.7 {
            c[2]
        } else {
            c[1]
        };
        p.blend(x, y, col, if gather > 0.25 { 0.7 } else { 0.35 + 0.3 * q });
    });
    // the current inside: streaks circling on a tilted plane, bright where they pass in front
    for k in 0..o.num("currents") as usize {
        let fk = k as f64;
        let rr = r * (0.38 + 0.2 * fk);
        let tilt = -0.5 + fk * 0.35;
        let spin = tt * (if k % 2 != 0 { -2.0 } else { 3.0 }) + fk * 2.0;
        let mut s = 0.0;
        while s < 1.0 {
            let a = spin + s * TAU;
            let x = js::cos(a) * rr;
            let z = js::sin(a);
            let y = x * js::sin(tilt) * 0.6 + z * rr * 0.62;
            let dash = (s * 3.0 + fk * 0.3) % 1.0;
            if dash <= 0.62 {
                let col = if z > 0.0 {
                    if dash < 0.1 {
                        WHITE
                    } else if dash < 0.4 {
                        c[6]
                    } else {
                        c[5]
                    }
                } else {
                    c[3]
                };
                p.px(cx + x * js::cos(tilt), cy + y, col);
            }
            s += 0.012;
        }
    }
    // bubbles drift up inside it
    cycle(t, D, o.num("bubbles") as usize, o.num("seed"), |g: &Rng| g.range(1.0, 1.8), |age, life, rg, _| {
        let k = age / life;
        let x = rg.range(-0.5, 0.5) * r + js::sin(age * 4.0 + rg.range(0.0, TAU)) * 1.5;
        let y = r * 0.6 - k * r * 1.2;
        if js::hypot(x, y) > r * 0.8 {
            return;
        }
        p.px(cx + x, cy + y, if k < 0.8 { c[6] } else { WHITE });
        if rg.next() < 0.35 {
            p.px(cx + x + 1.0, cy + y, c[5]);
        }
    });
    // the shine: a bright crescent up on the left, a small refracted glint low on the right
    let c6 = c[6];
    p.arc(cx, cy, r * 0.74, 1.8, PI * 1.12, PI * 1.4, move |u: f64, v: f64| if u > 0.25 && u < 0.75 && v > 0.4 { WHITE } else { c6 }, 1.0);
    p.px(cx - r * 0.45, cy - r * 0.62, WHITE);
    p.px(cx + r * 0.48, cy + r * 0.5, c[6]);
    p.px(cx + r * 0.48 + 1.0, cy + r * 0.5, c[5]);
    // motes in front
    for m in motes(ph, r, nm) {
        if m.z >= 0.0 {
            p.px(cx + m.x, cy + m.y, WHITE);
            p.px(cx + m.x - (if m.i % 2 != 0 { -1.0 } else { 1.0 }), cy + m.y, c[5]);
            p.glow(cx + m.x, cy + m.y, 4.0, c[5], 0.35 * gl);
        }
    }
    // drips: one swells on its belly and lets go every DRIP seconds, landing with a plink and a ring
    let dt = (t % drip) / drip;
    let fall = (t % drip) - drip * LET;
    let y0 = cy + r + 3.0;
    let land = ((2.0 * -y0) / G).sqrt();
    if fall < 0.0 && dt > 0.2 {
        let s = smooth(0.2, LET, dt);
        p.circle(cx, cy + r + 1.0 + s * 1.5, 0.8 + s * 1.2, c[5], 1.0);
        p.px(cx - 0.5, cy + r + s * 1.5, c[6]);
    } else if fall >= 0.0 && fall < land {
        bead(p, cx, y0 + 0.5 * G * fall * fall, 0.0, G * fall, 2.0, &c, 1.0);
    } else if fall >= land {
        let since = fall - land;
        if since < 0.08 {
            p.px(cx, 0.0, WHITE);
        }
        ring(p, cx, 0.0, 1.5 + since * 18.0, SY, 1.1 * (1.0 - since / 0.4), &c, &RingOpts { n: 1.0, half: 1.0, seed: 3.0, hot: since < 0.05, ..RingOpts::DEFAULT });
    }
    // where the lens brings the light to a point, low on the far side: a bright fleck, pulsing
    let fx = cx + r * 0.36;
    let fy = cy + r * 0.4;
    let pulse = 0.8 + 0.2 * js::sin(tt * 4.0);
    p.circle(fx, fy, 1.6, c[6], 1.0);
    p.px(fx, fy, WHITE);
    p.glow(fx, fy, 9.0, c[5], 0.45 * pulse * gl);
    p.glow(cx, cy, r * 1.4, c[5], 0.22 * gl);
    p.glow(cx - r * 0.4, cy - r * 0.5, 6.0, WHITE, 0.25 * gl);
}
