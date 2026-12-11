// The projectile recipe (a hot head, a trail that thins behind it, motes shed along the way, light riding the
// head) is adapted from Sprite Fusion's open-source energy bolt (https://www.spritefusion.com/pixel-art-vfx/energy),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{blade, blade_reach, BladeOpts};
use pixelfx::core::bounds::{box_reach, flown, reach};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 0.8;
// the wake: its shade runs `WAKE_LEN + 4` behind the tail, up to `WAKE_H` off the axis; the glow along the lance
const WAKE_LEN: f64 = 100.0;
const WAKE_H: f64 = 12.0;
const WAKE_GLOW: (f64, f64) = (60.0, 14.0);
// the spear: half its height, its head `SPEAR_T` long
const SPEAR_H: f64 = 3.5;
const SPEAR_T: f64 = 16.0;
// frost puffs: where they start along the lance, how far off it, launch speed, drag, life, and radius (start, growth)
const PUFF_X: f64 = 2.0;
const PUFF_Y: f64 = 2.5;
const PUFF_VX: [f64; 2] = [150.0, 230.0];
const PUFF_VY: [f64; 2] = [8.0, 30.0];
const PUFF_DRAG: f64 = 2.2;
const PUFF_LIFE: [f64; 2] = [0.35, 0.55];
const PUFF_R: (f64, f64) = (1.2, 5.5);
const PUFF_GLOW: f64 = 1.6;
// crystal flecks: start along the lance, off it, launch speed, gravity, drag, life, half length; the glint's glow
const FLECK_X: f64 = 6.0;
const FLECK_Y: f64 = 3.0;
const FLECK_VX: [f64; 2] = [170.0, 260.0];
const FLECK_VY: f64 = 35.0;
const FLECK_G: f64 = 60.0;
const FLECK_DRAG: f64 = 1.2;
const FLECK_LIFE: [f64; 2] = [0.4, 0.6];
const FLECK_LL: [f64; 2] = [1.2, 2.2];
const FLECK_GLOW: f64 = 6.0;
// air streaks: off the axis, where they start (`STREAK_X` ahead of the tail), their speed, life and length
const STREAK_Y: [f64; 2] = [4.0, 13.0];
const STREAK_X: f64 = 20.0;
const STREAK_V: [f64; 2] = [280.0, 380.0];
const STREAK_LIFE: [f64; 2] = [0.16, 0.26];
const STREAK_LL: [f64; 2] = [6.0, 16.0];
// cold rings: they drift `RING_OUT` past the lance's length and are drawn while `q` is at most `RING_Q`; half height
// (start, growth), half width (start, growth); the glow ring is `RING_GLOW` of the height, 3 wide
const RING_OUT: f64 = 20.0;
const RING_Q: f64 = 0.8;
const RING_RY: (f64, f64) = (4.5, 8.0);
const RING_RX: (f64, f64) = (1.2, 2.6);
const RING_GLOW: f64 = 0.75;
// the blades at the tail: [dy, length, width]
const BLADES: [[f64; 3]; 3] = [[-1.0, 10.0, 4.0], [1.0, 9.0, 4.0], [-0.2, 6.0, 3.0]];

// the wake and its glow, the spear and its glows, puffs, flecks, streaks, rings and the tail's blades; length and wake
// width move them
fn geometry(o: &Opts) -> Geometry {
    let l = o.num("length");
    let wake = o.num("wake_width");
    let wh = js::min(WAKE_H, wake + 2.0);
    let mut e = box_reach(-l - WAKE_LEN, -wh, -l + 4.0, wh);
    e = e.union(reach(-l - WAKE_GLOW.0, 0.0, WAKE_GLOW.1)).union(reach(0.0, 0.0, WAKE_GLOW.1));
    e = e.union(box_reach(-l - 1.0, -SPEAR_H - 2.0, 1.0, SPEAR_H + 2.0));
    for (x, r) in [(-l, 10.0), (0.0, 10.0), (-l, 8.0), (6.0, 8.0), (0.0, 8.0), (-l * 0.4, 30.0)] {
        e = e.union(reach(x, 0.0, r));
    }
    let puffs = flown([-l + PUFF_X, -8.0], [-PUFF_Y, PUFF_Y], [-PUFF_VX[1], -PUFF_VX[0]], [-PUFF_VY[1], PUFF_VY[1]], 0.0, PUFF_DRAG, PUFF_LIFE[1]);
    e = e.union(puffs.grow((PUFF_R.0 + PUFF_R.1) * PUFF_GLOW + 0.5));
    let flecks = flown([-l, -6.0], [-FLECK_Y, FLECK_Y], [-FLECK_VX[1], -FLECK_VX[0]], [-FLECK_VY, FLECK_VY], FLECK_G, FLECK_DRAG, FLECK_LIFE[1]);
    e = e.union(flecks.grow(js::max(FLECK_LL[1] + 1.0, FLECK_GLOW) + 1.0));
    let streaks = flown([-STREAK_X, 0.0], [-STREAK_Y[1], STREAK_Y[1]], [-STREAK_V[1], -STREAK_V[0]], [0.0; 2], 0.0, 0.0, STREAK_LIFE[1]);
    e = e.union(Extent::new(streaks.l, streaks.t, streaks.r + STREAK_LL[1], streaks.b).grow(1.0));
    let ring_r = js::max((RING_RY.0 + RING_RY.1 * RING_Q) * RING_GLOW + 3.0, RING_RY.0 + RING_RY.1 * RING_Q) + 0.5;
    e = e.union(reach(-4.0 - RING_Q * (l + RING_OUT), 0.0, ring_r)).union(reach(-4.0, 0.0, ring_r));
    for [dy, ll, w] in BLADES {
        e = e.union(blade_reach(-l + 3.0, dy * 1.5, -l + 3.0 - ll, dy * (2.0 + ll * 0.5), w));
    }
    e.slack().geometry()
}

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Ice lance",
        desc: "A faceted ice spear flying right: a light pulse runs through its core, rings of cold air shear off the tip, frost peels off into a wake and crystals shed behind it.",
        tags: &["ice", "lance", "spear", "projectile", "directional", "magic", "loop"],
        geometry,
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "dark",
        options: r##"{ "palette": ["#151a3d", "#212f6b", "#2c58aa", "#3a8bd8", "#62c8f4", "#a6ecff", "#dcfbff", "#ffffff"], "length": 40, "wake_width": 4.5, "puffs": 14, "flecks": 9, "streaks": 12, "rings": 3, "pulses": 2, "seed": 13 }"##,
        controls: &[
            Control { key: "length", label: "Lance length", group: "Lance", help: "Length of the ice spear.", kind: ControlKind::Num { min: 20.0, max: 46.0, step: 1.0 } },
            Control { key: "pulses", label: "Light pulses", group: "Lance", help: "Pulses of light running through the core each loop.", kind: ControlKind::Count { min: 1, max: 4 } },
            Control { key: "wake_width", label: "Wake width", group: "Wake", help: "How wide the frosty wake behind the lance is.", kind: ControlKind::Num { min: 2.0, max: 8.0, step: 0.25 } },
            Control { key: "puffs", label: "Frost puffs", group: "Wake", help: "Frost peeling off into the wake.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "streaks", label: "Air streaks", group: "Wake", help: "Streaks of cold air rushing past.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "rings", label: "Cold rings", group: "Wake", help: "Rings of cold air shearing off the tip.", kind: ControlKind::Count { min: 0, max: 5 } },
            Control { key: "flecks", label: "Crystal flecks", group: "Wake", help: "Crystals shed behind the lance.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

fn spear(p: &mut Painter, c: &[u32], l: f64, pulse: f64, glint: f64) {
    const T: f64 = SPEAR_T;
    const H: f64 = SPEAR_H;
    let half = |x: f64| if x > -T { H * (-x / T) + 0.3 } else if x < -l + 3.0 { H * (0.7 + 0.3 * ((x + l) / 3.0)) } else { H };
    p.shade(-l - 1.0, -H - 2.0, 1.0, H + 2.0, |x, y, o| {
        if x > 0.0 || x < -l {
            return 0;
        }
        let h = half(x);
        if y.abs() > h + 0.5 {
            if y.abs() < h + 1.5 {
                o.c = c[1];
            }
            return 0;
        }
        let v = y / js::max(0.5, h);
        if x > -1.5 {
            return WHITE;
        }
        if v > -0.3 && v < 0.35 && (x - pulse).abs() < 2.5 {
            return WHITE;
        }
        if v < -0.3 && (x - glint).abs() < 1.0 {
            return WHITE;
        }
        o.c = if v < -0.72 {
            WHITE
        } else if v < -0.36 {
            c[6]
        } else if v < -0.18 {
            c[7]
        } else if v < 0.38 {
            c[4]
        } else if v < 0.78 {
            c[2]
        } else {
            c[1]
        };
        0
    });
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let s = o.num("seed");
    let l = o.num("length");
    let wake = o.num("wake_width");
    let ph = t / D;
    p.on(Layer::Front);
    p.each(-l - WAKE_LEN, -WAKE_H, -l + 4.0, WAKE_H, |p, x, y, sx, sy| {
        let u = (-l + 4.0 - x) / (WAKE_LEN + 4.0);
        let w = wake * js::pow(1.0 - u, 0.7) + 0.5 + 1.5 * js::sin(u * 9.0 - ph * TAU * 2.0) * u;
        let v = y.abs() / w;
        if v >= 1.0 {
            return;
        }
        let a = (1.0 - v * v) * js::pow(1.0 - u, 1.4);
        if a < 0.04 {
            return;
        }
        p.blend_px(sx, sy, if v < 0.25 && u < 0.4 { c[6] } else if v < 0.6 { c[5] } else { c[4] }, a * 0.7);
        if a > 0.3 {
            p.add(sx, sy, c[5], 0.12 * a);
        }
    });
    p.glow_line(-l - WAKE_GLOW.0, 0.0, 0.0, 0.0, WAKE_GLOW.1, c[4], 0.22);
    cycle(t, D, o.num("puffs") as usize, s, |g: &Rng| g.range(PUFF_LIFE[0], PUFF_LIFE[1]), |age, life, r, _| {
        let x0 = r.range(-l + PUFF_X, -8.0);
        let y0 = r.range(-PUFF_Y, PUFF_Y);
        let vx = -r.range(PUFF_VX[0], PUFF_VX[1]);
        let vy = r.sign() * r.range(PUFF_VY[0], PUFF_VY[1]);
        let [x, y] = fly(x0, y0, vx, vy, age, 0.0, PUFF_DRAG);
        let k = age / life;
        let rad = PUFF_R.0 + PUFF_R.1 * k;
        let a = 0.5 * js::pow(1.0 - k, 1.3);
        p.disc(x, y, rad, if k < 0.3 { c[6] } else { c[5] }, |d: f64, _: f64| a * (1.0 - d * d));
        p.glow(x, y, rad * PUFF_GLOW, c[4], 0.1 * (1.0 - k));
    });
    p.on(Layer::Base);
    cycle(t, D, o.num("flecks") as usize, s + 1.0, |g: &Rng| g.range(FLECK_LIFE[0], FLECK_LIFE[1]), |age, life, r, _| {
        let x0 = r.range(-l, -FLECK_X);
        let y0 = r.range(-FLECK_Y, FLECK_Y);
        let vx = -r.range(FLECK_VX[0], FLECK_VX[1]);
        let vy = r.range(-FLECK_VY, FLECK_VY);
        let [x, y] = fly(x0, y0, vx, vy, age, FLECK_G, FLECK_DRAG);
        let k = age / life;
        let a = r.range(0.0, TAU) + age * r.range(10.0, 18.0) * r.sign();
        let ll = r.range(FLECK_LL[0], FLECK_LL[1]);
        let ca = js::cos(a);
        let sa = js::sin(a);
        if k > 0.85 && (age * 30.0) % 2.0 < 1.0 {
            return;
        }
        p.line(x - ca * ll, y - sa * ll, x + ca * ll, y + sa * ll, c[5], 1.0);
        p.px(x + ca * ll, y + sa * ll, WHITE);
        if js::cos(a * 2.0) > 0.9 {
            for [dx, dy] in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]] {
                p.px(x + dx, y + dy, c[6]);
            }
            p.glow(x, y, FLECK_GLOW, c[5], 0.45);
        }
    });
    cycle(t, D, o.num("streaks") as usize, s + 2.0, |g: &Rng| g.range(STREAK_LIFE[0], STREAK_LIFE[1]), |age, life, r, _| {
        let y = r.sign() * r.range(STREAK_Y[0], STREAK_Y[1]);
        let x = r.range(-STREAK_X, 0.0) - age * r.range(STREAK_V[0], STREAK_V[1]);
        let ll = r.range(STREAK_LL[0], STREAK_LL[1]);
        let k = age / life;
        p.line(x, y, x + ll, y, |u: f64| if u > 0.7 { c[6] } else { c[4] }, |u: f64| u * (1.0 - k) * 1.4);
    });
    let nr = o.num("rings") as usize;
    for i in 0..nr {
        let q = (ph * 3.0 + i as f64 / nr as f64) % 1.0;
        let x = -4.0 - q * (l + RING_OUT);
        let ry = RING_RY.0 + q * RING_RY.1;
        let rx = RING_RX.0 + q * RING_RX.1;
        if q > RING_Q {
            continue;
        }
        for k in 0..40 {
            let an = (k as f64 / 40.0) * TAU;
            let px = x + js::cos(an) * rx;
            let py = js::sin(an) * ry;
            if py.abs() < 4.6 && px > -l - 2.0 {
                continue;
            }
            p.px(px, py, if js::cos(an) > 0.0 { if q < 0.35 { WHITE } else { c[6] } } else if q < 0.4 { c[5] } else { c[4] });
        }
        p.glow_ring(x, 0.0, ry * RING_GLOW, 3.0, c[5], 0.14 * (1.0 - q));
    }
    for [dy, ll, w] in BLADES {
        blade(p, -l + 3.0, dy * 1.5, -l + 3.0 - ll, dy * (2.0 + ll * 0.5), w, &c, &BladeOpts::default());
    }
    let pulse = -l + ((ph * o.num("pulses")) % 1.0) * (l + 6.0);
    let glint = -((ph * 2.0 + 0.5) % 1.0) * l * 1.2;
    spear(p, &c, l, pulse, glint);
    p.glow_line(-l, 0.0, 0.0, 0.0, 10.0, c[4], 0.1);
    p.glow(pulse, 0.0, 8.0, c[6], 0.3);
    p.glow(0.0, 0.0, 8.0, WHITE, 0.4);
    p.glow(-l * 0.4, 0.0, 30.0, c[3], 0.16);
}
