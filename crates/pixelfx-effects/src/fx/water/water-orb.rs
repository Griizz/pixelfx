// The orb's build (a see-through body with a lit rim, an inner current drawn as streaks on a tilted plane, motes
// on tilted orbits split behind and in front, a pulsing light) follows Sprite Fusion's open-source energy orb
// (https://www.spritefusion.com/pixel-art-vfx/energy), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bead, bead_reach, ring, ring_reach, RingOpts};
use pixelfx::core::bounds::{box_reach, glow_reach, reach, rect, sweep};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Water orb",
        desc: "A sphere of water floats and wobbles: a current circles inside it, the floor shows upside down through it, it shines, light gathers on the floor under it, and drips fall and plink.",
        tags: &["water", "orb", "sphere", "magic", "float", "ambient", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        // palette: WATER
        options: r##"{
            "palette": ["#0a1630", "#123063", "#1b5596", "#2a7fc4", "#45a9e3", "#86d3f5", "#cdf1ff", "#ffffff"],
            "radius": 19,
            "wobble": 1,
            "currents": 3,
            "bubbles": 8,
            "motes": 7,
            "drips": 2,
            "glow": 1,
            "seed": 2
        }"##,
        steps: &[("wobble", Step::Num(0.1)), ("glow", Step::Num(0.1))],
        controls: &[
            Control { key: "radius", label: "Radius", group: "Orb", help: "How big the sphere of water is.", kind: ControlKind::Num { min: 10.0, max: 30.0, step: 1.0 } },
            Control { key: "wobble", label: "Wobble", group: "Orb", help: "How much the skin of the orb ripples and sags.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "currents", label: "Currents", group: "Orb", help: "Streaks of current circling inside the orb.", kind: ControlKind::Count { min: 0, max: 4 } },
            Control { key: "bubbles", label: "Bubbles", group: "Orb", help: "Bubbles drifting up inside.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "motes", label: "Spray motes", group: "Spray", help: "Motes of spray orbiting the orb.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "drips", label: "Drips per loop", group: "Spray", help: "How many drips fall from the orb each loop.", kind: ControlKind::Count { min: 1, max: 5 } },
            Control { key: "glow", label: "Glow", group: "Light", help: "Strength of the light round the orb and on the floor.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "palette", label: "Water colours", group: "Light", help: "Ramp of the water, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const D: f64 = 3.0;
const SY: f64 = 0.3;
const G: f64 = 700.0;
const LET: f64 = 0.5;
/// the orb's height above the floor and how far it bobs, the skin's two ripples and the sag of its belly (all times
/// `wobble`)
const CENTER: [f64; 2] = [-52.0, 2.0];
const RIPPLE: [f64; 2] = [0.6, 0.35];
const SAG: f64 = 2.2;
/// the motes' orbit (past the radius: base, per slot), their tilt per slot, how flat their orbit is, and the
/// current's radius (base, per ring of it)
const MOTE_ORBIT: [f64; 2] = [5.0, 3.0];
const TILT: f64 = 0.22;
const FLAT: f64 = 0.28;
const CURRENT: [f64; 2] = [0.38, 0.2];
/// the drip's ring on the floor (radius: base, growth) and how long it lasts; the caustic's half-box
const RING: [f64; 2] = [1.5, 18.0];
const RING_LIFE: f64 = 0.4;
const CAUSTIC: [f64; 2] = [9.0, 2.0];
/// lights (radius, strength): a mote's, the floor's, the fleck, the orb's heart (radius per `radius`), the
/// highlight; the halo (radius per `radius`, base, swing)
const MOTE_LIGHT: (f64, f64) = (4.0, 0.35);
const FLOOR_LIGHT: (f64, f64) = (22.0, 0.32);
const FOCUS_LIGHT: (f64, f64) = (9.0, 0.45);
const INNER_LIGHT: (f64, f64) = (1.4, 0.22);
const HIGHLIGHT: (f64, f64) = (6.0, 0.25);
const HALO: (f64, f64, f64) = (3.2, 0.3, 0.05);

// the orb at both ends of its bob: its skin at its most rippled and sagged, its halo and lights, the motes' orbits
// (tilted by up to `TILT` per slot; the farthest is the longest), the currents, the drip's swell and its fall from
// the belly to the floor, and the ring it makes there; and the caustic and light on the floor
fn extent(o: &Opts) -> Extent {
    let (r, gl, wob) = (o.num("radius"), o.num("glow"), o.num("wobble"));
    let (nm, nc) = (o.num("motes"), o.num("currents"));
    let bob = [CENTER[0] - CENTER[1], CENTER[0] + CENTER[1]];
    let on_orb = |e: Extent| sweep(e, [0.0; 2], bob);
    let mut e = on_orb(reach(0.0, 0.0, r + (RIPPLE[0] + RIPPLE[1] + SAG) * wob));
    e = e.union(on_orb(glow_reach(0.0, 0.0, r * HALO.0, (HALO.1 + HALO.2) * gl)));
    e = e.union(on_orb(glow_reach(0.0, 0.0, r * INNER_LIGHT.0, INNER_LIGHT.1 * gl)));
    e = e.union(on_orb(glow_reach(r * 0.36, r * 0.4, FOCUS_LIGHT.0, FOCUS_LIGHT.1 * gl)));
    e = e.union(on_orb(glow_reach(-r * 0.4, -r * 0.5, HIGHLIGHT.0, HIGHLIGHT.1 * gl)));
    if nm > 0.0 {
        let orbit = r + MOTE_ORBIT[0] + 2.0 * MOTE_ORBIT[1];
        let tilt = (nm - 1.0) / 2.0 * TILT;
        let high = orbit * js::hypot(js::sin(tilt), FLAT);
        e = e.union(on_orb(rect([-orbit, orbit], [-high, high]).plus(glow_reach(0.0, 0.0, MOTE_LIGHT.0, MOTE_LIGHT.1 * gl)).grow(1.0)));
    }
    if nc > 0.0 {
        e = e.union(on_orb(reach(0.0, 0.0, r * (CURRENT[0] + CURRENT[1] * (nc - 1.0)))));
    }
    // the drip lets go of the belly (`r + 3` under the centre) and falls to the floor
    let top = bob[0] + r + 3.0;
    let speed = (2.0 * G * -top).sqrt();
    e = e.union(sweep(bead_reach(0.0, 0.0, speed), [0.0; 2], [top, 0.0]));
    e = e.union(ring_reach(0.0, 0.0, RING[0] + RING_LIFE * RING[1], SY, 0.0, 0.0));
    e.union(glow_reach(0.0, 0.0, FLOOR_LIGHT.0, FLOOR_LIGHT.1 * gl)).union(box_reach(-CAUSTIC[0], -CAUSTIC[1], CAUSTIC[0], CAUSTIC[1]))
}

fn center(ph: f64) -> [f64; 2] {
    [0.0, CENTER[0] + js::sin(ph * TAU) * CENTER[1]]
}
// the skin wobbles: radius at angle a, and the belly sags into a drip before each one falls
fn skin(a: f64, r: f64, ph: f64, wob: f64, drip: f64) -> f64 {
    let dp = ((ph * D) % drip) / drip;
    let sag = js::pow(js::max(0.0, js::sin(a)), 6.0) * SAG * smooth(0.1, LET, dp) * (if dp < LET { 1.0 } else { 0.0 }) * wob;
    r + js::sin(a * 3.0 + ph * TAU * 2.0) * RIPPLE[0] * wob + js::sin(a * 5.0 - ph * TAU * 3.0) * RIPPLE[1] * wob + sag
}

struct Mote {
    x: f64,
    y: f64,
    z: f64,
    i: usize,
}
// motes of spray on tilted orbits round it: position, and whether it's in front
fn motes(ph: f64, r0: f64, n: usize) -> Vec<Mote> {
    (0..n)
        .map(|i| {
            let fi = i as f64;
            let a = (fi / n as f64) * TAU + ph * TAU * (if i % 2 != 0 { 1.0 } else { -1.0 });
            let r = r0 + MOTE_ORBIT[0] + (i % 3) as f64 * MOTE_ORBIT[1];
            let tilt = (fi - (n as f64 - 1.0) / 2.0) * TILT;
            let x = js::cos(a) * r;
            let z = js::sin(a);
            Mote { x: x * js::cos(tilt), y: x * js::sin(tilt) + z * r * FLAT, z, i }
        })
        .collect()
}

pub fn draw_back(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ph = t / D;
    let r = o.num("radius");
    let (gl, nm) = (o.num("glow"), o.num("motes") as usize);
    let [cx, cy] = center(ph);
    // light gathers on the floor under it, the orb's caustic
    p.glow(cx, 0.0, FLOOR_LIGHT.0, c[5], FLOOR_LIGHT.1 * gl);
    p.shade(cx - CAUSTIC[0], -CAUSTIC[1], cx + CAUSTIC[0], CAUSTIC[1], |x, y, out| {
        let d = js::pow(x - cx, 2.0) / 64.0 + js::pow(y * 2.5, 2.0) / 9.0;
        if d > 1.0 {
            return 0;
        }
        out.c = if d < 0.25 {
            WHITE
        } else if d < 0.6 {
            c[6]
        } else {
            c[5]
        };
        out.a = 1.2 - d;
        0
    });
    for m in motes(ph, r, nm) {
        if m.z < 0.0 {
            p.px(cx + m.x, cy + m.y, c[4]);
        }
    }
    p.glow(cx, cy, r * HALO.0, c[4], (HALO.1 + HALO.2 * js::sin(ph * TAU * 2.0)) * gl);
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ph = t / D;
    let r = o.num("radius");
    let (gl, nm, wob, drip) = (o.num("glow"), o.num("motes") as usize, o.num("wobble"), D / o.num("drips"));
    let [cx, cy] = center(ph);
    let tt = ph * TAU;
    // the body: see-through water, deeper toward the bottom (p.shade whose callback also blends)
    p.each(cx - r - 4.0, cy - r - 4.0, cx + r + 4.0, cy + r + 6.0, |p, x, y, sx, sy| {
        let dx = x - cx;
        let dy = y - cy;
        let d = js::hypot(dx, dy);
        let a = js::atan2(dy, dx);
        let rs = skin(a, r, ph, wob, drip);
        if d > rs {
            return;
        }
        let q = d / rs;
        let lit = (-dx - dy) / std::f64::consts::SQRT_2 / js::max(0.5, d);
        if q > 0.9 {
            let col = if lit > 0.35 {
                WHITE
            } else if lit > -0.2 {
                c[5]
            } else {
                c[3]
            };
            p.put(sx, sy, col, 1.0);
            return;
        }
        // a lens of water: dark on the side the light comes from, the light gathering low on the far side inside
        let gather = js::max(0.0, (dx + dy) / std::f64::consts::SQRT_2 / rs) * q;
        let col = if gather > 0.45 {
            c[4]
        } else if gather > 0.25 {
            c[3]
        } else if q > 0.7 {
            c[2]
        } else {
            c[1]
        };
        p.blend(x, y, col, if gather > 0.25 { 0.7 } else { 0.35 + 0.3 * q });
    });
    // the current inside: streaks circling on a tilted plane, bright where they pass in front
    for k in 0..o.num("currents") as usize {
        let fk = k as f64;
        let rr = r * (CURRENT[0] + CURRENT[1] * fk);
        let tilt = -0.5 + fk * 0.35;
        let spin = tt * (if k % 2 != 0 { -2.0 } else { 3.0 }) + fk * 2.0;
        let mut s = 0.0;
        while s < 1.0 {
            let a = spin + s * TAU;
            let x = js::cos(a) * rr;
            let z = js::sin(a);
            let y = x * js::sin(tilt) * 0.6 + z * rr * 0.62;
            let dash = (s * 3.0 + fk * 0.3) % 1.0;
            if dash <= 0.62 {
                let col = if z > 0.0 {
                    if dash < 0.1 {
                        WHITE
                    } else if dash < 0.4 {
                        c[6]
                    } else {
                        c[5]
                    }
                } else {
                    c[3]
                };
                p.px(cx + x * js::cos(tilt), cy + y, col);
            }
            s += 0.012;
        }
    }
    // bubbles drift up inside it
    cycle(t, D, o.num("bubbles") as usize, o.num("seed"), |g: &Rng| g.range(1.0, 1.8), |age, life, rg, _| {
        let k = age / life;
        let x = rg.range(-0.5, 0.5) * r + js::sin(age * 4.0 + rg.range(0.0, TAU)) * 1.5;
        let y = r * 0.6 - k * r * 1.2;
        if js::hypot(x, y) > r * 0.8 {
            return;
        }
        p.px(cx + x, cy + y, if k < 0.8 { c[6] } else { WHITE });
        if rg.next() < 0.35 {
            p.px(cx + x + 1.0, cy + y, c[5]);
        }
    });
    // the shine: a bright crescent up on the left, a small refracted glint low on the right
    let c6 = c[6];
    p.arc(cx, cy, r * 0.74, 1.8, PI * 1.12, PI * 1.4, move |u: f64, v: f64| if u > 0.25 && u < 0.75 && v > 0.4 { WHITE } else { c6 }, 1.0);
    p.px(cx - r * 0.45, cy - r * 0.62, WHITE);
    p.px(cx + r * 0.48, cy + r * 0.5, c[6]);
    p.px(cx + r * 0.48 + 1.0, cy + r * 0.5, c[5]);
    // motes in front
    for m in motes(ph, r, nm) {
        if m.z >= 0.0 {
            p.px(cx + m.x, cy + m.y, WHITE);
            p.px(cx + m.x - (if m.i % 2 != 0 { -1.0 } else { 1.0 }), cy + m.y, c[5]);
            p.glow(cx + m.x, cy + m.y, MOTE_LIGHT.0, c[5], MOTE_LIGHT.1 * gl);
        }
    }
    // drips: one swells on its belly and lets go every DRIP seconds, landing with a plink and a ring
    let dt = (t % drip) / drip;
    let fall = (t % drip) - drip * LET;
    let y0 = cy + r + 3.0;
    let land = ((2.0 * -y0) / G).sqrt();
    if fall < 0.0 && dt > 0.2 {
        let s = smooth(0.2, LET, dt);
        p.circle(cx, cy + r + 1.0 + s * 1.5, 0.8 + s * 1.2, c[5], 1.0);
        p.px(cx - 0.5, cy + r + s * 1.5, c[6]);
    } else if fall >= 0.0 && fall < land {
        bead(p, cx, y0 + 0.5 * G * fall * fall, 0.0, G * fall, 2.0, &c, 1.0);
    } else if fall >= land {
        let since = fall - land;
        if since < 0.08 {
            p.px(cx, 0.0, WHITE);
        }
        ring(p, cx, 0.0, RING[0] + since * RING[1], SY, 1.1 * (1.0 - since / RING_LIFE), &c, &RingOpts { n: 1.0, half: 1.0, seed: 3.0, hot: since < 0.05, ..RingOpts::DEFAULT });
    }
    // where the lens brings the light to a point, low on the far side: a bright fleck, pulsing
    let fx = cx + r * 0.36;
    let fy = cy + r * 0.4;
    let pulse = 0.8 + 0.2 * js::sin(tt * 4.0);
    p.circle(fx, fy, 1.6, c[6], 1.0);
    p.px(fx, fy, WHITE);
    p.glow(fx, fy, FOCUS_LIGHT.0, c[5], FOCUS_LIGHT.1 * pulse * gl);
    p.glow(cx, cy, r * INNER_LIGHT.0, c[5], INNER_LIGHT.1 * gl);
    p.glow(cx - r * 0.4, cy - r * 0.5, HIGHLIGHT.0, WHITE, HIGHLIGHT.1 * gl);
}
