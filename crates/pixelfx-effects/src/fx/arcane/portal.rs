// The dithered light ramp and the streaked, knotted disc texture are adapted from Sprite Fusion's open-source
// black hole (https://www.spritefusion.com/pixel-art-vfx/black-hole), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{mote, streak, tone};
use pixelfx::core::bounds::{cell_box, ellipse_reach, glow_reach, halo_reach};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 2.4;

// what reaches: the rim's breath, how the field widens outside the rim (per unit of radius, across and up),
// how far out the motes and streaks start (in rims) and the motes orbit, the skaters' start, the pools of light on the
// floor (spaced `FLOOR_STEP` apart), the row of light on the floor; the pixels of each light source that can sit within
// one block of the halo's cells: the rift's rim and crests, and the motes and streaks pulled in
const RIM_BREATH: f64 = 0.018;
const FIELD: (f64, f64) = (21.0, 16.0);
const INFALL_D: [f64; 2] = [1.8, 3.0];
const STREAK_D: [f64; 2] = [2.3, 3.0];
const ORBIT: (f64, f64) = (1.2, 0.35);
const SKATE_X: [f64; 2] = [22.0, 50.0];
const RIFT_PX: f64 = 250.0;
const PULL_PX: f64 = 60.0;
const FLOOR_GLOW: (f64, f64) = (16.0, 0.12);
const FLOOR_STEP: f64 = 7.0;
const FLOOR_HALF: f64 = 36.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Portal",
        desc: "An upright rift: fibrous spiral arms wind down into the dark, a lit rim wobbles, motes and streaks are pulled in, the floor glows.",
        tags: &["arcane", "portal", "rift", "teleport", "magic", "ground", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        // palette: PAL.arcane
        options: r##"{ "palette": ["#140a26", "#2b1252", "#481c88", "#6b2cc0", "#9a48ec", "#c684ff", "#ecc8ff", "#ffffff"], "width": 17, "height": 29, "wobble": 0.05, "specks": 18, "rift_glow": 1, "orbiters": 7, "infall": 60, "streaks": 12, "skaters": 14, "pull_glow": 1, "seed": 4 }"##,
        controls: &[
            Control { key: "width", label: "Portal width", group: "Rift", help: "Half-width of the rift.", kind: ControlKind::Num { min: 8.0, max: 32.0, step: 1.0 } },
            Control { key: "height", label: "Portal height", group: "Rift", help: "Half-height of the rift.", kind: ControlKind::Num { min: 12.0, max: 36.0, step: 1.0 } },
            Control { key: "wobble", label: "Rim wobble", group: "Rift", help: "How much the lit rim ripples.", kind: ControlKind::Num { min: 0.0, max: 0.12, step: 0.005 } },
            Control { key: "specks", label: "Deep specks", group: "Rift", help: "Specks of light swept round deep in the well.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control::glow("rift_glow", "Rift"),
            Control { key: "orbiters", label: "Orbiting motes", group: "Pull", help: "Motes riding round just outside the rim.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "infall", label: "Falling motes", group: "Pull", help: "Motes pulled in from round about.", kind: ControlKind::Count { min: 0, max: 120 } },
            Control { key: "streaks", label: "Streaks", group: "Pull", help: "Streaks of light pulled into the rim.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "skaters", label: "Floor grit", group: "Pull", help: "Grit and sparks skating in along the floor.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control::glow("pull_glow", "Pull"),
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

fn wrap_pi(a: f64) -> f64 {
    a - TAU * ((a + PI) / TAU).floor()
}

struct Setup {
    c: Vec<u32>,
    rx: f64,
    ry: f64,
    ph: f64,
    s: f64,
    cy: f64,
    spots: [f64; 2],
    wobble: f64,
    specks: usize,
    orbiters: usize,
    infall: usize,
    streaks: usize,
    skaters: usize,
}

fn setup(t: f64, o: &Opts) -> Setup {
    let ry = o.num("height");
    let ph = t / D;
    Setup {
        c: fit(&o.ramp("palette"), 8),
        rx: o.num("width"),
        ry,
        ph,
        s: o.num("seed"),
        cy: -(ry + 5.0),
        // two hot spots chase round the rim with the spin
        spots: [ph * TAU * 2.0 - 0.6, ph * TAU * 2.0 + PI - 0.6],
        wobble: o.num("wobble"),
        specks: o.num("specks") as usize,
        orbiters: o.num("orbiters") as usize,
        infall: o.num("infall") as usize,
        streaks: o.num("streaks") as usize,
        skaters: o.num("skaters") as usize,
    }
}

impl Setup {
    // the rim's radius (1 = the oval) at angle th: slow noise rolling round it, plus a three-lobed breath
    fn rim(&self, th: f64) -> f64 {
        let ph = self.ph;
        1.0 + self.wobble * tile_noise((th / TAU) * 10.0 + ph * 10.0, ph * 4.0, 10.0, 4.0, self.s) + RIM_BREATH * js::sin(th * 3.0 - ph * TAU * 2.0)
    }
    // where a point at angle th and radius rho (1 = the rim) sits; outside, the field widens
    fn at(&self, th: f64, rho: f64) -> [f64; 2] {
        let out = js::max(0.0, rho - 1.0);
        let k = js::min(1.0, rho);
        [js::cos(th) * (k * self.rx + out * FIELD.0), js::min(-1.0, self.cy + js::sin(th) * (k * self.ry + out * FIELD.1))]
    }
    fn hot(&self, th: f64) -> f64 {
        let s = &self.spots;
        js::max(js::exp(-js::pow(wrap_pi(th - s[0]), 2.0) / 0.12), 0.85 * js::exp(-js::pow(wrap_pi(th - s[1]), 2.0) / 0.08)) + 0.35 * js::max(0.0, js::cos(th + 2.3))
    }
}

// the rift itself: the dark well, the fibrous arms winding down into it, the lit rim
fn rift(p: &mut Painter, s: &Setup, g: f64) {
    let (rx, ry, cy) = (s.rx, s.ry, s.cy);
    // light comes off the rim and the crests of the arms, not the void: two passes, the lit pixels and the rest
    for lit in [false, true] {
        p.glowing(if lit { g } else { 0.0 }, |p| {
            p.shade(-rx - 4.0, cy - ry - 4.0, rx + 4.0, cy + ry + 4.0, |x, y, out| {
                if rift_px(s, x, y, out) != lit {
                    out.c = 0;
                }
                0
            })
        });
    }
}

// one pixel of the rift: whether it is lit (the rim, a crest of an arm), its colour and alpha put in `out`
fn rift_px(s: &Setup, x: f64, y: f64, out: &mut Out) -> bool {
    let (c, rx, ry, ph, cy) = (&s.c, s.rx, s.ry, s.ph, s.cy);
    {
        let u = x / rx;
        let v = (y - cy) / ry;
        let r = js::hypot(u, v);
        let r = if r == 0.0 || r.is_nan() { 1e-6 } else { r };
        let th = js::atan2(v, u);
        let r0 = s.rim(th);
        let g = js::hypot(u / rx, v / ry) / r;
        let e = (r - r0) / g;
        let h = s.hot(th);
        if e > 2.5 {
            return false;
        }
        // outside the rim: a coloured line where it's lit, a dark one elsewhere, a faint halo past it
        if e > 1.5 {
            if h > 0.6 {
                out.c = c[3];
                out.a = 0.5;
            }
            return false;
        }
        if e > 0.5 {
            out.c = if h > 0.5 { c[4] } else { c[2] };
            return false;
        }
        if e > -0.5 {
            out.c = if h > 0.42 { WHITE } else { c[6] };
            return true;
        }
        // inside, in ramp steps: depth bands, spiral arms with knots of light, the light that spills in round the rim
        let d = r / r0;
        let z = -js::log(js::max(0.02, d));
        let phi = 3.0 * th + 6.5 * z - TAU * 3.0 * ph;
        let c1 = 0.5 + 0.5 * js::cos(phi);
        let c2 = 0.5 + 0.5 * js::cos(phi + PI + 0.6 * z);
        let lit = js::pow(d, 1.5);
        let sink = smooth(0.2, 0.62, d);
        let knot = js::pow(js::max(0.0, js::cos(4.0 * z - phi / 3.0 + TAU * 5.0 * ph)), 6.0);
        let mut st = smooth(0.4, 0.7, d) + 0.6 * smooth(0.8, 0.95, d);
        let crest = js::pow(c1, 16.0) * (0.6 + 5.6 * lit) * (1.0 + 0.5 * knot) * sink;
        st += crest + js::pow(c1, 5.0) * 1.1 * lit;
        st += js::pow(c2, 18.0) * (0.3 + 1.8 * lit) * sink;
        // rings of the tunnel shrinking away down the well, two a loop
        st += js::pow(0.5 + 0.5 * js::cos(TAU * (z * 1.5 - ph * 2.0)), 20.0) * 1.3 * sink * (1.0 - 0.5 * c1);
        // fine strands between the arms
        st += js::pow(0.5 + 0.5 * js::cos(3.0 * phi + 2.0 * z + 1.3), 10.0) * 1.1 * lit * sink;
        st += 2.2 * js::pow(smooth(0.8, 1.0, d), 2.0) * (0.75 + 0.45 * h);
        out.c = tone(c, st / 7.0, x, y, 0.0, 0.65);
        crest > 2.2
    }
}

// specks of light deep in the well, swept round with the arms and sinking towards the far end
fn well(p: &mut Painter, s: &Setup) {
    let (c, rx, ry, ph, cy) = (&s.c, s.rx, s.ry, s.ph, s.cy);
    let t = ph * D;
    cycle(t, D, s.specks, s.s * 7.0 + 5.0, |g: &Rng| g.range(1.1, 1.8), |age, life, r, _| {
        let q = age / life;
        let th = r.range(0.0, TAU) + q * 2.6;
        let rho = 0.92 * (1.0 - ease::in_quad(q) * 0.9);
        let r0 = s.rim(th);
        let x = js::cos(th) * rho * r0 * rx;
        let y = cy + js::sin(th) * rho * r0 * ry;
        let tw = js::sin(ph * TAU * r.int(14.0, 22.0) + r.range(0.0, TAU));
        let a = js::min(1.0, q * 6.0) * (if rho > 0.25 { 1.0 } else { rho / 0.25 });
        if tw > -0.3 {
            p.dot(x, y, if rho > 0.6 && tw > 0.6 { WHITE } else if rho > 0.45 { c[6] } else { c[5] }, a);
        }
    });
}

// motes riding round just outside the rim, sinking in as they go
fn orbit(p: &mut Painter, s: &Setup, g: f64) {
    let (c, rx, ry, ph, cy) = (&s.c, s.rx, s.ry, s.ph, s.cy);
    let n = s.orbiters;
    for i in 0..n {
        let fi = i as f64;
        let k = (ph * 2.0 + fi / n as f64) % 1.0;
        let th = ((fi * 2.39 + s.s) % TAU) + ph * TAU * 2.0 + k * 2.5;
        let rho = ORBIT.0 + ORBIT.1 * ((fi * 0.618) % 1.0) - 0.3 * ease::in_quad(k);
        let x = js::cos(th) * rho * rx;
        let y = cy + js::sin(th) * rho * ry;
        let a = js::min(1.0, js::sin(k * PI) * 2.2);
        p.glowing(g, |p| mote(p, x, y, -js::sin(th) * rx * 10.0, js::cos(th) * ry * 10.0, if i % 3 != 0 { c[6] } else { WHITE }, 0.6, a));
    }
}

// motes and streaks pulled in from round about, spinning faster as they fall; inside they sink into the dark
fn infall(p: &mut Painter, s: &Setup, g: f64) {
    let (c, ph) = (&s.c, s.ph);
    let t = ph * D;
    cycle(t, D, s.infall, s.s * 7.0 + 1.0, |g: &Rng| g.range(0.3, 0.5), |age, life, r, _| {
        let a0 = r.range(0.0, TAU);
        let d0 = r.range(INFALL_D[0], INFALL_D[1]);
        let spin = r.range(0.8, 1.8) * (if r.chance(0.8) { 1.0 } else { 0.35 });
        let size = r.range(0.8, 1.5);
        let hue = r.next();
        let pos = |q: f64| s.at(a0 + spin * q * q, d0 * (1.0 - js::pow(q, 1.4)));
        let q = age / life;
        let [x, y] = pos(q);
        let [x2, y2] = pos(js::min(1.0, q + 0.015));
        let vx = (x2 - x) / (0.015 * life);
        let vy = (y2 - y) / (0.015 * life);
        let rho = d0 * (1.0 - js::pow(q, 1.4));
        let r0 = s.rim(a0 + spin * q * q);
        let fade = js::min(1.0, q * 5.0);
        if rho > r0 + 0.06 {
            let col = if hue < 0.25 {
                WHITE
            } else if hue < 0.55 {
                c[6]
            } else if hue < 0.8 {
                c[5]
            } else {
                c[4]
            };
            p.glowing(g, |p| mote(p, x, y, vx, vy, col, if hue < 0.8 { size } else { size * 1.4 }, fade));
        } else if rho > 0.3 {
            p.dot(x, y, if rho > 0.65 { c[6] } else { c[5] }, rho);
        }
    });
    cycle(t, D, s.streaks, s.s * 7.0 + 2.0, |g: &Rng| g.range(0.36, 0.5), |age, life, r, _| {
        let a0 = r.range(0.0, TAU);
        let d0 = r.range(STREAK_D[0], STREAK_D[1]);
        let spin = r.range(0.2, 0.5);
        let qc = (1.0 - 1.05 / d0).sqrt();
        let q = age / life;
        let pos = |q: f64| s.at(a0 + spin * q * q, d0 * (1.0 - q * q));
        if q < qc {
            let [x, y] = pos(q);
            let [x2, y2] = pos(q + 0.015);
            p.glowing(g, |p| streak(p, x, y, (x2 - x) / (0.015 * life), (y2 - y) / (0.015 * life), c[6], js::min(1.0, q * 5.0), 7.0));
        } else {
            // it hits the rim: a pinprick of white, lighter as it fades
            let k = 1.0 - (q - qc) / (1.0 - qc);
            let [x, y] = pos(qc);
            if k > 0.55 {
                p.glowing(g * k * k, |p| p.px(x, y, WHITE));
            }
        }
    });
}

// grit and sparks skating in along the floor, lifting into the foot of the rift
fn skaters(p: &mut Painter, s: &Setup, g: f64) {
    let (c, ph, cy, ry) = (&s.c, s.ph, s.cy, s.ry);
    let t = ph * D;
    let foot = cy + ry;
    cycle(t, D, s.skaters, s.s * 7.0 + 3.0, |g: &Rng| g.range(0.7, 1.1), |age, life, r, _| {
        let side = r.sign();
        let x0 = side * r.range(SKATE_X[0], SKATE_X[1]);
        let y0 = -1.0 - r.range(0.0, 1.5);
        let q = age / life;
        let e = ease::in_cubic(q);
        let x = x0 * (1.0 - e);
        let y = y0 + (foot + 2.0) * smooth(0.55, 1.0, q);
        let xb = x0 * (1.0 - ease::in_cubic(js::max(0.0, q - 0.04)));
        let yb = y0 + (foot + 2.0) * smooth(0.55, 1.0, q - 0.04);
        let big = r.chance(0.3);
        p.glowing(g, |p| mote(p, x, y, (x - xb) * 25.0, (y - yb) * 25.0, if big { c[6] } else { c[5] }, if big { 0.9 } else { 0.6 }, js::min(1.0, q * 4.0) * (1.0 - smooth(0.85, 1.0, q))));
    });
}

fn floor(p: &mut Painter, s: &Setup, g: f64) {
    let c = &s.c;
    let pulse = 0.85 + 0.15 * js::sin(s.ph * TAU * 2.0);
    for x in -(FLOOR_HALF as i32)..=(FLOOR_HALF as i32) {
        let x = x as f64;
        let u = (x + 0.5).abs() / FLOOR_HALF;
        let a = (if u < 0.55 { 1.0 } else { 1.0 - (u - 0.55) / 0.45 }) * (0.8 + 0.2 * pulse);
        p.dot(x, 0.0, if u < 0.2 { WHITE } else if u < 0.5 { c[6] } else { c[5] }, a);
        if u < 0.3 {
            p.dot(x, 1.0, if u < 0.15 { c[5] } else { c[4] }, if u < 0.15 { 1.0 } else { 0.5 });
        }
    }
    // the pools of light on the floor have no source drawn there: they stay glows, at the rift's strength
    for i in -3..=3 {
        p.glow(i as f64 * FLOOR_STEP, -1.0, FLOOR_GLOW.0, c[5], FLOOR_GLOW.1 * pulse * g);
    }
}

// the rift's box and the floor's row of light and pools of light under it, which have no source drawn there: they stay
// glows, at the rift's strength; the motes orbiting, falling and streaking in (the field widens outside the rim,
// motes trail up to 16 cells a size, streaks 7) and the grit skating in along the floor
fn extent(o: &Opts) -> Extent {
    let (rx, ry) = (o.num("width"), o.num("height"));
    let cy = -(ry + 5.0);
    let rim = 1.0 + o.num("wobble") + RIM_BREATH;
    let rift = cell_box(-rx - 4.0, cy - ry - 4.0, rx + 4.0, cy + ry + 4.0);
    let mut e = rift.union(cell_box(-FLOOR_HALF, 0.0, FLOOR_HALF, 1.0));
    let mut pull = Extent::ZERO;
    for i in [-3.0, 3.0] {
        e = e.union(glow_reach(i * FLOOR_STEP, -1.0, FLOOR_GLOW.0, FLOOR_GLOW.1 * o.num("rift_glow")));
    }
    if o.num("orbiters") > 0.0 {
        pull = pull.union(ellipse_reach(0.0, cy, rx * (ORBIT.0 + ORBIT.1), ry * (ORBIT.0 + ORBIT.1)).grow(8.5));
    }
    let out = INFALL_D[1].max(STREAK_D[1]) - 1.0;
    let field = ellipse_reach(0.0, cy, rx + out * FIELD.0, ry + out * FIELD.1).intersect(Extent::new(f64::MAX, f64::MAX, f64::MAX, -1.0));
    if o.num("infall") > 0.0 {
        pull = pull.union(field.grow(16.0 * 2.1 + 1.0));
    }
    if o.num("streaks") > 0.0 {
        pull = pull.union(field.grow(8.0));
    }
    if o.num("skaters") > 0.0 {
        pull = pull.union(cell_box(-SKATE_X[1], -5.5, SKATE_X[1], -1.0).grow(5.0));
    }
    e = e.union(pull);
    e = e.union(halo_reach(ellipse_reach(0.0, cy, rx * rim, ry * rim), RIFT_PX, o.num("rift_glow")));
    e.union(halo_reach(pull, PULL_PX, o.num("pull_glow")))
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    floor(p, &setup(t, o), o.num("rift_glow"));
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let s = setup(t, o);
    let (g, pull) = (o.num("rift_glow"), o.num("pull_glow"));
    rift(p, &s, g);
    well(p, &s);
    orbit(p, &s, pull);
    infall(p, &s, pull);
    skaters(p, &s, pull);
}
