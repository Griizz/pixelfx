// The bead swelling at the tip and the falling drop's tail follow Sprite Fusion's open-source blood
// (https://www.spritefusion.com/pixel-art-vfx/blood), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bead, bead_reach, ring, ring_reach, rock, RingOpts};
use pixelfx::core::bounds::{box_reach, ellipse_reach, glow_reach, reach, rect, sweep};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Drip",
        desc: "A bead swells under a wet stone tip and catches the light, pinches off, falls stretched by its speed and plinks into a puddle with a crown, a ring and a tiny rebound.",
        tags: &["water", "drip", "drop", "puddle", "cave", "ambient", "loop"],
        canvas: reach!(extent),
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
/// the dripstone's box: its width, and its height above the tip
const STONE_X: [f64; 2] = [-24.0, 22.0];
const STONE_UP: f64 = 14.0;
/// the swelling bead: its radius (start, growth), wobble, stretch, neck and glow (radius, growth), strength
const TIP_R: [f64; 2] = [0.7, 2.3];
const TIP_WOB: f64 = 0.15;
const TIP_TALL: f64 = 0.3;
const NECK: f64 = 2.5;
const TIP_GLOW: (f64, f64) = (4.0, 2.0);
const TIP_K: [f64; 2] = [0.14, 0.14];
/// the falling bead starts this far under the tip, and its glow
const FALL_Y0: f64 = 3.0;
const DROP_LIGHT: (f64, f64) = (6.0, 0.2);
/// the rings (radius at the start and growth, in puddle widths), their gap and wander
const RING: [f64; 2] = [2.0, 17.0];
const RING2: [f64; 2] = [1.5, 9.0];
const RING_GAP: f64 = 2.5;
const RING_WOB: f64 = 0.4;
/// the crown flecks: (sideways speed, up speed) and how long they fly; the rebound's up speed and radius
const CROWN: [[f64; 2]; 3] = [[-26.0, 70.0], [24.0, 64.0], [-6.0, 90.0]];
const CROWN_LIFE: f64 = 0.3;
const REBOUND_V: f64 = 52.0;
const REBOUND_R: f64 = 1.1;
/// lights (radius, strength): the plink's flash, the splash, the tip, the puddle
const FLASH_LIGHT: (f64, f64) = (10.0, 0.5);
const PLINK_LIGHT: (f64, f64) = (18.0, 0.22);
const TIP_LIGHT: (f64, f64) = (8.0, 0.16);
const POOL_LIGHT: (f64, f64) = (26.0, 0.14);

// the stone the water gathers on: a lump of ceiling rock tapering to a dripstone point
fn dripstone(p: &mut Painter, h: f64) {
    let st = rock();
    // C_WET: the JS builds these by hand as ABGR ints, the same values hex() gives
    let wet = [hex("#5d6a86"), hex("#9fb6d6")];
    let top = -h - STONE_UP;
    p.shade(STONE_X[0], top, STONE_X[1], -h + 0.5, |x, y, out| {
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

// the dripstone, the puddle with its rings (the outer crest goes to `RING` and wanders by `RING_WOB`; the glint is on
// the first), the bead at the tip through its swelling, the falling bead (its tail grows with the speed it lands at),
// the crown's flecks, the rebound at its peak and the lights
fn extent(o: &Opts) -> Extent {
    let (h, prx, gl) = (o.num("height"), o.num("puddle"), o.num("glow"));
    let rk = prx / PRX;
    let mut e = ellipse_reach(0.0, 0.0, prx, prx * SY);
    e = e.union(ring_reach(0.0, 0.0, (RING[0] + RING[1]) * rk, SY, RING_WOB, 1.0));
    e = e.union(ring_reach(0.0, 0.0, (RING2[0] + RING2[1]) * rk, SY, 0.0, 0.0));
    if o.flag("source") {
        e = e.union(box_reach(STONE_X[0], -h - STONE_UP, STONE_X[1], -h + 0.5));
    }
    // the bead swells (its radius and neck follow k) and its glow grows with it
    for i in 0..=64 {
        let k = i as f64 / 64.0;
        let r = TIP_R[0] + TIP_R[1] * ease::in_quad(k);
        let cy = -h + r + smooth(0.82, 1.0, k) * NECK;
        e = e.union(ellipse_reach(0.0, cy, r, r * (1.0 + TIP_WOB) + TIP_TALL * k));
        e = e.union(glow_reach(0.0, cy, TIP_GLOW.0 + r * TIP_GLOW.1, (TIP_K[0] + TIP_K[1] * k) * gl));
    }
    // the fall, from the tip to the puddle, at up to the speed it lands at
    let speed = (2.0 * G * h).sqrt();
    let fall = [-h + FALL_Y0, FALL_Y0];
    e = e.union(sweep(bead_reach(0.0, 0.0, speed), [0.0; 2], fall));
    e = e.union(sweep(glow_reach(0.0, 0.0, DROP_LIGHT.0, DROP_LIGHT.1 * gl), [0.0; 2], fall));
    let vx = CROWN.iter().fold([0.0, 0.0], |m, v| [f64::min(m[0], v[0]), f64::max(m[1], v[0])]);
    let vh = CROWN.iter().fold([f64::MAX, 0.0], |m, v| [f64::min(m[0], v[1]), f64::max(m[1], v[1])]);
    let s = o.num("splash");
    e = e.union(fly_box(0.0, 0.0, vx, [-vh[1] * s, -vh[0] * s], G, 0.0, CROWN_LIFE).grow(0.5));
    let peak = js::pow(REBOUND_V * o.num("rebound"), 2.0) / (2.0 * G);
    e = e.union(reach(0.0, -peak, REBOUND_R));
    e.union(glow_reach(0.0, -1.0, FLASH_LIGHT.0, FLASH_LIGHT.1 * gl))
        .union(glow_reach(0.0, 0.0, PLINK_LIGHT.0, PLINK_LIGHT.1 * gl))
        .union(glow_reach(0.0, -h + 2.0, TIP_LIGHT.0, TIP_LIGHT.1 * gl))
        .union(glow_reach(0.0, 0.0, POOL_LIGHT.0, POOL_LIGHT.1 * gl))
        .union(rect([-1.0, 1.0], [0.0, 4.0]).grow(1.0))
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let h = o.num("height");
    let (prx, rk) = (o.num("puddle"), o.num("puddle") / PRX);
    puddle(p, &c, prx);
    let u = t - land_at(h);
    if u >= 0.0 {
        ring(p, 0.0, 0.0, (RING[0] + RING[1] * ease::out_cubic(u / 0.75)) * rk, SY, 1.1 * (1.0 - u / 0.75), &c, &RingOpts { n: 2.0, gap: RING_GAP, half: -1.0, seed: 1.0, wob: RING_WOB, ..RingOpts::DEFAULT });
    }
    let v = t - land_at(h) - REBOUND - BACK;
    if v >= 0.0 {
        ring(p, 0.0, 0.0, (RING2[0] + RING2[1] * ease::out_cubic(v / 0.5)) * rk, SY, 0.9 * (1.0 - v / 0.5), &c, &RingOpts { n: 1.0, half: -1.0, seed: 2.0, ..RingOpts::DEFAULT });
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
        let r = TIP_R[0] + TIP_R[1] * ease::in_quad(k);
        let wob = TIP_WOB * js::sin(t * 26.0) * k;
        let neck = smooth(0.82, 1.0, k) * NECK;
        let cy = -h + r + neck;
        if neck > 0.2 {
            p.line(0.0, -h, 0.0, cy - r, c[5], 1.0);
        }
        p.ellipse(
            0.0,
            cy,
            r * (1.0 - wob),
            r * (1.0 + wob) + TIP_TALL * k,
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
        p.glow(0.0, cy, TIP_GLOW.0 + r * TIP_GLOW.1, c[5], (TIP_K[0] + TIP_K[1] * k) * gl);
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
        let y = -h + FALL_Y0 + 0.5 * G * f * f;
        let vy = G * f;
        bead(p, 0.0, y, 0.0, vy, drop, &c, 1.0);
        p.glow(0.0, y, DROP_LIGHT.0, c[5], DROP_LIGHT.1 * gl);
    }
    // the plink: a white fleck, a little crown thrown up, the near half of the ring, light
    let u = t - land;
    if u >= 0.0 {
        ring(
            p,
            0.0,
            0.0,
            (RING[0] + RING[1] * ease::out_cubic(u / 0.75)) * rk,
            SY,
            1.1 * (1.0 - u / 0.75),
            &c,
            &RingOpts { n: 2.0, gap: RING_GAP, half: 1.0, hot: u < 0.08, seed: 1.0, wob: RING_WOB, glint: if u < 0.5 { 1.0 - u * 2.0 } else { 0.0 } },
        );
        if u < 0.06 {
            p.px(0.0, 0.0, WHITE);
            p.px(-1.0, 0.0, c[6]);
            p.px(1.0, 0.0, c[6]);
            p.glow(0.0, -1.0, FLASH_LIGHT.0, c[5], FLASH_LIGHT.1 * (1.0 - u / 0.06) * gl);
        }
        // the crown: three flecks thrown out and back
        for [vx, vh] in CROWN {
            let hh = vh * o.num("splash") * u - 0.5 * G * u * u;
            if hh > 0.0 && u < CROWN_LIFE {
                p.px(vx * u, -hh, if u < 0.1 { WHITE } else { c[6] });
            }
        }
        // the rebound: a bead pops up out of the middle and drops back
        let r = u - REBOUND;
        let hh = REBOUND_V * o.num("rebound") * r - 0.5 * G * 0.5 * r * r * 2.0;
        if r > 0.0 && hh > 0.0 {
            p.line(0.0, -1.0, 0.0, -hh + 1.0, c[5], 1.0);
            p.circle(0.0, -hh, REBOUND_R, c[6], 1.0);
            p.px(0.0, -hh - 1.0, WHITE);
        }
        let v = u - REBOUND - BACK;
        if v >= 0.0 {
            ring(p, 0.0, 0.0, (RING2[0] + RING2[1] * ease::out_cubic(v / 0.5)) * rk, SY, 0.9 * (1.0 - v / 0.5), &c, &RingOpts { n: 1.0, half: 1.0, seed: 2.0, hot: v < 0.06, ..RingOpts::DEFAULT });
        }
        p.glow(0.0, 0.0, PLINK_LIGHT.0, c[4], PLINK_LIGHT.1 * (1.0 - clamp01(u / 0.6)) * gl);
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
    p.glow(0.0, -h + 2.0, TIP_LIGHT.0, c[5], TIP_LIGHT.1 * gl);
    p.glow(0.0, 0.0, POOL_LIGHT.0, c[3], POOL_LIGHT.1 * gl);
}
