//! The lit floor line is adapted from Sprite Fusion's open-source heal (https://www.spritefusion.com/pixel-art-vfx/heal),
//! MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{actor_box, feather, feather_path, recolor, shape_of, sparkle_reach, tone_of, FeatherAdd, Feathers, Shape, FAR, FEATHER_AMP, FEATHER_DRAG, FEATHER_SINK, NEAR};
use pixelfx::core::bounds::{ellipse_reach, ember, glow_reach, halo_reach, mote, reach, spark, twinkle, Fly};
use pixelfx::core::js;
use pixelfx::core::*;
use std::collections::HashMap;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Resurrection",
        desc: "Light pours down on the fallen and life climbs back up the body; wings of light unfold, a halo forms, one great wingbeat, then the wings scatter into feathers.",
        tags: &["holy", "revive", "resurrect", "wings", "halo", "light", "character", "one-shot"],
        canvas: reach!(extent),
        duration: 4.8,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        // palette: GOLD, ash: ASH
        options: r##"{ "palette": ["#3b1d2a", "#7a3a2c", "#c4652e", "#f0a040", "#ffd25e", "#fff0a0", "#fffbe0", "#ffffff"], "ash": ["#16131c", "#26222f", "#3a3546", "#524c5e", "#6e6878", "#8c8796"], "rays": 6, "beam": 1, "motes": 34, "streaks": 0.16, "pour_sparks": 10, "revive_stars": 18, "halo": 9.5, "feather_size": 1, "shed": 1, "down_motes": 7, "shaft_glow": 1, "revival_glow": 1, "wings_and_halo_glow": 1, "seed": 5 }"##,
        controls: &[
            Control { key: "rays", label: "Light rays", group: "Shaft", help: "Rays of light inside the shaft.", kind: ControlKind::Count { min: 2, max: 10 } },
            Control { key: "beam", label: "Shaft width", group: "Shaft", help: "How wide the shaft of light pouring down is.", kind: ControlKind::Num { min: 0.5, max: 1.6, step: 0.05 } },
            Control { key: "streaks", label: "Light streaks", group: "Shaft", help: "How often streaks of light fall down the shaft.", kind: ControlKind::Num { min: 0.0, max: 0.5, step: 0.02 } },
            Control { key: "motes", label: "Dust motes", group: "Shaft", help: "Dust motes lit where they cross a ray.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control::glow("shaft_glow", "Shaft"),
            Control { key: "pour_sparks", label: "Pour sparks", group: "Revival", help: "Sparks thrown up where the light first lands.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "revive_stars", label: "Revival stars", group: "Revival", help: "Stars that burst out when the body comes back to life.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control::glow("revival_glow", "Revival"),
            Control { key: "halo", label: "Halo width", group: "Wings and halo", help: "Width of the halo.", kind: ControlKind::Num { min: 6.0, max: 16.0, step: 0.5 } },
            Control { key: "feather_size", label: "Wing feather length", group: "Wings and halo", help: "Length of the feathers in the wings.", kind: ControlKind::Num { min: 0.6, max: 1.3, step: 0.05 } },
            Control { key: "down_motes", label: "Wingbeat motes", group: "Wings and halo", help: "Motes flung out by the great wingbeat.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "shed", label: "Shed feathers", group: "Wings and halo", help: "Loose feathers each wing feather leaves behind as the wings scatter.", kind: ControlKind::Count { min: 0, max: 3 } },
            Control::glow("wings_and_halo_glow", "Wings and halo"),
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
            Control { key: "ash", label: "Ash colours", group: "Colour", help: "Colours of the lifeless body before it is restored, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let down = pose! { turn: 0.9, crouch: 8, lean: 6, hy: 2, fx: -4, fy: -10, bx: 9, by: -10, ffx: 8, fbx: -7 };
    let risen = pose! { turn: 1.15, crouch: -1, fx: -15, fy: -33, bx: 16, by: -33, hy: -1, ffx: -3, ffy: -5, fbx: 4, fby: -5 };
    Act {
        on_body: true,
        follow: Some(0.6),
        poses: Some(vec![
            key(0.0, down.clone()),
            key(0.5, down.clone()),
            key(0.85, pose! { ..down, crouch: 6, lean: 4, hy: 1 }),
            key(1.15, pose! { turn: 1, crouch: 2, fx: -8, fy: -17, bx: 9, by: -17 }),
            key(1.5, pose! { ..risen, y: -2 }),
            key(1.95, pose! { ..risen, y: -3 }),
            key(2.1, pose! { ..risen, y: -2, crouch: 1, fy: -37, by: -37 }),
            key(2.3, pose! { ..risen, y: -9, fx: -15, fy: -38, bx: 16, by: -38 }),
            key(2.95, pose! { ..risen, y: -6 }),
            key(3.8, pose! { turn: 1, y: 0, crouch: 2, fx: -8, fy: -17, bx: 9, by: -17 }),
            key(4.3, READY.clone()),
            key(4.8, READY.clone()),
        ]),
        dust: vec![Dust { t: 3.8, x: 0.0, n: Some(5.0), dir: None, c: None }],
        ..Act::DEFAULT
    }
}

const TOP: f64 = -140.0;
const POUR: f64 = 0.34;
const CL0: f64 = 0.5;
const CL1: f64 = 1.15;
const W0: f64 = 1.1;
const H0: f64 = 1.24;
const H1: f64 = 1.5;
const B0: f64 = 1.95;
const B1: f64 = 2.25;
const B2: f64 = 2.37;
const B3: f64 = 2.8;
const SC: f64 = 2.95;
const HX: f64 = 0.0;
const HY: f64 = -47.0;
const HRY: f64 = 2.6;

const SHOULDER: [f64; 2] = [4.0, -20.0];
const ARM_OPEN: [[f64; 2]; 4] = [[0.0, 0.0], [7.0, -9.0], [15.0, -19.0], [20.0, -27.0]];
const ARM_FOLD: [[f64; 2]; 4] = [[0.0, 0.0], [2.0, -2.0], [3.0, -3.0], [4.0, -3.0]];
/// [where along the arm 0..1, angle spread, length, width, kind]: 0 primary, 1 secondary, 2 covert
const QUILLS: [[f64; 5]; 18] = [
    [0.14, 1.35, 11.0, 2.6, 1.0],
    [0.26, 1.12, 14.0, 2.8, 1.0],
    [0.38, 0.88, 17.0, 3.0, 1.0],
    [0.5, 0.62, 19.0, 3.1, 1.0],
    [0.62, 0.35, 21.0, 3.2, 1.0],
    [0.72, 0.08, 23.0, 3.3, 1.0],
    [0.8, -0.2, 26.0, 3.4, 0.0],
    [0.85, -0.45, 29.0, 3.5, 0.0],
    [0.9, -0.72, 31.0, 3.6, 0.0],
    [0.95, -1.0, 30.0, 3.6, 0.0],
    [1.0, -1.3, 26.0, 3.4, 0.0],
    [0.22, 1.2, 7.0, 2.2, 2.0],
    [0.34, 0.98, 8.0, 2.3, 2.0],
    [0.46, 0.75, 9.0, 2.4, 2.0],
    [0.58, 0.5, 10.0, 2.5, 2.0],
    [0.7, 0.22, 10.0, 2.5, 2.0],
    [0.81, -0.1, 11.0, 2.6, 2.0],
    [0.92, -0.5, 11.0, 2.6, 2.0],
];
const FLEX: [f64; 3] = [1.0, 0.5, 0.3];
// the shaft's half-width (top, floor) times the option, drawn over `SHAFT_PAD` of it; the pool is `POOL_W` of it wide;
// the ring where it lands starts `RING.0` out, grows `RING.1` and is `RING.2` as flat as the floor; the downstroke's
// ripple starts `RIPPLE.0` out and runs `RIPPLE.1`; the pixels that can sit within one block of the halo's cells: the
// shaft (and only where it is `SHAFT_LIT` bright), the pool and ring, the halo, the body's outline, the wings, a
// feather, a ripple, a streak, a mote or a star
const SHAFT_LIT: f64 = 0.5;
const SHAFT_PX: f64 = 200.0;
const POOL_PX: f64 = 60.0;
const RING_PX: f64 = 100.0;
const HALO_PX: f64 = 100.0;
const OUTLINE_PX: f64 = 100.0;
const WINGS_PX: f64 = 400.0;
const FEATHER_PX: f64 = 40.0;
const RIPPLE_PX: f64 = 20.0;
const BIT_PX: f64 = 6.0;
const HALF_W: [f64; 2] = [8.0, 25.0];
const SHAFT_PAD: f64 = 1.3;
const POOL_W: f64 = 1.25;
const RING: [f64; 3] = [4.0, 32.0, 0.18];
const RIPPLE: [f64; 2] = [10.0, 70.0];
// the glint's arm on the halo (`.0 + .1 sin`), the sparkle it opens with, the motes that gather to it (distance,
// squash) and the embers it melts into (vx, vy, life)
const HALO_ARM: [f64; 2] = [2.0, 2.0];
const HALO_FLASH: f64 = 7.0;
const HALO_GATHER: [f64; 3] = [14.0, 24.0, 0.5];
const HALO_MELT: [f64; 5] = [6.0, 10.0, 25.0, 0.5, 0.9];
// life climbs the body: the bits it sheds (vx, vy, life, size), the flare; the revival's stars (x, y, y radius, speed,
// life, size) and the pour's (x, y, vx, vy, life, size)
const BITS_V: [f64; 4] = [8.0, 30.0, 15.0, 45.0];
const BITS_LIFE: f64 = 0.7;
const BITS_SIZE: f64 = 1.1;
const FLARE: f64 = 22.0;
const REVIVE: [f64; 6] = [6.0, -24.0, 12.0, 30.0, 110.0, 0.9];
const REVIVE_SIZE: f64 = 2.0;
const POUR_STARS: [f64; 7] = [18.0, 6.0, 20.0, 10.0, 50.0, 1.1, 2.2];
const POUR_SPARKS: [f64; 5] = [1.2, 60.0, 150.0, 3.0, 0.5];
// the light the wings throw on the character from behind (x, y, radius, strength), which no pixel carries
const WING_LIGHT: [f64; 4] = [0.0, -34.0, 76.0, 0.14];
// the sparkle that runs along a wing's arm (its reach), and the particles it throws: stars as
// it opens (vx, vy, life, size), twinkles on a primary's tip (rise, life, size), motes lifting off (vx, vy, life), the
// downstroke's motes (x, y, vx, vy, life, size) and sparks off the primaries (vx, vy, life), the feathers it loses
// (vx, vy, length, life) and every feather's shed (speed, jitter, lift, length, life)
const WING_SPARKLE: f64 = 5.5;
const WING_BURST: [f64; 4] = [25.0, 25.0, 0.6, 1.6];
const WING_TWINKLE: [f64; 3] = [8.0, 0.6, 2.4];
const WING_MOTE: [f64; 3] = [8.0, 25.0, 1.1];
const DOWN_MOTES: [f64; 8] = [8.0, 22.0, 1.0, 4.0, 160.0, 8.0, 0.45, 1.0];
const DOWN_SPARKS: [f64; 3] = [90.0, 160.0, 0.6];
const DOWN_FEATHER: [f64; 4] = [70.0, 50.0, 12.0, 1.6];
const SHED: [f64; 5] = [150.0, 15.0, 50.0, 12.0, 1.45];
const SHED_EMBER: [f64; 3] = [15.0, 40.0, 1.1];
const SHED_STAR: [f64; 3] = [15.0, 0.6, 2.0];
const SHED_AT: [f64; 2] = [0.55, 0.6];
// a shed feather leaves its start at `SHED_V0..SHED.0` along the line from the body, half of it up or down, lifted by
// `SHED_LIFT0..SHED.2`
const SHED_V0: f64 = 60.0;
const SHED_LIFT0: f64 = 20.0;
// the last quill is gone `WING_END` after the wings open
const WING_END: f64 = SC + 0.3;
// the wings burst open with a scatter of light for `WING_BURST_AT`; `wing_box` steps `STEP`
const WING_BURST_AT: f64 = 0.35;
const STEP: f64 = 0.004;

fn quill_fold(i: usize) -> f64 {
    1.45 + (i % 6) as f64 * 0.04
}

fn quill_open(kind: f64, s: f64) -> f64 {
    if kind == 0.0 {
        0.06 + (s - 0.8) * 0.45
    } else if kind == 1.0 {
        s * 0.06
    } else {
        0.03 + s * 0.05
    }
}

/// What the wings reach: `all`, every cell their feathers, arm and glows cover as they open, beat and come apart; and
/// where each thing that comes off them starts, in the slice it is thrown in: `open` the tips as they burst open,
/// `twinkle` the primaries' tips and `lift` the feathers' 70% marks while they hold, `spark` the primaries' tips and
/// `down_from` the secondaries' 60% marks at the downstroke, and as they come apart `shed` both ends of every
/// feather and `shed_from` the 55% marks of those that shed (x, y, and the offset from the body they are thrown along).
struct WingBox {
    all: Extent,
    open: Extent,
    twinkle: Extent,
    lift: Extent,
    spark: Extent,
    down_from: Extent,
    shed_from: Vec<[f64; 4]>,
    shed: Extent,
}

/// `wing` stepped over the whole of it, the shape of each feather being its two ends and its width (a little more than
/// the wings show, as the feathers that are gone are still counted). The downstroke's slice runs a frame past its time.
fn wing_box(flen: f64) -> WingBox {
    let none = Extent::new(-1e9, -1e9, -1e9, -1e9);
    let mut b = WingBox { all: reach(SHOULDER[0], SHOULDER[1], 0.0), open: none, twinkle: none, lift: none, spark: none, down_from: none, shed_from: Vec::new(), shed: none };
    let mut t = W0;
    while t <= WING_END {
        let oa = ease::out_back_s(seg(t, W0, W0 + 0.4), 1.6);
        let rot = beat(t);
        let om = (beat(t) - beat(t - 0.03)) / 0.03;
        let arm: Vec<[f64; 2]> = ARM_FOLD.iter().enumerate().map(|(i, f)| [lerp(f[0], ARM_OPEN[i][0], oa), lerp(f[1], ARM_OPEN[i][1], oa)]).collect();
        let (cr, sr) = (js::cos(rot), js::sin(rot));
        let [opening, holding, stroking, shedding] = [
            t <= W0 + WING_BURST_AT + STEP,
            (W0 + 0.45 - STEP..=SC + STEP).contains(&t),
            (B2 - 0.03 - STEP..=B2 - 0.03 + 0.04).contains(&t),
            t >= SC - STEP,
        ];
        for side in [1.0, -1.0] {
            let place = |[x, y]: [f64; 2]| [side * (SHOULDER[0] + x * cr - y * sr), SHOULDER[1] + x * sr + y * cr];
            for (i, q) in QUILLS.iter().enumerate() {
                let open = quill_open(q[4], q[0]);
                let of = ease::out_back_s(seg(t, W0 + open, W0 + open + 0.42), 2.0);
                let [bx, by] = place(along(&arm, q[0]));
                let ang = lerp(quill_fold(i), q[1], of) + rot - clamp(om * 0.045 * FLEX[q[4] as usize], -0.5, 0.5);
                let ang = if side > 0.0 { ang } else { PI - ang };
                let len = q[2] * flen * lerp(0.3, 1.0, of);
                let (x1, y1) = (bx + js::cos(ang) * len, by + js::sin(ang) * len);
                let pad = q[3] + 1.2 + 0.5;
                b.all = b.all.union(Extent::new(pad - bx.min(x1), pad - by.min(y1), pad + bx.max(x1), pad + by.max(y1)));
                let (tip, base) = (reach(x1, y1, 0.0), reach(bx, by, 0.0));
                let mark = |u: f64| reach(bx + (x1 - bx) * u, by + (y1 - by) * u, 0.0);
                if opening {
                    b.open = b.open.union(tip);
                }
                if holding {
                    b.lift = b.lift.union(mark(0.7));
                    if q[4] == 0.0 {
                        b.twinkle = b.twinkle.union(tip);
                    }
                }
                if stroking {
                    if q[4] == 0.0 {
                        b.spark = b.spark.union(tip);
                    } else if q[4] == 1.0 {
                        b.down_from = b.down_from.union(mark(SHED_AT[1]));
                    }
                }
                if shedding {
                    b.shed = b.shed.union(tip).union(base);
                    if q[4] != 2.0 {
                        let (px, py) = (bx + (x1 - bx) * SHED_AT[0], by + (y1 - by) * SHED_AT[0]);
                        b.shed_from.push([px, py, px - side * 4.0, py + 20.0]);
                    }
                }
            }
            for p in &arm {
                let [x, y] = place(*p);
                b.all = b.all.union(reach(x, y, WING_SPARKLE));
            }
        }
        t += STEP;
    }
    b
}

// the character, the shaft, its pool, ring and ripple, the halo and what gathers to and melts off it, the climb and the
// revival, the wings with the particles they throw and the feathers they lose (the floor stops those), and what throws
// light of them; the shaft's width, the halo's width and the feathers' length move them
fn extent(o: &Opts) -> Extent {
    let a = o.actor().unwrap();
    let (beam, hrx, flen) = (o.num("beam"), o.num("halo"), o.num("feather_size"));
    let half = HALF_W[1] * beam;
    let side = SHAFT_PAD * half + 1.5;
    let pool = POOL_W * half;
    let (sg, rv, wg) = (o.num("shaft_glow"), o.num("revival_glow"), o.num("wings_and_halo_glow"));
    let lit = |src: Extent, px: f64, k: f64| src.union(halo_reach(src, px, k));
    let mut e = actor_box(a).union(lit(Extent::new(side, -TOP, side, 1.0), SHAFT_PX, sg));
    e = e.union(lit(Extent::new(pool + 1.5, 0.5, pool + 1.5, 3.5), POOL_PX, rv));
    let ring = RING[0] + RING[1] + 3.0;
    e = e.union(lit(ellipse_reach(0.0, 0.0, ring, ring * RING[2]), RING_PX, rv)).union(lit(Extent::new(RIPPLE[0] + RIPPLE[1] + 0.5, 0.5, RIPPLE[0] + RIPPLE[1] + 0.5, 0.5), RIPPLE_PX, wg));
    // the halo
    e = e.union(lit(ellipse_reach(HX, HY + 0.5, hrx, HRY + 0.5).union(sparkle_reach(HX, HY + HRY + 0.5, HALO_FLASH)).union(sparkle_reach(HX, HY + HRY, HALO_ARM[0] + HALO_ARM[1])), HALO_PX, wg));
    let (gx, gy) = (js::max(HALO_GATHER[1], hrx) + 7.5, js::max(HALO_GATHER[1] * HALO_GATHER[2], HRY) + 7.5);
    e = e.union(lit(Extent::new(gx, -HY + gy, gx, HY + gy), BIT_PX, wg));
    let melt = Fly::at(0.0, 0.0, HALO_MELT[4]).x(-hrx, hrx).y(HY - HRY, HY + HRY).speed([-HALO_MELT[0], HALO_MELT[0]], [-HALO_MELT[2], -HALO_MELT[1]]);
    e = e.union(lit(ember(&melt, 1.0), BIT_PX, wg));
    // the climb and the revival
    let (xs, ys) = ([-a.x - 1.0, a.x + a.w + 1.0], [a.y, a.y + a.h + 1.0]);
    e = e.union(lit(actor_box(a), OUTLINE_PX, rv)).union(lit(reach(0.0, a.y - 1.0, FLARE), RING_PX, rv));
    let bits = Fly::at(0.0, 0.0, BITS_LIFE).x(xs[0] - 1.0, xs[1] + 1.0).y(ys[0], ys[1]).speed([-BITS_V[1], BITS_V[1]], [-BITS_V[3], -BITS_V[2]]);
    e = e.union(lit(mote(&bits, BITS_SIZE).union(twinkle(&bits, BITS_SIZE)), BIT_PX, rv));
    let sp = REVIVE[4];
    let revive = Fly::at(0.0, REVIVE[1], REVIVE[5]).x(-REVIVE[0], REVIVE[0]).y(REVIVE[1] - REVIVE[2], REVIVE[1] + REVIVE[2]).speed([-sp, sp], [-sp * 0.7 - 20.0, sp * 0.7 - 20.0]);
    e = e.union(lit(twinkle(&revive, REVIVE_SIZE), BIT_PX, rv));
    let pour = Fly::at(0.0, 0.0, POUR_STARS[5]).x(-POUR_STARS[0], POUR_STARS[0]).y(-POUR_STARS[1], 0.0).speed([-POUR_STARS[2], POUR_STARS[2]], [-POUR_STARS[4], -POUR_STARS[3]]);
    let (ss, sc) = (js::sin(POUR_SPARKS[0]), js::cos(POUR_SPARKS[0]));
    let sparks = Fly::at(0.0, -1.0, POUR_SPARKS[4]).x(-POUR_SPARKS[3], POUR_SPARKS[3]).speed([-POUR_SPARKS[2] * ss, POUR_SPARKS[2] * ss], [-POUR_SPARKS[2], -POUR_SPARKS[1] * sc]);
    e = e.union(lit(twinkle(&pour, POUR_STARS[6]).union(spark(&sparks, 0.0)), BIT_PX, rv));
    // the wings and what they throw from their feathers, in the slice each is thrown in
    let w = wing_box(flen);
    e = e.union(lit(w.all, WINGS_PX, wg));
    let burst = Fly::at(0.0, 0.0, WING_BURST[2]).speed([-WING_BURST[0], WING_BURST[0]], [-WING_BURST[1], -5.0]);
    let twink = Fly::at(0.0, 0.0, WING_TWINKLE[1]).speed([0.0, 0.0], [-WING_TWINKLE[0], -2.0]);
    let lift = Fly::at(0.0, 0.0, WING_MOTE[2]).speed([-WING_MOTE[0], WING_MOTE[0]], [-WING_MOTE[1], -8.0]);
    e = e.union(lit(w.open.plus(twinkle(&burst, WING_BURST[3])).union(w.twinkle.plus(twinkle(&twink, WING_TWINKLE[2]))).union(w.lift.plus(ember(&lift, 1.0))), BIT_PX, wg));
    let motes = Fly::at(0.0, 0.0, DOWN_MOTES[6]).x(-DOWN_MOTES[1], DOWN_MOTES[1]).y(-DOWN_MOTES[3], -DOWN_MOTES[2]).speed([-DOWN_MOTES[4], DOWN_MOTES[4]], [-DOWN_MOTES[5], 0.0]);
    e = e.union(lit(mote(&motes, DOWN_MOTES[7]), BIT_PX, wg));
    // sparks off the primaries start at their tips, fall and bounce on the floor (so how far they fly sideways does not
    // depend on the height they start from)
    let fall = Fly::at(0.0, -400.0, DOWN_SPARKS[2]).speed([-DOWN_SPARKS[0], DOWN_SPARKS[0]], [60.0, DOWN_SPARKS[1]]);
    let flung = spark(&fall, 0.0);
    e = e.union(lit(Extent::new(w.spark.l + flung.l, w.spark.t + 9.5, w.spark.r + flung.r, js::max(w.spark.b, 0.0) + 9.5), BIT_PX, wg));
    // loose feathers start in the wings (at the downstroke, or as the wings come apart) and are stopped by the floor;
    // a shed one is thrown along the line from the body to where it starts, so that is how far it can go each way
    let floor = SHED[3] / 2.0 + 1.5;
    let rock = feather_path(&Fly::at(0.0, 0.0, SHED[4]), FEATHER_SINK, FEATHER_AMP).grow(floor);
    let carry = (1.0 - js::exp(-FEATHER_DRAG * SHED[4])) / FEATHER_DRAG;
    for &[px, py, ox, oy] in &w.shed_from {
        let l = js::hypot(ox, oy);
        let (ux, uy) = (ox / l, oy * 0.5 / l);
        let (vx, vy) = ([ux * SHED_V0, ux * SHED[0]], [uy * SHED_V0, uy * SHED[0]]);
        let (vx0, vx1) = (js::min(vx[0], vx[1]) - SHED[1], js::max(vx[0], vx[1]) + SHED[1]);
        let (vy0, vy1) = (js::min(vy[0], vy[1]) - SHED[2], js::max(vy[0], vy[1]) - SHED_LIFT0);
        let l = Extent::new(rock.l - px - js::min(vx0, 0.0) * carry, rock.t - py - js::min(vy0, 0.0) * carry, px + js::max(vx1, 0.0) * carry + rock.r, py + js::max(vy1, 0.0) * carry + rock.b);
        e = e.union(lit(Extent::new(l.l, l.t, l.r, js::min(l.b, floor)), FEATHER_PX, wg));
    }
    let down = Fly::at(0.0, 0.0, DOWN_FEATHER[3]).speed([-DOWN_FEATHER[0], DOWN_FEATHER[0]], [10.0, DOWN_FEATHER[1]]);
    let l = w.down_from.plus(feather_path(&down, FEATHER_SINK, FEATHER_AMP).grow(DOWN_FEATHER[2] / 2.0 + 1.5));
    e = e.union(lit(Extent::new(l.l, l.t, l.r, js::min(l.b, floor)), FEATHER_PX, wg));
    let shed_ember = Fly::at(0.0, 0.0, SHED_EMBER[2]).speed([-SHED_EMBER[0], SHED_EMBER[0]], [-SHED_EMBER[1], -10.0]);
    let shed_star = Fly::at(0.0, 0.0, SHED_STAR[1]).speed([0.0, 0.0], [-SHED_STAR[0], -5.0]);
    e = e.union(lit(w.shed.plus(ember(&shed_ember, 1.0).union(twinkle(&shed_star, SHED_STAR[2]))), BIT_PX, wg));
    e.union(glow_reach(WING_LIGHT[0], WING_LIGHT[1], WING_LIGHT[2], WING_LIGHT[3] * wg))
}

fn along(pts: &[[f64; 2]], s: f64) -> [f64; 2] {
    let mut l = 0.0;
    let mut seglen = Vec::with_capacity(pts.len());
    for i in 1..pts.len() {
        let v = js::hypot(pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1]);
        seglen.push(v);
        l += v;
    }
    let mut d = s * l;
    for i in 0..seglen.len() {
        if d <= seglen[i] || i == seglen.len() - 1 {
            let f = if seglen[i] != 0.0 && !seglen[i].is_nan() { clamp01(d / seglen[i]) } else { 0.0 };
            return [lerp(pts[i][0], pts[i + 1][0], f), lerp(pts[i][1], pts[i + 1][1], f)];
        }
        d -= seglen[i];
    }
    pts[pts.len() - 1]
}

// the beat: a slow raise, a hard fast downstroke, a recovery that overshoots a touch
fn beat(t: f64) -> f64 {
    if t < B0 {
        return 0.0;
    }
    if t < B1 {
        return -0.34 * ease::in_out_sine(seg(t, B0, B1));
    }
    if t < B2 {
        return lerp(-0.34, 0.66, ease::in_quad(seg(t, B1, B2)));
    }
    0.66 * (1.0 - ease::out_back_s(seg(t, B2, B3), 1.3))
}

/// `R.pick(list)` that may meet an empty list (JS gets undefined; the rng still draws).
fn pick_opt(r: &Rng, len: usize) -> Option<usize> {
    let i = r.pick_index(len);
    if i < len {
        Some(i)
    } else {
        None
    }
}

struct Ray {
    o: f64,
    w: f64,
    b: f64,
    f: f64,
    ph: f64,
}
struct Mote {
    q: f64,
    y: f64,
    v: f64,
    amp: f64,
    ph: f64,
    f: f64,
}
struct Quill {
    s: f64,
    ang: f64,
    len: f64,
    wid: f64,
    kind: usize,
    fold: f64,
    open: f64,
    off: [f64; 2],
    gone: [bool; 2],
}
/// One feather of a wing as posed.
#[derive(Clone, Copy)]
struct Wf {
    i: usize,
    kind: usize,
    qang: f64,
    x: f64,
    y: f64,
    ang: f64,
    len: f64,
    wid: f64,
    a: f64,
    hot: f64,
}

struct Resurrection {
    c: Vec<u32>,
    ash: Vec<u32>,
    wing_c: Vec<u32>,
    s: Shape,
    r: Rng,
    ps: Particles,
    pz: Particles,
    pv: Particles,
    sg: f64,
    rv: f64,
    wg: f64,
    loose: Feathers,
    rows: HashMap<i64, Vec<f64>>,
    rays: Vec<Ray>,
    cores: Vec<usize>,
    motes: Vec<Mote>,
    quills: Vec<Quill>,
    t: f64,
    poured: bool,
    flashed: bool,
    formed: bool,
    beaten: bool,
    beam: f64,
    hrx: f64,
    streak: f64,
    pour_sparks: usize,
    revive: usize,
    down_motes: usize,
    shed: usize,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let ash = fit(&o.ramp("ash"), 6);
    let s = shape_of(o.actor().unwrap());
    let r = Rng::new(o.num("seed"));
    let wing_c = vec![c[2], c[3], c[4], c[5], c[6], WHITE];
    let mk = |g: &[u8], v: f64| {
        let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![WHITE, c[6], c[5], c[3]]), haze: Some(c[4]), ..Default::default() });
        for &k in g {
            ps.glow[k as usize] = v;
        }
        ps
    };
    let (sg, rv, wg) = (o.num("shaft_glow"), o.num("revival_glow"), o.num("wings_and_halo_glow"));
    // what the shaft throws (streaks, stars), what the revival throws (the pour's sparks and stars, the bits off the climb)
    // and what the wings and halo throw, each lit by its own glow
    let pz = mk(&[P::STREAK, P::STAR], sg);
    let pv = mk(&[P::STAR, P::MOTE, P::SPARK], rv);
    let ps = mk(&[P::STREAK, P::STAR, P::EMBER, P::MOTE, P::SPARK], wg);
    let loose = Feathers::new(r.clone(), 0.0);
    let mut rows: HashMap<i64, Vec<f64>> = HashMap::new();
    for &[x, y] in &s.edge {
        rows.entry(y as i64).or_default().push(x);
    }
    // the shaft of light: a few rays of their own width and shimmer
    let nrays = o.num("rays") as usize;
    let step = 1.5 / (nrays - 1) as f64;
    let rays: Vec<Ray> = (0..nrays)
        .map(|i| {
            let o = -0.75 + i as f64 * step + r.range(-0.08, 0.08);
            let w = r.range(0.1, 0.2);
            let b = r.range(0.55, 1.0);
            let f = r.range(1.5, 3.5);
            let ph = r.range(0.0, TAU);
            Ray { o, w, b, f, ph }
        })
        .collect();
    let mut order: Vec<usize> = (0..rays.len()).collect();
    order.sort_by(|&a, &b| (rays[b].b - rays[a].b).partial_cmp(&0.0).unwrap());
    let cores = order[..2].to_vec();
    let flen = o.num("feather_size");
    let motes = (0..o.num("motes") as usize)
        .map(|_| {
            let q = r.range(-1.0, 1.0);
            let y = r.range(0.0, 1.0);
            let v = r.range(4.0, 11.0);
            let amp = r.range(0.6, 2.4);
            let ph = r.range(0.0, TAU);
            let f = r.range(0.6, 1.4);
            Mote { q, y, v, amp, ph, f }
        })
        .collect();
    // each feather opens on its own beat, outer ones last, and comes off at its own time, tips first
    let reach: Vec<f64> = QUILLS
        .iter()
        .map(|&[s, ang, len, _, _]| {
            let b = along(&ARM_OPEN, s);
            js::hypot(b[0] + js::cos(ang) * len, b[1] + js::sin(ang) * len)
        })
        .collect();
    let far = js::max_n(&reach);
    let quills = QUILLS
        .iter()
        .enumerate()
        .map(|(i, &[s, ang, len, wid, kind])| {
            let off0 = SC + (1.0 - reach[i] / far) * 0.2 + r.range(0.0, 0.04);
            let off1 = SC + (1.0 - reach[i] / far) * 0.2 + r.range(0.0, 0.04);
            Quill {
                s,
                ang,
                len: len * flen,
                wid,
                kind: kind as usize,
                fold: quill_fold(i),
                open: quill_open(kind, s),
                off: [off0, off1],
                gone: [false, false],
            }
        })
        .collect();
    Box::new(Resurrection {
        c,
        ash,
        wing_c,
        s,
        r,
        ps,
        pz,
        pv,
        sg,
        rv,
        wg,
        loose,
        rows,
        rays,
        cores,
        motes,
        quills,
        t: 0.0,
        poured: false,
        flashed: false,
        formed: false,
        beaten: false,
        beam: o.num("beam"),
        hrx: o.num("halo"),
        streak: o.num("streaks"),
        pour_sparks: o.num("pour_sparks") as usize,
        revive: o.num("revive_stars") as usize,
        down_motes: o.num("down_motes") as usize,
        shed: o.num("shed") as usize,
    })
}

fn shaft_k(tt: f64) -> f64 {
    smooth(0.0, 0.12, tt) * (1.0 - smooth(3.0, 3.75, tt))
}
fn shaft_w(tt: f64) -> f64 {
    lerp(0.4, 1.0, ease::out_cubic(seg(tt, 0.0, 0.6))) * lerp(1.0, 0.12, ease::in_cubic(seg(tt, 2.9, 3.6)))
}
fn half_w(y: f64, tt: f64, k: f64) -> f64 {
    lerp(HALF_W[0], HALF_W[1], (y - TOP) / -TOP) * shaft_w(tt) * k
}

impl Resurrection {
    fn climb_y(&self, tt: f64) -> f64 {
        lerp(1.0, self.s.top - 2.0, ease::in_out_sine(seg(tt, CL0, CL1)))
    }

    // the pose of every feather of one wing at time tt
    fn wing(&self, tt: f64, side: f64) -> (Vec<Wf>, [[f64; 2]; 4]) {
        let oa = ease::out_back_s(seg(tt, W0, W0 + 0.4), 1.6);
        let rot = beat(tt);
        let om = (beat(tt) - beat(tt - 0.03)) / 0.03;
        let arm: Vec<[f64; 2]> = ARM_FOLD.iter().enumerate().map(|(i, f)| [lerp(f[0], ARM_OPEN[i][0], oa), lerp(f[1], ARM_OPEN[i][1], oa)]).collect();
        let cr = js::cos(rot);
        let sr = js::sin(rot);
        let place = |[x, y]: [f64; 2]| [side * (SHOULDER[0] + x * cr - y * sr), SHOULDER[1] + x * sr + y * cr];
        let a0 = smooth(W0, W0 + 0.1, tt);
        let si = if side > 0.0 { 0 } else { 1 };
        let mut out = Vec::new();
        for (i, q) in self.quills.iter().enumerate() {
            if tt >= q.off[si] + 0.05 {
                continue;
            }
            let of = ease::out_back_s(seg(tt, W0 + q.open, W0 + q.open + 0.42), 2.0);
            let [bx, by] = place(along(&arm, q.s));
            let ang = lerp(q.fold, q.ang, of) + rot - clamp(om * 0.045 * FLEX[q.kind], -0.5, 0.5);
            out.push(Wf {
                i,
                kind: q.kind,
                qang: q.ang,
                x: bx,
                y: by,
                ang: if side > 0.0 { ang } else { PI - ang },
                len: q.len * lerp(0.3, 1.0, of),
                wid: q.wid,
                a: a0,
                hot: if tt < W0 + q.open + 0.07 || tt >= q.off[si] { 1.0 } else { 0.0 },
            });
        }
        (out, [place(arm[0]), place(arm[1]), place(arm[2]), place(arm[3])])
    }

    fn draw_wing(&self, p: &mut Painter, side: f64) {
        let (c, t, wing_c) = (&self.c, self.t, &self.wing_c);
        let (out, arm) = self.wing(t, side);
        if out.is_empty() {
            return;
        }
        let mut order = out.clone();
        order.sort_by(|a, b| (b.qang - a.qang).partial_cmp(&0.0).unwrap());
        for f in &order {
            if f.kind != 2 {
                feather(p, f.x, f.y, f.ang, f.len, f.wid, wing_c, f.a, side, f.hot, 0.02);
            }
        }
        for f in &order {
            if f.kind == 2 {
                feather(p, f.x, f.y, f.ang, f.len, f.wid, wing_c, f.a, side, f.hot, 0.02);
            }
        }
        // the leading edge
        let k = out.len() as f64 / self.quills.len() as f64;
        if k > 0.5 {
            let low: Vec<[f64; 2]> = arm.iter().map(|&[x, y]| [x, y + 1.0]).collect();
            p.polyline(&low, c[5], out[0].a);
            p.polyline(&arm, WHITE, out[0].a);
        }
        let g = ((t - W0 - 0.45) * 1.3) % 1.0;
        if k > 0.9 && t > W0 + 0.45 && g < 0.8 {
            let [gx, gy] = along(&arm, g / 0.8);
            sparkle(p, gx, gy, 2.0 + js::sin((g / 0.8) * PI) * 2.0, WHITE, c[6], 0.0);
        }
        // the tips of the primaries leave trails of light as they come down
        if t > B1 + 0.03 && t < B2 + 0.14 {
            for i in [6, 8, 10] {
                let mut pts = Vec::new();
                for j in 0..10 {
                    let tt = js::max(B1 + 0.01, t - j as f64 * 0.012);
                    if let Some(w) = self.wing(tt, side).0.into_iter().find(|f| f.i == i) {
                        pts.push([w.x + js::cos(w.ang) * (w.len - 1.0), w.y + js::sin(w.ang) * (w.len - 1.0)]);
                    }
                }
                let fade = 1.0 - smooth(B2, B2 + 0.14, t);
                for j in 1..pts.len() {
                    let col = if j < 3 {
                        WHITE
                    } else if j < 6 {
                        c[6]
                    } else {
                        c[4]
                    };
                    p.line(pts[j - 1][0], pts[j - 1][1], pts[j][0], pts[j][1], col, fade * (1.1 - j as f64 / 10.0));
                }
            }
        }
    }

    fn shaft(&self, p: &mut Painter) {
        let (c, t, sg, rv) = (&self.c, self.t, self.sg, self.rv);
        let was = p.layer();
        let k = shaft_k(t);
        if k <= 0.0 {
            p.on(was);
            return;
        }
        // JS Float32Array(121)
        let mut profile = [0f32; 121];
        for (i, pv) in profile.iter_mut().enumerate() {
            let q = (i as f64 - 60.0) / 40.0;
            let mut iv = 0.0;
            for r in &self.rays {
                let d = (q - r.o) / r.w;
                iv += r.b * js::exp(-d * d) * (0.72 + 0.28 * js::sin(t * r.f + r.ph));
            }
            *pv = ((iv * 0.6 + 0.35 * js::max(0.0, 1.0 - q * q)) * smooth(1.25, 0.7, q.abs())) as f32;
        }
        // profile[i] (undefined, NaN in maths, outside the array)
        let prof = |i: f64| -> f64 {
            if (0.0..121.0).contains(&i) {
                profile[i as usize] as f64
            } else {
                f64::NAN
            }
        };
        let front = lerp(TOP, 1.0, ease::in_quad(seg(t, 0.0, POUR)));
        let w0 = half_w(0.0, t, self.beam) * SHAFT_PAD;
        p.glowing(sg, |p| {
        p.each(-w0 - 1.0, TOP, w0 + 1.0, js::min(front, 0.5), |p, x, y, sx, sy| {
            let w = half_w(y, t, self.beam);
            let q = x / w;
            if q < -1.5 || q > 1.5 {
                return;
            }
            let iv = prof(js::round(q * 40.0) + 60.0) * k * (0.75 + 0.25 * smooth(TOP, 0.0, y)) * smooth(front, front - 10.0, y);
            if iv <= 0.01 {
                return;
            }
            // only the bright rays throw light, as the faint body of the shaft would light everything it covers
            p.glowing(if iv > SHAFT_LIT { 1.0 } else { 0.0 }, |p| {
                p.blend_px(sx, sy, c[6], iv * 0.24);
                p.add(sx, sy, c[4], iv * 0.3);
            });
        });
        // the brightest rays show as fine lines, light running down them
        for &ri in &self.cores {
            let r = &self.rays[ri];
            let sh = 0.75 + 0.25 * js::sin(t * r.f + r.ph);
            let mut y = TOP;
            while y < js::min(front, 0.0) {
                let pulse = 0.5 + 0.5 * js::sin(y * 0.13 - t * 11.0 + r.ph);
                p.dot(r.o * half_w(y, t, self.beam), y, if pulse > 0.8 { WHITE } else { c[6] }, k * sh * (0.15 + 0.55 * pulse) * smooth(front, front - 10.0, y));
                y += 1.0;
            }
        }
        });
        // the head of the pour
        if t < POUR + 0.05 && front > TOP + 14.0 {
            let fy = js::min(front, 0.0);
            p.glowing(rv, |p| {
                for dy in -6..=0 {
                    let dy = dy as f64;
                    p.dot(0.0, fy + dy, if dy > -3.0 { WHITE } else { c[6] }, 1.0 + dy / 7.0);
                }
            });
        }
        // dust motes lit where they cross a ray
        p.on(Layer::Front);
        p.glowing(sg, |p| {
        for m in &self.motes {
            let y = TOP + ((((m.y * -TOP + t * m.v) % -TOP) + -TOP) % -TOP);
            if y > front {
                continue;
            }
            let w = half_w(y, t, self.beam);
            let x = m.q * w + js::sin(t * m.f + m.ph) * m.amp;
            let iv = prof(js::round((x / w) * 40.0) + 60.0) * k;
            if iv < 0.25 {
                continue;
            }
            p.dot(x, y, if iv > 0.75 { WHITE } else if iv > 0.5 { c[6] } else { c[5] }, js::min(1.0, iv * 1.4));
        }
        });
        p.on(was);
    }

    fn pool(&self, p: &mut Painter) {
        let (c, t) = (&self.c, self.t);
        let k = shaft_k(t) * smooth(POUR - 0.05, POUR + 0.1, t);
        let w = half_w(0.0, t, self.beam) * POOL_W;
        if k <= 0.0 {
            return;
        }
        p.glowing(self.rv, |p| {
        for yi in 0..=3 {
            let y = yi as f64;
            let mut x = (-w).floor();
            while x <= w {
                let u = js::hypot(x / w, y / 4.0);
                if u < 1.0 {
                    let a = k * if y == 0.0 { (1.0 - u).sqrt() * 1.2 } else { (1.0 - u) * 0.9 };
                    let col = if u < 0.3 {
                        if y != 0.0 {
                            c[5]
                        } else {
                            WHITE
                        }
                    } else if u < 0.6 {
                        c[5]
                    } else if u < 0.85 {
                        c[4]
                    } else {
                        c[3]
                    };
                    p.dot(x, y, col, a);
                }
                x += 1.0;
            }
        }
        });
    }

    fn halo(&self, p: &mut Painter) {
        let (c, t) = (&self.c, self.t);
        let form = ease::out_cubic(seg(t, H0, H1));
        let k = 1.0 - smooth(3.35, 3.9, t);
        if form <= 0.0 || k <= 0.0 {
            return;
        }
        let white = (H1..H1 + 0.06).contains(&t);
        let gl = (t - H1) * 4.2 + PI / 2.0;
        let n = 96.0;
        let mut j = 0.0;
        while j < n {
            let g = (j / n) * TAU;
            let from_front = ((((g - PI / 2.0 + PI) % TAU) + TAU) % TAU - PI).abs();
            if from_front <= form * PI + 0.02 {
                let x = HX + js::cos(g) * self.hrx * (0.9 + 0.1 * form);
                let y = HY + js::sin(g) * HRY;
                let near = js::sin(g) >= 0.0;
                let dg = ((((g - gl + PI) % TAU) + TAU) % TAU - PI).abs();
                let hot = white || dg < 0.22 || from_front > form * PI - 0.3;
                if near {
                    p.dot(x, y, if hot { WHITE } else { c[6] }, k);
                    p.dot(x, y + 1.0, if hot { c[6] } else { c[4] }, k);
                } else {
                    p.dot(x, y, if hot { c[6] } else { c[5] }, k * 0.9);
                }
            }
            j += 1.0;
        }
        let gx = HX + js::cos(gl) * self.hrx;
        let gy = HY + js::sin(gl) * HRY;
        if t > H1 && js::sin(gl) > 0.2 {
            sparkle(p, gx, gy + 0.5, HALO_ARM[0] + HALO_ARM[1] * js::sin(gl), c[6], c[4], 0.0);
        }
        if (H1..H1 + 0.3).contains(&t) {
            sparkle(p, HX, HY + HRY + 0.5, HALO_FLASH * (1.0 - (t - H1) / 0.3), WHITE, c[5], 0.0);
        }
    }

    fn body(&self, p: &mut Painter, a_: &Actor) {
        let (c, t, s) = (&self.c, self.t, &self.s);
        if t >= CL1 + 0.6 {
            return;
        }
        let ly = self.climb_y(t);
        if t < CL1 {
            recolor(
                p,
                a_,
                |col, _x, y| {
                    let d = y - ly;
                    if d < -0.5 {
                        return tone_of(&self.ash, col, 0.0);
                    }
                    if d < 0.5 {
                        return WHITE;
                    }
                    if d < 1.5 {
                        return c[6];
                    }
                    let k = js::exp(-(d - 1.5) / 4.0) * 0.7;
                    if k > 0.08 {
                        mix(col, c[5], k)
                    } else {
                        0
                    }
                },
                1.0,
            );
            // the outline catches the light where the glow has been
            p.glowing(self.rv, |p| {
                for &[x, y] in &s.out {
                    let d = y - ly;
                    if d < -0.5 || d > 12.0 {
                        continue;
                    }
                    p.dot(x, y, if d < 1.0 { WHITE } else if d < 5.0 { c[5] } else { c[4] }, if d < 1.0 { 1.0 } else { 1.1 - d / 12.0 });
                }
            });
            return;
        }
        // the hero frame
        let u = t - CL1;
        recolor(
            p,
            a_,
            |col, _x, _y| {
                if u < 0.06 {
                    WHITE
                } else if u < 0.45 {
                    mix(col, c[5], 0.55 * js::pow(1.0 - u / 0.45, 2.0))
                } else {
                    0
                }
            },
            1.0,
        );
        if u < 0.25 {
            p.glowing(self.rv, |p| {
                for &[x, y] in &s.out {
                    p.dot(x, y, if u < 0.08 { WHITE } else { c[5] }, 1.0 - u / 0.25);
                }
            });
        }
    }
}

impl Sim for Resurrection {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let c = self.c.clone();
        let r = self.r.clone();
        // light streaks pour down the shaft, faster as they fall
        if t > 0.05 && t < 2.9 && r.chance(self.streak) {
            let q = r.range(-0.9, 0.9);
            let y = TOP + r.range(8.0, 24.0);
            let v0 = r.range(50.0, 90.0);
            let life = js::log(1.0 + (3.0 * (-y - 2.0)) / v0) / 3.0;
            let col = if r.chance(0.5) { c[6] } else { c[5] };
            self.pz.spawn(P::STREAK, q * half_w(y, t, self.beam), y, q * 2.0, v0, life, col, 1.0, 0.0, 0);
        }
        if t > 0.3 && t < 2.8 && r.chance(0.05) {
            let x = r.range(-1.0, 1.0) * half_w(-30.0, t, self.beam);
            let y = -r.range(4.0, 90.0);
            let vx = r.range(-3.0, 3.0);
            let vy = r.range(-4.0, 6.0);
            let life = r.range(0.4, 0.8);
            let col = if r.chance(0.5) { c[6] } else { WHITE };
            let size = r.range(0.6, 1.8);
            self.pz.spawn(P::STAR, x, y, vx, vy, life, col, size, 0.0, 0);
        }
        if !self.poured && t >= POUR {
            self.poured = true;
            for _ in 0..14 {
                let x = r.range(-POUR_STARS[0], POUR_STARS[0]);
                let y = -r.range(0.0, POUR_STARS[1]);
                let vx = r.range(-POUR_STARS[2], POUR_STARS[2]);
                let vy = -r.range(POUR_STARS[3], POUR_STARS[4]);
                let life = r.range(0.5, POUR_STARS[5]);
                let col = if r.chance(0.5) { WHITE } else { c[6] };
                let size = r.range(0.6, POUR_STARS[6]);
                self.pv.spawn(P::STAR, x, y, vx, vy, life, col, size, 0.0, 0);
            }
            for _ in 0..self.pour_sparks {
                let a = -PI / 2.0 + r.range(-POUR_SPARKS[0], POUR_SPARKS[0]);
                let sp = r.range(POUR_SPARKS[1], POUR_SPARKS[2]);
                let x = r.range(-POUR_SPARKS[3], POUR_SPARKS[3]);
                let life = r.range(0.25, POUR_SPARKS[4]);
                self.pv.spawn(P::SPARK, x, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
        }
        // life climbs the body: bits of light peel off the rim at the front
        if t > CL0 && t < CL1 {
            let ly = js::round(self.climb_y(t));
            for y in [ly, ly + 1.0] {
                let Some(xs) = self.rows.get(&(y as i64)) else { continue };
                if !r.chance(0.35) {
                    continue;
                }
                let x = r.pick(xs);
                let s = js::sign(x + 0.5);
                let kind = if r.chance(0.6) { P::MOTE } else { P::STAR };
                let vx = s * r.range(BITS_V[0], BITS_V[1]);
                let vy = -r.range(BITS_V[2], BITS_V[3]);
                let life = r.range(0.35, BITS_LIFE);
                let col = if r.chance(0.5) { c[6] } else { c[5] };
                let size = r.range(0.5, BITS_SIZE);
                self.pv.spawn(kind, x + s, y, vx, vy, life, col, size, 0.0, 0);
            }
        }
        if !self.flashed && t >= CL1 {
            self.flashed = true;
            for _ in 0..self.revive {
                let a = r.range(0.0, TAU);
                let sp = r.range(REVIVE[3], REVIVE[4]);
                let life = r.range(0.4, REVIVE[5]);
                let col = if r.chance(0.5) { WHITE } else { c[6] };
                let size = r.range(0.6, REVIVE_SIZE);
                self.pv.spawn(P::STAR, js::cos(a) * REVIVE[0], REVIVE[1] + js::sin(a) * REVIVE[2], js::cos(a) * sp, js::sin(a) * sp * 0.7 - 20.0, life, col, size, 0.0, 0);
            }
        }
        // motes spiral in to make the halo
        if t > H0 - 0.2 && t < H0 + 0.1 && r.chance(0.6) {
            let g = r.range(0.0, TAU);
            let d = r.range(HALO_GATHER[0], HALO_GATHER[1]);
            let x = HX + js::cos(g) * d;
            let y = HY + js::sin(g) * d * HALO_GATHER[2];
            let tx = HX + js::cos(g + 0.6) * self.hrx;
            let ty = HY + js::sin(g + 0.6) * HRY;
            let tt = r.range(0.16, 0.24);
            let mut l = js::hypot(tx - x, ty - y);
            if l == 0.0 || l.is_nan() {
                l = 1.0;
            }
            let v = (l * 3.0) / (js::exp(3.0 * tt) - 1.0);
            let col = if r.chance(0.5) { c[6] } else { c[5] };
            self.ps.spawn(P::STREAK, x, y, ((tx - x) / l) * v, ((ty - y) / l) * v, tt, col, 1.0, 0.0, 0);
        }
        if !self.formed && t >= H1 {
            self.formed = true;
        }
        // the wings burst open with a scatter of light
        if t > W0 && t < W0 + 0.35 && r.chance(0.5) {
            for side in [-1.0, 1.0] {
                let out = self.wing(t, side).0;
                if let Some(fi) = pick_opt(&r, out.len()) {
                    let f = out[fi];
                    let vx = side * r.range(5.0, WING_BURST[0]);
                    let vy = -r.range(5.0, WING_BURST[1]);
                    let life = r.range(0.3, WING_BURST[2]);
                    let col = if r.chance(0.5) { WHITE } else { c[6] };
                    let size = r.range(0.6, WING_BURST[3]);
                    self.ps.spawn(P::STAR, f.x + js::cos(f.ang) * f.len, f.y + js::sin(f.ang) * f.len, vx, vy, life, col, size, 0.0, 0);
                }
            }
        }
        // while the wings hold, light twinkles on the tips and motes lift off them
        if t > W0 + 0.45 && t < SC {
            for side in [-1.0, 1.0] {
                if r.chance(0.045) {
                    let out: Vec<Wf> = self.wing(t, side).0.into_iter().filter(|w| w.kind == 0).collect();
                    if let Some(fi) = pick_opt(&r, out.len()) {
                        let f = out[fi];
                        let vy = -r.range(2.0, WING_TWINKLE[0]);
                        let life = r.range(0.3, WING_TWINKLE[1]);
                        let col = if r.chance(0.5) { WHITE } else { c[6] };
                        let size = r.range(1.0, WING_TWINKLE[2]);
                        self.ps.spawn(P::STAR, f.x + js::cos(f.ang) * (f.len - 2.0), f.y + js::sin(f.ang) * (f.len - 2.0), 0.0, vy, life, col, size, 0.0, 0);
                    }
                }
                if r.chance(0.03) {
                    let out = self.wing(t, side).0;
                    if let Some(fi) = pick_opt(&r, out.len()) {
                        let f = out[fi];
                        let vx = r.range(-WING_MOTE[0], WING_MOTE[0]);
                        let vy = -r.range(8.0, WING_MOTE[1]);
                        let life = r.range(0.6, WING_MOTE[2]);
                        self.ps.spawn(P::EMBER, f.x + js::cos(f.ang) * f.len * 0.7, f.y + js::sin(f.ang) * f.len * 0.7, vx, vy, life, c[5], 1.0, 0.0, 0);
                    }
                }
            }
        }
        // the downstroke
        if !self.beaten && t >= B2 - 0.03 {
            self.beaten = true;
            for side in [-1.0, 1.0] {
                for _ in 0..self.down_motes {
                    let x = side * r.range(DOWN_MOTES[0], DOWN_MOTES[1]);
                    let y = -r.range(DOWN_MOTES[2], DOWN_MOTES[3]);
                    let vx = side * r.range(90.0, DOWN_MOTES[4]);
                    let vy = -r.range(0.0, DOWN_MOTES[5]);
                    let life = r.range(0.25, DOWN_MOTES[6]);
                    let col = if r.chance(0.5) { c[6] } else { c[5] };
                    let size = r.range(0.6, DOWN_MOTES[7]);
                    self.ps.spawn(P::MOTE, x, y, vx, vy, life, col, size, 0.0, 0);
                }
                for f in self.wing(t, side).0 {
                    if f.kind == 0 {
                        let tx = f.x + js::cos(f.ang) * f.len;
                        let ty = f.y + js::sin(f.ang) * f.len;
                        let vx = side * r.range(30.0, DOWN_SPARKS[0]);
                        let vy = r.range(60.0, DOWN_SPARKS[1]);
                        let life = r.range(0.3, DOWN_SPARKS[2]);
                        self.ps.spawn(P::SPARK, tx, ty, vx, vy, life, WHITE, 1.0, 0.0, 0);
                    }
                }
                for _ in 0..3 {
                    let out: Vec<Wf> = self.wing(t, side).0.into_iter().filter(|w| w.kind == 1).collect();
                    if let Some(fi) = pick_opt(&r, out.len()) {
                        let f = out[fi];
                        let vx = side * r.range(20.0, DOWN_FEATHER[0]);
                        let vy = r.range(10.0, DOWN_FEATHER[1]);
                        let len = r.range(9.0, DOWN_FEATHER[2]);
                        let wid = r.range(2.2, 2.8);
                        let life = r.range(1.2, DOWN_FEATHER[3]);
                        self.loose.add(FeatherAdd {
                            x: f.x + js::cos(f.ang) * f.len * 0.6,
                            y: f.y + js::sin(f.ang) * f.len * 0.6,
                            vx: Some(vx),
                            vy: Some(vy),
                            a: Some(f.ang),
                            len: Some(len),
                            wid: Some(wid),
                            life,
                            side: Some(side),
                            ..Default::default()
                        });
                    }
                }
            }
        }
        // the wings come apart, tips first
        for side in [-1.0, 1.0] {
            let si = if side > 0.0 { 0 } else { 1 };
            for qi in 0..self.quills.len() {
                let (gone, off) = (self.quills[qi].gone[si], self.quills[qi].off[si]);
                if gone || t < off {
                    continue;
                }
                self.quills[qi].gone[si] = true;
                let Some(f) = self.wing(off - 0.001, side).0.into_iter().find(|w| w.i == qi) else { continue };
                let ca = js::cos(f.ang);
                let sa = js::sin(f.ang);
                let n = if self.quills[qi].kind == 2 { 0 } else { self.shed };
                for _ in 0..n {
                    let u = 0.55;
                    let x = f.x + ca * f.len * u;
                    let y = f.y + sa * f.len * u;
                    let ox = x - side * 4.0;
                    let oy = y + 20.0;
                    let mut l = js::hypot(ox, oy);
                    if l == 0.0 || l.is_nan() {
                        l = 1.0;
                    }
                    let sp = r.range(SHED_V0, SHED[0]);
                    let vx = (ox / l) * sp + r.range(-SHED[1], SHED[1]);
                    let vy = (oy / l) * sp * 0.5 - r.range(SHED_LIFT0, SHED[2]);
                    let a = f.ang + r.range(-0.4, 0.4);
                    let len = r.range(9.0, SHED[3]);
                    let wid = r.range(2.2, 2.8);
                    let life = r.range(1.0, SHED[4]);
                    let back = r.chance(0.35);
                    self.loose.add(FeatherAdd {
                        x,
                        y,
                        vx: Some(vx),
                        vy: Some(vy),
                        a: Some(a),
                        len: Some(len),
                        wid: Some(wid),
                        life,
                        side: Some(side),
                        back: Some(back),
                        ..Default::default()
                    });
                }
                for _ in 0..2 {
                    let x = f.x + ca * f.len * r.range(0.3, 1.0);
                    let y = f.y + sa * f.len * r.range(0.3, 1.0);
                    let vx = r.range(-SHED_EMBER[0], SHED_EMBER[0]);
                    let vy = -r.range(10.0, SHED_EMBER[1]);
                    let life = r.range(0.6, SHED_EMBER[2]);
                    self.ps.spawn(P::EMBER, x, y, vx, vy, life, c[5], 1.0, 0.0, 0);
                }
                if r.chance(0.6) {
                    let vy = -r.range(5.0, SHED_STAR[0]);
                    let life = r.range(0.3, SHED_STAR[1]);
                    let size = r.range(1.0, SHED_STAR[2]);
                    self.ps.spawn(P::STAR, f.x + ca * f.len, f.y + sa * f.len, 0.0, vy, life, WHITE, size, 0.0, 0);
                }
            }
        }
        // the halo melts into rising motes
        if t > 3.35 && t < 3.75 && r.chance(0.4) {
            let g = r.range(0.0, TAU);
            let vx = r.range(-HALO_MELT[0], HALO_MELT[0]);
            let vy = -r.range(HALO_MELT[1], HALO_MELT[2]);
            let life = r.range(HALO_MELT[3], HALO_MELT[4]);
            self.ps.spawn(P::EMBER, HX + js::cos(g) * self.hrx, HY + js::sin(g) * HRY, vx, vy, life, c[5], 1.0, 0.0, 0);
        }
        self.ps.update(dt);
        self.pz.update(dt);
        self.pv.update(dt);
        self.loose.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        p.on(Layer::Base);
        self.shaft(p);
        p.on(Layer::Back);
        if t > POUR && t < POUR + 0.4 {
            let u = seg(t, POUR, POUR + 0.4);
            p.glowing(self.rv, |p| band(p, 0.0, 0.0, RING[0] + RING[1] * ease::out_cubic(u), RING[2], 2.5 * (1.0 - u) + 0.5, 1.1 - u, &c[3..], FAR, t < POUR + 0.06));
        }
        p.on(Layer::Base);
        for side in [-1.0, 1.0] {
            p.glowing(self.wg, |p| self.draw_wing(p, side));
        }
        p.glowing(self.wg, |p| self.loose.draw(p, &self.wing_c, Some(Pass::Back)));
        p.glowing(1.0, |p| {
            self.pz.draw(p, Some(Pass::Back));
            self.pv.draw(p, Some(Pass::Back));
            self.ps.draw(p, Some(Pass::Back));
        });
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let (c, t) = (&self.c, self.t);
        p.on(Layer::Back);
        self.pool(p);
        p.on(Layer::Base);
        if t > POUR && t < POUR + 0.4 {
            let u = seg(t, POUR, POUR + 0.4);
            p.glowing(self.rv, |p| band(p, 0.0, 0.0, RING[0] + RING[1] * ease::out_cubic(u), RING[2], 2.5 * (1.0 - u) + 0.5, 1.1 - u, &c[3..], NEAR, t < POUR + 0.06));
        }
        self.body(p, o.actor().unwrap());
        // the downstroke sends a ripple of light out along the floor
        p.on(Layer::Back);
        if t > B2 - 0.03 && t < B2 + 0.45 {
            let u = seg(t, B2 - 0.03, B2 + 0.45);
            let fx = RIPPLE[0] + RIPPLE[1] * ease::out_cubic(u);
            p.glowing(self.wg, |p| {
                for s in [-1.0, 1.0] {
                    for d in 0..12 {
                        let d = d as f64;
                        p.dot(s * (fx - d), 0.0, if d < 2.0 { WHITE } else if d < 5.0 { c[6] } else { c[4] }, (1.0 - u) * (1.0 - d / 12.0) * 1.3);
                    }
                }
            });
        }
        p.on(Layer::Base);
        // the wings light the character from behind
        let wk = smooth(W0, W0 + 0.2, t) * (1.0 - smooth(SC, SC + 0.3, t));
        if wk > 0.0 {
            for &[x, y] in &self.s.out {
                if y < -8.0 {
                    p.light(x, y, c[5], 0.55 * wk * self.wg);
                }
            }
            p.glow(WING_LIGHT[0], WING_LIGHT[1], WING_LIGHT[2], c[4], WING_LIGHT[3] * wk * self.wg);
        }
        p.glowing(self.wg, |p| self.halo(p));
        if (CL1..CL1 + 0.22).contains(&t) {
            p.glowing(self.rv, |p| flare(p, 0.0, self.s.top - 1.0, FLARE * (1.0 - (t - CL1) / 0.22), 1.0 - (t - CL1) / 0.22, &c[3..]));
        }
        p.glowing(self.wg, |p| self.loose.draw(p, &self.wing_c, Some(Pass::Front)));
        p.glowing(1.0, |p| {
            self.pz.draw(p, Some(Pass::Front));
            self.pv.draw(p, Some(Pass::Front));
            self.ps.draw(p, Some(Pass::Front));
        });
    }
}
