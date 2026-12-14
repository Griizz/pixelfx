// The faceted shading (a lit ridge, a bright face toward the light, a dark one away, a bright rim) follows
// Sprite Fusion's open-source ice crystals (https://www.spritefusion.com/pixel-art-vfx/ice), MIT License,
// Copyright (c) 2026 Hugo Duprez.
use super::lib_::{glint, rect, screen_meta, Clip, H, W};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: screen_meta! {
        name: "Diamond wipe",
        desc: "A wave of faceted diamonds swells across the screen, rims bright and ridges lit, cooling to black as they lock; then they rise as gems again and shrink away with glints.",
        tags: ["diamond", "lattice", "geometric", "wipe"],
        duration: 2.0,
        // palette: PAL.arcane
        options: r##"{ "color": "#0b0a10", "seed": 1, "palette": ["#140a26", "#2b1252", "#481c88", "#6b2cc0", "#9a48ec", "#c684ff", "#ecc8ff", "#ffffff"], "size": 32, "diamonds_glow": 1, "grow": 0.24, "slant": 0.45, "jitter": 0.08, "glints": 0.3, "glints_glow": 1 }"##,
        controls: &[
            Control { key: "size", label: "Diamond size", group: "Diamonds", help: "Width of each diamond in pixels.", kind: ControlKind::Num { min: 16.0, max: 64.0, step: 2.0 } },
            Control::glow("diamonds_glow", "Diamonds"),
            Control { key: "grow", label: "Swell time", group: "Timing", help: "How long each diamond takes to swell or shrink, in seconds.", kind: ControlKind::Num { min: 0.08, max: 0.35, step: 0.01 } },
            Control { key: "slant", label: "Wave slant", group: "Timing", help: "How steeply the wave runs down the screen.", kind: ControlKind::Num { min: 0.0, max: 1.5, step: 0.05 } },
            Control { key: "jitter", label: "Jitter", group: "Timing", help: "How early or late each diamond is.", kind: ControlKind::Num { min: 0.0, max: 0.3, step: 0.01 } },
            Control { key: "glints", label: "Glints", group: "Glints", help: "Share of diamonds that glint as they lock in.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control::glow("glints_glow", "Glints"),
            Control { key: "color", label: "Locked colour", group: "Colour", help: "Colour the diamonds cool to when they lock.", kind: ControlKind::Color },
            Control { key: "palette", label: "Gem palette", group: "Colour", help: "Gem colours, dark to bright.", kind: ControlKind::Palette },
        ],
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const IN0: f64 = 0.04;
const IN1: f64 = 0.66;
const OUT0: f64 = 1.05;
const OUT1: f64 = 1.56;

struct Diamond {
    cx: f64,
    cy: f64,
    tin: f64,
    tout: f64,
    glint: bool,
    spin: f64,
}

// the lattice: rows of diamonds S apart, every other row shifted half a step, so they tile when full
// (JS caches it per seed; it is a pure function of the seed)
fn lattice(seed: f64, s: f64, slant: f64, jit: f64, glints: f64) -> Vec<Diamond> {
    let hd = s / 2.0 + 1.0;
    let mut out = Vec::new();
    let mut j = -1i64;
    while j as f64 <= (H / (s / 2.0)).ceil() + 1.0 {
        let mut i = -1i64;
        while i as f64 <= (W / s).ceil() + 1.0 {
            let (fi, fj) = (i as f64, j as f64);
            let cx = fi * s + (if j & 1 != 0 { s / 2.0 } else { 0.0 });
            let cy = (fj * s) / 2.0;
            if !(cx + hd < 0.0 || cy + hd < 0.0 || cx - hd > W || cy - hd > H) {
                // the wave runs left to right on a slant, each diamond a little early or late
                let u = clamp01((cx + slant * cy) / (W + slant * H));
                let jr = rand!(fi, fj, seed);
                out.push(Diamond {
                    cx,
                    cy,
                    tin: IN0 + (IN1 - IN0) * clamp01(u + (jr - 0.5) * jit),
                    tout: OUT0 + (OUT1 - OUT0) * clamp01(u + (rand!(fi, fj, seed + 1.0) - 0.5) * jit),
                    glint: jr < glints,
                    spin: rand!(fi, fj, seed + 2.0) * 3.0,
                });
            }
            i += 1;
        }
        j += 1;
    }
    out
}

pub fn draw(p0: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ink = o.color("color");
    let clip = Clip::to(p0);
    let (s, grow, dg, gg) = (o.num("size"), o.num("grow"), o.num("diamonds_glow"), o.num("glints_glow"));
    let hd0 = s / 2.0 + 1.0;
    let l = lattice(o.num("seed"), s, o.num("slant"), o.num("jitter"), o.num("glints"));
    let mut glints: Vec<(usize, f64, f64)> = Vec::new();
    // facets, toward the light first: top left, top right, bottom left, bottom right; and how each cools
    // (faces stay in the shadow end of the ramp: the rims and ridges carry the light)
    let face = [[c[2], c[1], c[0]], [c[1], c[0], c[0]], [c[1], c[0], c[0]], [c[0], c[0], ink]];
    p0.glowing(dg, |p0| {
    for (di, d) in l.iter().enumerate() {
        let ki = (t - d.tin) / grow;
        let ko = (t - d.tout) / grow;
        // the last glint as it winks out
        if d.glint && ko > 0.7 && ko < 1.5 {
            glints.push((di, (ko - 0.7) / 0.8, 0.0));
        }
        if ki <= 0.0 || ko >= 1.0 {
            continue;
        }
        // its size: swelling in with an overshoot; out, a breath bigger and then shrinking to nothing
        let hd = hd0 * (if ko > 0.0 { 1.0 - ease::in_back_s(ko, 2.0) } else { ease::out_back_s(js::min(1.0, ki), 2.2) });
        // its heat: bright while it swells, cooling once it's locked in; lighting up again as it goes
        let heat = if ko > 0.0 { smooth(0.0, 0.35, ko) } else { 1.0 - smooth(0.45, 1.25, ki) };
        if hd < 0.5 {
            continue;
        }
        let settled = heat <= 0.0;
        let y0 = js::max(0.0, (d.cy - hd).floor());
        let y1 = js::min(H - 1.0, (d.cy + hd).ceil());
        let mut y = y0;
        while y <= y1 {
            let dy = y + 0.5 - d.cy;
            let w = hd - dy.abs();
            if w <= 0.0 {
                y += 1.0;
                continue;
            }
            let x0 = js::max(0.0, (d.cx - w - 0.5).ceil());
            let x1 = js::min(W - 1.0, (d.cx + w - 0.5).floor());
            if x1 < x0 {
                y += 1.0;
                continue;
            }
            if settled {
                p0.glowing(0.0, |p0| rect(p0, x0, y, x1 - x0 + 1.0, 1.0, ink));
                y += 1.0;
                continue;
            }
            let st = if heat > 0.66 { 0 } else if heat > 0.33 { 1 } else { 2 };
            let mut x = x0;
            while x <= x1 {
                let dx = x + 0.5 - d.cx;
                let e = hd - dx.abs() - dy.abs(); // e: px in from the rim
                let q = (if dy < 0.0 { 0 } else { 2 }) + (if dx < 0.0 { 0 } else { 1 });
                let vr = dx > -1.0 && dx <= 0.0;
                let hr = dy > -1.0 && dy <= 0.0; // the centre column and row
                let col;
                let mut lit = 0.0;
                if e < 1.0 {
                    // the rim, lit from the top left: white there, cooling round to the far side
                    let hot = heat > 0.5;
                    let r = [if hot { WHITE } else { c[6] }, if hot { c[6] } else { c[5] }, if hot { c[5] } else { c[4] }, if hot { c[4] } else { c[3] }][q];
                    col = if heat > 0.15 { r } else { ink };
                    if heat > 0.15 {
                        lit = heat * (if q == 0 { 1.0 } else { 0.6 });
                    }
                } else if e < 2.0 && q == 0 && heat > 0.4 {
                    col = c[5];
                    lit = 0.5 * heat;
                } else if (vr || hr) && heat > 0.3 {
                    // ridges, with a white tip at the top point and a sheen running down them
                    let tip = vr && dy < -hd + 4.0;
                    lit = 0.5 * heat;
                    let sheen = ((((x + y - t * 260.0) % 90.0) + 90.0) % 90.0 - 45.0).abs() < 3.0;
                    col = if tip || (sheen && heat > 0.5) {
                        WHITE
                    } else if vr && dy < 0.0 {
                        if heat > 0.6 {
                            c[6]
                        } else {
                            c[5]
                        }
                    } else if heat > 0.6 {
                        c[3]
                    } else {
                        c[2]
                    };
                } else {
                    col = if heat > 0.15 { face[q][st] } else { ink };
                }
                p0.glowing(lit, |p0| p0.px(x, y, col));
                x += 1.0;
            }
            y += 1.0;
        }
        // a glint on its top point as it locks in
        if ki > 0.6 && ki < 1.8 && d.glint {
            glints.push((di, (ki - 0.6) / 1.2, hd));
        }
    }
    });
    clip.run(p0, |p| p.glowing(gg, |p| {
        for &(di, u, hd) in &glints {
            if u <= 0.0 || u >= 1.0 {
                continue;
            }
            let d = &l[di];
            let y = if hd != 0.0 && !hd.is_nan() { d.cy - hd } else { d.cy };
            glint(p, d.cx, y, 9.0 * js::pow(js::sin(PI * u), 0.7), d.spin + u * 1.5, c[6], c[5], 1.0);
        }
    }));
}
