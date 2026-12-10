// The basin's caustic light (two warped sine nets, light where they cross zero) is adapted from Sprite Fusion's
// open-source bubbles (https://www.spritefusion.com/pixel-art-vfx/bubbles), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bead, ring, rock, RingOpts};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Fountain",
        desc: "A stone basin; a jet rises from its spout and blooms into glassy arcs that break into beads, fall back and plink into the water with rings.",
        tags: &["water", "fountain", "jet", "basin", "prop", "ambient", "loop"],
        size: [120.0, 104.0],
        origin: [60.0, 96.0],
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        // palette: WATER
        options: r##"{
            "palette": ["#0a1630", "#123063", "#1b5596", "#2a7fc4", "#45a9e3", "#86d3f5", "#cdf1ff", "#ffffff"],
            "jet": 54,
            "arcs": 12,
            "spread": 1,
            "arc_height": 1,
            "beads": 6,
            "glints": 10,
            "mist": 16,
            "glow": 1,
            "seed": 3
        }"##,
        layers: &[Layer::Back, Layer::Base, Layer::Front, Layer::Light],
        layers_fn: Some(layers),
        steps: &[("spread", Step::Num(0.05)), ("arc_height", Step::Num(0.05)), ("glow", Step::Num(0.1))],
        controls: &[
            Control { key: "jet", label: "Jet height", group: "Jet", help: "How high the central jet rises above the basin.", kind: ControlKind::Num { min: 30.0, max: 70.0, step: 1.0 } },
            Control { key: "arcs", label: "Arcs", group: "Arcs", help: "Glassy arcs thrown out of the top of the jet.", kind: ControlKind::Count { min: 4, max: 24 } },
            Control { key: "spread", label: "Arc reach", group: "Arcs", help: "How far the arcs are thrown across the basin.", kind: ControlKind::Num { min: 0.4, max: 1.4, step: 0.05 } },
            Control { key: "arc_height", label: "Arc rise", group: "Arcs", help: "How high the arcs lift before they fall.", kind: ControlKind::Num { min: 0.5, max: 1.6, step: 0.05 } },
            Control { key: "beads", label: "Beads per arc", group: "Arcs", help: "Beads sliding down each arc.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "glints", label: "Glints", group: "Light", help: "Glints that wink along the arcs.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "glow", label: "Glow", group: "Light", help: "Strength of the light on the jet and basin water.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "mist", label: "Mist", group: "Mist", help: "A fine mist hanging round the bloom.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "palette", label: "Water colours", group: "Water", help: "Ramp of the water, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const D: f64 = 2.0;
const SY: f64 = 0.34;
const G: f64 = 600.0;
const RIM: f64 = 10.0;
const RX: f64 = 36.0;
const IN: f64 = 29.5;
// the basin stands on the floor: its base ellipse touches y = 0 at the front
const BY: f64 = -RX * SY;
const LEVEL: f64 = RIM - 1.2;

struct Arc {
    a: f64,
    vr: f64,
    vh: f64,
    tl: f64,
    ca: f64,
    sa: f64,
    top: f64,
}
// the arcs: water thrown out of the top of the jet in every direction, each a parabola back down to the basin
fn arcs(s: f64, o: &Opts) -> Vec<Arc> {
    let n = o.num("arcs") as usize;
    let (top, spread, rise) = (o.num("jet"), o.num("spread"), o.num("arc_height"));
    (0..n)
        .map(|i| {
            let a = ((i as f64 + 0.5) / n as f64) * TAU + rand!(i, s) * 0.25;
            let vr = (38.0 + 14.0 * rand!(i, s + 1.0)) * spread;
            let vh = (30.0 + 26.0 * rand!(i, s + 2.0)) * rise;
            let tl = (vh + (vh * vh + 2.0 * G * (top - LEVEL)).sqrt()) / G;
            Arc { a, vr, vh, tl, ca: js::cos(a), sa: js::sin(a), top }
        })
        .collect()
}
// a point along an arc tau seconds into its flight: screen x, y and the height above the floor
fn along(q: &Arc, tau: f64) -> [f64; 3] {
    let r = q.vr * tau;
    let h = q.top + q.vh * tau - 0.5 * G * tau * tau;
    [q.ca * r, BY + q.sa * r * SY - h, h]
}

fn in_ell(x: f64, y: f64, rx: f64, cy: f64) -> bool {
    js::pow(x / rx, 2.0) + js::pow((y - cy) / (rx * SY), 2.0) <= 1.0
}
fn basin(p: &mut Painter, st: &[u32], half: f64) {
    let cy = BY - RIM;
    let ry = RX * SY;
    p.shade(-RX - 1.0, cy - ry - 1.0, RX + 1.0, 1.0, |x, y, out| {
        if in_ell(x, y, RX, cy) {
            if in_ell(x, y, IN, cy) {
                return 0;
            }
            let near = y > cy;
            if near != (half > 0.0) {
                return 0;
            }
            let outer = !in_ell(x, y - 1.0, RX, cy) || !in_ell(x, y + 1.0, RX, cy) || !in_ell(x - 1.0, y, RX, cy) || !in_ell(x + 1.0, y, RX, cy);
            let inner = in_ell(x, y - 1.0, IN, cy) || in_ell(x, y + 1.0, IN, cy) || in_ell(x - 1.0, y, IN, cy) || in_ell(x + 1.0, y, IN, cy);
            let a = js::atan2((y - cy) / ry, x / RX);
            let lit = -js::cos(a) * 0.65 - js::sin(a) * 0.45;
            out.c = if outer {
                st[0]
            } else if inner {
                if y < cy {
                    st[2]
                } else {
                    st[1]
                }
            } else if lit > 0.4 {
                st[5]
            } else if lit > -0.05 {
                st[4]
            } else if lit > -0.45 {
                st[3]
            } else {
                st[2]
            };
            return 0;
        }
        // the wall, under the near half of the rim
        if half < 0.0 || x.abs() >= RX {
            return 0;
        }
        let dx = x / RX;
        let top = cy + (1.0 - dx * dx).sqrt() * ry;
        let base = top + RIM;
        if y < top || y > base {
            return 0;
        }
        let u = js::asin(clamp01(dx)) * RX * 0.62;
        let row = y - top;
        let course = if row > RIM * 0.5 { 1.0 } else { 0.0 };
        let joint = (((((u + 40.0 + course * 4.5) / 9.0) % 1.0) + 1.0) % 1.0) < 0.1;
        out.c = if y > base - 1.0 || x.abs() > RX - 1.0 || row < 1.0 {
            st[0]
        } else if joint || (row - RIM * 0.5).abs() < 0.5 {
            st[1]
        } else if dx < -0.4 {
            st[4]
        } else if dx < 0.3 {
            st[3]
        } else {
            st[2]
        };
        if (1.0..2.0).contains(&row) && !joint {
            out.c = if dx < 0.0 { st[2] } else { st[1] };
        }
        0
    });
}

// the water in the basin: dark and see-through, a lit band at the far side, caustic light swimming in it
fn pool(p: &mut Painter, c: &[u32], ph: f64) {
    let rx = IN;
    let ry = rx * SY;
    let cy = BY - LEVEL;
    let tt = ph * TAU;
    let mut yy = (cy - ry).floor();
    while yy < cy + ry {
        let mut xx = -rx.ceil();
        while xx < rx {
            let x = xx + 0.5;
            let y = yy + 0.5;
            let dx = x / rx;
            let dy = (y - cy) / ry;
            let d = dx * dx + dy * dy;
            if d <= 1.0 {
                p.blend(x, y, if dy < -0.55 { c[3] } else { c[1] }, if dy < -0.55 { 0.8 } else { 0.85 });
                let u = x * 0.25 + 1.6 * js::sin(y * 0.6 + tt);
                let w = y * 0.7 + 1.6 * js::sin(x * 0.14 - tt * 2.0);
                let f = js::max(0.0, 1.0 - (js::sin(u) + js::sin(w)).abs() * 2.6) * (1.0 - d);
                if f > 0.35 {
                    p.light(x, y, c[5], 0.3 * f);
                }
            }
            xx += 1.0;
        }
        yy += 1.0;
    }
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ph = t / D;
    let s = o.num("seed");
    let st = rock();
    let q = arcs(s, o);
    basin(p, &st, -1.0);
    pool(p, &c, ph);
    p.on(Layer::Base);
    // the arcs on the far side, dimmer, behind the jet
    for a in &q {
        if a.sa < 0.0 {
            arc(p, &c, a, ph, true, o.num("beads") as usize);
        }
    }
}

// one arc: a glassy stream that thins as it falls and breaks into beads at the end; beads slide down it
fn arc(p: &mut Painter, c: &[u32], q: &Arc, ph: f64, back: bool, nb: usize) {
    let mut prev: Option<[f64; 2]> = None;
    let mut tau = 0.0;
    while tau <= q.tl {
        let [x, y, _] = along(q, tau);
        let u = tau / q.tl;
        if let Some(pv) = prev {
            if u < 0.66 {
                let col = if back {
                    if u < 0.25 {
                        c[5]
                    } else {
                        c[4]
                    }
                } else if u < 0.2 {
                    WHITE
                } else if u < 0.45 {
                    c[6]
                } else {
                    c[5]
                };
                p.line(pv[0], pv[1], x, y, col, 1.0);
            }
        }
        prev = Some([x, y]);
        tau += 0.012;
    }
    // the beads it breaks into, sliding down at the water's own speed
    let dim = [c[0], c[1], c[2], c[2], c[3], c[4], c[5], c[5]];
    for k in 0..nb {
        let u = ((ph * 2.0 + k as f64 / nb as f64) % 1.0) * 0.42 + 0.58;
        let tau = u * q.tl;
        let [x, y, _] = along(q, tau);
        let vy = -(q.vh - G * tau) + q.sa * q.vr * SY;
        bead(
            p,
            x,
            y,
            q.ca * q.vr,
            vy,
            if back {
                1.0
            } else if k % 3 == 0 {
                2.0
            } else {
                1.0
            },
            if back { &dim } else { c },
            1.0,
        );
    }
    // and the ones sliding along the stream itself catch the light
    let g = ((ph * 4.0 + q.a) % 1.0) * 0.6;
    let [gx, gy, _] = along(q, g * q.tl);
    p.px(gx, gy, WHITE);
    if !back {
        p.glow(gx, gy, 3.0, c[5], 0.3);
    }
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ph = t / D;
    let s = o.num("seed");
    let st = rock();
    let q = arcs(s, o);
    let (jet, gl) = (o.num("jet"), o.num("glow"));
    let tt = ph * TAU;
    // the spout: a little stone stem in the middle of the basin
    p.shade(-3.5, BY - 16.0, 3.5, BY - LEVEL + 0.5, |x, y, out| {
        let w = if y < BY - 14.0 { 3.4 } else { 2.2 };
        if x.abs() > w {
            return 0;
        }
        out.c = if x.abs() > w - 0.8 || y < BY - 15.5 {
            st[0]
        } else if x < -0.6 {
            st[4]
        } else if x < 0.8 {
            st[3]
        } else {
            st[2]
        };
        0
    });
    // the jet: a glassy column, white down its middle, wobbling a little at the top
    p.shade(-3.0, BY - jet - 1.0, 3.0, BY - 16.0, |x, y, out| {
        let v = (BY - 16.0 - y) / (jet - 16.0);
        let sway = js::sin(tt * 2.0 + v * 5.0) * 0.5 * v;
        let w = 1.3 + 0.5 * v + 0.3 * js::sin(tt * 3.0 + y * 0.4);
        let qq = (x - sway) / w;
        if qq.abs() > 1.0 {
            return 0;
        }
        let n = tile_noise(x * 0.9, y * 0.15 + ph * 16.0, 0.0, 16.0, s);
        out.c = if qq < -0.4 {
            c[6]
        } else if qq < 0.35 {
            if n > -0.3 {
                WHITE
            } else {
                c[6]
            }
        } else {
            c[5]
        };
        0
    });
    // the bloom where it opens out at the top
    p.circle(0.0, BY - jet - 1.0, 2.4, c[6], 1.0);
    p.circle(-0.4, BY - jet - 1.5, 1.4, WHITE, 1.0);
    p.glow(0.0, BY - jet, 22.0, c[5], (0.46 + 0.06 * js::sin(tt * 4.0)) * gl);
    p.glow(0.0, BY - jet - 1.0, 8.0, WHITE, 0.3 * gl);
    // glints wink along the arcs
    cycle(t, D, o.num("glints") as usize, s + 30.0, |g: &Rng| g.range(0.2, 0.35), |age, life, r, _| {
        let a = &q[(r.next() * q.len() as f64).floor() as usize];
        let [x, y, _] = along(a, r.range(0.1, 0.7) * a.tl);
        let k = js::sin((PI * age) / life);
        if a.sa < -0.3 {
            return;
        }
        p.px(x, y, WHITE);
        if k > 0.6 {
            for [dx, dy] in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]] {
                p.px(x + dx, y + dy, c[6]);
            }
        }
        p.glow(x, y, 5.0, c[5], 0.4 * k);
    });
    // foam where the jet leaves the spout
    for i in 0..4 {
        p.px(js::sin(tt * 3.0 + i as f64 * 1.7) * 2.5, BY - 16.0 - (i % 2) as f64, if i % 2 != 0 { c[6] } else { WHITE });
    }
    // the arcs on the near side, in front of the jet
    for a in &q {
        if a.sa >= 0.0 {
            arc(p, &c, a, ph, false, o.num("beads") as usize);
        }
    }
    // where they come down: near halves of the rings, flecks and tiny crowns thrown up, light on the water
    for (i, a) in q.iter().enumerate() {
        let f = (ph * 2.0 + rand!(i, s + 9.0)) % 1.0;
        let [x, y, _] = along(a, a.tl);
        ring(p, x, y, 2.0 + f * 8.0, SY, 0.8 * js::pow(1.0 - f, 1.3), &c, &RingOpts { n: 1.0, half: 1.0, seed: i as f64, ..RingOpts::DEFAULT });
        let g = (ph * 6.0 + rand!(i, s + 10.0)) % 1.0;
        if g < 0.15 {
            p.px(x, y - 1.0, WHITE);
        }
        if g < 0.3 && a.sa > -0.2 {
            p.line(x, y - 1.0, x + (rand!(i, s + 11.0) - 0.5) * 2.0, y - 1.0 - 3.0 * (1.0 - g / 0.3), c[6], 1.0);
        }
        p.glow(x, y, 6.0, c[5], 0.18 * (1.0 - g));
    }
    basin(p, &st, 1.0);
    // a fine mist hangs round the bloom
    p.on(Layer::Front);
    cycle(t, D, o.num("mist") as usize, s + 20.0, |g: &Rng| g.range(0.8, 1.4), |age, life, r, _| {
        let k = age / life;
        let a = r.range(0.0, TAU);
        let rr = r.range(4.0, 20.0) + k * 6.0;
        let x = js::cos(a) * rr;
        let y = BY - jet + r.range(-4.0, 16.0) + k * 10.0;
        if k > 0.75 && r.next() < (k - 0.75) * 4.0 {
            return;
        }
        p.px(x, y, if r.next() < 0.4 { WHITE } else { c[6] });
    });
    // light: the jet, and the basin water lit from above
    p.glow_line(0.0, BY - 16.0, 0.0, BY - jet, 10.0, c[5], 0.18 * gl);
    p.glow(0.0, BY - LEVEL - 2.0, 46.0, c[4], (0.26 + 0.03 * js::sin(tt * 2.0)) * gl);
    p.glow(0.0, BY - LEVEL - 20.0, 30.0, c[5], 0.12 * gl);
}

fn layers(o: &Opts) -> &'static [Layer] {
    if o.num("mist") > 0.0 {
        &[Layer::Back, Layer::Base, Layer::Front, Layer::Light]
    } else {
        &[Layer::Back, Layer::Base, Layer::Light]
    }
}
