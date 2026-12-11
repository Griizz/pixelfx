//! The re-struck filaments, the glass shell with its specular arc and the core follow Sprite Fusion's open-source
//! energy orb (https://www.spritefusion.com/pixel-art-vfx/energy), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::glow_reach;
use pixelfx::core::bounds::reach;
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Plasma ball",
        desc: "A glass globe on a dark pedestal: wandering plasma tendrils reach from the core to the glass and fan out in bright feet where they touch it, lighting the stand and floor.",
        tags: &["lightning", "electric", "plasma", "lamp", "prop", "loop"],
        geometry,
        duration: 3.0,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#1a0828", "#3b0f5e", "#6a1d9c", "#a03ad6", "#d46cf2", "#f2a8ff", "#ffe2ff", "#ffffff"], "tendrils": 9, "core": 3.6, "wobble": 1, "hot": 0.2, "glow": 1, "beats": 6, "depth": 0.15, "seed": 6 }"##,
        controls: &[
            Control { key: "tendrils", label: "Tendrils", group: "Tendrils", help: "Plasma filaments reaching from the core to the glass.", kind: ControlKind::Count { min: 3, max: 14 } },
            Control { key: "wobble", label: "Wobble", group: "Tendrils", help: "How far the filaments wander off a straight line.", kind: ControlKind::Num { min: 0.2, max: 2.0, step: 0.1 } },
            Control { key: "hot", label: "Hot filaments", group: "Tendrils", help: "Share of filaments that flare white-hot.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "core", label: "Core size", group: "Core", help: "Radius of the glowing core.", kind: ControlKind::Num { min: 2.0, max: 6.0, step: 0.1 } },
            Control { key: "glow", label: "Glow", group: "Core", help: "Strength of the glow round the core, glass and floor.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "beats", label: "Pulse beats", group: "Pulse", help: "Pulses of the glow per loop.", kind: ControlKind::Count { min: 1, max: 12 } },
            Control { key: "depth", label: "Pulse depth", group: "Pulse", help: "How strongly the glow pulses.", kind: ControlKind::Num { min: 0.0, max: 0.3, step: 0.01 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    ..Effect::EMPTY
};

const FPS: f64 = 30.0;
const N: f64 = 90.0;
const GX: f64 = 0.0;
const GY: f64 = -55.0;
const RG: f64 = 24.0;
// the pulse (base, flicker), the glow on the floor (y, radius, strength), round the globe (past the glass, strength)
// and the core (radius, strength), the glass ring's width, the stand's half width and height
const PULSE: [f64; 2] = [0.85, 0.05];
const FLOOR_GLOW: [f64; 3] = [-6.0, 52.0, 0.22];
const GLOBE_GLOW: [f64; 2] = [14.0, 0.32];
const CORE_GLOW: [f64; 2] = [16.0, 0.65];
const RING_W: f64 = 5.0;
const STAND: [f64; 2] = [18.0, 32.0];
// a tendril's wander (smooth part, ripple, jitter), its foot fingers' length and the glow it carries
const WANDER: [f64; 2] = [3.2, 1.6];
const JITTER: f64 = 0.7;
const FOOT_L: [f64; 2] = [2.5, 5.0];
const FEET_GLOW: f64 = 9.0;

// the stand, the globe with its glows and what runs inside it; tendrils wander off their chord by at most
// `wobble` times the wander
fn geometry(o: &Opts) -> Geometry {
    let (wob, glow, core, depth) = (o.num("wobble"), o.num("glow"), o.num("core"), o.num("depth"));
    let pulse = PULSE[0] + depth + PULSE[1];
    let mut e = Extent::new(STAND[0] + 1.0, STAND[1] + 1.0, STAND[0] + 1.0, 1.0);
    e = e.union(glow_reach(0.0, FLOOR_GLOW[0], FLOOR_GLOW[1], FLOOR_GLOW[2] * pulse * glow));
    e = e.union(reach(GX, GY, RG + 1.6 + 1.0).union(reach(GX, GY, RG - 1.0 + RING_W + 1.0)));
    e = e.union(glow_reach(GX, GY, RG + GLOBE_GLOW[0], GLOBE_GLOW[1] * pulse * glow)).union(glow_reach(GX, GY, CORE_GLOW[0], CORE_GLOW[1] * pulse * glow));
    e = e.union(reach(GX, GY, core + 0.5 * pulse + 1.3 + 1.0));
    let tendril = RG + (WANDER[0] + WANDER[1]) * wob + JITTER + FOOT_L[1] + 1.0;
    e.union(reach(GX, GY, tendril.max(RG + FEET_GLOW))).slack().geometry()
}

struct Tendril {
    a: f64,
    front: bool,
    ex: f64,
    ey: f64,
    rim: bool,
    w1: f64,
    w2: f64,
}

// a tendril at phase ph: its end wanders over the glass, front ones end on the near face, back ones on the far
fn tendril(i: f64, n: f64, ph: f64, seed: f64) -> Tendril {
    let a = ((i + 0.5) / n) * TAU + 0.9 * loop_noise(ph, 0.9, seed + i * 7.0);
    let z = loop_noise(ph, 0.7, seed + i * 7.0 + 3.0);
    let rho = RG * (0.72 + 0.28 * (1.0 - js::min(1.0, z * z * 1.6)).sqrt());
    Tendril {
        a,
        front: z > -0.15,
        ex: GX + js::cos(a) * rho,
        ey: GY + js::sin(a) * rho,
        rim: rho > RG * 0.93,
        w1: loop_noise(ph, 1.1, seed + i * 7.0 + 5.0),
        w2: loop_noise(ph, 1.3, seed + i * 7.0 + 6.0),
    }
}

// the pedestal: a flared stand lit from above by the globe, a collar under the glass
fn pedestal(p: &mut Painter, c: &[u32], base: &[u32], glow: f64) {
    p.shade(-18.0, -32.0, 18.0, 0.0, |x, y, _o| {
        let hw = if y < -27.0 {
            7.0
        } else if y < -2.0 {
            9.0 + ((y + 27.0) / 25.0) * 6.0
        } else {
            16.0
        };
        if x.abs() > hw {
            return 0;
        }
        let u = (x / hw + 1.0) / 2.0;
        if y < -27.0 {
            return if y < -30.0 {
                if u < 0.6 {
                    c[4]
                } else {
                    base[5]
                }
            } else if u < 0.3 {
                base[5]
            } else if u < 0.75 {
                base[3]
            } else {
                base[1]
            };
        }
        if y >= -2.0 {
            return if y < -1.0 {
                if u < 0.55 {
                    base[4]
                } else {
                    base[2]
                }
            } else {
                base[1]
            };
        }
        // glossy body
        let i: usize = if u < 0.1 {
            2
        } else if u < 0.2 {
            3
        } else if u < 0.3 {
            5
        } else if u < 0.42 {
            4
        } else if u < 0.6 {
            3
        } else if u < 0.8 {
            2
        } else if u < 0.92 {
            1
        } else {
            0
        };
        if y < -24.0 && u < 0.5 {
            mix(base[i], c[4], 0.3 * glow)
        } else if y > -5.0 {
            base[i.saturating_sub(1)]
        } else {
            base[i]
        }
    });
    p.px(9.0, -9.0, c[5]);
    p.glow(9.0, -9.0, 3.0, c[5], 0.5);
}

struct Line {
    pts: Vec<[f64; 2]>,
    w: f64,
}

#[allow(clippy::too_many_arguments)]
fn draw_tendril(p: &mut Painter, c: &[u32], seed: f64, f: f64, q: &Tendril, i: usize, bright: bool, wob: f64, hot_p: f64) {
    let fi = i as f64;
    let sx = GX + js::cos(q.a) * 4.5;
    let sy = GY + js::sin(q.a) * 4.5;
    let dx = q.ex - sx;
    let dy = q.ey - sy;
    let l = js::hypot(dx, dy);
    let nx = -dy / l;
    let ny = dx / l;
    let r = rng!(seed, 17, i, f);
    let mut pts = Vec::new();
    let m = js::max(4.0, js::round(l / 2.2));
    let mut j = 0.0;
    while j <= m {
        let u = j / m;
        let w = WANDER[0] * wob * q.w1 * js::sin(PI * u) + WANDER[1] * wob * q.w2 * js::sin(TAU * u + fi);
        let jit = if j != 0.0 && j < m { r.range(-JITTER, JITTER) } else { 0.0 };
        pts.push([sx + dx * u + nx * (w + jit), sy + dy * u + ny * (w + jit)]);
        j += 1.0;
    }
    // the foot: the filament fans into short fingers where it meets the glass
    let [bx, by] = pts[m as usize - 2];
    let mut paths = vec![Line { pts, w: 1.0 }];
    for k in 0..3 {
        let a = q.a + (k as f64 - 1.0) * r.range(0.25, 0.45);
        let l = r.range(FOOT_L[0], FOOT_L[1]);
        let mx = bx + js::cos(a) * l * 0.5 + r.range(-0.6, 0.6);
        let my = by + js::sin(a) * l * 0.5 + r.range(-0.6, 0.6);
        paths.push(Line { pts: vec![[bx, by], [mx, my], [bx + js::cos(a) * l, by + js::sin(a) * l]], w: 0.5 });
    }
    let hot = r.next() < hot_p;
    for q2 in &paths {
        for j in 0..q2.pts.len() - 1 {
            let [ax, ay] = q2.pts[j];
            let [bx, by] = q2.pts[j + 1];
            let u = j as f64 / (q2.pts.len() as f64 - 1.0);
            if bright && q2.w >= 1.0 {
                p.line(ax + 1.0, ay + 1.0, bx + 1.0, by + 1.0, c[3], 1.0);
            }
            let col = if !bright {
                if q2.w >= 1.0 {
                    c[3]
                } else {
                    c[2]
                }
            } else if q2.w < 1.0 || hot || u > 0.75 || u < 0.2 {
                c[6]
            } else {
                c[5]
            };
            p.line(ax, ay, bx, by, col, 1.0);
            if q2.w >= 1.0 && j % 3 == 0 {
                p.glow(ax, ay, if bright { 6.0 } else { 4.0 }, c[4], if bright { if hot { 0.4 } else { 0.24 } } else { 0.12 });
            }
        }
    }
    // where it touches, the glass flares
    if bright {
        p.circle(q.ex, q.ey, 1.6, c[6], 1.0);
        p.px(q.ex, q.ey, WHITE);
        p.glow(q.ex, q.ey, FEET_GLOW, c[5], 0.55);
        if q.rim {
            let mut s = -1.0;
            while s <= 1.0 {
                p.px(GX + js::cos(q.a + s * 0.09) * (RG - 0.5), GY + js::sin(q.a + s * 0.09) * (RG - 0.5), c[6]);
                s += 2.0;
            }
        }
    } else {
        p.glow(q.ex, q.ey, 6.0, c[4], 0.25);
    }
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let base = ramp(&["#0d0b12", "#17131f", "#231d2d", "#342b43", "#4b3f60", "#6b5c87"]);
    let c = fit(&o.ramp("palette"), 8);
    let seed = o.num("seed");
    let f = (t * FPS + 1e-6).floor() % N;
    let ph = f / N;
    let n = o.num("tendrils");
    let (core, wob, hot_p, glow, beats, depth) = (o.num("core"), o.num("wobble"), o.num("hot"), o.num("glow"), o.num("beats"), o.num("depth"));
    let r = rng!(seed, 3, f);
    let pulse = PULSE[0] + depth * js::sin(ph * TAU * beats) + 0.1 * (r.next() - 0.5);
    let ts: Vec<Tendril> = (0..n as usize).map(|i| tendril(i as f64, n, ph, seed)).collect();
    // light the floor and the stand, then the stand
    p.glow(0.0, FLOOR_GLOW[0], FLOOR_GLOW[1], c[3], FLOOR_GLOW[2] * pulse * glow);
    pedestal(p, &c, &base, pulse);
    // the glass: a faint tint over what's behind (JS shade whose callback blends and returns nothing)
    p.each(GX - RG, GY - RG, GX + RG, GY + RG, |p, x, y, _, _| {
        let d = js::hypot(x - GX, y - GY);
        if d < RG - 0.5 {
            p.blend(x, y, if d > RG - 4.0 { c[1] } else { c[0] }, 0.22 + 0.4 * js::pow(d / RG, 4.0));
        }
    });
    p.glow(GX, GY, RG + GLOBE_GLOW[0], c[3], GLOBE_GLOW[1] * pulse * glow);
    p.glow_ring(GX, GY, RG - 1.0, RING_W, c[3], 0.22 * pulse);
    for (i, q) in ts.iter().enumerate() {
        if !q.front {
            draw_tendril(p, &c, seed, f, q, i, false, wob, hot_p);
        }
    }
    // the core
    let cr = core + 0.5 * pulse;
    p.circle(GX, GY, cr + 1.3, c[3], 1.0);
    p.circle(GX, GY, cr, c[5], 1.0);
    p.circle(GX - 0.6, GY - 0.6, cr * 0.55, c[6], 1.0);
    p.circle(GX - 0.8, GY - 0.8, cr * 0.25, WHITE, 1.0);
    p.glow(GX, GY, CORE_GLOW[0], c[5], CORE_GLOW[1] * pulse * glow);
    for (i, q) in ts.iter().enumerate() {
        if q.front {
            draw_tendril(p, &c, seed, f, q, i, true, wob, hot_p);
        }
    }
    // the glass shell
    p.ring(GX, GY, RG + 1.6, 1.0, c[1], 1.0);
    p.ring(GX, GY, RG + 0.6, 1.1, |_v: f64, a: f64| if a > 2.2 && a < 3.3 { c[5] } else if a > 0.3 && a < 1.3 { c[4] } else { c[3] }, 1.0);
    p.arc(GX, GY, RG - 1.6, 1.3, 3.55, 4.55, |u: f64, _: f64| if u > 0.25 && u < 0.7 { WHITE } else { c[6] }, 1.0);
    let mut a = 0.35;
    while a < 1.15 {
        p.dot(GX + js::cos(a) * (RG - 2.6), GY + js::sin(a) * (RG - 2.6), c[4], 0.85);
        a += 0.045;
    }
    p.px(GX - RG * 0.42, GY - RG * 0.62, WHITE);
}
