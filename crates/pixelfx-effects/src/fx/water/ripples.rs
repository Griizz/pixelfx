use super::lib_::{ring, ring_reach, RingOpts};
use pixelfx::core::bounds::{ellipse_reach, glow_reach, halo_reach, rect};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Ripples",
        desc: "A drop plinks on still dark water and rings spread out across it at a low angle: the swell of each ring catches the light, crests glint, and they fade into the calm.",
        tags: &["water", "ripples", "rings", "surface", "pond", "ambient", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        // palette: WATER
        options: r##"{
            "palette": ["#0a1630", "#123063", "#1b5596", "#2a7fc4", "#45a9e3", "#86d3f5", "#cdf1ff", "#ffffff"],
            "rings": 4,
            "spread": 60,
            "lines": 2,
            "plink": 1,
            "glints": 10,
            "rings_glow": 1,
            "drop_glow": 1,
            "seed": 2
        }"##,
        steps: &[("plink", Step::Num(0.1)), ("rings_glow", Step::Num(0.1))],
        controls: &[
            Control { key: "rings", label: "Rings per loop", group: "Rings", help: "How many drops, and so rings, fall each loop.", kind: ControlKind::Count { min: 2, max: 8 } },
            Control { key: "spread", label: "Spread", group: "Rings", help: "How far each ring travels before it fades.", kind: ControlKind::Num { min: 20.0, max: 60.0, step: 1.0 } },
            Control { key: "lines", label: "Lines per ring", group: "Rings", help: "Crest lines in each ring.", kind: ControlKind::Count { min: 1, max: 3 } },
            Control { key: "glints", label: "Glints", group: "Rings", help: "Glints that wink on the near crests.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control::glow("rings_glow", "Rings"),
            Control { key: "plink", label: "Drop height", group: "Drop", help: "How high the bead from each plink is thrown.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control::glow("drop_glow", "Drop"),
            Control { key: "palette", label: "Water colours", group: "Colour", help: "Ramp of the water, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const D: f64 = 2.0;
const SY: f64 = 0.26;
const LIFE: f64 = 2.0;
const PATCH: f64 = 64.0;
// the pixels one line of a ring can put inside one block of the halo's cells
const RINGS_PX: f64 = 30.0;

// the rings' timing and size
#[derive(Clone, Copy)]
struct Cfg {
    every: f64,
    rmax: f64,
    lines: f64,
}
fn cfg(o: &Opts) -> Cfg {
    Cfg { every: D / o.num("rings"), rmax: o.num("spread"), lines: o.num("lines") }
}

// one ring at age a: its radius (fast out, slowing) and strength
fn radius(a: f64, rmax: f64) -> f64 {
    R0 + (rmax - R0) * ease::out_cubic(a / LIFE)
}
fn power(a: f64) -> f64 {
    js::pow(1.0 - a / LIFE, 1.5) * js::min(1.0, a / 0.08)
}

// the rings' gap (base, per age) and wander (base, per age), the first radius, the drop's rise (speed, gravity), and
// the lights (radius, strength) the rings throw on the water: the cool light and the bright heart of it
const GAP: [f64; 2] = [3.0, 1.4];
const WOB: [f64; 2] = [0.4, 1.1];
const R0: f64 = 2.0;
const PLINK: (f64, f64) = (90.0, 700.0);
const COOL: (f64, f64) = (40.0, 0.14);
const HEART: (f64, f64) = (14.0, 0.12);

// the patch of water, the outermost ring (`rmax`, its crest wandering by up to the last `WOB`, with its glint), the
// glints that ride it, the drop's bead at the top of its throw, and what the rings and the drop's fleck light
fn extent(o: &Opts) -> Extent {
    let (rmax, rg, dg) = (o.num("spread"), o.num("rings_glow"), o.num("drop_glow"));
    let mut e = ellipse_reach(0.0, 0.0, PATCH, PATCH * SY);
    let rings = ring_reach(0.0, 0.0, rmax, SY, WOB[0] + LIFE * WOB[1]);
    e = e.union(rings).union(halo_reach(rings, RINGS_PX * o.num("lines") * js::max(1.0, o.num("rings") / 4.0), rg));
    let top = PLINK.0 * PLINK.0 * o.num("plink") * o.num("plink") / (2.0 * PLINK.1);
    e = e.union(rect([-1.0, 1.0], [-top - 1.0, 1.0]).grow(0.5));
    e = e.union(halo_reach(rect([-1.0, 1.0], [0.0, 0.0]), 3.0, dg));
    e.union(glow_reach(0.0, 0.0, COOL.0, COOL.1 * rg)).union(glow_reach(0.0, 0.0, HEART.0, HEART.1 * rg))
}

// the rings alive at t, newest first: [age, index]
fn alive(t: f64, every: f64) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    let mut k = 0.0;
    while k * every < LIFE {
        let a = (((t - k * every) % D) + D) % D;
        if a < LIFE {
            out.push([a, js::round(((((t - a) % D) + D) % D) / every)]);
        }
        k += 1.0;
    }
    out
}

// the water: dark and see-through, shading with the slope of the swell each ring carries
fn surface(p: &mut Painter, c: &[u32], t: f64, cf: Cfg) {
    let rs: Vec<[f64; 3]> = alive(t, cf.every).iter().map(|&[a, _]| [radius(a, cf.rmax), power(a), 3.0 + a * 2.2]).collect();
    let mut yy = (-PATCH * SY).floor();
    while yy < PATCH * SY {
        let mut xx = -PATCH;
        while xx < PATCH {
            let x = xx + 0.5;
            let y = yy + 0.5;
            let z = y / SY;
            let r = js::hypot(x, z);
            let e = r / PATCH;
            xx += 1.0;
            if e > 1.0 {
                continue;
            }
            let edge = 1.0 - smooth(0.6, 1.0, e);
            p.blend(x, y, c[1], 0.55 * edge);
            let mut slope = 0.0;
            for &[rr, k, w] in &rs {
                let d = r - rr;
                if d > 2.2 * w || d < -2.2 * w {
                    continue;
                }
                slope += k * js::exp(-js::pow(d / w, 2.0)) * -js::sin(d * 1.15) * 1.15;
            }
            if slope == 0.0 {
                continue;
            }
            // the side of a swell facing the light (back and left) catches it; the side away from it goes dark
            let face = slope * (-(x * -0.55 + z * -0.84) / js::max(1.0, r));
            if face > 0.18 {
                p.blend(x, y, if face > 0.6 { c[5] } else { c[4] }, js::min(0.9, (face - 0.18) * 2.2) * edge);
            } else if face < -0.25 {
                p.blend(x, y, c[0], js::min(0.8, (-face - 0.25) * 2.0) * edge);
            }
        }
        yy += 1.0;
    }
}

fn rings(p: &mut Painter, c: &[u32], t: f64, half: f64, cf: Cfg, gl: f64) {
    p.glowing(gl, |p| {
        for [a, i] in alive(t, cf.every) {
            let r = radius(a, cf.rmax);
            let k = power(a);
            ring(
                p,
                0.0,
                0.0,
                r,
                SY,
                0.85 * k,
                c,
                &RingOpts { n: cf.lines, gap: GAP[0] + a * GAP[1], half, hot: a < 0.14, glint: if half > 0.0 && a > 0.1 { k } else { 0.0 }, seed: i + 1.0, wob: WOB[0] + a * WOB[1] },
            );
        }
    });
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    surface(p, &c, t, cfg(o));
    rings(p, &c, t, -1.0, cfg(o), o.num("rings_glow"));
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let s = o.num("seed");
    let (cf, gl, dg) = (cfg(o), o.num("rings_glow"), o.num("drop_glow"));
    rings(p, &c, t, 1.0, cf, gl);
    // each ring starts with a drop: a white fleck, a bead thrown up and back down, a little light
    for [a, _] in alive(t, cf.every) {
        if a < 0.08 {
            p.glowing(dg * (1.0 - a / 0.08), |p| {
                p.px(0.0, 0.0, WHITE);
                p.px(-1.0, 0.0, c[6]);
                p.px(1.0, 0.0, c[6]);
            });
        }
        let b = a - 0.04;
        let h = PLINK.0 * o.num("plink") * b - 0.5 * PLINK.1 * b * b;
        if b > 0.0 && h > 0.0 {
            p.px(0.0, -h, WHITE);
            p.px(0.0, -h + 1.0, c[5]);
        }
    }
    // glints ride the near crests, winking
    cycle(t, D, o.num("glints") as usize, s + 5.0, |g: &Rng| g.range(0.25, 0.45), |age, life, r, _| {
        let all = alive(t, cf.every);
        let idx = (r.next() * all.len() as f64).floor() as usize;
        let a = all.get(idx).map(|v| v[0]).unwrap_or(0.0);
        let ang = r.range(0.3, PI - 0.3);
        let rr = radius(a, cf.rmax);
        let k = js::sin((PI * age) / life) * power(a);
        if k < 0.15 || rr < 6.0 {
            return;
        }
        let x = js::cos(ang) * rr;
        let y = js::sin(ang) * rr * SY;
        p.glowing(gl * k, |p| {
            p.px(x, y, WHITE);
            if k > 0.5 {
                for [dx, dy] in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]] {
                    p.px(x + dx, y + dy, c[6]);
                }
            }
        });
    });
    // a cool light on the water, brightest where the rings start
    p.glow(0.0, 0.0, COOL.0, c[4], COOL.1 * gl);
    p.glow(0.0, 0.0, HEART.0, c[5], HEART.1 * gl);
}
