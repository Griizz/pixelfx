// The swirl's texture (streaks laid along a differentially wound flow, light on the brightest pixels) is adapted
// from Sprite Fusion's open-source black hole (https://www.spritefusion.com/pixel-art-vfx/black-hole), MIT License, Copyright (c) 2026 Hugo Duprez.
use pixelfx::core::bounds::{ellipse_reach, glow_reach, sweep};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Whirlpool",
        desc: "Seen from above, dark water winds into a vortex: foam arms spiral in, darkening as they're drawn down into a deep eye with a lit far rim, flecks of foam circling in after them.",
        tags: &["water", "whirlpool", "vortex", "maelstrom", "swirl", "top-down", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "dark",
        // palette: WATER
        options: r##"{
            "palette": ["#0a1630", "#123063", "#1b5596", "#2a7fc4", "#45a9e3", "#86d3f5", "#cdf1ff", "#ffffff"],
            "size": 60,
            "eye": 0.16,
            "arms": 7,
            "winding": 2.4,
            "flecks": 30,
            "glints": 8,
            "glow": 1,
            "seed": 5
        }"##,
        steps: &[("eye", Step::Num(0.01)), ("winding", Step::Num(0.1)), ("glow", Step::Num(0.1))],
        controls: &[
            Control { key: "size", label: "Radius", group: "Vortex", help: "How wide the whirlpool is.", kind: ControlKind::Num { min: 30.0, max: 62.0, step: 1.0 } },
            Control { key: "eye", label: "Eye size", group: "Vortex", help: "How big the dark eye at the centre is.", kind: ControlKind::Num { min: 0.08, max: 0.3, step: 0.01 } },
            Control { key: "arms", label: "Foam arms", group: "Foam", help: "Arms of foam spiralling in.", kind: ControlKind::Count { min: 3, max: 12 } },
            Control { key: "winding", label: "Winding", group: "Foam", help: "How tightly the arms wind round the eye.", kind: ControlKind::Num { min: 0.8, max: 4.0, step: 0.1 } },
            Control { key: "flecks", label: "Foam flecks", group: "Foam", help: "Flecks of foam circling in after the arms.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "glints", label: "Glints", group: "Light", help: "Glints winking on the foam.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "glow", label: "Glow", group: "Light", help: "Strength of the sheen and the glow off the eye's rim.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "palette", label: "Water colours", group: "Light", help: "Ramp of the water, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const D: f64 = 3.0;
const SY: f64 = 0.6;

/// where the glints sit (of the radius), and the lights (radius, strength): a glint's, the sheen's (per radius), the
/// eye's (per radius times the eye, base) and the eye's rim's (per eye height, radius)
const GLINT_RHO: [f64; 2] = [0.35, 0.8];
const GLINT_LIGHT: (f64, f64) = (5.0, 0.4);
const SHEEN: (f64, f64) = (0.9, 0.2);
const EYE_LIGHT: (f64, f64, f64) = (1.6, 6.0, 0.28);
const RIM_LIGHT: (f64, f64, f64) = (0.8, 14.0, 0.32);

// the pool (an ellipse: the flecks and the foam stay inside it), the glints on the foam, and the lights, which go
// farther down the page than the pool does
fn extent(o: &Opts) -> Extent {
    let (rad, eye, gl) = (o.num("size"), o.num("eye"), o.num("glow"));
    let ry = rad * SY;
    let mut e = ellipse_reach(0.0, 0.0, rad, ry);
    if o.num("glints") > 0.0 {
        e = e.union(sweep(glow_reach(0.0, 0.0, GLINT_LIGHT.0, GLINT_LIGHT.1), [-GLINT_RHO[1] * rad, GLINT_RHO[1] * rad], [-GLINT_RHO[1] * ry, GLINT_RHO[1] * ry]));
    }
    e.union(glow_reach(0.0, 0.0, rad * SHEEN.0, SHEEN.1 * gl))
        .union(glow_reach(0.0, 0.0, rad * eye * EYE_LIGHT.0 + EYE_LIGHT.1, EYE_LIGHT.2 * gl))
        .union(glow_reach(0.0, -ry * eye * RIM_LIGHT.0, RIM_LIGHT.1, RIM_LIGHT.2 * gl))
}

// the whirlpool's shape: eye size (0 to 1 of the radius), arm count, winding
#[derive(Clone, Copy)]
struct W {
    eye: f64,
    arms: f64,
    k: f64,
}

// the flow at radius rho (0 eye, 1 rim), angle th: thin streaks of foam laid along a log spiral
fn foam(rho: f64, th: f64, ph: f64, w: W) -> f64 {
    let s = js::log(js::max(rho, 0.02));
    let a = th + w.k * s + ph * TAU;
    let b = th + w.k * 1.35 * s + ph * TAU * 2.0;
    let one = js::pow(0.5 + 0.5 * js::cos(w.arms * a + 0.9 * js::sin(3.0 * a + s * 4.0)), 26.0);
    let two = js::pow(0.5 + 0.5 * js::cos(11.0 * b + 1.3), 34.0) * 0.7;
    // finer streaks crowd in near the eye, where the water runs fastest
    let three = js::pow(0.5 + 0.5 * js::cos(17.0 * (th + w.k * 0.8 * s + ph * TAU * 3.0)), 30.0) * 0.8 * js::max(0.0, 1.0 - (rho - w.eye) * 2.2);
    let dash = 0.55 + 0.45 * js::sin(s * 22.0 - ph * TAU * 4.0 + a * 2.0);
    (one + two + three) * dash
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ph = t / D;
    let rad = o.num("size");
    let w = W { eye: o.num("eye"), arms: o.num("arms"), k: o.num("winding") };
    let gl = o.num("glow");
    let ry = rad * SY;
    p.on(Layer::Back);
    // p.shade whose callback also blends: shade's per-pixel logic with each
    p.each(-rad, -ry, rad, ry, |p, x, y, sx, sy| {
        let dx = x / rad;
        let dy = y / ry;
        let rho = js::hypot(dx, dy);
        if rho > 1.0 {
            return;
        }
        let th = js::atan2(dy, dx);
        let mut oc: u32 = 0;
        let mut ol: u32 = 0;
        let mut ok = 0.0;
        // the eye: a hole down into the dark, its far wall lit, a ring of foam racing round its lip
        if rho < w.eye {
            let far = -dy / rho;
            // the far wall of the funnel, lit, falling off into the dark below the lip on the near side
            let wall = (rho / w.eye - 0.35) / 0.65;
            oc = if far > 0.0 {
                if wall > 0.8 {
                    if far > 0.6 {
                        c[5]
                    } else {
                        c[4]
                    }
                } else if wall > 0.45 {
                    c[3]
                } else if wall > 0.15 {
                    c[2]
                } else {
                    c[0]
                }
            } else if wall > 0.85 && far > -0.5 {
                c[2]
            } else {
                c[0]
            };
        } else {
            let k = (rho - w.eye) / (1.0 - w.eye);
            let fade = 1.0 - smooth(0.62, 1.0, k);
            // dark see-through water, darker toward the eye, a faint sheen mid-way
            p.blend(x, y, if k < 0.25 { c[0] } else { c[1] }, (0.75 - 0.25 * k) * (1.0 - smooth(0.8, 1.0, k)));
            if k > 0.3 && k < 0.8 {
                p.blend(x, y, c[2], 0.18 * js::sin(PI * (k - 0.3) / 0.5));
            }
            if k < 0.035 {
                // the foam ring round the eye
                let g = 0.5 + 0.5 * js::cos(th * 9.0 - ph * TAU * 6.0);
                oc = if g > 0.7 {
                    WHITE
                } else if g > 0.3 {
                    c[6]
                } else {
                    c[4]
                };
            } else {
                let i = foam(rho, th, ph, w) * fade * js::min(1.0, (k - 0.08) * 4.0) * (0.45 + 0.55 * js::sin(PI * js::min(1.0, k * 1.25)));
                if i > 0.12 {
                    oc = if i > 0.75 {
                        WHITE
                    } else if i > 0.45 {
                        c[6]
                    } else if i > 0.25 {
                        c[5]
                    } else {
                        c[4]
                    };
                    if i > 0.25 {
                        ol = c[5];
                        ok = 0.08 + 0.14 * js::min(1.0, i);
                    }
                }
            }
        }
        if oc != 0 {
            p.put(sx, sy, oc, 1.0);
        }
        if ok > 0.0 {
            p.add(sx, sy, if ol != 0 { ol } else { oc }, ok);
        }
    });
    let seed = o.num("seed");
    // flecks of foam drawn round and in along the arms, each a short streak along its path
    cycle(t, D, o.num("flecks") as usize, seed, |g: &Rng| g.range(1.2, 2.2), |age, life, r, _| {
        let u = age / life;
        let rho = 0.8 - 0.62 * u * u;
        let a0 = r.range(0.0, TAU);
        let th = a0 - w.k * js::log(rho);
        let ang = th - age * (1.5 + 2.2 / rho);
        let x = js::cos(ang) * rho * rad;
        let y = js::sin(ang) * rho * ry;
        let ang2 = ang + 0.12 / rho;
        let x2 = js::cos(ang2) * rho * rad;
        let y2 = js::sin(ang2) * rho * ry;
        if u > 0.85 && r.next() < (u - 0.85) * 6.0 {
            return;
        }
        p.line(
            x2,
            y2,
            x,
            y,
            if u < 0.2 {
                c[5]
            } else if u < 0.6 {
                WHITE
            } else {
                c[6]
            },
            1.0,
        );
    });
    // glints winking on the foam
    cycle(t, D, o.num("glints") as usize, seed + 3.0, |g: &Rng| g.range(0.25, 0.45), |age, life, r, _| {
        let rho = r.range(GLINT_RHO[0], GLINT_RHO[1]);
        let th = r.range(0.0, TAU) - age * 2.5;
        let k = js::sin((PI * age) / life);
        let x = js::cos(th) * rho * rad;
        let y = js::sin(th) * rho * ry;
        if foam(rho, th, ph, w) < 0.35 {
            return;
        }
        p.px(x, y, WHITE);
        if k > 0.55 {
            for [dx, dy] in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]] {
                p.px(x + dx, y + dy, c[6]);
            }
        }
        p.glow(x, y, GLINT_LIGHT.0, c[5], GLINT_LIGHT.1 * k);
    });
    // light: a cool sheen on the swirl, a glow off the eye's lit rim
    p.glow(0.0, 0.0, rad * SHEEN.0, c[4], SHEEN.1 * gl);
    p.glow(0.0, 0.0, rad * w.eye * EYE_LIGHT.0 + EYE_LIGHT.1, c[5], EYE_LIGHT.2 * gl);
    p.glow(0.0, -ry * w.eye * RIM_LIGHT.0, RIM_LIGHT.1, c[5], RIM_LIGHT.2 * gl);
}
