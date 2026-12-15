// The charge recipe (motes spiralling in, pulse rings collapsing onto a layered ball with flickering rays, short
// crackling sparks) is adapted from Sprite Fusion's open-source energy charge
// (https://www.spritefusion.com/pixel-art-vfx/energy), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{arc, draw_arc, mote, streak, ArcCols, ArcOpts};
use pixelfx::core::bounds::{cell_box, glow_reach, halo_reach, ray_reach, reach};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 1.6;
const HX: f64 = 15.0;
const HY: f64 = -22.0;
const RT: f64 = 0.5;
// what reaches: the orb's wobble and swell (the swell peaks at 1.5), the rays' length, the streaks and motes spiralling
// in (angles, distance, spin; the streaks' tail), the arcs (length, jag, share the swell adds), the glints (distance,
// flattening) and the floor's pool of light (radius, strength; its peak is `PULSE.0 + PULSE.1 + PULSE.2 * 1.5`); the
// pixels of each light source that can sit within one block of the halo's cells: the orb, the rings and the gathering
const ORB_PX: f64 = 700.0;
const RINGS_PX: f64 = 150.0;
const GATHER_PX: f64 = 150.0;
const R_WOBBLE: f64 = 0.5;
const R_SWELL: f64 = 1.4;
const SWELL_MAX: f64 = 1.5;
const RAY: f64 = 6.0;
const STREAK_A: [f64; 2] = [2.8, 5.75];
const STREAK_D: [f64; 2] = [20.0, 52.0];
const STREAK_SPIN: [f64; 2] = [0.6, 1.3];
const STREAK_FLAT: f64 = 0.92;
const STREAK_TAIL: f64 = 7.0;
const MOTE_A: [f64; 2] = [2.6, 5.2];
const MOTE_D: [f64; 2] = [12.0, 32.0];
const MOTE_SPIN: [f64; 2] = [1.0, 2.2];
const MOTE_SIZE: [f64; 2] = [0.6, 1.0];
const ARC_L: [f64; 2] = [5.0, 10.0];
const ARC_JAG: f64 = 0.35;
const ARC_SWELL: f64 = 0.4;
const GLINT_D: [f64; 2] = [5.0, 15.0];
const GLINT_FLAT: f64 = 0.9;
const PULSE: (f64, f64, f64) = (0.85, 0.15, 0.2);
const FLOOR: (f64, f64) = (22.0, 0.16);

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Spell charge",
        desc: "Energy gathers in the caster's hand: streaks and motes spiral in, rings collapse into a swelling orb that crackles with arcs, ready to fire.",
        tags: &["arcane", "charge", "spell", "orb", "cast", "magic", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        // palette: PAL.arcane
        options: r##"{ "palette": ["#140a26", "#2b1252", "#481c88", "#6b2cc0", "#9a48ec", "#c684ff", "#ecc8ff", "#ffffff"], "orb": 6.1, "rays": 1, "filaments": 3, "crackle": 0.6, "orb_glow": 1, "rings": 4, "reach": 22, "rings_glow": 1, "streaks": 110, "motes": 56, "glints": 7, "gather_glow": 1, "seed": 5 }"##,
        controls: &[
            Control { key: "orb", label: "Orb size", group: "Orb", help: "Radius of the charging ball.", kind: ControlKind::Num { min: 3.0, max: 10.0, step: 0.1 } },
            Control { key: "rays", label: "Ray length", group: "Orb", help: "How far the flickering rays reach out of the ball.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "filaments", label: "Heart filaments", group: "Orb", help: "Filaments crackling from the heart to the shell.", kind: ControlKind::Count { min: 0, max: 6 } },
            Control { key: "crackle", label: "Arc crackle", group: "Orb", help: "How often arcs crackle off the orb.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control::glow("orb_glow", "Orb"),
            Control { key: "rings", label: "Rings", group: "Rings", help: "Rings collapsing onto the orb each loop.", kind: ControlKind::Count { min: 1, max: 6 } },
            Control { key: "reach", label: "Ring reach", group: "Rings", help: "How far out each ring starts.", kind: ControlKind::Num { min: 8.0, max: 32.0, step: 1.0 } },
            Control::glow("rings_glow", "Rings"),
            Control { key: "streaks", label: "Streaks", group: "Gather", help: "Streaks spiralling in to the hand.", kind: ControlKind::Count { min: 0, max: 250 } },
            Control { key: "motes", label: "Motes", group: "Gather", help: "Slower motes drifting in on the same swirl.", kind: ControlKind::Count { min: 0, max: 120 } },
            Control { key: "glints", label: "Glints", group: "Gather", help: "Glints winking round the orb.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control::glow("gather_glow", "Gather"),
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let hold = pose! { ..READY, x: -3, crouch: 4, lean: 2, fx: 18, fy: -22, bx: 11, by: -17, ffx: 10, fbx: -8 };
    Act {
        poses: Some(vec![
            key(-0.46, pose! { ..READY, x: -3 }),
            key(-0.12, pose! { ..hold, crouch: 3 }),
            key(0.0, hold.clone()),
            key(0.4, pose! { ..hold, crouch: 5 }),
            key(0.8, pose! { ..hold, lean: 3 }),
            key(1.2, pose! { ..hold, crouch: 5 }),
            key(1.6, hold),
        ]),
        ..Act::DEFAULT
    }
}

// the orb at its biggest and shivering a pixel either way: its rays, rings (tilted every way, so a circle of the ring's
// radius cut off at the floor), arcs (their reach is `length * (1 + jag)` with a fork, the path ending above the floor
// and straying about `jag * length` below it), glints and the floor's pool of light, which has no source drawn there:
// it stays a glow, at the orb's strength; the streaks and motes spiralling in
fn extent(o: &Opts) -> Extent {
    let r = o.num("orb") + R_WOBBLE + R_SWELL * SWELL_MAX;
    let a = o.actor().unwrap();
    let hand = reach(HX, HY, r + 1.8).grow(1.0);
    let mut e = cell_box(a.x, a.y, a.x + a.w, a.y + a.h).grow(1.0).union(hand);
    let mut orb = hand.union(reach(HX, HY, r + 1.2 + RAY * o.num("rays")).grow(1.0));
    let pulse = PULSE.0 + PULSE.1 + PULSE.2 * SWELL_MAX;
    e = e.union(glow_reach(HX, -1.0, FLOOR.0, FLOOR.1 * pulse * o.num("orb_glow")));
    let ring = r + 1.5 + o.num("reach");
    let rings = reach(HX, HY, ring).intersect(Extent::new(f64::MAX, f64::MAX, f64::MAX, -0.5)).grow(1.0);
    let long = ARC_L[1] * (1.0 + SWELL_MAX * ARC_SWELL);
    let arcs = r + 0.5 + long * (1.0 + ARC_JAG) + 0.5 * long * (1.0 + 1.1 * ARC_JAG);
    orb = orb.union(reach(HX, HY, arcs).intersect(Extent::new(f64::MAX, f64::MAX, f64::MAX, -2.0 + 1.5 * ARC_JAG * long)).grow(1.5));
    let mut gather = Extent::ZERO;
    if o.num("glints") > 0.0 {
        gather = gather.union(reach(HX, HY, r + GLINT_D[1] + 5.0));
    }
    if o.num("streaks") > 0.0 {
        gather = gather.union(ray_reach(HX, HY, STREAK_A, STREAK_D[1] + r, STREAK_TAIL + 0.5));
    }
    if o.num("motes") > 0.0 {
        // a streak of at most 16 cells a size
        let sp = (2.0 * MOTE_D[1] + MOTE_SPIN[1] * (MOTE_D[1] + r)) / 0.4;
        let len = js::min(16.0, 0.5 + sp * 0.026) * MOTE_SIZE[1];
        gather = gather.union(ray_reach(HX, HY, [MOTE_A[0], MOTE_A[1] + MOTE_SPIN[1]], MOTE_D[1] + r, len + 0.5));
    }
    e = e.union(rings).union(orb).union(gather);
    e = e.union(halo_reach(orb, ORB_PX, o.num("orb_glow"))).union(halo_reach(rings, RINGS_PX, o.num("rings_glow")));
    e.union(halo_reach(gather, GATHER_PX, o.num("gather_glow")))
}

// each ring is born at k * D / n and lands RT later; the times it lands, wrapped into the loop
fn since_last(t: f64, n: usize) -> f64 {
    let l: Vec<f64> = (0..n).map(|k| (k as f64 * D) / n as f64 + RT).map(|l| (((t - l) % D) + D) % D).collect();
    js::min_n(&l)
}

#[allow(clippy::too_many_arguments)]
fn orb(p: &mut Painter, c: &[u32], x: f64, y: f64, r: f64, t: f64, ph: f64, ray_len: f64, filaments: usize) {
    // rays flickering round the ball, turning three steps a loop
    for i in 0..8 {
        let fi = i as f64;
        let a = (fi / 8.0) * TAU + ph * (TAU / 8.0) * 3.0;
        let l = (1.5 + 4.5 * loop_noise(ph, 3.0, fi * 7.0 + 1.0).abs()) * (if i % 2 != 0 { 0.7 } else { 1.0 }) * ray_len;
        let x0 = x + js::cos(a) * (r + 1.2);
        let y0 = y + js::sin(a) * (r + 1.2);
        let (c6, cc) = (c[6], if i % 2 != 0 { c[4] } else { c[5] });
        p.line(x0, y0, x0 + js::cos(a) * l, y0 + js::sin(a) * l, |u: f64| if u < 0.4 { c6 } else { cc }, |u: f64| if u < 0.6 { 1.0 } else { 1.6 - u });
    }
    // the ball: a violet rim, a bright body lit from the top left, a big white heart
    p.circle(x, y, r + 1.3, c[4], 1.0);
    p.circle(x, y, r + 0.3, c[5], 1.0);
    p.circle(x - r * 0.12, y - r * 0.12, r * 0.8, c[6], 1.0);
    p.circle(x, y, r * 0.5, WHITE, 1.0);
    // filaments crackling out from the heart through the body to the shell, new ones every other frame
    let rg = rng!((t * 15.0).floor(), 77);
    let c6 = c[6];
    for _ in 0..filaments {
        let a = rg.range(0.0, TAU);
        let x1 = x + js::cos(a + rg.range(-0.6, 0.6)) * (r + 0.6);
        let y1 = y + js::sin(a + rg.range(-0.6, 0.6)) * (r + 0.6);
        let pts = arc(&rg, x + js::cos(a) * r * 0.4, y + js::sin(a) * r * 0.4, x1, y1, ArcOpts { jag: 0.45, forks: 0.0, ..ArcOpts::default() }).swap_remove(0).pts;
        p.polyline(&pts, |u: f64| if u < 0.6 { WHITE } else { c6 }, 1.0);
    }
    // a glint on the shell
    p.px(x - r * 0.5, y - r * 0.62, WHITE);
}

#[allow(clippy::too_many_arguments)]
fn ring_at(p: &mut Painter, c: &[u32], x: f64, y: f64, rr: f64, sy: f64, rot: f64, q: f64) {
    let n = (rr * TAU * 1.4).ceil();
    let co = js::cos(rot);
    let s = js::sin(rot);
    let col = if q > 0.85 {
        WHITE
    } else if q > 0.55 {
        c[6]
    } else {
        c[5]
    };
    let a = js::min(1.0, q * 3.0);
    let mut j = 0.0;
    while j < n {
        let g = (j / n) * TAU;
        let lx = js::cos(g) * rr;
        let ly = js::sin(g) * rr * sy;
        let px = x + lx * co - ly * s;
        let py = y + lx * s + ly * co;
        if py <= -0.5 {
            // the floor hides the bottom of a big ring
            p.dot(px, py, col, a);
        }
        j += 1.0;
    }
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    // one scope for the whole pass: every light source is shined together
    p.glowing(1.0, |p| draw_lit(p, t, o));
}

fn draw_lit(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ph = t / D;
    let s = o.num("seed");
    let f = (t * 30.0).floor();
    let (orb_g, rings_g, gather_g) = (o.num("orb_glow"), o.num("rings_glow"), o.num("gather_glow"));
    let nr = o.num("rings") as usize;
    let since = since_last(t, nr);
    let swell = js::exp(-js::pow(since / 0.07, 2.0)) + 0.5 * js::exp(-js::pow(since / 0.18, 2.0));
    let r = o.num("orb") + R_WOBBLE * js::sin(ph * TAU * 4.0) + R_SWELL * swell;
    // unstable: it shivers a pixel as each ring lands
    let jit = if swell > 0.4 {
        if f % 2.0 != 0.0 {
            1.0
        } else {
            -1.0
        }
    } else {
        0.0
    };
    let x = HX + jit;
    let y = HY;

    // streaks spiralling in from all round, faster as they near the hand
    cycle(t, D, o.num("streaks") as usize, s * 3.0 + 1.0, |g: &Rng| g.range(0.2, 0.34), |age, life, rr, _| {
        // they come from the left, above and the upper right
        let a0 = rr.range(STREAK_A[0], STREAK_A[1]);
        let d0 = rr.range(STREAK_D[0], STREAK_D[1]);
        let spin = rr.range(STREAK_SPIN[0], STREAK_SPIN[1]);
        let pos = |q: f64| {
            let a = a0 + spin * q * q;
            let d = d0 * (1.0 - q * q) + r;
            [HX + js::cos(a) * d, HY + js::sin(a) * d * STREAK_FLAT]
        };
        let q = age / life;
        let [px, py] = pos(q);
        let [qx, qy] = pos(js::min(1.0, q + 0.02));
        // their light dies as they reach the orb, so it isn't washed out by them
        let col = if rr.chance(0.55) { c[6] } else { c[5] };
        p.glowing(gather_g * (1.0 - smooth(0.6, 0.9, q)), |p| streak(p, px, py, (qx - px) / (0.02 * life), (qy - py) / (0.02 * life), col, js::min(1.0, q * 4.0) * (1.0 - smooth(0.9, 1.0, q)), STREAK_TAIL));
    });
    // slower motes, drifting in on the same swirl
    cycle(t, D, o.num("motes") as usize, s * 3.0 + 2.0, |g: &Rng| g.range(0.4, 0.7), |age, life, rr, _| {
        let a0 = rr.range(MOTE_A[0], MOTE_A[1]);
        let d0 = rr.range(MOTE_D[0], MOTE_D[1]);
        let spin = rr.range(MOTE_SPIN[0], MOTE_SPIN[1]);
        let size = rr.range(MOTE_SIZE[0], MOTE_SIZE[1]);
        let pos = |q: f64| {
            let a = a0 + spin * q;
            let d = d0 * (1.0 - ease::in_quad(q)) + r;
            [HX + js::cos(a) * d, HY + js::sin(a) * d]
        };
        let q = age / life;
        let [px, py] = pos(q);
        let [qx, qy] = pos(js::min(1.0, q + 0.02));
        let col = rr.pick(&[c[5], c[6], c[6], WHITE]);
        p.glowing(gather_g * (1.0 - smooth(0.55, 0.85, q)), |p| mote(p, px, py, (qx - px) / (0.02 * life), (qy - py) / (0.02 * life), col, size, js::min(1.0, q * 3.0) * (if q > 0.9 { (1.0 - q) / 0.1 } else { 1.0 })));
    });

    // rings collapsing onto the orb, each tilted its own way
    for k in 0..nr {
        for off in [-D, 0.0] {
            let q = (t - (k as f64 * D) / nr as f64 - off) / RT;
            if q < 0.0 || q >= 1.0 {
                continue;
            }
            let rr = r + 1.5 + o.num("reach") * (1.0 - ease::in_quad(q));
            let shape = [[1.0, 0.0], [0.38, 0.55], [1.0, 0.0], [0.42, -0.7], [0.6, 0.3], [0.5, -0.4]][k];
            p.glowing(rings_g, |p| ring_at(p, &c, x, y, rr, shape[0], shape[1], q));
        }
    }

    p.glowing(orb_g, |p| orb(p, &c, x, y, r, t, ph, o.num("rays"), o.num("filaments") as usize));

    // arcs crackling off it, new ones every other frame
    let w = (f / 2.0).floor();
    let rw = rng!(s, w, 3);
    let n = (if rw.next() < o.num("crackle") { 1 } else { 0 }) + (if swell > 0.3 { 1 } else { 0 });
    let fresh = if f % 2.0 == 0.0 { 0.8 } else { 0.4 };
    for _ in 0..n {
        let a = rw.range(0.0, TAU);
        let l = rw.range(ARC_L[0], ARC_L[1]) * (1.0 + swell * ARC_SWELL);
        let a1 = a + rw.range(-0.5, 0.5);
        let x0 = x + js::cos(a) * (r + 0.5);
        let y0 = y + js::sin(a) * (r + 0.5);
        let x1 = x0 + js::cos(a1) * l;
        let y1 = js::min(-2.0, y0 + js::sin(a1) * l);
        let forks = if rw.next() < 0.5 { 1.0 } else { 0.0 };
        let paths = arc(&rw, x0, y0, x1, y1, ArcOpts { jag: ARC_JAG, forks, ..ArcOpts::default() });
        p.glowing(orb_g, |p| draw_arc(p, &paths, ArcCols { core: WHITE, body: c[5], halo: c[3] }, fresh));
    }
    // glints winking round it
    cycle(t, D, o.num("glints") as usize, s * 3.0 + 4.0, 0.22, |age, life, rr, _| {
        let a = rr.range(0.0, TAU);
        let d = rr.range(r + GLINT_D[0], r + GLINT_D[1]);
        let k = js::sin((age / life) * PI);
        p.glowing(gather_g, |p| sparkle(p, x + js::cos(a) * d, y + js::sin(a) * d * GLINT_FLAT, 1.0 + 2.5 * k, c[6], c[4], 0.0));
    });
    if since < 0.07 {
        p.glowing(orb_g, |p| sparkle(p, x, y, 4.0 + 6.0 * (1.0 - since / 0.07), c[6], c[5], 0.0));
    }

    // the floor beneath the hand has no source drawn there: it stays a glow, at the orb's strength
    let pulse = PULSE.0 + PULSE.1 * js::sin(ph * TAU * 4.0) + PULSE.2 * swell;
    p.glow(HX, -1.0, FLOOR.0, c[5], FLOOR.1 * pulse * orb_g);
}
