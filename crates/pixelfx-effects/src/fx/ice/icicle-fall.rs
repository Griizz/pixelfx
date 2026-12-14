// The break recipe (a white frame, the ice flung apart as shards with ice dust and glints) is adapted from
// Sprite Fusion's open-source ice (https://www.spritefusion.com/pixel-art-vfx/ice), MIT License,
// Copyright (c) 2026 Hugo Duprez.
use super::lib_::{centroid, centroid_reach, end_by, pane_centres, split_poly, sparkle_r, Pane, PaneEv, Panes};
use pixelfx::core::bounds::{bits, box_reach, dust, ellipse_reach, flake, halo_reach, mote, reach, shard, twinkle, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

const DUR: f64 = 2.6;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Icicle fall",
        desc: "An icicle drips and trembles, snaps off its frosted root, drops, stabs the floor and bursts into skidding shards, splinters and rolling frost.",
        tags: &["ice", "icicle", "fall", "trap", "shatter", "one-shot"],
        canvas: reach!(extent),
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#151a3d", "#212f6b", "#2c58aa", "#3a8bd8", "#62c8f4", "#a6ecff", "#dcfbff", "#ffffff"], "length": 36, "width": 12, "force": 1, "shards": 52, "dust": 10, "flurry": 12, "glints": 6, "ring": 34, "icicle_glow": 1, "impact_glow": 1, "debris_glow": 1, "seed": 4 }"##,
        controls: &[
            Control { key: "length", label: "Icicle length", group: "Icicle", help: "How long the icicle is.", kind: ControlKind::Num { min: 20.0, max: 56.0, step: 1.0 } },
            Control { key: "width", label: "Icicle width", group: "Icicle", help: "How thick the icicle is at the root.", kind: ControlKind::Num { min: 6.0, max: 18.0, step: 0.5 } },
            Control::glow("icicle_glow", "Icicle"),
            Control { key: "force", label: "Burst force", group: "Impact", help: "How hard the pieces are flung when it lands.", kind: ControlKind::Num { min: 0.5, max: 1.3, step: 0.05 } },
            Control { key: "ring", label: "Frost ring reach", group: "Impact", help: "How far the ring of frost rolls out along the floor.", kind: ControlKind::Num { min: 15.0, max: 60.0, step: 1.0 } },
            Control::glow("impact_glow", "Impact"),
            Control { key: "shards", label: "Ice shards", group: "Debris", help: "Shards flung up by the impact.", kind: ControlKind::Count { min: 0, max: 100 } },
            Control { key: "dust", label: "Ice dust", group: "Debris", help: "Puffs of ice dust rolling out.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "flurry", label: "Snow flurry", group: "Debris", help: "Flakes of snow thrown up.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "glints", label: "Glints", group: "Debris", help: "Glints that wink in the burst.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control::glow("debris_glow", "Debris"),
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const ROOT: f64 = -80.0;
const DRIP: f64 = 0.16;
const TREMBLE: f64 = 0.3;
const SNAP: f64 = 0.6;
const FREE: f64 = SNAP + 0.04;
// the rime along the root (`RIME_X` to each side, `RIME_H` tall); the icicle's shade `ICICLE_PAD` wider than it, its
// tremble `TREMBLE_JIT` (scale, base); the speed lines `SPEED_X` off the axis, `SPEED_K` of the speed long (at most
// `SPEED_L`)
const RIME_X: i32 = 18;
const RIME_H: (f64, f64) = (0.6, 1.8);
const ICICLE_PAD: f64 = 4.0;
const TREMBLE_JIT: (f64, f64) = (1.4, 0.4);
const SPEED_X: f64 = 4.0;
const SPEED_K: f64 = 0.07;
const SPEED_L: f64 = 30.0;
// the pixels of each light source that can sit within one block of the halo's cells: the icicle, the ring and
// sparkle of the impact, the pieces and glints
const ICICLE_PX: f64 = 200.0;
const IMPACT_PX: f64 = 120.0;
const DEBRIS_PX: f64 = 150.0;
// the tremble's flakes: off the root, speed, life, size
const TREMBLE_X: f64 = 6.0;
const TREMBLE_Y: f64 = 3.0;
const TREMBLE_VX: f64 = 8.0;
const TREMBLE_VY: [f64; 2] = [5.0, 20.0];
const TREMBLE_LIFE: [f64; 2] = [0.6, 1.1];
// the snap: seven shards (start, speed, lift, life, size, physics), vapour, flakes
const SNAP_SHARD_X: f64 = 4.0;
const SNAP_SHARD_V: [f64; 2] = [30.0, 110.0];
const SNAP_LIFT: f64 = 20.0;
const SNAP_SHARD_LIFE: [f64; 2] = [0.5, 0.9];
const SNAP_SHARD_S: [f64; 2] = [1.0, 2.0];
const SNAP_SHARD_PHYS: (f64, f64, f64) = (0.8, 0.8, 0.3);
const SNAP_PUFF_X: f64 = 5.0;
const SNAP_PUFF_VX: f64 = 25.0;
const SNAP_PUFF_VY: f64 = 5.0;
const SNAP_PUFF_LIFE: [f64; 2] = [0.4, 0.7];
const SNAP_PUFF_SIZE: [f64; 2] = [1.6, 2.6];
const SNAP_FLAKE_X: f64 = 6.0;
const SNAP_FLAKE_VX: f64 = 30.0;
const SNAP_FLAKE_VY: f64 = 20.0;
const SNAP_FLAKE_LIFE: [f64; 2] = [0.6, 1.2];
// motes shed while it falls: start across (`SHED_X`) and down `SHED_LEN` of the icicle, speed, life
const SHED_X: f64 = 3.0;
const SHED_LEN: f64 = 0.6;
const SHED_VX: f64 = 10.0;
const SHED_VY: [f64; 2] = [10.0, 40.0];
const SHED_LIFE: [f64; 2] = [0.2, 0.35];
// the landing: shards and chunks (fan, speed, start across and up, physics, life, size); ice dust; flurry; glints
const BURST_FAN: f64 = 1.25;
const BURST_V: [f64; 2] = [60.0, 230.0];
const BURST_X: f64 = 3.0;
const BURST_Y: [f64; 2] = [1.0, 10.0];
const BURST_PHYS: (f64, f64, f64) = (0.85, 0.6, 0.32);
const BURST_LIFE: [f64; 2] = [0.6, 1.2];
const BURST_S: [f64; 2] = [1.2, 3.0];
const DUST_X: [f64; 2] = [0.0, 8.0];
const DUST_Y: [f64; 2] = [1.0, 6.0];
const DUST_VX: [f64; 2] = [25.0, 90.0];
const DUST_VY: [f64; 2] = [2.0, 14.0];
const DUST_LIFE: [f64; 2] = [0.6, 1.1];
const DUST_SIZE: [f64; 2] = [2.2, 3.8];
const FLURRY_X: f64 = 6.0;
const FLURRY_Y: [f64; 2] = [2.0, 16.0];
const FLURRY_VX: f64 = 70.0;
const FLURRY_VY: [f64; 2] = [30.0, 110.0];
const FLURRY_LIFE: [f64; 2] = [1.0, 1.5];
const GLINT_X: f64 = 24.0;
const GLINT_Y: [f64; 2] = [4.0, 34.0];
const GLINT_VX: f64 = 10.0;
const GLINT_VY: [f64; 2] = [4.0, 14.0];
const GLINT_LIFE: [f64; 2] = [0.4, 0.8];
const GLINT_SIZE: [f64; 2] = [1.0, 2.2];
// a twinkle off a flying bit: rise, life, size
const WINK_RISE: f64 = 3.0;
const WINK_LIFE: [f64; 2] = [0.2, 0.4];
const WINK_SIZE: [f64; 2] = [0.6, 1.4];
// the pieces: the icicle splits at `SPLIT` of its length (jitter `SPLIT_JIT`, tilt `SPLIT_TILT`); a piece leaves at
// `PANE_VX` to its side and `PANE_VY` up scaled by `0.4 + height`, with `PANE_SPREAD` more; physics, life; the ring
// of frost; the puff where a piece lands; the splinters it sheds
const SPLIT: [f64; 3] = [0.3, 0.58, 0.8];
const SPLIT_JIT: f64 = 2.0;
const SPLIT_TILT: f64 = 0.4;
const PANE_VX: [f64; 2] = [30.0, 110.0];
const PANE_SPREAD: f64 = 15.0;
const PANE_VY: [f64; 2] = [70.0, 200.0];
const PANE_LOW: f64 = 0.4;
const PANE_PHYS: (f64, f64, f64) = (0.9, 0.6, 0.35);
const PANE_LIFE: [f64; 2] = [1.0, 1.4];
const RING_SY: f64 = 0.18;
const RING_START: f64 = 6.0;
const LAND_VX: f64 = 15.0;
const LAND_VY: [f64; 2] = [2.0, 8.0];
const LAND_LIFE: [f64; 2] = [0.4, 0.6];
const LAND_SIZE: [f64; 2] = [1.4, 2.2];
const SPLINTER_X: f64 = 2.0;
const SPLINTER_KEEP: f64 = 0.5;
const SPLINTER_VX: f64 = 45.0;
const SPLINTER_VY: [f64; 2] = [30.0, 100.0];
const SPLINTER_PHYS: (f64, f64, f64) = (0.8, 0.6, 0.35);
const SPLINTER_LIFE: [f64; 2] = [0.4, 0.75];
const SPLINTER_S: [f64; 2] = [1.2, 2.4];
// the backdrop: the shadow under the icicle (half width at most `SHADOW_X`), the frost along the floor (`FROST_X` to
// each side, `FROST_UP` and `FROST_DOWN` (least, scale) tall), the sparkle at the landing (`SPARK_ARM`, with
// the overshoot of `out_back`)
const SHADOW_X: f64 = 10.0;
const FROST_X: i32 = 26;
const FROST_UP: (f64, f64) = (1.0, 2.5);
const FROST_DOWN: (f64, f64) = (2.0, 3.0);
const PANE_CRUMBLE: [f64; 2] = [0.15, 0.45];
const PANE_BRITTLE: f64 = 2.0;
const SPARK_ARM: f64 = 10.0;
const OVERSHOOT: f64 = 1.2;

// the rime, the icicle over its whole fall with its streaks, the landing sparkle, the light it throws, the shadow,
// frost and ring along the floor, and everything the break throws: the snap's shards, vapour and flakes, the motes
// shed on the way down, the landing's shards, chunks, dust, flurry and glints, the pieces (their centres flown by the
// engine, plus the most a piece reaches from its centre) with the puffs and splinters they shed, and the twinkles off
// all the bits; length, width, force and the ring's reach move them
fn extent(o: &Opts) -> Extent {
    let (len, wd, force, ring) = (o.num("length"), o.num("width"), o.num("force"), o.num("ring"));
    let hw = wd / 2.0 + ICICLE_PAD + js::round(TREMBLE_JIT.0 + TREMBLE_JIT.1) + 0.5;
    let rime = 1.0 + js::round(RIME_H.0 + RIME_H.1);
    let mut e = Extent::new(RIME_X as f64 + 2.0, -ROOT + 1.0 + rime + 1.0, RIME_X as f64 + 2.0, 0.0);
    e = e.union(box_reach(-hw, ROOT - 1.0, hw, 1.0));
    e = e.union(Extent::new(SPEED_X + 1.0, -ROOT + SPEED_K * SPEED_K * GRAVITY / 2.0 + 1.0, SPEED_X + 1.0, 0.0));
    let icicle = e;
    let sparkle = reach(0.5, -3.0, sparkle_r(SPARK_ARM * OVERSHOOT));
    e = e.union(sparkle);
    e = e.union(Extent::new(SHADOW_X + 1.0, 0.0, SHADOW_X + 1.0, 2.0));
    e = e.union(Extent::new(FROST_X as f64 + 2.0, js::round(FROST_UP.0 + FROST_UP.1) + 1.0, FROST_X as f64 + 2.0, js::round(FROST_DOWN.0 + FROST_DOWN.1) + 1.0));
    let ring_box = ellipse_reach(0.0, 0.5, RING_START + ring, (RING_START + ring) * RING_SY).grow(0.5);
    e = e.union(ring_box);
    // what the snap and the fall throw
    let (sp, sq, sb) = (SNAP_SHARD_PHYS.0, SNAP_SHARD_PHYS.1, SNAP_SHARD_PHYS.2);
    let snap = Fly::at(0.0, ROOT + 2.0, SNAP_SHARD_LIFE[1]).x(-SNAP_SHARD_X, SNAP_SHARD_X).polar([0.0, TAU], SNAP_SHARD_V).push([0.0; 2], [-SNAP_LIFT; 2]);
    e = e.union(shard(&snap, sp, sq, sb, SNAP_SHARD_S[1]));
    e = e.union(flake(&Fly::at(0.0, ROOT, TREMBLE_LIFE[1]).x(-TREMBLE_X, TREMBLE_X).y(0.0, TREMBLE_Y).speed([-TREMBLE_VX, TREMBLE_VX], TREMBLE_VY)));
    let puff = Fly::at(0.0, ROOT + 2.0, SNAP_PUFF_LIFE[1]).x(-SNAP_PUFF_X, SNAP_PUFF_X).speed([-SNAP_PUFF_VX, SNAP_PUFF_VX], [-SNAP_PUFF_VY, SNAP_PUFF_VY]);
    e = e.union(dust(&puff, SNAP_PUFF_SIZE[1] * HAZE));
    let sflake = Fly::at(0.0, ROOT + 2.0, SNAP_FLAKE_LIFE[1]).x(-SNAP_FLAKE_X, SNAP_FLAKE_X).speed([-SNAP_FLAKE_VX, SNAP_FLAKE_VX], [-SNAP_FLAKE_VY, SNAP_FLAKE_VY]);
    e = e.union(flake(&sflake));
    let shed = Fly::at(0.0, ROOT, SHED_LIFE[1]).x(-SHED_X, SHED_X).y(0.0, -ROOT - len * (1.0 - SHED_LEN)).speed([-SHED_VX, SHED_VX], [-SHED_VY[1], -SHED_VY[0]]);
    e = e.union(mote(&shed, 0.6));
    // what the landing throws
    let fan = Fly::at(0.0, 0.0, BURST_LIFE[1]).x(-BURST_X, BURST_X).y(-BURST_Y[1], -BURST_Y[0]).polar([-PI / 2.0 - BURST_FAN, -PI / 2.0 + BURST_FAN], [BURST_V[0] * force, BURST_V[1] * force]);
    let (bg, bd, bb) = BURST_PHYS;
    let mut debris = shard(&fan, bg, bd, bb, BURST_S[1]).union(bits(B::CHUNK, &fan, bg, bd, bb, BURST_S[1], BURST_S[1].ceil() + 2.0));
    let dust_f = Fly::at(0.0, 0.0, DUST_LIFE[1]).x(-DUST_X[1], DUST_X[1]).y(-DUST_Y[1], -DUST_Y[0]).speed([-DUST_VX[1], DUST_VX[1]], [-DUST_VY[1], -DUST_VY[0]]);
    e = e.union(dust(&dust_f, DUST_SIZE[1] * HAZE));
    let flurry = Fly::at(0.0, 0.0, FLURRY_LIFE[1]).x(-FLURRY_X, FLURRY_X).y(-FLURRY_Y[1], -FLURRY_Y[0]).speed([-FLURRY_VX, FLURRY_VX], [-FLURRY_VY[1], -FLURRY_VY[0]]);
    e = e.union(flake(&flurry));
    let glints = Fly::at(0.0, 0.0, GLINT_LIFE[1]).x(-GLINT_X, GLINT_X).y(-GLINT_Y[1], -GLINT_Y[0]).speed([-GLINT_VX, GLINT_VX], [-GLINT_VY[1], -GLINT_VY[0]]);
    let glints = twinkle(&glints, GLINT_SIZE[1]);
    e = e.union(glints);
    // the pieces: their centres, the most a piece reaches from its centre (the longest slice, tilted), the puffs and
    // splinters they shed from anywhere on that flight
    let vx = PANE_VX[1] * force + PANE_SPREAD;
    let launch = Fly::at(0.0, 0.0, PANE_LIFE[1]).x(-wd / 2.0, wd / 2.0).y(-len, 0.0).speed([-vx, vx], [-PANE_VY[1] * (PANE_LOW + 1.0) * force, -PANE_VY[0] * PANE_LOW * force]);
    let (pg, pd, pb) = SPLINTER_PHYS;
    let shed = |pvx: f64| {
        let k = pvx * SPLINTER_KEEP;
        shard(&Fly::at(0.0, -1.0, SPLINTER_LIFE[1]).x(-SPLINTER_X, SPLINTER_X).speed([k - SPLINTER_VX, k + SPLINTER_VX], [-SPLINTER_VY[1], -SPLINTER_VY[0]]), pg, pd, pb, SPLINTER_S[1])
    };
    let (centres, events, splinters) = pane_centres(&launch, PANE_PHYS, 0.0, Some(PANE_CRUMBLE[1]), PANE_BRITTLE, shed);
    let slice = SPLIT[0] * len + 2.0 * SPLIT_JIT + wd * js::tan(SPLIT_TILT);
    let pieces = centres.grow(centroid_reach(js::hypot(slice, wd)) + 1.0);
    e = e.union(pieces);
    let land = Fly::at(0.0, -1.0, LAND_LIFE[1]).speed([-LAND_VX, LAND_VX], [-LAND_VY[1], -LAND_VY[0]]);
    e = e.union(events.plus(dust(&land, LAND_SIZE[1] * HAZE)));
    debris = debris.union(shard(&snap, sp, sq, sb, SNAP_SHARD_S[1])).union(splinters);
    e = e.union(debris);
    let wink = Fly::at(0.0, -1.0, WINK_LIFE[1]).speed([0.0; 2], [-WINK_RISE; 2]);
    let winks = debris.plus(twinkle(&wink, WINK_SIZE[1]));
    e = e.union(winks);
    e = e.union(halo_reach(icicle, ICICLE_PX, o.num("icicle_glow")));
    e = e.union(halo_reach(ring_box.union(sparkle), IMPACT_PX, o.num("impact_glow")));
    e.union(halo_reach(pieces.union(glints).union(winks), DEBRIS_PX, o.num("debris_glow")))
}
/// The haze of a vapour puff reaches `1.8 r` (`Particles::draw`): `dust` of a size grown by it.
const HAZE: f64 = 1.8;

fn impact(len: f64) -> f64 {
    FREE + ((2.0 * (-ROOT - len)) / GRAVITY).sqrt()
}

struct IcicleOpts {
    tilt: f64,
    cut: f64,
    white: bool,
    glint: f64,
}

#[allow(clippy::too_many_arguments)]
fn icicle(p: &mut Painter, c: &[u32], x: f64, top: f64, len: f64, w: f64, opts: &IcicleOpts) {
    let hw = |u: f64| (w / 2.0) * js::pow(1.0 - u, 0.75) * (1.0 + 0.14 * js::sin(u * 13.0 + 0.5)) * (if u < 0.08 { 1.15 } else { 1.0 }) + 0.3;
    let (tilt, cut) = (opts.tilt, opts.cut);
    p.shade(x - w / 2.0 - ICICLE_PAD, top - 1.0, x + w / 2.0 + ICICLE_PAD + tilt.abs() * len, top + len + 1.0, |px, py, o| {
        let u = (py - top) / len;
        let cx = x + tilt * len * u + 0.7 * js::sin(u * 6.0 + 1.0);
        let s = px - cx;
        if u < cut || u > 1.0 {
            return 0;
        }
        let h = hw(u);
        if s.abs() > h + 1.0 {
            return 0;
        }
        if s.abs() > h {
            o.c = c[1];
            return 0;
        }
        if opts.white {
            return WHITE;
        }
        let q = s / h;
        let ring = js::sin(u * 13.0 + 0.5) > 0.7;
        let mut col = if u > 0.88 {
            WHITE
        } else if q < -0.72 {
            c[6]
        } else if q < -0.2 {
            if ring { c[7] } else { c[5] }
        } else if q < 0.18 {
            if u < 0.72 { c[7] } else { c[6] }
        } else if q > 0.8 {
            c[2]
        } else if (q - 0.45).abs() < 0.1 && u > 0.15 && u < 0.6 {
            c[5]
        } else if q < 0.6 {
            c[4]
        } else {
            c[3]
        };
        if opts.glint >= 0.0 && q < 0.25 && (u - opts.glint).abs() < 0.06 {
            col = WHITE;
        }
        o.c = col;
        0
    });
}

fn splinter(bits: &mut Bits, r: &Rng, c: &[u32], x: f64, y: f64, vx: f64, n: usize) {
    for _ in 0..n {
        bits.add(Bit {
            kind: B::SHARD,
            x: x + r.range(-SPLINTER_X, SPLINTER_X),
            y: y - 1.0,
            vx: vx * SPLINTER_KEEP + r.range(-SPLINTER_VX, SPLINTER_VX),
            vy: -r.range(SPLINTER_VY[0], SPLINTER_VY[1]),
            g: SPLINTER_PHYS.0,
            drag: SPLINTER_PHYS.1,
            bounce: SPLINTER_PHYS.2,
            life: r.range(SPLINTER_LIFE[0], SPLINTER_LIFE[1]),
            a: r.range(0.0, TAU),
            va: r.range(-18.0, 18.0),
            s: r.range(SPLINTER_S[0], SPLINTER_S[1]),
            c: c[r.int(4.0, 7.0) as usize],
            ..Bit::default()
        });
    }
}

struct Rime {
    x: f64,
    h: f64,
    stub: f64,
}

struct Icicle {
    c: Vec<u32>,
    r: Rng,
    ps: Particles,
    bits: Bits,
    glow: [f64; 3],
    panes: Panes,
    rime: Vec<Rime>,
    t: f64,
    snapped: bool,
    landed: bool,
    dripped: bool,
    len: f64,
    wd: f64,
    force: f64,
    ring: f64,
    shards: usize,
    dust: usize,
    flurry: usize,
    glints: usize,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[7], c[6], c[5], c[4]]), haze: Some(c[5]), ..Default::default() });
    let glow = [o.num("icicle_glow"), o.num("impact_glow"), o.num("debris_glow")];
    // the glints and the haze are the debris'
    ps.glow[P::STAR as usize] = glow[2];
    ps.glow[P::VAPOUR as usize] = glow[2];
    let bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    let panes = Panes::new(Some(Box::new(|_| 0.0)));
    let seed = o.num("seed");
    let mut rime = Vec::new();
    for x in -RIME_X..=RIME_X {
        let x = x as f64;
        let h = rand!(x, seed, 2);
        let d = x.abs() / RIME_X as f64;
        rime.push(Rime {
            x,
            h: 1.0 + js::round((RIME_H.0 + h * RIME_H.1) * (1.0 - d * 0.7)),
            stub: if h < 0.3 && x.abs() > 7.0 { 2.0 + js::round(rand!(x, 5) * 5.0 * (1.0 - d * 0.5)) } else { 0.0 },
        });
    }
    Box::new(Icicle { c, r, ps, bits, glow, panes, rime, t: 0.0, snapped: false, landed: false, dripped: false, len: o.num("length"), wd: o.num("width"), force: o.num("force"), ring: o.num("ring"), shards: o.num("shards") as usize, dust: o.num("dust") as usize, flurry: o.num("flurry") as usize, glints: o.num("glints") as usize })
}

impl Icicle {
    fn top(&self) -> f64 {
        let t = self.t;
        ROOT + (if t < FREE { 0.0 } else { 0.5 * GRAVITY * js::pow(t - FREE, 2.0) })
    }
}

impl Sim for Icicle {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (len, wd, force, shards, dust, flurry, glints) = (self.len, self.wd, self.force, self.shards, self.dust, self.flurry, self.glints);
        let imp = impact(len);
        let tp_now = self.top();
        let (c, r) = (&self.c, &self.r);
        let ps = &mut self.ps;
        let bits = &mut self.bits;
        if !self.dripped && t >= DRIP {
            self.dripped = true;
            bits.add(Bit { kind: B::DRIP, x: 0.5, y: ROOT + len + 1.0, vy: 20.0, g: 0.9, life: 1.2, c: c[6], ..Bit::default() });
        }
        if t > TREMBLE && t < SNAP && r.chance(0.25) {
            ps.spawn(P::FLAKE, r.range(-TREMBLE_X, TREMBLE_X), ROOT + r.range(0.0, TREMBLE_Y), r.range(-TREMBLE_VX, TREMBLE_VX), r.range(TREMBLE_VY[0], TREMBLE_VY[1]), r.range(TREMBLE_LIFE[0], TREMBLE_LIFE[1]), if r.chance(0.5) { WHITE } else { c[6] }, r.range(0.5, 1.1), 0.0, 0);
        }
        if !self.snapped && t >= SNAP {
            self.snapped = true;
            for _ in 0..7 {
                let a = r.range(0.0, TAU);
                let sp = r.range(SNAP_SHARD_V[0], SNAP_SHARD_V[1]);
                bits.add(Bit {
                    kind: B::SHARD,
                    x: r.range(-SNAP_SHARD_X, SNAP_SHARD_X),
                    y: ROOT + 2.0,
                    vx: js::cos(a) * sp,
                    vy: js::sin(a) * sp - SNAP_LIFT,
                    g: SNAP_SHARD_PHYS.0,
                    drag: SNAP_SHARD_PHYS.1,
                    bounce: SNAP_SHARD_PHYS.2,
                    life: r.range(SNAP_SHARD_LIFE[0], SNAP_SHARD_LIFE[1]),
                    a: r.range(0.0, TAU),
                    va: r.range(-20.0, 20.0),
                    s: r.range(SNAP_SHARD_S[0], SNAP_SHARD_S[1]),
                    c: c[r.int(5.0, 7.0) as usize],
                    ..Bit::default()
                });
            }
            for _ in 0..3 {
                ps.spawn(P::VAPOUR, r.range(-SNAP_PUFF_X, SNAP_PUFF_X), ROOT + 2.0, r.range(-SNAP_PUFF_VX, SNAP_PUFF_VX), r.range(-SNAP_PUFF_VY, SNAP_PUFF_VY), r.range(SNAP_PUFF_LIFE[0], SNAP_PUFF_LIFE[1]), c[6], r.range(SNAP_PUFF_SIZE[0], SNAP_PUFF_SIZE[1]), 0.0, 0);
            }
            for _ in 0..5 {
                ps.spawn(P::FLAKE, r.range(-SNAP_FLAKE_X, SNAP_FLAKE_X), ROOT + 2.0, r.range(-SNAP_FLAKE_VX, SNAP_FLAKE_VX), r.range(-SNAP_FLAKE_VY, SNAP_FLAKE_VY), r.range(SNAP_FLAKE_LIFE[0], SNAP_FLAKE_LIFE[1]), if r.chance(0.5) { WHITE } else { c[6] }, r.range(0.5, 1.3), 0.0, 0);
            }
        }
        if t > FREE && t < imp && r.chance(0.5) {
            let tp = tp_now;
            ps.spawn(P::MOTE, r.range(-SHED_X, SHED_X), tp + r.range(0.0, len * SHED_LEN), r.range(-SHED_VX, SHED_VX), r.range(-SHED_VY[1], -SHED_VY[0]), r.range(SHED_LIFE[0], SHED_LIFE[1]), if r.chance(0.5) { c[6] } else { c[5] }, 0.6, 0.0, 0);
        }
        if !self.landed && t >= imp {
            self.landed = true;
            let tp = -len;
            let mut parts = vec![vec![[-wd / 2.0, tp], [wd / 2.0, tp], [0.5, 0.0]]];
            for v in SPLIT {
                parts = parts
                    .iter()
                    .flat_map(|poly| {
                        let y = tp + len * v + r.range(-SPLIT_JIT, SPLIT_JIT);
                        let a = r.range(-SPLIT_TILT, SPLIT_TILT);
                        split_poly(poly, 0.0, y, a)
                    })
                    .collect();
            }
            parts = parts
                .into_iter()
                .flat_map(|poly| {
                    if centroid(&poly).area > 22.0 {
                        let m = centroid(&poly);
                        split_poly(&poly, m.x, m.y, PI / 2.0 + r.range(-0.5, 0.5))
                    } else {
                        vec![poly]
                    }
                })
                .collect();
            for part in &parts {
                let m = centroid(part);
                let side = if m.x < 0.5 { -1.0 } else { 1.0 };
                let low = clamp01(-m.y / len);
                self.panes.add(Pane {
                    pts: part.iter().map(|&[x, y]| [x - m.x, y - m.y]).collect(),
                    x: m.x,
                    y: m.y,
                    vx: side * r.range(PANE_VX[0], PANE_VX[1]) * force + r.range(-PANE_SPREAD, PANE_SPREAD),
                    vy: -r.range(PANE_VY[0], PANE_VY[1]) * (PANE_LOW + low) * force,
                    a: 0.0,
                    va: r.range(-12.0, 12.0),
                    f: r.range(-0.7, 0.7),
                    vf: r.range(-8.0, 8.0),
                    lit: 0.75,
                    g: PANE_PHYS.0,
                    drag: PANE_PHYS.1,
                    bounce: PANE_PHYS.2,
                    solid: true,
                    ridge: Some(PI / 2.0),
                    brittle: PANE_BRITTLE,
                    crumble: Some(r.range(PANE_CRUMBLE[0], PANE_CRUMBLE[1])),
                    life: r.range(PANE_LIFE[0], PANE_LIFE[1]),
                    ..Pane::DEFAULT
                });
            }
            for _ in 0..shards {
                let a = -PI / 2.0 + r.range(-BURST_FAN, BURST_FAN);
                let sp = r.range(BURST_V[0], BURST_V[1]) * force;
                bits.add(Bit {
                    kind: if r.chance(0.15) { B::CHUNK } else { B::SHARD },
                    x: r.range(-BURST_X, BURST_X),
                    y: -r.range(BURST_Y[0], BURST_Y[1]),
                    vx: js::cos(a) * sp,
                    vy: js::sin(a) * sp,
                    g: BURST_PHYS.0,
                    drag: BURST_PHYS.1,
                    bounce: BURST_PHYS.2,
                    life: r.range(BURST_LIFE[0], BURST_LIFE[1]),
                    a: r.range(0.0, TAU),
                    va: r.range(-22.0, 22.0),
                    s: r.range(BURST_S[0], BURST_S[1]),
                    c: c[r.int(4.0, 7.0) as usize],
                    ramp: Some(vec![c[1], c[3], c[4], c[6], c[7]]),
                    ..Bit::default()
                });
            }
            for _ in 0..dust {
                let s = r.sign();
                ps.spawn(P::VAPOUR, s * r.range(DUST_X[0], DUST_X[1]), -r.range(DUST_Y[0], DUST_Y[1]), s * r.range(DUST_VX[0], DUST_VX[1]), -r.range(DUST_VY[0], DUST_VY[1]), r.range(DUST_LIFE[0], DUST_LIFE[1]), c[6], r.range(DUST_SIZE[0], DUST_SIZE[1]), 0.0, 0);
            }
            for _ in 0..flurry {
                ps.spawn(P::FLAKE, r.range(-FLURRY_X, FLURRY_X), -r.range(FLURRY_Y[0], FLURRY_Y[1]), r.range(-FLURRY_VX, FLURRY_VX), -r.range(FLURRY_VY[0], FLURRY_VY[1]), r.range(FLURRY_LIFE[0], FLURRY_LIFE[1]), if r.chance(0.6) { WHITE } else { c[6] }, r.range(0.5, 1.5), 0.0, 0);
            }
            for _ in 0..glints {
                ps.spawn(P::STAR, r.range(-GLINT_X, GLINT_X), -r.range(GLINT_Y[0], GLINT_Y[1]), r.range(-GLINT_VX, GLINT_VX), -r.range(GLINT_VY[0], GLINT_VY[1]), r.range(GLINT_LIFE[0], GLINT_LIFE[1]), if r.chance(0.5) { WHITE } else { c[6] }, r.range(GLINT_SIZE[0], GLINT_SIZE[1]), 0.0, 0);
            }
        }
        if self.landed && t < imp + 0.9 && r.chance(0.08) && !bits.list.is_empty() {
            let b = &bits.list[r.pick_index(bits.list.len())];
            let (bx, by) = (b.x, b.y);
            ps.spawn(P::STAR, bx, by - 1.0, 0.0, -WINK_RISE, r.range(WINK_LIFE[0], WINK_LIFE[1]), if r.chance(0.5) { WHITE } else { c[6] }, r.range(WINK_SIZE[0], WINK_SIZE[1]), 0.0, 0);
        }
        ps.update(dt);
        bits.update(dt);
        self.panes.update(dt, |q, ev| match ev {
            PaneEv::Land { x, y, v } => {
                if v < 100.0 {
                    return;
                }
                ps.spawn(P::VAPOUR, x, y - 1.0, r.range(-LAND_VX, LAND_VX), -r.range(LAND_VY[0], LAND_VY[1]), r.range(LAND_LIFE[0], LAND_LIFE[1]), c[6], r.range(LAND_SIZE[0], LAND_SIZE[1]), 0.0, 0);
                splinter(bits, r, c, x, y, q.vx, 2);
            }
            PaneEv::Crumble => splinter(bits, r, c, q.x, 0.0, q.vx, 3),
            PaneEv::Skid { .. } => {}
        });
        end_by(t, DUR, &mut [ps, bits, &mut self.panes]);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c) = (self.t, &self.c);
        let imp = impact(self.len);
        if t > TREMBLE && t < imp + 0.05 {
            let k = if t < FREE { seg(t, TREMBLE, FREE) * 0.35 } else { 0.35 + 0.65 * seg(t, FREE, imp) };
            let rx = 3.0 + (SHADOW_X - 3.0) * k;
            let mut x = (-rx).floor();
            while x <= rx {
                let f = 1.0 - js::pow(x / rx, 2.0);
                p.blend(x + 0.5, 0.0, c[0], 0.7 * k * f);
                if x.abs() < rx * 0.7 {
                    p.blend(x + 0.5, 1.0, c[0], 0.45 * k * f);
                }
                x += 1.0;
            }
        }
        if t >= imp {
            let g = ease::out_cubic(seg(t, imp, imp + 0.25));
            let out = 1.0 - smooth(imp + 0.8, imp + 1.5, t);
            for x in -FROST_X..=FROST_X {
                let x = x as f64;
                let d = (x + 0.5).abs() / FROST_X as f64;
                let h = rand!(x, 23);
                let a = out * clamp01((g * 1.15 - d) / 0.15);
                if a <= 0.0 {
                    continue;
                }
                p.dot(x, 0.0, if h < 0.35 || d > g - 0.12 { WHITE } else { c[6] }, a);
                if h < 0.4 {
                    let mut j = 1.0;
                    while j <= js::round((FROST_UP.0 + rand!(x, 3) * FROST_UP.1) * (1.0 - d)) {
                        p.dot(x + js::sign(x) * (if j > 1.0 { 1.0 } else { 0.0 }), -j, if j > 1.0 { WHITE } else { c[5] }, a);
                        j += 1.0;
                    }
                }
                let mut j = 1.0;
                while j <= js::round((FROST_DOWN.0 + rand!(x, 7) * FROST_DOWN.1) * (1.0 - d * 0.6)) {
                    p.dot(x, j, if j < 2.0 { c[5] } else { c[4] }, a * (1.1 - j / 6.0));
                    j += 1.0;
                }
            }
            let k = seg(t, imp, imp + 0.35);
            if k < 1.0 {
                p.glowing(self.glow[1], |p| band(p, 0.0, 0.5, RING_START + self.ring * ease::out_cubic(k), RING_SY, js::max(1.0, 4.0 * (1.0 - k)), 1.1 - k, &[c[3], c[4], c[5], c[6]], |a| js::sin(a) < 0.0, false));
            }
        }
        p.on(Layer::Base);
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Back)));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c) = (self.t, &self.c);
        let imp = impact(self.len);
        let (len, wd) = (self.len, self.wd);
        let ra = 1.0 - smooth(DUR - 0.7, DUR - 0.2, t);
        p.glowing(self.glow[0] * ra, |p| {
            for rm in &self.rime {
                let mut j = 0.0;
                while j < rm.h + 1.0 {
                    p.dot(rm.x, ROOT - 1.0 - j, if j == rm.h { WHITE } else if j == rm.h - 1.0 { c[6] } else if j == 0.0 { c[3] } else { c[5] }, ra);
                    j += 1.0;
                }
                let mut j = 0.0;
                while j < rm.stub {
                    p.dot(rm.x, ROOT + j, if j == rm.stub - 1.0 { WHITE } else if j == 0.0 { c[5] } else { c[4] }, ra);
                    j += 1.0;
                }
                if rm.stub > 4.0 {
                    p.dot(rm.x + 1.0, ROOT, c[3], ra);
                }
            }
            if self.snapped {
                let mut x = -wd / 2.0 + 1.0;
                while x <= wd / 2.0 - 1.0 {
                    let l = 1.0 + js::round(rand!(x, 77) * 2.5);
                    let mut j = 0.0;
                    while j < l {
                        p.dot(x, ROOT + j, if j == l - 1.0 { if t < SNAP + 0.15 { WHITE } else { c[6] } } else if x < 0.0 { c[5] } else { c[3] }, ra);
                        j += 1.0;
                    }
                    x += 1.0;
                }
            }
        });
        if t >= imp {
            let k = seg(t, imp, imp + 0.35);
            p.glowing(self.glow[1], |p| {
                if k < 1.0 {
                    band(p, 0.0, 0.5, RING_START + self.ring * ease::out_cubic(k), RING_SY, js::max(1.0, 4.0 * (1.0 - k)), 1.1 - k, &[c[3], c[4], c[5], c[6]], |a| js::sin(a) >= 0.0, k < 0.15);
                }
                if t < imp + 0.22 {
                    sparkle(p, 0.5, -3.0, SPARK_ARM * ease::out_back(js::min(1.0, (t - imp) / 0.05)) * (1.0 - (t - imp) / 0.22), c[6], c[4], 0.0);
                }
            });
        }
        if t < imp {
            let tp = self.top();
            let jx = if t > TREMBLE && t < SNAP { (if (t * 36.0).floor() % 2.0 != 0.0 { 1.0 } else { 0.0 }) * js::round(seg(t, TREMBLE, SNAP) * TREMBLE_JIT.0 + TREMBLE_JIT.1) } else { 0.0 };
            let falling = t >= FREE;
            let sp = if falling { GRAVITY * (t - FREE) } else { 0.0 };
            if falling {
                for [dx, k] in [[-3.0, 0.7], [0.5, 1.0], [4.0, 0.6]] {
                    let l = js::min(SPEED_L, sp * SPEED_K) * k;
                    if l > 2.0 {
                        p.line(dx, tp - l, dx, tp + 3.0, |u: f64| if u > 0.75 { c[6] } else if u > 0.4 { c[4] } else { c[3] }, 1.0);
                    }
                }
            }
            let gl = (t - 0.04) / 0.3;
            p.glowing(self.glow[0], |p| {
                icicle(p, c, jx + 0.5, tp, len, wd, &IcicleOpts { tilt: 0.0, cut: 0.0, white: t >= imp - 0.025 || (SNAP..SNAP + 0.03).contains(&t), glint: if (0.0..=1.0).contains(&gl) { gl } else { -1.0 } });
                if self.snapped && t < SNAP + 0.12 {
                    p.line(-wd / 2.0 - 1.0, ROOT + 1.0, wd / 2.0 + 1.0, ROOT + 1.0, WHITE, 1.0);
                }
            });
            if t < DRIP {
                let s = seg(t, 0.0, DRIP);
                p.dot(0.5, ROOT + len + 1.0, c[6], s);
                if s > 0.6 {
                    p.px(0.5, ROOT + len + 2.0, WHITE);
                }
            }
        }
        p.glowing(self.glow[2], |p| self.panes.draw(p, c));
        self.bits.draw(p);
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Front)));
    }
}
