// The beam (banded across, pulses running down it, sine strands that brighten in front, a source flare with
// spinning rays, an end flare spraying rays and sparks) is adapted from Sprite Fusion's open-source energy beam
// (https://www.spritefusion.com/pixel-art-vfx/energy), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bayer, mote};
use pixelfx::core::bounds::{cell_box, glow_reach, halo_reach, ray_reach, reach, Fly};
use pixelfx::core::extent::fly_box;
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 1.2;
const HX: f64 = 15.0;
const HY: f64 = -24.0;
// what reaches: the body's wobble and edge, the source's rays and the energy drawn in, the end's rays (spread per
// ray, length) and rings (radius, growth), the sparks thrown off (angle, speed, lift, life, gravity, drag, tail), the
// glints, the vapour, the motes and the floor glows; the pixels of each light source that can sit within one block of
// the halo's cells: the body, the source and the end
const WOBBLE: f64 = 0.12;
const EDGE: f64 = 1.3;
const BEAM_PX: f64 = 900.0;
const SOURCE_PX: f64 = 250.0;
const END_PX: f64 = 350.0;
const SRC_RAY: (f64, f64) = (7.0, 3.0);
const DRAW_IN: (f64, f64) = (16.0, 3.0);
const END_FAN: f64 = 0.36;
const END_RAY: (f64, f64) = (8.0, 8.0);
const RING: (f64, f64) = (3.0, 15.0);
const SPARK_ANGLE: [f64; 2] = [-1.7, 0.45];
const SPARK_V: [f64; 2] = [70.0, 260.0];
const SPARK_LIFT: f64 = 30.0;
const SPARK_LIFE: [f64; 2] = [0.18, 0.5];
const SPARK_G: f64 = 480.0;
const SPARK_DRAG: f64 = 2.2;
const SPARK_TAIL: f64 = 8.0;
const GLINT_X: [f64; 2] = [-12.0, 4.0];
const GLINT_Y: [f64; 2] = [-12.0, 12.0];
const VAPOUR_X: [f64; 2] = [-8.0, 4.0];
const VAPOUR_DRIFT: f64 = 6.0;
const VAPOUR_RISE: [f64; 2] = [14.0, 24.0];
const VAPOUR_R: [f64; 2] = [3.0, 5.0];
const MOTE_OFF: [f64; 2] = [4.0, 10.0];
const FLOOR_END: (f64, f64) = (30.0, 0.25);
const FLOOR_MID: (f64, f64) = (60.0, 0.12);

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Arcane beam",
        desc: "A beam fires right from the hand: a white core, strands twisting round it, pulses running down it, a flaring source and an end that sprays sparks.",
        tags: &["arcane", "beam", "laser", "ray", "magic", "directional", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        // palette: PAL.arcane
        options: r##"{ "palette": ["#140a26", "#2b1252", "#481c88", "#6b2cc0", "#9a48ec", "#c684ff", "#ecc8ff", "#ffffff"], "length": 168, "width": 6, "strands": 3, "pulses": 4, "motes": 16, "beam_glow": 1, "flare": 4.2, "source_glow": 1, "end_flare": 5, "rays": 7, "rings": 3, "sparks": 220, "vapour": 7, "end_glow": 1, "seed": 10 }"##,
        controls: &[
            Control { key: "length", label: "Beam length", group: "Beam", help: "How far the beam reaches.", kind: ControlKind::Num { min: 60.0, max: 200.0, step: 1.0 } },
            Control { key: "width", label: "Beam width", group: "Beam", help: "How thick the beam is.", kind: ControlKind::Num { min: 3.0, max: 9.0, step: 0.5 } },
            Control { key: "strands", label: "Strands", group: "Beam", help: "Strands twisting round the beam.", kind: ControlKind::Count { min: 0, max: 6 } },
            Control { key: "pulses", label: "Pulses", group: "Beam", help: "Bright pulses running down the beam each loop.", kind: ControlKind::Count { min: 1, max: 8 } },
            Control { key: "motes", label: "Motes", group: "Beam", help: "Motes shed along the beam.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control::glow("beam_glow", "Beam"),
            Control { key: "flare", label: "Source flare", group: "Source", help: "Radius of the flare at the hand.", kind: ControlKind::Num { min: 2.0, max: 8.0, step: 0.1 } },
            Control::glow("source_glow", "Source"),
            Control { key: "end_flare", label: "End flare", group: "End", help: "Radius of the flare at the far end.", kind: ControlKind::Num { min: 2.0, max: 9.0, step: 0.1 } },
            Control { key: "rays", label: "End rays", group: "End", help: "Rays spraying back from the end flare.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "rings", label: "Shock rings", group: "End", help: "Rings shocking out from the end each loop.", kind: ControlKind::Count { min: 0, max: 6 } },
            Control { key: "sparks", label: "Sparks", group: "End", help: "Sparks thrown off the end.", kind: ControlKind::Count { min: 0, max: 400 } },
            Control { key: "vapour", label: "Vapour", group: "End", help: "Violet vapour lifting off the end.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control::glow("end_glow", "End"),
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let aim = pose! { ..READY, x: -3, crouch: 4, lean: 4, fx: 18, fy: -24, bx: 13, by: -20, ffx: 11, fbx: -9, toeB: true };
    let pull = pose! { ..READY, x: -3, crouch: 4, lean: -3, fx: 1, fy: -20, bx: 4, by: -22, ffx: 9, fbx: -7 };
    Act {
        targets: vec![TargetDef { x: Some(186.0) }],
        poses: Some(vec![
            key(-0.62, pose! { ..READY, x: -3 }),
            key(-0.3, pull.clone()),
            key(-0.04, pose! { ..pull, crouch: 5, lean: -4 }),
            key_how(0.0, pose! { ..aim, crouch: 3 }, "snap"),
            key(0.3, aim.clone()),
            key(0.6, pose! { ..aim, crouch: 5, lean: 3 }),
            key(0.9, aim.clone()),
            key(1.2, pose! { ..aim, crouch: 3 }),
        ]),
        hits: vec![
            Hit { t: 0.1, push: Some(0.5), straw: Some(3.0), flash: Some(0.02), y: Some(-24.0), ..Hit::DEFAULT },
            Hit { t: 0.7, push: Some(0.5), straw: Some(3.0), flash: Some(0.02), y: Some(-24.0), ..Hit::DEFAULT },
        ],
        dust: vec![Dust { t: 0.0, x: -10.0, n: Some(5.0), dir: Some(-1.0), c: None }],
        ..Act::DEFAULT
    }
}

// the body at its widest, the source flare, rays and the energy drawn in, the end's flare, rays and rings, the sparks
// (a flight under gravity and drag, cut off at the floor), the glints, vapour, motes, the light they throw and the
// glows on the floor
fn extent(o: &Opts) -> Extent {
    let (len, wid) = (o.num("length"), o.num("width"));
    let (rays, rings, sparks) = (o.num("rays"), o.num("rings"), o.num("sparks"));
    let ex = HX + len;
    let w = wid * (1.0 + WOBBLE);
    let body = cell_box(HX, HY - w * EDGE, ex, HY + w * EDGE);
    let mut beam = body;
    let mut source = ray_reach(HX, HY, [-PI, PI], SRC_RAY.0 + SRC_RAY.1, 1.0).union(reach(HX, HY, o.num("flare") + 0.6 + 1.5));
    source = source.union(reach(HX, HY, DRAW_IN.0 + DRAW_IN.1));
    let mut end = reach(ex, HY, o.num("end_flare") + 0.8 + 1.5);
    if rays > 0.0 {
        let half = (rays - 1.0) / 2.0 * END_FAN;
        end = end.union(ray_reach(ex, HY, [PI - half, PI + half], END_RAY.0 + END_RAY.1, 1.0));
    }
    if rings > 0.0 {
        end = end.union(reach(ex, HY, RING.0 + RING.1));
    }
    if sparks > 0.0 {
        let f = Fly::at(ex, HY, SPARK_LIFE[1]).polar([PI * 1.5 + SPARK_ANGLE[0], PI * 1.5 + SPARK_ANGLE[1]], SPARK_V).push([0.0; 2], [-SPARK_LIFT; 2]);
        let flight = fly_box(ex, HY, f.vx, f.vy, SPARK_G, SPARK_DRAG, f.life).intersect(Extent::new(f64::MAX, f64::MAX, f64::MAX, -1.0));
        end = end.union(flight.grow(SPARK_TAIL + 0.5));
    }
    end = end.union(cell_box(ex + GLINT_X[0], HY + GLINT_Y[0], ex + GLINT_X[1], HY + GLINT_Y[1]).grow(4.0));
    let mut e = body.union(source).union(end);
    if o.num("vapour") > 0.0 {
        let r = VAPOUR_R[1] * 1.5;
        e = e.union(cell_box(ex + VAPOUR_X[0] - VAPOUR_DRIFT - r, HY - 4.0 - VAPOUR_RISE[1] - r, ex + VAPOUR_X[1] + r, HY - 4.0 + r));
    }
    if o.num("motes") > 0.0 {
        // a streak of at most 1 cell and a glow of 3
        let motes = cell_box(HX + 10.0, HY - wid - 1.0 - MOTE_OFF[1], ex, HY + wid + 1.0 + MOTE_OFF[1]).grow(4.0);
        e = e.union(motes);
        beam = beam.union(motes);
    }
    // the floor pools have no source drawn there: they stay glows, at the strength of the group that lights them
    e = e.union(halo_reach(beam, BEAM_PX, o.num("beam_glow"))).union(halo_reach(source, SOURCE_PX, o.num("source_glow"))).union(halo_reach(end, END_PX, o.num("end_glow")));
    e.union(glow_reach(ex, -1.0, FLOOR_END.0, FLOOR_END.1 * o.num("end_glow"))).union(glow_reach(HX + len / 2.0, -1.0, FLOOR_MID.0, FLOOR_MID.1 * o.num("beam_glow")))
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 8);
    let ph = t / D;
    let s = o.num("seed");
    let (len, wid, strands, pulses) = (o.num("length"), o.num("width"), o.num("strands") as usize, o.num("pulses"));
    let (rays, rings) = (o.num("rays") as usize, o.num("rings"));
    let ex = HX + len;
    // the body, built across from a white core out to a dithered violet edge, wobbling and pulsing as it goes
    let lvs = [WHITE, c[6], c[5], c[4], c[3], c[2]];
    let (beam_g, source_g, end_g) = (o.num("beam_glow"), o.num("source_glow"), o.num("end_glow"));
    let mut d = 0.0;
    p.glowing(beam_g, |p| while d <= len {
        let x = HX + d;
        let w = wid * (1.0 + WOBBLE * js::sin(d * 0.35 - ph * TAU * 8.0)) * js::min(1.0, (d + 3.0) / 7.0);
        let pulse = if fract(d * 0.025 - ph * pulses) < 0.07 { 1.0 } else { 0.0 };
        let mut q0 = -w * EDGE;
        while q0 <= w * EDGE {
            let q = q0.abs() / w;
            let y = HY + q0;
            let mut lv: f64 = if q < 0.2 {
                0.0
            } else if q < 0.4 {
                1.0
            } else if q < 0.62 {
                2.0
            } else if q < 0.85 {
                3.0
            } else if q < 1.0 {
                4.0
            } else {
                5.0
            };
            lv = js::max(0.0, lv - pulse);
            if !(lv == 5.0 && bayer(x, y) > (1.3 - q) / 0.3) {
                p.px(x, y, lvs[lv as usize]);
            }
            q0 += 0.5;
        }
        // three strands twisting round it: bright on the near side, gone behind
        for st in 0..strands {
            let a = d * 0.17 - ph * TAU * 6.0 + (st as f64 * TAU) / strands as f64;
            let off = js::sin(a) * w * 1.05;
            if js::cos(a) > -0.15 {
                p.dot(x, HY + off, if js::cos(a) > 0.55 { WHITE } else { c[6] }, 1.0);
            }
        }
        d += 0.5;
    });

    // the source: a flickering flare with spinning rays at the hand
    let fr = o.num("flare") + js::sin(ph * TAU * 10.0) * 0.6;
    let c6 = c[6];
    p.glowing(source_g, |p| {
        for i in 0..4 {
            let a = ph * TAU * 2.5 + (i as f64 * TAU) / 4.0;
            let l = SRC_RAY.0 + SRC_RAY.1 * js::sin(ph * TAU * 6.0 + i as f64);
            p.line(HX, HY, HX + js::cos(a) * l, HY + js::sin(a) * l, |u: f64| if u < 0.5 { WHITE } else { c6 }, |u: f64| if u < 0.6 { 1.0 } else { 1.6 - u });
        }
        p.circle(HX, HY, fr + 1.5, c[4], 1.0);
        p.circle(HX, HY, fr, c[6], 1.0);
        p.circle(HX, HY, fr * 0.6, WHITE, 1.0);
        // energy drawn into the hand
        cycle(t, D, 10, s * 3.0 + 1.0, 0.18, |age, life, r, _| {
            let a = r.range(0.0, TAU);
            let dd = DRAW_IN.0 * (1.0 - age / life) + DRAW_IN.1;
            let x = HX + js::cos(a) * dd;
            let y = HY + js::sin(a) * dd;
            p.dot(x, y, if age / life > 0.6 { WHITE } else { c[6] }, 1.0);
        });
    });

    // the end: a hot flare spraying rays, rings shocking out, sparks thrown back and falling
    let ir = o.num("end_flare") + js::sin(ph * TAU * 12.0) * 0.8;
    p.glowing(end_g, |p| {
        for i in 0..rays {
            let a = PI + (i as f64 - (rays as f64 - 1.0) / 2.0) * END_FAN;
            let l = END_RAY.0 + END_RAY.1 * loop_noise(ph, 4.0, s * 7.0 + i as f64).abs();
            let cc = if i % 2 != 0 { c[5] } else { c[6] };
            p.line(ex, HY, ex + js::cos(a) * l, HY + js::sin(a) * l, |u: f64| if u < 0.4 { WHITE } else { cc }, |u: f64| if u < 0.6 { 1.0 } else { 1.6 - u });
        }
        for k in 0..rings as usize {
            let q = fract(ph * rings + k as f64 / rings);
            p.ring(ex, HY, RING.0 + RING.1 * ease::out_cubic(q), js::max(1.0, 2.0 * (1.0 - q)), if q < 0.25 { WHITE } else { c[5] }, 1.1 - q);
        }
        p.circle(ex, HY, ir + 1.5, c[4], 1.0);
        p.circle(ex, HY, ir, c[6], 1.0);
        p.circle(ex, HY, ir * 0.55, WHITE, 1.0);
    });
    p.on(Layer::Front);
    // a fountain of sparks thrown up and back off the end, arcing down
    p.glowing(end_g, |p| cycle(t, D, o.num("sparks") as usize, s * 3.0 + 2.0, |g: &Rng| g.range(SPARK_LIFE[0], SPARK_LIFE[1]), |age, life, r, _| {
        let a = PI * 1.5 + r.range(SPARK_ANGLE[0], SPARK_ANGLE[1]);
        let sp = r.range(SPARK_V[0], SPARK_V[1]);
        let vx = js::cos(a) * sp;
        let vy = js::sin(a) * sp - SPARK_LIFT;
        let [x, y] = fly(ex, HY, vx, vy, age, SPARK_G, SPARK_DRAG);
        let [ux, uy] = fly_v(vx, vy, age, SPARK_G, SPARK_DRAG);
        let k = 1.0 - age / life;
        if y > -1.0 {
            return;
        }
        let head = if k > 0.6 {
            WHITE
        } else if k > 0.3 {
            c[6]
        } else {
            c[5]
        };
        let sp2 = js::hypot(ux, uy);
        let sp2 = if sp2 == 0.0 || sp2.is_nan() { 1.0 } else { sp2 };
        let len = js::min(SPARK_TAIL, 1.0 + sp2 * 0.022);
        let c4 = c[4];
        p.line(x - (ux / sp2) * len, y - (uy / sp2) * len, x, y, |u: f64| if u > 0.5 { head } else { c4 }, 1.0);
    }));
    p.on(Layer::Base);
    p.glowing(end_g, |p| cycle(t, D, 6, s * 3.0 + 3.0, 0.3, |age, life, r, _| {
        let k = js::sin((age / life) * PI);
        let x = ex + r.range(GLINT_X[0], GLINT_X[1]);
        let y = HY + r.range(GLINT_Y[0], GLINT_Y[1]);
        sparkle(p, x, y, 1.0 + 2.5 * k, c[6], c[5], 0.0);
    }));
    p.on(Layer::Front);
    // violet vapour lifting off the end
    cycle(t, D, o.num("vapour") as usize, s * 3.0 + 5.0, |g: &Rng| g.range(0.8, 1.2), |age, life, r, _| {
        let q = age / life;
        let x = ex + r.range(VAPOUR_X[0], VAPOUR_X[1]) - q * VAPOUR_DRIFT;
        let y = HY - 4.0 - q * r.range(VAPOUR_RISE[0], VAPOUR_RISE[1]);
        let rad = r.range(VAPOUR_R[0], VAPOUR_R[1]) * (0.7 + 0.8 * q);
        p.disc(x, y, rad, c[4], |dd: f64, _: f64| 0.28 * js::sin(q * PI) * (1.0 - dd * dd));
    });
    p.on(Layer::Base);
    // motes shed along the beam
    p.glowing(beam_g, |p| cycle(t, D, o.num("motes") as usize, s * 3.0 + 4.0, |g: &Rng| g.range(0.3, 0.6), |age, life, r, _| {
        let q = age / life;
        let x = HX + r.range(10.0, len - 10.0) + q * 20.0;
        let sg = r.sign();
        let y = HY + sg * (wid + 1.0 + q * r.range(MOTE_OFF[0], MOTE_OFF[1]));
        mote(p, x, y, 40.0, (y - HY) * 1.5, if r.chance(0.5) { c[6] } else { c[5] }, 0.6, 1.0 - q);
    }));
    // the floor beneath catches the light: no source is drawn there, so it stays a glow at its group's strength
    p.glow(ex, -1.0, FLOOR_END.0, c[5], FLOOR_END.1 * end_g);
    p.glow(HX + len / 2.0, -1.0, FLOOR_MID.0, c[4], FLOOR_MID.1 * beam_g);
}
