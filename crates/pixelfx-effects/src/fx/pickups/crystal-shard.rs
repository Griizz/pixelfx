// The crystal shading (a lit ridge, bright faces turned to the light, a dark rim) and the orbiting motes
// follow Sprite Fusion's open-source ice crystals and pickup (https://www.spritefusion.com/pixel-art-vfx/ice),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{blob_shadow, blob_shadow_reach, draw_gem, gem_reach, glint, glint_reach, pool, Gem, GemOpts, Offscreen, Plane};
use pixelfx::core::bounds::{box_reach, glow_radius, reach, sweep, trace};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;
use std::sync::LazyLock;

const D: f64 = 3.2;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Crystal shard",
        desc: "A broken amber shard hovers and sways: chipped uneven faces, its top sheared off, light pulsing up through glowing cracks and flaring out of the break; splinters orbit it.",
        tags: &["pickup", "crystal", "shard", "relic", "broken", "loop"],
        geometry,
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#1a0a04", "#3e1606", "#702a08", "#a8480c", "#e07818", "#ffa838", "#ffd890", "#ffffff"],
            "hover": 27,
            "sway": 0.62,
            "splinters": 3,
            "orbit_w": 15,
            "orbit_tilt": 3.8,
            "embers": 7,
            "glow": 0.22,
            "seed": 8
        }"##,
        controls: &[
            Control { key: "hover", label: "Hover height", group: "Shard", help: "How high the shard floats, in pixels.", kind: ControlKind::Num { min: 18.0, max: 32.0, step: 1.0 } },
            Control { key: "sway", label: "Sway", group: "Shard", help: "How far the shard turns back and forth.", kind: ControlKind::Num { min: 0.0, max: 1.2, step: 0.01 } },
            Control { key: "glow", label: "Halo", group: "Shard", help: "Strength of the ring of light round the shard.", kind: ControlKind::Num { min: 0.0, max: 0.5, step: 0.02 } },
            Control { key: "splinters", label: "Splinters", group: "Splinters", help: "Splinters orbiting the shard.", kind: ControlKind::Count { min: 0, max: 6 } },
            Control { key: "orbit_w", label: "Orbit width", group: "Splinters", help: "How wide the splinters' ring is, in pixels.", kind: ControlKind::Num { min: 8.0, max: 24.0, step: 1.0 } },
            Control { key: "orbit_tilt", label: "Orbit tilt", group: "Splinters", help: "How steeply the splinters' ring tilts toward the viewer.", kind: ControlKind::Num { min: 1.0, max: 8.0, step: 0.1 } },
            Control { key: "embers", label: "Break embers", group: "Break", help: "Embers thrown up where the pulse reaches the break.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "palette", label: "Amber colours", group: "Colour", help: "Amber ramp, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const HALF: f64 = 6.0;
const TILT: f64 = 0.18;
const LEAN: f64 = 0.2;
// what reaches: how far the shard bobs, the halo (radius, width), the glow of its heart (radius, strength), the
// cracks' glows (radius base and per brightness, strength per brightness, brightest), the flare at the break (its
// place in the shard, the star's arm and strength, the glow's radius and strength), the embers (spread, sway, rise
// base and spread, life base and spread, glow and its strength), the splinters (length base and per nearness, glow
// radius base and per nearness, strength far and near, out of line down, rise with the orbit, glint arm and
// strength) and the floor's shadow half-width and light pool (half-width, half-height, centre, strength)
const BOB: f64 = 1.8;
const RING: [f64; 2] = [7.0, 20.0];
const HEART_GLOW: [f64; 2] = [10.0, 0.2];
const CRACK_GLOW: [f64; 2] = [2.0, 3.0];
const CRACK_K: f64 = 0.16;
const CRACK_BRIGHT: f64 = 1.3;
const FLARE_AT: [f64; 3] = [1.8, 8.4, 0.9];
const FLARE_STAR: [f64; 2] = [3.5, 0.55];
const FLARE_GLOW: [f64; 2] = [12.0, 0.4];
const EMBER_SPREAD: f64 = 4.0;
const EMBER_SWAY: f64 = 2.0;
const EMBER_RISE: [f64; 2] = [14.0, 14.0];
const EMBER_LIFE: [f64; 2] = [0.6, 0.45];
const EMBER_GLOW: [f64; 2] = [3.0, 0.35];
const SPLINTER_LEN: [f64; 2] = [3.0, 1.6];
const SPLINTER_GLOW: [f64; 2] = [6.0, 3.0];
const SPLINTER_K: [f64; 2] = [0.18, 0.32];
const SPLINTER_DROP: f64 = 1.0;
const SPLINTER_LIFT: f64 = 1.5;
const SPLINTER_GLINT: [f64; 2] = [2.5, 0.4];
const SHADOW_RX: f64 = 6.0;
const POOL: [f64; 4] = [20.0, 3.5, 0.5, 0.3];

fn roll([x, y, z]: [f64; 3]) -> [f64; 3] {
    [x * js::cos(LEAN) - y * js::sin(LEAN), x * js::sin(LEAN) + y * js::cos(LEAN), z]
}
fn unit(x: f64, y: f64, z: f64) -> [f64; 3] {
    let l = js::hypot_n(&[x, y, z]);
    [x / l, y / l, z / l]
}

// the broken shard as a convex solid: an uneven six-sided body, a point on top sheared off on one side by a
// fracture, a lopsided point below, two corners chipped away
static SOLID: LazyLock<Gem> = LazyLock::new(|| {
    let mut planes = Vec::new();
    let deg = PI / 180.0;
    let jit = [0.0, 8.0, -6.0, 4.0, -9.0, 5.0];
    let rr = [1.0, 0.86, 1.08, 0.94, 0.82, 1.04];
    let low = [6.5, 5.5, 7.0, 6.0, 5.0, 6.8];
    for k in 0..6 {
        let a = (k as f64 * 60.0 + jit[k]) * deg;
        let r = 4.8 * rr[k];
        let ct = js::atan2(13.0, r);
        let cb = js::atan2(low[k], r);
        planes.push(Plane { n: [js::cos(a), 0.0, js::sin(a)], d: r, kind: 6 });
        planes.push(Plane { n: [js::sin(ct) * js::cos(a), js::cos(ct), js::sin(ct) * js::sin(a)], d: js::sin(ct) * r + js::cos(ct) * HALF, kind: 7 });
        planes.push(Plane { n: [js::sin(cb) * js::cos(a), -js::cos(cb), js::sin(cb) * js::sin(a)], d: js::sin(cb) * r + js::cos(cb) * HALF, kind: 8 });
    }
    let shear = unit(0.7, 0.62, 0.34);
    planes.push(Plane { n: shear, d: shear[1] * 7.2 + shear[0] * -0.6, kind: 9 });
    for (n, d) in [(unit(-0.7, -0.25, 0.65), 4.0), (unit(0.75, 0.15, 0.6), 3.9), (unit(-0.55, 0.5, 0.3), 6.8)] {
        planes.push(Plane { n, d, kind: 10 });
    }
    // the whole shard leans off upright
    for q in &mut planes {
        q.n = roll(q.n);
    }
    Gem { planes, r: 8.0, top: HALF + 13.0, bottom: HALF + 8.0 }
});

// cracks running through it, in its own frame (y up): they turn with it
const CRACKS: [&[[f64; 3]]; 4] = [
    &[[0.5, -9.0, 0.3], [-0.8, -5.0, 0.5], [0.6, -1.0, 0.2], [-0.4, 3.0, 0.6], [1.4, 6.5, 0.4], [2.2, 8.5, 0.6]],
    &[[0.6, -1.0, 0.2], [2.4, 1.5, 1.0], [3.4, 4.2, 1.2]],
    &[[-0.4, 3.0, 0.6], [-2.0, 6.5, 0.4], [-2.6, 10.5, 0.2], [-2.4, 14.5, 0.1]],
    &[[-0.8, -5.0, 0.5], [-2.8, -3.0, 0.8]],
];

fn pose(ph: f64, o: &Opts) -> (f64, f64) {
    (-o.num("hover") - BOB * js::sin(ph * TAU), 0.3 + o.num("sway") * js::sin(ph * TAU))
}
// a pulse of light climbing the cracks, twice a loop: where it is, from below the shard (-0.3) to past its top
fn climb(ph: f64) -> f64 {
    ((ph * 2.0) % 1.0) * 1.7 - 0.3
}

// where a point of the shard lands on screen, turned by spin and seen from a little above
fn project(pt: [f64; 3], spin: f64, cy: f64) -> [f64; 2] {
    let [x, y, z] = roll(pt);
    let xr = x * js::cos(spin) - z * js::sin(spin);
    let zr = x * js::sin(spin) + z * js::cos(spin);
    [xr, cy - (y * js::cos(TILT) - zr * js::sin(TILT))]
}

// the shard bobs by `BOB` about `hover`; round it go its box, the cracks' glows (inside the box), the halo and the
// glow of its heart, the flare at the break (it turns about, so the point's whole circle) and the embers rising from
// it for their life, the splinters on their ring (their body, glow and glint), and on the floor the shadow and pool
fn geometry(o: &Opts) -> Geometry {
    let hover = o.num("hover");
    let crack = glow_radius(CRACK_GLOW[0] + CRACK_GLOW[1] * CRACK_BRIGHT, CRACK_K * CRACK_BRIGHT) + 0.5;
    let mut e = gem_reach(&SOLID)
        .grow(crack)
        .union(reach(0.0, 0.0, RING[0] + glow_radius(RING[1], o.num("glow"))))
        .union(reach(0.0, 0.0, glow_radius(HEART_GLOW[0], HEART_GLOW[1])));
    let (fx, fy) = trace(TAU, |s| project(FLARE_AT, s, 0.0));
    let flare = sweep(glint_reach(FLARE_STAR[0], FLARE_STAR[1]).union(reach(0.0, 0.0, glow_radius(FLARE_GLOW[0], FLARE_GLOW[1]))), fx, fy);
    e = e.union(flare);
    if o.num("embers") > 0.0 {
        let x = EMBER_SPREAD / 2.0 + EMBER_SWAY;
        let rise = (EMBER_RISE[0] + EMBER_RISE[1]) * (EMBER_LIFE[0] + EMBER_LIFE[1]);
        let ember = reach(0.5, 0.5, glow_radius(EMBER_GLOW[0], EMBER_GLOW[1])).union(Extent::ZERO.grow(1.0));
        e = e.union(sweep(ember, [fx[0] - x, fx[1] + x], [fy[0] - rise, fy[1]]));
    }
    let n = o.num("splinters");
    if n > 0.0 {
        let (rx, ry) = (o.num("orbit_w"), o.num("orbit_tilt"));
        let body = reach(0.0, 0.0, SPLINTER_LEN[0] + SPLINTER_LEN[1] + 1.5);
        let glow = reach(0.0, 0.0, glow_radius(SPLINTER_GLOW[0] + SPLINTER_GLOW[1], SPLINTER_K[1]));
        let star = sweep(glint_reach(SPLINTER_GLINT[0], SPLINTER_GLINT[1]), [-1.0, -1.0], [-1.0, -1.0]);
        e = e.union(sweep(body.union(glow).union(star), [-rx, rx], [SPLINTER_DROP - ry - SPLINTER_LIFT, SPLINTER_DROP + ry + SPLINTER_LIFT]));
    }
    let e = sweep(e, [0.0, 0.0], [-(hover + BOB), -(hover - BOB)]);
    e.union(blob_shadow_reach([0.0, 0.0], SHADOW_RX, 0.0)).union(box_reach(-POOL[0], POOL[2] - POOL[1], POOL[0], POOL[2] + POOL[1])).slack().geometry()
}

fn cracks(p: &mut Painter, l: &Offscreen, c: &[u32], spin: f64, cy: f64, ph: f64) {
    let s0 = climb(ph);
    let rim = c[0];
    for crack in CRACKS {
        for i in 1..crack.len() {
            let [x0, y0] = project(crack[i - 1], spin, cy);
            let [x1, y1] = project(crack[i], spin, cy);
            let n = (js::hypot(x1 - x0, y1 - y0) * 2.0).ceil();
            let mut j = 0.0;
            while j <= n {
                let u = j / n;
                let x = x0 + (x1 - x0) * u;
                let y = y0 + (y1 - y0) * u;
                let h = crack[i - 1][1] + (crack[i][1] - crack[i - 1][1]) * u;
                let cc = l.get(x, y);
                if cc != 0 && cc != rim {
                    // light runs up the crack: brightest where the pulse is
                    let b = 0.3 + js::exp(-js::pow((((h + 9.0) / 22.0) - s0) / 0.14, 2.0));
                    p.px(x, y, if b > 0.9 { WHITE } else if b > 0.55 { c[6] } else { c[5] });
                    if j % 4.0 == 0.0 && b > 0.5 {
                        p.glow(x + 0.5, y + 0.5, CRACK_GLOW[0] + CRACK_GLOW[1] * b, c[5], CRACK_K * b);
                    }
                }
                j += 1.0;
            }
        }
    }
}

// a splinter: a little two-tone sliver with a dark rim, turned to angle a
#[allow(clippy::too_many_arguments)]
fn splinter(p: &mut Painter, c: &[u32], x: f64, y: f64, len: f64, a: f64, far: bool) {
    let ca = js::cos(a);
    let sa = js::sin(a);
    let xx = js::round(x);
    let yy = js::round(y);
    let mut sl = Offscreen::new(16, 16);
    sl.begin(xx - 7.0, yy - 7.0);
    sl.fill(xx - 7.0, yy - 7.0, xx + 6.0, yy + 6.0, |px, py| {
        let dx = px - xx;
        let dy = py - yy;
        let u = dx * ca + dy * sa;
        let v = -dx * sa + dy * ca;
        if u.abs() / len + v.abs() / (if u > 0.0 { 1.7 } else { 1.1 }) > 1.0 {
            return 0;
        }
        let lit = -(ca * 0.6 + sa * 0.8) * js::sign(if v != 0.0 && !v.is_nan() { v } else { 1.0 });
        if far {
            if v < 0.0 {
                c[4]
            } else {
                c[3]
            }
        } else if v.abs() < 0.5 && u < 0.0 {
            WHITE
        } else if (v < 0.0) == (lit > 0.0) {
            c[6]
        } else {
            c[4]
        }
    });
    sl.outline(c[if far { 1 } else { 0 }], false).draw(p, 0.0, 0.0, 1.0, None);
}

// the splinters on their tilted ring; back draws the far half, front the near half
fn splinters(p: &mut Painter, c: &[u32], ph: f64, cy: f64, back: bool, o: &Opts) {
    let n = o.num("splinters") as usize;
    let (rx, ry) = (o.num("orbit_w"), o.num("orbit_tilt"));
    for i in 0..n {
        let fi = i as f64;
        let a = ph * TAU + (fi * TAU) / n as f64;
        let s = js::sin(a);
        if (s < 0.0) != back {
            continue;
        }
        let x = js::cos(a) * rx;
        let y = cy + SPLINTER_DROP + s * ry - js::cos(a) * SPLINTER_LIFT;
        let near = (s + 1.0) / 2.0;
        splinter(p, c, x, y, SPLINTER_LEN[0] + SPLINTER_LEN[1] * near, a * 2.0 + fi * 1.7, back);
        p.glow(x, y, SPLINTER_GLOW[0] + SPLINTER_GLOW[1] * near, c[5], (if back { SPLINTER_K[0] } else { SPLINTER_K[1] }) * (0.6 + 0.4 * near));
        if !back && s > 0.92 {
            glint(p, x - 1.0, y - 1.0, (SPLINTER_GLINT[0] * (s - 0.92)) / 0.08, WHITE, SPLINTER_GLINT[1], scale(WHITE, 0.8));
        }
    }
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ph = t / D;
    let (y, _) = pose(ph, o);
    blob_shadow(p, 0.0, SHADOW_RX, 0.75, 0.0);
    pool(p, 0.0, POOL[2], POOL[0], POOL[1], c[4], POOL[3]);
    p.glow_ring(0.0, y, RING[0], RING[1], c[4], o.num("glow"));
    splinters(p, &c, ph, y, true, o);
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let seed = o.num("seed");
    let ph = t / D;
    let (y, spin) = pose(ph, o);
    let s0 = climb(ph);
    let mut l = Offscreen::new(32, 52);
    draw_gem(&mut l, p, &SOLID, 0.0, y, spin, &c, &GemOpts { tilt: TILT, gain: 0.6, ..GemOpts::default() });
    cracks(p, &l, &c, spin, y, ph);
    // lit from within, brighter while the pulse is inside it
    let inside = js::exp(-js::pow((s0 - 0.45) / 0.45, 2.0));
    p.glow(0.0, y, HEART_GLOW[0], c[5], HEART_GLOW[1] * inside);
    splinters(p, &c, ph, y, false, o);
    // when the pulse reaches the break it flares out of the sheared face and throws up embers
    let [fx, fy] = project(FLARE_AT, spin, y);
    let out = clamp01(1.0 - (s0 - 1.05).abs() / 0.18);
    if out > 0.0 {
        glint(p, fx, fy, FLARE_STAR[0] * out, WHITE, FLARE_STAR[1] * out, scale(WHITE, 0.8));
        p.glow(fx, fy, FLARE_GLOW[0], c[5], FLARE_GLOW[1] * out);
    }
    let p2 = D / 2.0;
    let burst = ((1.05 + 0.3) / 1.7) * p2;
    for i in 0..o.num("embers") as usize {
        let fi = i as f64;
        let born = burst + rand!(i, seed, 1) * 0.12;
        let at = (((t - born) % p2) + p2) % p2;
        let life = EMBER_LIFE[0] + rand!(i, seed, 2) * EMBER_LIFE[1];
        if at > life {
            continue;
        }
        let k = 1.0 - at / life;
        let x = fx + (rand!(i, seed, 3) - 0.5) * EMBER_SPREAD + js::sin(at * 5.0 + fi) * EMBER_SWAY * (at / life);
        let yy = fy - at * (EMBER_RISE[0] + rand!(i, seed, 4) * EMBER_RISE[1]);
        p.px(x, yy, if k > 0.6 { WHITE } else if k > 0.3 { c[6] } else { c[5] });
        p.glow(x + 0.5, yy + 0.5, EMBER_GLOW[0], c[5], EMBER_GLOW[1] * k);
    }
}
