// The puddle (a domed wet surface with glints sliding along it, bubbles that swell and pop) is adapted from
// Sprite Fusion's open-source poison puddle (https://www.spritefusion.com/pixel-art-vfx/poison),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{curve, lnoise, shift, spring, toss, Cells, Grid};
use pixelfx::core::bounds::{flown, glow_radius, halo_reach, reach, rect};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Slime",
        desc: "A glossy slime hops in place: it squashes to wind up, stretches into the jump, rounds out in the air, splats down flinging droplets that creep back, then wobbles and blinks.",
        tags: &["critter", "slime", "monster", "hop", "goo", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#061412", "#0b2f2b", "#12594a", "#1f8f4f", "#47c752", "#a6f06a", "#f0ffd2"], "hop": 24, "width": 30, "height": 22, "droplets": 12, "spores": 7, "bubbles": 4, "body_glow": 1, "splat_glow": 1, "spores_glow": 1, "seed": 1 }"##,
        controls: &[
            Control { key: "width", label: "Body width", group: "Body", help: "Width of the slime at rest.", kind: ControlKind::Num { min: 22.0, max: 38.0, step: 1.0 } },
            Control { key: "height", label: "Body height", group: "Body", help: "Height of the slime at rest.", kind: ControlKind::Num { min: 16.0, max: 28.0, step: 1.0 } },
            Control { key: "hop", label: "Hop height", group: "Body", help: "How high it jumps.", kind: ControlKind::Num { min: 8.0, max: 36.0, step: 1.0 } },
            Control::glow("body_glow", "Body"),
            Control { key: "droplets", label: "Droplets", group: "Splat", help: "Droplets flung off the landing that creep back.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "bubbles", label: "Puddle bubbles", group: "Splat", help: "Bubbles that swell and pop in the puddle.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control::glow("splat_glow", "Splat"),
            Control { key: "spores", label: "Spores", group: "Air", help: "Glowing spores drifting up out of the puddle.", kind: ControlKind::Count { min: 1, max: 20 } },
            Control::glow("spores_glow", "Air"),
            Control { key: "palette", label: "Slime palette", group: "Colour", help: "Slime colours, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    draw_back: Some(draw_back),
    ..Effect::EMPTY
};

const D: f64 = 1.8;
const T_SQ: f64 = 0.5;
const T_UP: f64 = 0.84;
const T_LIFT: f64 = 0.9;
const T_LAND: f64 = 1.44;
const SNAP: f64 = 0.965;
const VC: f64 = 0.4;
const G: f64 = 640.0;
const CELLS: Cells = Cells::new(-30.0, -64.0, 60, 66);
// the body: stretched up to STRETCH in the air, flattened by SPLAT on the splat and wobbling WOBBLE round it, leaning
// at most LEAN of its height; the puddle sits PUDDLE_PAD past its edge and splashes SPLASH further, PUDDLE_HP high
const STRETCH: f64 = 0.36;
const SPLAT: f64 = 0.46;
const WOBBLE: f64 = 0.02;
const LEAN: f64 = 0.07;
const PUDDLE_PAD: f64 = 3.0;
const SPLASH: f64 = 9.0;
const PUDDLE_HP: f64 = 2.4;
// droplets: they leave an ellipse of (x, y) DROP_R at an angle off straight up of up to DROP_SPREAD, at a speed in
// DROP_V (x scaled by DROP_FWD) and land on DROP_FLOOR
const DROP_SPREAD: f64 = 1.2;
const DROP_V: [f64; 2] = [60.0, 118.0];
const DROP_FWD: f64 = 0.75;
const DROP_R: [f64; 2] = [21.0, 12.5];
const DROP_FLOOR: f64 = -1.0;
// spores: x spread and sway, rise a second and fall (a second squared), life; puddle bubbles' largest radius; the
// light: the pool [radius, y], the flash on the splat; the pixels that can sit in one block of the halo's cells: the body's,
// a droplet's, a puddle bubble's, a drip's, a spore's
// the tag of the jelly of the body, which shines (the face and outline don't)
const SPORE_X: f64 = 24.0;
const SPORE_SWAY: f64 = 3.0;
const SPORE_RISE: [f64; 2] = [9.0, 17.0];
const SPORE_FALL: f64 = 5.0;
const SPORE_LIFE: [f64; 2] = [1.2, 1.8];
const PUDDLE_BUBBLE: f64 = 2.6;
const POOL: [f64; 3] = [64.0, -14.0, 0.3];
const JELLY: f64 = 1.0;
const BODY_PX: f64 = 700.0;
const DROPLET_PX: f64 = 7.0;
const PUDDLE_BUBBLE_PX: f64 = 6.0;
const DRIP_PX: f64 = 4.0;
const SPORE_PX: f64 = 3.0;
const FLASH: [f64; 2] = [40.0, 0.42];

// the body in its grid, the pop on its top, the light it and what it sheds throw, the puddle and what it sheds: droplets,
// spores, drips, bubbles and the string of goo
fn extent(o: &Opts) -> Extent {
    let (hop, dim, gl) = (o.num("hop"), [o.num("width"), o.num("height")], o.num("splat_glow"));
    // the most it is ever stretched or flattened: tallest and widest
    let s = STRETCH.max(SPLAT + WOBBLE);
    let (tall, wide) = (dim[1] * (1.0 + s), dim[0] / (1.0 - (SPLAT + WOBBLE)).sqrt());
    let rr = wide / 2.0 + PUDDLE_PAD + SPLASH;
    let cx = LEAN * tall * 0.4;
    // the pop sits on the body's top at rest: a ring and flecks round it
    let pop = rect([-LEAN * tall - 6.0, LEAN * tall + 6.0], [-1.0 - tall - 0.5; 2]).grow(6.5);
    let body = CELLS.extent().union(pop);
    let mut e = body.union(halo_reach(body, BODY_PX, o.num("body_glow")));
    e = e.union(rect([-cx * 0.5, cx * 0.5], [POOL[1]; 2]).grow(glow_radius(POOL[0], POOL[2] * gl) + 0.5));
    // the glow over the puddle adds up to 0.12 + 0.08, with no pixels of its own
    e = e.union(reach(0.0, -2.0, glow_radius(rr * 1.3 + 6.0, 0.2 * gl))).union(reach(0.0, -3.0, glow_radius(FLASH[0], FLASH[1] * gl)));
    // the puddle, its bubbles, the string of goo
    let puddle = rect([-rr - 1.0, rr + 1.0], [-1.0 - PUDDLE_HP - 1.0, 1.0]);
    let bubbles = rect([-0.85 * rr, 0.85 * rr], [-1.0 - PUDDLE_HP - PUDDLE_BUBBLE; 2]).grow(PUDDLE_BUBBLE + 2.5);
    e = e.union(puddle).union(rect([-1.0, 1.0], [-(hop + 1.0), 1.0]).grow(1.0));
    let (mut splat, mut splat_px) = (bubbles, PUDDLE_BUBBLE_PX * o.num("bubbles"));
    let life = SPORE_LIFE[1];
    let spores = rect([-SPORE_X - SPORE_SWAY, SPORE_X + SPORE_SWAY], [-2.0 - (SPORE_RISE[1] + SPORE_FALL * life) * life, -2.0]).grow(1.5);
    e = e.union(spores).union(halo_reach(spores, SPORE_PX * o.num("spores"), o.num("spores_glow")));
    // drips fall from the underside at DRIPS x, and splash 4 either side
    let dx = DRIPS.iter().fold(0.0f64, |m, d| m.max(d[1].abs())) + 4.0;
    splat = splat.union(rect([-dx, dx], [-hop - 1.5, 0.0]).grow(1.5));
    splat_px += DRIP_PX;
    if o.num("droplets") >= 1.0 {
        let (sn, cs) = (js::sin(DROP_SPREAD), js::cos(DROP_SPREAD));
        let (up, y0) = (DROP_V[1], -1.0 - cs * DROP_R[1]);
        // the longest flight: straight up fast, from the highest start, down to the floor
        let t = (up + (up * up + 2.0 * G * (DROP_FLOOR - (-1.0 - DROP_R[1]))).sqrt()) / G;
        let x0 = sn * DROP_R[0];
        let fly = flown([-x0, x0], [-1.0 - DROP_R[1], y0], [-sn * DROP_V[1] * DROP_FWD, sn * DROP_V[1] * DROP_FWD], [-DROP_V[1], -cs * DROP_V[0]], G, 0.0, t);
        // sideways it goes as far as it lands: the fastest, at the angle that trades height for distance
        let mut xr = 0.0f64;
        for i in 0..=120 {
            let d = DROP_SPREAD * i as f64 / 120.0;
            let (vy, y1) = (js::cos(d) * DROP_V[1], -1.0 - js::cos(d) * DROP_R[1]);
            let tl = (vy + (vy * vy + 2.0 * G * (DROP_FLOOR - y1)).sqrt()) / G;
            xr = xr.max(js::sin(d) * (DROP_R[0] + DROP_V[1] * DROP_FWD * tl));
        }
        // a droplet is a few pixels, and it stops at the floor
        splat = splat.union(Extent { l: xr, r: xr, b: fly.b.min(DROP_FLOOR), ..fly }.grow(3.5));
        // landed, it creeps home to the body's edge
        let home = xr.max(dim[0] / 2.0);
        splat = splat.union(rect([-home, home], [-2.0, 1.0]).grow(1.5));
        splat_px += DROPLET_PX * o.num("droplets");
    }
    e.union(splat).union(halo_reach(splat, splat_px, gl))
}
struct Pose {
    s: f64,
    by: f64,
    lean: f64,
    round: f64,
    q: f64,
    age: f64,
    w: f64,
    h: f64,
}
// the body's shape and squash at loop time t: s > 0 stretched tall, s < 0 squashed flat
fn pose(t: f64, hop: f64, dim: [f64; 2]) -> Pose {
    let age = wrap(t - T_LAND, D);
    let mut s;
    let (mut by, mut lean, mut round, mut q) = (0.0, 0.0, 0.1, -1.0);
    if (T_LIFT..T_LAND).contains(&t) {
        q = (t - T_LIFT) / (T_LAND - T_LIFT);
        by = -hop * 4.0 * q * (1.0 - q);
        s = curve(q, &[[0.0, STRETCH], [0.4, 0.02], [0.55, -0.05], [0.85, 0.08], [1.0, 0.16]]);
        round = 0.1 + 0.8 * smooth(0.0, 0.16, q) * (1.0 - smooth(0.86, 1.0, q));
    } else if (T_UP..T_LIFT).contains(&t) {
        s = lerp(-0.3, STRETCH, ease::out_cubic(seg(t, T_UP, T_LIFT)));
    } else if (T_SQ..T_UP).contains(&t) {
        let u = seg(t, T_SQ, T_UP);
        s = -0.3 * ease::in_out_sine(u) + 0.018 * js::sin(t * TAU * 16.0) * smooth(0.55, 1.0, u);
    } else {
        // the splat holds for a beat, then rings out into a wobble; the top sways a little as it settles
        s = if age < 0.06 { -SPLAT } else { -SPLAT * spring(age - 0.06, 2.1, 4.6) };
        lean = LEAN * js::exp(-age * 4.0) * js::sin(age * TAU * 1.9);
        if t < T_SQ {
            s += WOBBLE * js::sin((t / T_SQ) * TAU);
        }
    }
    Pose { s, by, lean, round, q, age, w: dim[0] / (1.0 + s).sqrt(), h: dim[1] * (1.0 + s) }
}

// half the body's width at height v (0 base .. 1 top): a dome over a soft foot with rounded corners
fn half_w(v: f64, pz: &Pose) -> f64 {
    if v < 0.0 || v > 1.0 {
        return -1.0;
    }
    let (w, h, round) = (pz.w, pz.h, pz.round);
    if v >= VC {
        let q = (v - VC) / (1.0 - VC);
        return (w / 2.0) * (1.0 - q * q).sqrt();
    }
    let q = (VC - v) / VC;
    let hb = v * h;
    let rc = 3.0;
    let mut hw = (w / 2.0) * js::max(0.0, 1.0 - round * q * q).sqrt();
    if hb < rc {
        hw -= rc - (rc * rc - js::pow(rc - hb, 2.0)).sqrt();
    }
    hw
}
fn inside(pz: &Pose, x: f64, y: f64) -> bool {
    let v = (pz.by - 1.0 - y) / pz.h;
    let hw = half_w(v, pz);
    hw >= 0.0 && (x - pz.lean * v * pz.h).abs() <= hw
}

// shaded the way a pixel artist shades jelly
fn body(g: &mut Grid, c: &[u32], pz: &Pose) {
    let yb = pz.by - 1.0;
    let half = pz.w / 2.0 + 3.0;
    let cx = pz.lean * 0.45 * pz.h;
    let cy = yb - pz.h * 0.5;
    let lx = cx - pz.w * 0.24;
    let ly = cy - pz.h * 0.36;
    let lit = |x: f64, y: f64, k: f64| inside(pz, lx + (x - lx) / k, ly + (y - ly) / k);
    g.clear();
    g.shade(-half, yb - pz.h - 1.0, half, yb, |x, y, o| {
        if !inside(pz, x, y) {
            return 0;
        }
        o.t = 1.0;
        o.a = 0.92;
        let mut i: usize = if lit(x, y, 0.42) {
            5
        } else if lit(x, y, 0.7) {
            4
        } else {
            3
        };
        // light pooled in the jelly along the bottom, brightest just inside the rim
        let v = (yb - y) / pz.h;
        if v < 0.3 && inside(pz, x, y + 1.4) {
            i = if !inside(pz, x, y + 2.4) {
                5
            } else if v < 0.2 {
                4
            } else {
                i
            };
        }
        if !inside(pz, x + 2.0, y + 2.4) {
            i = 2;
            o.a = 1.0;
        }
        let ang = js::atan2(y - cy, (x - cx) * (pz.h / pz.w));
        if !inside(pz, x - 1.6, y - 1.6) && inside(pz, x - 0.7, y - 0.7) && ang > -2.75 && ang < -1.55 {
            i = if ang > -2.45 && ang < -1.8 { 6 } else { 5 };
            o.a = 1.0;
        }
        if i == 2 && inside(pz, x + 1.0, y + 1.2) && !inside(pz, x + 2.0, y + 2.4) && ang > 0.3 && ang < 1.5 {
            i = 4;
        }
        c[i]
    });
    // the hot spot: a tiny bright window reflection under the streak
    let hx = js::round(cx - pz.w * 0.27);
    let hy = js::round(cy - pz.h * 0.14);
    if inside(pz, hx - 1.0, hy) && inside(pz, hx + 1.0, hy + 1.0) {
        g.set(hx, hy, c[6], 1.0, 0.0);
        g.set(hx, hy + 1.0, c[5], 1.0, 0.0);
    }
}

// the eyes ride the squash: squint while winding up, wide in the air, screwed shut on the splat, a blink at rest
fn face(g: &mut Grid, c: &[u32], pz: &Pose, t: f64) {
    let yb = pz.by - 1.0;
    let ev = 0.47;
    let ey = js::round(yb - pz.h * ev);
    let ex = js::max(3.0, js::round(pz.w * 0.16));
    let xc = js::round(pz.lean * ev * pz.h);
    let air = pz.q >= 0.0;
    let shut = pz.age < 0.16 && !air;
    let blink = t > 0.22 && t < 0.29;
    let wind = if (T_SQ..T_LIFT).contains(&t) { seg(t, T_SQ, T_UP) } else { 0.0 };
    let look = if air {
        if pz.q < 0.45 {
            -1.0
        } else if pz.q > 0.7 {
            1.0
        } else {
            0.0
        }
    } else {
        0.0
    };
    let eh = clamp(js::round(4.0 * (1.0 + pz.s * 0.8) - wind * 2.0 + (if air && pz.q < 0.6 { 1.0 } else { 0.0 })), 1.0, 5.0);
    for side in [-1.0, 1.0] {
        let x = xc + side * ex - (if side > 0.0 { 1.0 } else { 0.0 });
        if shut {
            let a = if side < 0.0 { 0.0 } else { 1.0 };
            let b = 1.0 - a;
            g.set(x + a, ey - 1.0, c[0], 1.0, 0.0);
            g.set(x + b, ey, c[0], 1.0, 0.0);
            g.set(x + a, ey + 1.0, c[0], 1.0, 0.0);
            continue;
        }
        if blink {
            g.set(x, ey + 1.0, c[0], 1.0, 0.0);
            g.set(x + 1.0, ey + 1.0, c[0], 1.0, 0.0);
            continue;
        }
        let top = ey + 2.0 - eh + look;
        let mut k = 0.0;
        while k < eh {
            g.set(x, top + k, c[0], 1.0, 0.0);
            g.set(x + 1.0, top + k, c[0], 1.0, 0.0);
            k += 1.0;
        }
        let lk = if look > 0.0 { 1.0 } else { 0.0 };
        g.set(x + lk, top + lk, c[6], 1.0, 0.0);
        if eh >= 4.0 {
            g.set(x + 1.0, top + eh - 1.0, c[2], 1.0, 0.0);
        }
    }
    let my = js::round(yb - pz.h * 0.31);
    if air && pz.q < 0.75 {
        g.set(xc, my, c[0], 1.0, 0.0);
        g.set(xc - 1.0, my, c[0], 1.0, 0.0);
        g.set(xc, my + 1.0, c[1], 1.0, 0.0);
        g.set(xc - 1.0, my + 1.0, c[1], 1.0, 0.0);
    } else if !shut {
        g.set(xc, my, c[1], 1.0, 0.0);
        g.set(xc - 1.0, my, c[1], 1.0, 0.0);
    }
}

// a bubble works its way up through the jelly while it rests and pops at the top
const POP: f64 = 0.4;
fn bubble_in(g: &mut Grid, c: &[u32], pz: &Pose, t: f64) {
    if t > POP {
        return;
    }
    let v = lerp(0.18, 0.86, ease::in_quad(t / POP));
    let hw = half_w(v, pz);
    let x = pz.lean * v * pz.h - hw * lerp(0.35, 0.05, t / POP);
    let y = pz.by - 1.0 - v * pz.h;
    g.set(x, y, c[6], 1.0, 0.0);
    g.set(x + 1.0, y, c[5], 1.0, 0.0);
    g.set(x, y + 1.0, c[5], 1.0, 0.0);
    g.set(x + 1.0, y + 1.0, c[4], 1.0, 0.0);
}

struct Droplet {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    landed: bool,
    lx: f64,
    size: f64,
    k: f64,
    gone: bool,
    splat: f64,
}
// droplets flung off the splat: they arc, land with a little splat, and creep back to the body to rejoin it
fn droplet(i: usize, seed: f64, age: f64, w0: f64) -> Droplet {
    let r = rng!(seed, i, 7);
    let a = -PI / 2.0 + r.range(-DROP_SPREAD, DROP_SPREAD);
    let sp = r.range(DROP_V[0], DROP_V[1]);
    let size = if r.chance(0.35) {
        1.0
    } else if r.chance(0.7) {
        2.0
    } else {
        3.0
    };
    let fa = a + PI / 2.0;
    let x0 = js::sin(fa) * DROP_R[0];
    let y0 = -1.0 - js::cos(fa) * DROP_R[1];
    let f = toss(x0, y0, js::cos(a) * sp * DROP_FWD, js::sin(a) * sp, age, G, DROP_FLOOR);
    let mut d = Droplet { x: f.x, y: f.y, vx: f.vx, vy: f.vy, landed: f.landed, lx: f.lx, size, k: f64::NAN, gone: false, splat: f64::NAN };
    if f.landed {
        let lx = if f.lx != 0.0 && !f.lx.is_nan() { f.lx } else { 1.0 };
        let home = js::sign(lx) * (w0 / 2.0 - 2.0);
        let dur = js::min(0.55, 0.22 + (f.lx - home).abs() / 60.0);
        let u = seg(age - f.at - 0.14, 0.0, dur);
        d.x = lerp(f.lx, home, ease::in_out_sine(u));
        d.k = 1.0 - u;
        d.gone = u >= 1.0;
        d.splat = clamp01(1.0 - (age - f.at) / 0.14);
    }
    d
}

// the wet patch it sits in: wider while squashed, splashed out on landing, left behind while it jumps
fn puddle_r(t: f64, pz: &Pose, w0: f64) -> f64 {
    if pz.q >= 0.0 {
        return (w0 / 1.36f64.sqrt() / 2.0 + PUDDLE_PAD) * (1.0 - 0.22 * pz.q);
    }
    pz.w / 2.0 + PUDDLE_PAD + SPLASH * js::exp(-pz.age * 5.0) * (1.0 - js::exp(-pz.age * 40.0)) * (if t >= T_LAND || t < T_SQ { 1.0 } else { 0.0 })
}

const DRIPS: [[f64; 2]; 2] = [[1.02, -4.0], [1.18, 3.0]];

pub fn draw(p: &mut Painter, time: f64, o: &Opts) {
    let seed = o.num("seed");
    let hop = o.num("hop");
    let t = shift(time, D, seed);
    let c = fit(&o.ramp("palette"), 7);
    let dim = [o.num("width"), o.num("height")];
    let (nd, gl, sg, pg) = (o.num("droplets") as usize, o.num("body_glow"), o.num("splat_glow"), o.num("spores_glow"));
    let pz = pose(t, hop, dim);
    let yb = pz.by - 1.0;
    let age = pz.age;
    let mut g = CELLS.grid();
    body(&mut g, &c, &pz);
    face(&mut g, &c, &pz, t);
    bubble_in(&mut g, &c, &pz, t);
    let lim = yb - pz.h * 0.5;
    g.outline(|_: f64, y: f64, nx: f64, ny: f64| if ny < 0.0 && nx <= 0.0 && y < lim { c[1] } else { c[0] }, 1.0);
    g.draw_lit(p, 1.0, 0.0, 0.0, gl, |tag| tag == JELLY as u8);

    // the bubble pops out of the top: a ring and two flecks
    if (POP..POP + 0.16).contains(&t) {
        let k = (t - POP) / 0.16;
        let x = pz.lean * pz.h - half_w(0.86, &pz) * 0.05;
        let y = yb - pz.h - 0.5;
        p.glowing(gl * (1.0 - k), |p| {
            let mut a = 0.0;
            while a < TAU {
                p.dot(x + js::cos(a) * (1.0 + k * 3.0), y + js::sin(a) * (1.0 + k * 3.0) * 0.7, c[6], 1.2 - k);
                a += 0.6;
            }
            for s in [-1.0, 1.0] {
                p.dot(x + s * (1.0 + k * 4.0), y - 1.0 - k * 6.0 + k * k * 4.0, c[5], 1.3 - k);
            }
        });
    }
    // droplets in flight
    for i in 0..nd {
        let f = droplet(i, seed, age, dim[0]);
        if f.landed || inside(&pz, f.x, f.y) {
            continue;
        }
        let h = js::hypot(f.vx, f.vy);
        let sv = if h != 0.0 && !h.is_nan() { h } else { 1.0 };
        let ux = f.vx / sv;
        let uy = f.vy / sv;
        let l = js::min(2.5, sv / 50.0);
        p.glowing(sg, |p| {
            p.line(f.x - ux * l, f.y - uy * l, f.x, f.y, c[3], 1.0);
            if f.size >= 2.0 {
                p.px(f.x - 1.0, f.y, c[4]);
                p.px(f.x - 1.0, f.y + 1.0, c[3]);
                p.px(f.x, f.y + 1.0, c[2]);
            }
            if f.size >= 3.0 {
                p.px(f.x + 1.0, f.y, c[3]);
                p.px(f.x - 1.0, f.y - 1.0, c[4]);
                p.px(f.x, f.y - 1.0, c[5]);
            }
            p.px(f.x, f.y, if f.size >= 2.0 { c[6] } else { c[5] });
        });
    }
    p.on(Layer::Front);
    // spores drifting up out of the puddle, glowing
    cycle(t, D, o.num("spores") as usize, seed * 13.0 + 1.0, |r: &Rng| r.range(SPORE_LIFE[0], SPORE_LIFE[1]), |ag, l, r, i| {
        let fi = i as f64;
        let k = ag / l;
        let x = r.range(-SPORE_X, SPORE_X) + js::sin(ag * 2.1 + fi * 1.7) * SPORE_SWAY;
        let y = -2.0 - r.range(SPORE_RISE[0], SPORE_RISE[1]) * ag - SPORE_FALL * ag * ag;
        let a = js::min(1.0, k * 4.0) * js::min(1.0, (1.0 - k) * 2.5);
        let tw = 0.6 + 0.4 * js::sin(ag * 7.0 + fi * 2.3);
        let big = r.chance(0.35);
        p.glowing(pg * tw, |p| {
            p.dot(x, y, if tw > 0.8 { c[6] } else { c[5] }, a);
            if big {
                p.dot(x + 1.0, y, c[5], a);
                p.dot(x, y + 1.0, c[4], a);
                p.dot(x + 1.0, y + 1.0, c[4], a * 0.6);
            }
        });
    });
    p.on(Layer::Base);
    // drips let go of its underside while it's in the air and plop into the puddle
    for [t0, dx] in DRIPS {
        let a2 = wrap(t - t0, D);
        if a2 > 0.6 {
            continue;
        }
        let p0 = pose(t0, hop, dim);
        let f = toss(dx, p0.by - 0.5, 0.0, 12.0, a2, G, -1.0);
        if !f.landed {
            p.glowing(sg, |p| {
                p.px(dx, f.y, c[5]);
                p.px(dx, f.y - 1.0, c[4]);
            });
        } else if a2 - f.at < 0.14 {
            let k = (a2 - f.at) / 0.14;
            for s2 in [-1.0, 1.0] {
                p.dot(dx + s2 * (1.0 + k * 3.0), -2.0 - k * 3.0 + k * k * 3.0, c[5], 1.2 - k);
            }
        }
    }
    // a glint on the dome at the top of the hop
    if pz.q > 0.4 && pz.q < 0.64 {
        let k = js::sin(PI * seg(pz.q, 0.4, 0.64));
        p.glowing(gl * k, |p| sparkle(p, pz.lean * 0.8 * pz.h - pz.w * 0.21, yb - pz.h * 0.8, 1.0 + 2.5 * k, c[6], c[5], 0.0));
    }
    // light the puddle throws on the floor and the air, a flash on the splat: none has pixels of its own
    let cx = pz.lean * pz.h * 0.4;
    let near = clamp01(1.0 + pz.by / (hop * 1.1));
    let rr = puddle_r(t, &pz, dim[0]);
    let br = 0.9 + 0.1 * js::sin((t / D) * TAU * 2.0);
    p.glow(cx * 0.5, POOL[1], POOL[0], c[3], POOL[2] * sg * br);
    p.glow(0.0, -2.0, rr * 1.3 + 6.0, c[4], (0.12 + 0.08 * near) * sg);
    if t >= T_LAND || t < T_SQ {
        p.glow(0.0, -3.0, FLASH[0], c[5], FLASH[1] * sg * js::exp(-age * 9.0));
    }
}

pub fn draw_back(p: &mut Painter, time: f64, o: &Opts) {
    let seed = o.num("seed");
    let hop = o.num("hop");
    let t = shift(time, D, seed);
    let c = fit(&o.ramp("palette"), 7);
    let dim = [o.num("width"), o.num("height")];
    let nd = o.num("droplets") as usize;
    let pz = pose(t, hop, dim);
    let age = pz.age;
    let sg = o.num("splat_glow");
    // the puddle: a low dome of goo, lit along its top with glints sliding over it
    let rr = puddle_r(t, &pz, dim[0]);
    let hp = js::min(PUDDLE_HP, 0.9 + rr * 0.06);
    let mut x = (-rr).floor();
    while x <= rr.ceil() {
        let d = (x + 0.5).abs() / rr;
        if d <= 1.0 {
            let top = -1.0 - js::round((1.0 - d * d).sqrt() * hp);
            let mut y = top;
            while y <= 0.0 {
                let mut col = if y == top {
                    c[5]
                } else if y == 0.0 {
                    c[2]
                } else {
                    c[4]
                };
                if d > 0.88 {
                    col = if y == top { c[4] } else { c[3] };
                }
                if y == top && d < 0.88 {
                    let n = lnoise(t, D, 7.0, x * 0.18, 3.0) + lnoise(t, D, 4.0, x * 0.07, 4.0) * 0.6;
                    if n > 0.55 {
                        col = c[6];
                    }
                } else if y == top + 1.0 && d < 0.8 && lnoise(t, D, 3.0, x * 0.12, 5.0) > 0.3 {
                    col = c[5];
                }
                p.px(x, y, col);
                y += 1.0;
            }
            if d > 0.96 {
                p.px(x, top - 1.0, c[1]);
            }
        }
        x += 1.0;
    }
    // bubbles swell out of the puddle and pop, flicking flecks
    cycle(t, D, o.num("bubbles") as usize, seed * 17.0 + 3.0, |r: &Rng| r.range(0.45, 0.75), |ag, l, r, _| {
        let x = r.range(-0.85, 0.85) * rr;
        let k = ag / l;
        let rb = r.range(1.4, PUDDLE_BUBBLE) * (0.3 + 0.7 * ease::out_cubic(js::min(1.0, k * 1.25)));
        if x.abs() < pz.w / 2.0 + 1.0 && pz.q < 0.0 {
            return;
        }
        let sy = -1.0 - js::round(js::max(0.0, 1.0 - js::pow(x / rr, 2.0)).sqrt() * hp);
        if k < 0.85 {
            let mut y = (sy - rb).floor();
            while y <= sy {
                let mut xx = (x - rb - 1.0).floor();
                let xe = (x + rb + 1.0).ceil();
                while xx <= xe {
                    let dx = xx + 0.5 - x;
                    let dy = y + 0.5 - sy;
                    let dd = js::hypot(dx, dy);
                    if dd <= rb + 0.5 {
                        if dd > rb - 0.7 {
                            p.glowing(sg, |p| p.px(xx, y, if dx < 0.0 && dy < -rb * 0.3 { c[6] } else { c[4] }));
                        } else {
                            p.blend(xx, y, c[5], 0.3);
                        }
                    }
                    xx += 1.0;
                }
                y += 1.0;
            }
        } else {
            let q = (k - 0.85) / 0.15;
            for [dx, dy] in [[1.0, 0.0], [-1.0, 0.0], [0.6, -0.7], [-0.6, -0.7], [0.0, -1.0]] {
                p.dot(x + dx * (2.0 + 3.0 * q), sy + dy * (2.0 + 3.0 * q), c[6], 1.2 - q);
            }
        }
    });
    // landed droplets: a flattened splat, then a bead of goo creeping home, a wet trail behind it
    for i in 0..nd {
        let f = droplet(i, seed, age, dim[0]);
        if !f.landed || f.gone {
            continue;
        }
        let x = js::round(f.x);
        let w = f.size + (if f.splat > 0.0 { 1.0 } else { 0.0 });
        let hw = (w as i32 >> 1) as f64;
        p.glowing(sg * (0.4 + f.k), |p| {
            let mut j = 0.0;
            while j < w {
                p.px(x - hw + j, -1.0, if j == 0.0 { c[5] } else { c[4] });
                j += 1.0;
            }
            if f.size >= 2.0 && f.splat <= 0.0 {
                p.px(x, -2.0, c[5]);
                p.px(x - 1.0, -2.0, c[4]);
            }
            p.px(x, 0.0, c[3]);
            let dir = js::sign(f.lx - f.x);
            let mut j = 1.0;
            while j < js::min(8.0, (f.lx - f.x).abs()) {
                p.dot(x + dir * j, 0.0, c[2], 0.7 - j * 0.08);
                j += 1.0;
            }
        });
    }
    p.on(Layer::Base);
    // the goo string it pulls off the floor as it leaves; when it snaps, a drip falls back and the rest pulls up
    if (T_LIFT..SNAP).contains(&t) {
        let bot = pz.by - 1.0;
        let u = (t - T_LIFT) / (SNAP - T_LIFT);
        let mut y = bot.floor();
        while y < 0.0 {
            let m = js::sin(((y - bot) / -bot) * PI);
            p.px(-1.0, y, c[4]);
            if m * u < 0.45 {
                p.px(0.0, y, c[3]);
            }
            y += 1.0;
        }
    } else if (SNAP..SNAP + 0.3).contains(&t) {
        let a2 = t - SNAP;
        let ys = pose(SNAP, hop, dim).by - 1.0;
        let f = toss(-1.0, ys * 0.45, 0.0, 0.0, a2, G * 1.3, -2.0);
        if !f.landed {
            p.px(-1.0, f.y, c[5]);
            p.px(-1.0, f.y - 1.0, c[3]);
        }
        let nub = 3.0 * (1.0 - a2 / 0.12);
        let mut j = 0.0;
        while j < nub {
            p.px(-1.0, pz.by + j, if j == 0.0 { c[3] } else { c[4] });
            j += 1.0;
        }
    }
}
