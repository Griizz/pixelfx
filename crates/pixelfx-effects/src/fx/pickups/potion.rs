// The bubbles (lit and shaded rims, a highlight, a dotted pop) follow Sprite Fusion's open-source bubbles
// (https://www.spritefusion.com/pixel-art-vfx/bubbles), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{blob_shadow, blob_shadow_reach, glint, glint_reach, pool, Offscreen};
use pixelfx::core::bounds::{box_reach, glow_radius, reach, sweep};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 2.4;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Potion",
        desc: "A round glass flask of glowing brew rocks in the air: the brew sloshes behind the rock, bubbles rise and pop, light glows through the glass, wisps curl off the cork.",
        tags: &["pickup", "potion", "flask", "brew", "magic", "loop"],
        geometry,
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#1a0516", "#3d0a33", "#701560", "#b0228f", "#f53cd1", "#ff86e6", "#ffd2f6", "#ffffff"],
            "hover": 17,
            "rock": 0.13,
            "slosh": 1,
            "bubbles": 10,
            "wisps": 7,
            "glow": 0.22,
            "seed": 5
        }"##,
        controls: &[
            Control { key: "hover", label: "Hover height", group: "Flask", help: "How high the flask floats, in pixels.", kind: ControlKind::Num { min: 10.0, max: 24.0, step: 1.0 } },
            Control { key: "rock", label: "Rock", group: "Flask", help: "How far the flask rocks back and forth.", kind: ControlKind::Num { min: 0.0, max: 0.3, step: 0.01 } },
            Control { key: "slosh", label: "Slosh", group: "Brew", help: "How much the brew sloshes.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "bubbles", label: "Bubbles", group: "Brew", help: "Bubbles rising through the brew.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "glow", label: "Brew glow", group: "Brew", help: "Strength of the light glowing through the glass.", kind: ControlKind::Num { min: 0.0, max: 0.5, step: 0.02 } },
            Control { key: "wisps", label: "Cork wisps", group: "Wisps", help: "Wisps curling up off the cork.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "palette", label: "Brew colours", group: "Colour", help: "Brew ramp, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const RB: f64 = 7.0;
const NECK: f64 = 2.0;
const LIP: f64 = -12.0;
const CORK_TOP: f64 = -16.0;
const CORK: &[&str] = &["#2a160c", "#4e2c16", "#7a4a26", "#a8703a", "#d09a5a"];
// what reaches: how far the flask bobs, the brew's glow (radius, down from the flask's centre) and the glow of its
// heart (radius, strength and swing, down), the glint's arm and strength, the floor's shadow half-width and light
// pool (half-width, half-height, centre, strength), and the cork's wisps: life, speed, sway (base, growth), start
// out, start up, glow and its strength
const BOB: f64 = 1.4;
const BREW_GLOW: [f64; 2] = [26.0, 1.5];
const HEART_GLOW: [f64; 2] = [10.0, 2.0];
const HEART_K: [f64; 2] = [0.38, 0.08];
const GLINT_ARM: f64 = 2.6;
const GLINT_K: f64 = 0.4;
const SHADOW_RX: f64 = 7.5;
const POOL: [f64; 4] = [18.0, 3.0, 0.5, 0.3];
const WISP_LIFE: [f64; 2] = [1.2, 1.8];
const WISP_SPEED: [f64; 2] = [11.0, 16.0];
const WISP_SWAY: [f64; 2] = [0.8, 3.2];
const WISP_X0: f64 = 1.0;
const WISP_UP: f64 = 1.0;
const WISP_GLOW: [f64; 2] = [4.0, 0.3];

// the flask hovers and rocks; the brew's surface stays level in the world and lags behind the rock
fn pose(ph: f64, o: &Opts) -> (f64, f64) {
    (-o.num("hover") - BOB * js::sin(ph * TAU), o.num("rock") * js::sin(ph * TAU + 0.4))
}
fn surface(x: f64, ph: f64, slosh: f64) -> f64 {
    -0.5 + (0.17 * slosh) * js::sin(ph * TAU - 0.9) * x + (0.45 * slosh) * js::sin(x * 0.85 + ph * TAU * 3.0)
}

// the flask bobs by `BOB` about `hover` and rocks by up to `rock`: its cork top (`CORK_TOP` up, `NECK + 0.2` across)
// swings out, round it goes the outline and cell slop (2); its glows, the glint, the wisps (swaying out to
// `WISP_X0 + WISP_SWAY` and rising `WISP_SPEED` for their life) and, on the floor, the shadow and light pool
fn geometry(o: &Opts) -> Geometry {
    let (hover, rock) = (o.num("hover"), o.num("rock"));
    let cork = NECK + 0.2;
    let side = js::max(RB, -CORK_TOP * js::sin(rock) + cork) + 2.0;
    let mut e = Extent::new(side, js::hypot(-CORK_TOP, cork) + 2.0, side, RB + 2.0)
        .union(reach(0.0, BREW_GLOW[1], glow_radius(BREW_GLOW[0], o.num("glow"))))
        .union(reach(0.0, HEART_GLOW[1], glow_radius(HEART_GLOW[0], HEART_K[0] + HEART_K[1])))
        .union(sweep(glint_reach(GLINT_ARM, GLINT_K), [-4.0, -4.0], [-4.0, -4.0]));
    if o.num("wisps") > 0.0 {
        let x = WISP_X0 + WISP_SWAY[0] + WISP_SWAY[1] * WISP_LIFE[1];
        let up = -CORK_TOP + WISP_UP + WISP_SPEED[1] * WISP_LIFE[1];
        e = e.union(sweep(reach(0.0, 0.0, glow_radius(WISP_GLOW[0], WISP_GLOW[1])), [-x, x], [-up, -(-CORK_TOP + WISP_UP)]));
    }
    let e = sweep(e, [0.0, 0.0], [-(hover + BOB), -(hover - BOB)]);
    e.union(blob_shadow_reach([0.0, 0.0], SHADOW_RX, 0.0)).union(box_reach(-POOL[0], POOL[2] - POOL[1], POOL[0], POOL[2] + POOL[1])).slack().geometry()
}

#[allow(clippy::too_many_arguments)]
fn flask(p: &mut Painter, c: &[u32], t: f64, ph: f64, cy: f64, tilt: f64, o: &Opts) {
    let (seed, slosh) = (o.num("seed"), o.num("slosh"));
    let ink = hex("#120d1a");
    let glass = hex("#2a2236");
    let cork = ramp(CORK);
    let ct = js::cos(tilt);
    let st = js::sin(tilt);
    let mut l = Offscreen::new(40, 44);
    l.begin(-20.0, cy.floor() - 22.0);
    l.fill(-20.0, cy.floor() - 22.0, 19.0, cy.floor() + 12.0, |px, py| {
        let wx = px;
        let wy = py - cy;
        let fx = wx * ct + wy * st;
        let fy = -wx * st + wy * ct;
        let d = js::hypot(fx, fy);
        // the cork, the lip, the neck and the bulb, in the flask's own frame
        if (CORK_TOP..LIP - 0.5).contains(&fy) && fx.abs() <= NECK + 0.2 {
            return cork[if fy < CORK_TOP + 1.0 {
                4
            } else if fx < -0.6 {
                3
            } else if fx > 1.0 {
                1
            } else {
                2
            }];
        }
        if (LIP - 0.5..LIP + 1.0).contains(&fy) && fx.abs() <= NECK + 1.4 {
            return if fx < 0.0 { mix(WHITE, c[6], 0.4) } else { mix(glass, c[5], 0.45) };
        }
        let in_neck = (LIP + 1.0..-RB + 2.0).contains(&fy) && fx.abs() <= NECK + 0.6;
        if d > RB && !in_neck {
            return 0;
        }
        let wall = if in_neck { fx.abs() > NECK - 0.5 } else { d > RB - 1.0 };
        // the brew: below its sloshing surface, glowing from within, a bright skin on top
        let s = surface(wx, ph, slosh);
        let depth = wy - s;
        if !wall && !in_neck && depth > 0.0 {
            // dark at the bottom and the edges, a lit heart, a bright skin with a sheen on its left
            let core = 1.0 - js::hypot(wx * 0.85, wy - 1.8) / RB;
            if depth < 0.9 {
                return if wx < -1.5 && wx > -4.5 { WHITE } else { c[6] };
            }
            let mut k: i32 = if core > 0.62 {
                5
            } else if core > 0.38 {
                4
            } else if core > 0.18 {
                3
            } else {
                2
            };
            if depth < 1.9 && k < 5 {
                k += 1;
            }
            if wx > 1.5 && wy > 2.0 {
                k -= 1;
            }
            return c[k.clamp(2, 6) as usize];
        }
        if wall {
            // the glass: catching light on its left, showing the brew through its lower half
            let lit = (-fx * 0.75 - fy * 0.66) / js::max(1.0, d);
            if in_neck {
                return if fx < 0.0 { mix(glass, c[6], 0.55) } else { mix(glass, c[5], 0.3) };
            }
            if lit > 0.82 {
                return mix(WHITE, c[6], 0.3);
            }
            if lit > 0.3 {
                return mix(glass, c[6], 0.5);
            }
            return if depth > 0.0 { c[3] } else { mix(glass, c[5], 0.28) };
        }
        // empty glass above the brew
        glass
    });
    l.outline(ink, false).draw(p, 0.0, 0.0, 1.0, None);
    // a curved streak of light on the glass, and a pin-point
    let mut a = 3.45;
    while a < 4.35 {
        let lx = js::cos(a + tilt) * (RB - 2.2);
        let ly = js::sin(a + tilt) * (RB - 2.2);
        p.px(lx, cy + ly, if a > 3.7 && a < 4.1 { WHITE } else { mix(WHITE, c[6], 0.5) });
        a += 0.04;
    }
    p.px(js::round(2.0 * js::cos(tilt) + 3.0 * js::sin(tilt)), js::round(cy - 3.0), WHITE);
    // bubbles rising through the brew and popping at its surface
    cycle(t, D, o.num("bubbles") as usize, seed, |g: &Rng| g.range(0.7, 1.3), |age, life, r, _| {
        let x0 = r.range(-4.0, 4.0);
        let r0 = r.range(0.6, 1.7);
        let vy = r.range(7.0, 13.0);
        let f = r.range(5.0, 9.0);
        let x = x0 + js::sin(age * f + r.range(0.0, TAU)) * 0.7;
        let y = cy + 5.5 - vy * age;
        let ph2 = (t + age) / D;
        let top = cy + surface(x, ph2, slosh);
        if y > top + 0.8 {
            let rr = r0 * (0.7 + 0.5 * (age / life));
            if js::hypot(x, y - cy) > RB - 1.5 {
                return;
            }
            if rr < 0.95 {
                p.px(x, y, c[6]);
            } else {
                p.px(x, y, c[3]);
                p.px(x + 1.0, y, c[6]);
                p.px(x, y - 1.0, WHITE);
                p.px(x + 1.0, y - 1.0, c[6]);
                if rr > 1.4 {
                    p.px(x - 1.0, y, c[5]);
                    p.px(x, y + 1.0, c[4]);
                }
            }
            p.glow(x + 0.5, y, 3.0, c[6], 0.15);
        } else {
            // the pop: a little arc of light and two flecks thrown up
            let k = clamp01((top + 0.8 - y) / 3.0);
            if k >= 1.0 {
                return;
            }
            let mut a = PI;
            while a < TAU {
                p.dot(x + js::cos(a) * (1.0 + k * 2.0), top - 0.5 + js::sin(a) * (1.0 + k * 2.0) * 0.5, if k < 0.5 { WHITE } else { c[6] }, 1.2 - k);
                a += 0.6;
            }
            p.dot(x - 1.0, top - 1.5 - k * 3.0, c[6], 1.0 - k);
            p.dot(x + 1.5, top - 2.0 - k * 4.0, WHITE, 1.0 - k);
        }
    });
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ph = t / D;
    let (y, _) = pose(ph, o);
    blob_shadow(p, 0.0, SHADOW_RX, 0.8 - (-y - o.num("hover") + BOB) * 0.06, 0.0);
    // light thrown on the floor through the brew
    pool(p, 0.0, POOL[2], POOL[0], POOL[1], c[5], POOL[3]);
    // wisps curling up off the cork: thin trails of light that sway wider as they rise and fade
    p.on(Layer::Base);
    cycle(t, D, o.num("wisps") as usize, o.num("seed") + 1.0, |g: &Rng| g.range(WISP_LIFE[0], WISP_LIFE[1]), |age, life, r, _| {
        let side = r.sign();
        let f = r.range(3.0, 4.5);
        let ph0 = r.range(0.0, TAU);
        let vy = r.range(WISP_SPEED[0], WISP_SPEED[1]);
        let x0 = r.range(-WISP_X0, WISP_X0);
        let at = |a: f64| [x0 + js::sin(a * f + ph0) * (WISP_SWAY[0] + a * WISP_SWAY[1]) * side, y + CORK_TOP - WISP_UP - a * vy];
        for i in 0..9 {
            let fi = i as f64;
            let a = age - fi * 0.04;
            if a < 0.0 {
                break;
            }
            let [x, yy] = at(a);
            let k = (1.0 - a / life) * js::min(1.0, a / 0.15) * (1.0 - fi / 9.0);
            p.dot(x, yy, if i == 0 { WHITE } else if i < 3 { c[6] } else { c[5] }, k * 1.4);
            if i == 0 {
                p.glow(x, yy, WISP_GLOW[0], c[5], WISP_GLOW[1] * k);
            }
        }
    });
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ph = t / D;
    let (y, tilt) = pose(ph, o);
    // the brew glows through the glass
    p.glow(0.0, y + BREW_GLOW[1], BREW_GLOW[0], c[4], o.num("glow"));
    flask(p, &c, t, ph, y, tilt, o);
    p.glow(0.0, y + HEART_GLOW[1], HEART_GLOW[0], c[5], HEART_K[0] + HEART_K[1] * js::sin(ph * TAU * 2.0));
    // a glint on the glass now and then
    let g = ((ph + 0.2) % 0.5) / 0.5;
    if g < 0.16 {
        glint(p, -4.0, y - 4.0, GLINT_ARM * js::sin((g / 0.16) * PI), WHITE, GLINT_K, scale(WHITE, 0.8));
    }
}
