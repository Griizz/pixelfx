// The bead swelling at the tip and the falling drop's tail follow Sprite Fusion's open-source blood
// (https://www.spritefusion.com/pixel-art-vfx/blood), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bead, ring, rock, RingOpts};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Drip",
        desc: "A bead swells under a wet stone tip and catches the light, pinches off, falls stretched by its speed and plinks into a puddle with a crown, a ring and a tiny rebound.",
        tags: &["water", "drip", "drop", "puddle", "cave", "ambient", "loop"],
        size: [72.0, 88.0],
        origin: [36.0, 78.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        // palette: WATER
        options: r##"{
            "palette": ["#0a1630", "#123063", "#1b5596", "#2a7fc4", "#45a9e3", "#86d3f5", "#cdf1ff", "#ffffff"],
            "height": 62,
            "source": true,
            "drop": 3,
            "puddle": 20,
            "splash": 1,
            "rebound": 1,
            "glow": 1,
            "seed": 1
        }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Light],
        steps: &[("drop", Step::Num(0.1)), ("splash", Step::Num(0.1)), ("rebound", Step::Num(0.1)), ("glow", Step::Num(0.1))],
        controls: &[
            Control { key: "height", label: "Fall height", group: "Drop", help: "How far the drop falls from the tip.", kind: ControlKind::Num { min: 24.0, max: 64.0, step: 1.0 } },
            Control { key: "source", label: "Dripstone", group: "Drop", help: "Draw the stone the water gathers on.", kind: ControlKind::Flag },
            Control { key: "drop", label: "Drop size", group: "Drop", help: "Radius of the falling drop.", kind: ControlKind::Num { min: 1.5, max: 4.5, step: 0.1 } },
            Control { key: "puddle", label: "Puddle radius", group: "Puddle", help: "How wide the puddle and its rings are.", kind: ControlKind::Num { min: 10.0, max: 30.0, step: 1.0 } },
            Control { key: "splash", label: "Crown height", group: "Puddle", help: "How high the flecks of the crown are thrown.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "rebound", label: "Rebound", group: "Puddle", help: "How high the bead springs back out of the puddle.", kind: ControlKind::Num { min: 0.0, max: 1.5, step: 0.1 } },
            Control { key: "glow", label: "Glow", group: "Water", help: "Strength of the wet light on the tip and puddle.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "palette", label: "Water colours", group: "Water", help: "Ramp of the water, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const D: f64 = 1.6;
const SY: f64 = 0.28;
const G: f64 = 760.0;
const LET: f64 = 0.78;
const PRX: f64 = 20.0;
const REBOUND: f64 = 0.06;
const BACK: f64 = 0.2;

// the stone the water gathers on: a lump of ceiling rock tapering to a dripstone point
fn dripstone(p: &mut Painter, h: f64) {
    let st = rock();
    // C_WET: the JS builds these by hand as ABGR ints, the same values hex() gives
    let wet = [hex("#5d6a86"), hex("#9fb6d6")];
    let top = -h - 14.0;
    p.shade(-24.0, top, 22.0, -h + 0.5, |x, y, out| {
        let under = top + 7.0 + js::sin(x * 0.45) * 1.2 + js::sin(x * 1.3 + 1.0) * 0.6 - (x + 4.0).abs() * 0.12;
        let cone = -h - x.abs() * 1.25;
        let bottom = js::max(under, js::min(cone, -h));
        let span = if x < 0.0 { 24.0 } else { 22.0 };
        if y > bottom || x.abs() > span - js::max(0.0, top + 3.0 - y) * 4.0 {
            return 0;
        }
        let rim = y > bottom - 1.0 || x.abs() > span - 1.0;
        let lx = (x + 24.0) / 46.0;
        let v = (y - top) / 14.0;
        out.c = if rim {
            st[0]
        } else if v < 0.25 {
            st[1]
        } else if y > under && x.abs() < 6.0 {
            if x < 0.0 {
                st[4]
            } else {
                st[2]
            }
        } else if lx < 0.3 {
            st[4]
        } else if lx < 0.62 {
            st[3]
        } else {
            st[2]
        };
        if !rim && (x - 9.0 - (y - top) * 0.4).abs() < 0.5 && v > 0.3 && v < 0.7 {
            out.c = st[0];
        }
        0
    });
    // a wet streak down to the point, catching the light
    let mut y = -h - 7.0;
    while y < -h {
        p.px(-1.0, y, if y > -h - 3.0 { wet[1] } else { wet[0] });
        y += 1.0;
    }
    p.px(-1.0, -h - 2.0, WHITE);
}

// the puddle: dark see-through water with a lit far edge, the drop's light in it
fn puddle(p: &mut Painter, c: &[u32], prx: f64) {
    let ry = prx * SY;
    let mut yy = (-ry).floor();
    while yy < ry {
        let mut xx = -prx;
        while xx < prx {
            let x = xx + 0.5;
            let y = yy + 0.5;
            let d = js::pow(x / prx, 2.0) + js::pow(y / ry, 2.0);
            if d <= 1.0 {
                p.blend(x, y, c[1], 0.72 * js::min(1.0, (1.0 - d) * 5.0));
            }
            xx += 1.0;
        }
        yy += 1.0;
    }
    // the far edge catches the light in one fine line
    let mut xx = -prx + 3.0;
    while xx < prx - 3.0 {
        let x = xx + 0.5;
        let y = -(1.0 - js::pow(x / prx, 2.0)).sqrt() * ry;
        p.dot(x, y + 0.5, if x.abs() < prx * 0.5 { c[4] } else { c[3] }, 0.95);
        xx += 1.0;
    }
}

fn land_at(h: f64) -> f64 {
    LET + ((2.0 * h) / G).sqrt()
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let h = o.num("height");
    let (prx, rk) = (o.num("puddle"), o.num("puddle") / PRX);
    puddle(p, &c, prx);
    let u = t - land_at(h);
    if u >= 0.0 {
        ring(p, 0.0, 0.0, (2.0 + 17.0 * ease::out_cubic(u / 0.75)) * rk, SY, 1.1 * (1.0 - u / 0.75), &c, &RingOpts { n: 2.0, gap: 2.5, half: -1.0, seed: 1.0, wob: 0.4, ..RingOpts::DEFAULT });
    }
    let v = t - land_at(h) - REBOUND - BACK;
    if v >= 0.0 {
        ring(p, 0.0, 0.0, (1.5 + 9.0 * ease::out_cubic(v / 0.5)) * rk, SY, 0.9 * (1.0 - v / 0.5), &c, &RingOpts { n: 1.0, half: -1.0, seed: 2.0, ..RingOpts::DEFAULT });
    }
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let h = o.num("height");
    let (rk, gl, drop) = (o.num("puddle") / PRX, o.num("glow"), o.num("drop"));
    let land = land_at(h);
    if o.flag("source") {
        dripstone(p, h);
    }
    // the bead swells at the tip, wobbling, and catches the light; its neck stretches before it lets go
    if t < LET {
        let k = t / LET;
        let r = 0.7 + 2.3 * ease::in_quad(k);
        let wob = 0.15 * js::sin(t * 26.0) * k;
        let neck = smooth(0.82, 1.0, k) * 2.5;
        let cy = -h + r + neck;
        if neck > 0.2 {
            p.line(0.0, -h, 0.0, cy - r, c[5], 1.0);
        }
        p.ellipse(
            0.0,
            cy,
            r * (1.0 - wob),
            r * (1.0 + wob) + 0.3 * k,
            |d: f64, a: f64| {
                if d > 0.72 {
                    if js::cos(a) < 0.0 && js::sin(a) < 0.3 {
                        c[5]
                    } else {
                        c[3]
                    }
                } else if d < 0.35 && js::cos(a) > 0.0 {
                    c[6]
                } else {
                    c[4]
                }
            },
            1.0,
        );
        if r > 1.0 {
            p.px(-r * 0.4, cy - r * 0.45, WHITE);
        }
        p.glow(0.0, cy, 4.0 + r * 2.0, c[5], (0.14 + 0.14 * k) * gl);
    } else {
        // a little of it springs back up the tip after it lets go
        let s = (t - LET) / 0.15;
        if s < 1.0 {
            p.ellipse(0.0, -h + 0.8, 1.2 * (1.0 - s * 0.6), 1.0 + js::sin(s * PI) * 0.8, c[4], 1.0);
        }
    }
    // the fall, stretched by its speed
    let f = t - LET;
    if f > 0.0 && t < land {
        let y = -h + 3.0 + 0.5 * G * f * f;
        let vy = G * f;
        bead(p, 0.0, y, 0.0, vy, drop, &c, 1.0);
        p.glow(0.0, y, 6.0, c[5], 0.2 * gl);
    }
    // the plink: a white fleck, a little crown thrown up, the near half of the ring, light
    let u = t - land;
    if u >= 0.0 {
        ring(
            p,
            0.0,
            0.0,
            (2.0 + 17.0 * ease::out_cubic(u / 0.75)) * rk,
            SY,
            1.1 * (1.0 - u / 0.75),
            &c,
            &RingOpts { n: 2.0, gap: 2.5, half: 1.0, hot: u < 0.08, seed: 1.0, wob: 0.4, glint: if u < 0.5 { 1.0 - u * 2.0 } else { 0.0 } },
        );
        if u < 0.06 {
            p.px(0.0, 0.0, WHITE);
            p.px(-1.0, 0.0, c[6]);
            p.px(1.0, 0.0, c[6]);
            p.glow(0.0, -1.0, 10.0, c[5], 0.5 * (1.0 - u / 0.06) * gl);
        }
        // the crown: three flecks thrown out and back
        for [vx, vh] in [[-26.0, 70.0], [24.0, 64.0], [-6.0, 90.0]] {
            let hh = vh * o.num("splash") * u - 0.5 * G * u * u;
            if hh > 0.0 && u < 0.3 {
                p.px(vx * u, -hh, if u < 0.1 { WHITE } else { c[6] });
            }
        }
        // the rebound: a bead pops up out of the middle and drops back
        let r = u - REBOUND;
        let hh = 52.0 * o.num("rebound") * r - 0.5 * G * 0.5 * r * r * 2.0;
        if r > 0.0 && hh > 0.0 {
            p.line(0.0, -1.0, 0.0, -hh + 1.0, c[5], 1.0);
            p.circle(0.0, -hh, 1.1, c[6], 1.0);
            p.px(0.0, -hh - 1.0, WHITE);
        }
        let v = u - REBOUND - BACK;
        if v >= 0.0 {
            ring(p, 0.0, 0.0, (1.5 + 9.0 * ease::out_cubic(v / 0.5)) * rk, SY, 0.9 * (1.0 - v / 0.5), &c, &RingOpts { n: 1.0, half: 1.0, seed: 2.0, hot: v < 0.06, ..RingOpts::DEFAULT });
        }
        p.glow(0.0, 0.0, 18.0, c[4], 0.22 * (1.0 - clamp01(u / 0.6)) * gl);
    }
    // the tip and the drop shimmer in the puddle
    p.on(Layer::Back);
    let sh = if js::sin(t * 20.0) > 0.0 { 0.0 } else { 1.0 };
    p.px(-1.0 + sh, 2.0, c[4]);
    if f > 0.0 && t < land {
        let ry = 2.0 + 0.5 * G * f * f * 0.04;
        p.px(sh, js::min(4.0, ry), c[5]);
    }
    // the wet light under the tip and in the puddle
    p.glow(0.0, -h + 2.0, 8.0, c[5], 0.16 * gl);
    p.glow(0.0, 0.0, 26.0, c[3], 0.14 * gl);
}
