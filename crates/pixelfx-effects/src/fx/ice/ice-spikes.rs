// The eruption recipe (a frost line racing ahead, each spike punching up white with a spray of shards, a puff
// and a glint, the floor frosting behind) is adapted from Sprite Fusion's open-source ice
// (https://www.spritefusion.com/pixel-art-vfx/ice), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{blade, blade_reach, centroid_reach, end_by, pane_centres, sparkle_r, split_poly, BladeOpts, Pane, PaneEv, Panes};
use pixelfx::core::bounds::{bits, dust, flake, flight, halo_reach, reach, shard, twinkle, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 3.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Ice spikes",
        desc: "A frost line races along the floor and clusters of jagged ice blades burst up behind it in a rising wave, glint, flash white together and shatter into toppling shards.",
        tags: &["ice", "spikes", "ground", "wave", "directional", "magic", "one-shot"],
        canvas: reach!(extent),
        duration: D,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#151a3d", "#212f6b", "#2c58aa", "#3a8bd8", "#62c8f4", "#a6ecff", "#dcfbff", "#ffffff"], "reach": 172, "height": 56, "spacing": 1, "width": 1, "lean": 1, "spray": 1, "break_shards": 1, "wave_glow": 1, "spikes_glow": 1, "debris_glow": 1, "seed": 3 }"##,
        controls: &[
            Control { key: "reach", label: "Wave reach", group: "Wave", help: "How far the frost line runs.", kind: ControlKind::Num { min: 40.0, max: 200.0, step: 1.0 } },
            Control::glow("wave_glow", "Wave"),
            Control { key: "height", label: "Spike height", group: "Spikes", help: "How tall the tallest spikes grow.", kind: ControlKind::Num { min: 20.0, max: 84.0, step: 1.0 } },
            Control { key: "width", label: "Spike width", group: "Spikes", help: "How thick the ice blades are.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "spacing", label: "Spike spacing", group: "Spikes", help: "How far apart the clusters of spikes stand.", kind: ControlKind::Num { min: 0.6, max: 1.6, step: 0.05 } },
            Control { key: "lean", label: "Spike lean", group: "Spikes", help: "How far the blades lean (0 is upright).", kind: ControlKind::Num { min: 0.0, max: 1.6, step: 0.05 } },
            Control::glow("spikes_glow", "Spikes"),
            Control { key: "spray", label: "Eruption spray", group: "Debris", help: "How many shards spray out as each cluster bursts up.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "break_shards", label: "Shatter shards", group: "Debris", help: "How many shards fly when the blades shatter.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control::glow("debris_glow", "Debris"),
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const START: f64 = 0.04;
const RUN: f64 = 0.44;
const SHIMMER: f64 = 0.74;
const TREMBLE: f64 = 1.2;
const FLASH: f64 = 1.36;
const SHATTER: f64 = 1.42;
const MELT: f64 = 1.75;
// the clusters: first and last stand `CLUSTER_X` in from the start and `CLUSTER_END` before the reach, `SPACING` apart;
// a cluster's height jitters by `HEIGHT_JIT`, its blades' width is `W_CLAMP` (scale, least, most) of that
const CLUSTER_X: f64 = 10.0;
const CLUSTER_END: f64 = 2.0;
const SPACING: [f64; 2] = [20.0, 26.0];
const HEIGHT_JIT: [f64; 2] = [0.88, 1.06];
const W_CLAMP: (f64, f64, f64) = (0.36, 5.0, 14.0);
// the three blades: the one behind (offset, height, lean as shares of width and height; its width), the main one (lean),
// the one at the side (offset, height, lean, width)
const BACK_DX: [f64; 2] = [0.35, 0.6];
const BACK_H: [f64; 2] = [0.5, 0.7];
const BACK_LEAN: [f64; 2] = [0.4, 0.6];
const BACK_W: f64 = 0.7;
const MAIN_LEAN: [f64; 2] = [0.2, 0.34];
const SIDE_DX: [f64; 2] = [0.35, 0.55];
const SIDE_H: [f64; 2] = [0.24, 0.4];
const SIDE_LEAN: [f64; 2] = [0.0, 0.12];
const SIDE_W: f64 = 0.55;
// `out_back_s(.., 2.2)` overshoots its end by this much on the way
const GROW_MAX: f64 = 1.16;
// the frost: dots up to `FROST_UP` and down `FROST_DOWN` (scale; least)
const FROST_UP: f64 = 2.6;
const FROST_DOWN: [f64; 2] = [2.0, 4.0];
// the pixels of each light source that can sit within one block of the halo's cells: the frost line, the blades, the
// pieces and glints of the shatter
const WAVE_PX: f64 = 200.0;
const SPIKES_PX: f64 = 800.0;
const DEBRIS_PX: f64 = 200.0;
// the start puff, the streaks and flakes at the head, the vapour at the head: (start across, up, speed, life, size)
type Ranges6 = ([f64; 2], [f64; 2], [f64; 2], [f64; 2], [f64; 2], [f64; 2]);
const START_PUFF: Ranges6 = ([0.0, 6.0], [0.0, 3.0], [10.0, 60.0], [2.0, 12.0], [0.4, 0.7], [2.0, 3.2]);
const STREAK_BACK: [f64; 2] = [4.0, 12.0];
const STREAK_Y: [f64; 2] = [1.0, 3.0];
const STREAK_VX: [f64; 2] = [40.0, 80.0];
const STREAK_VY: [f64; 2] = [0.0, 6.0];
const STREAK_LIFE: [f64; 2] = [0.08, 0.14];
const HEAD_FLAKE_VX: [f64; 2] = [10.0, 50.0];
const HEAD_FLAKE_VY: [f64; 2] = [20.0, 70.0];
const HEAD_FLAKE_LIFE: [f64; 2] = [0.5, 0.9];
const HEAD_PUFF_Y: [f64; 2] = [0.0, 3.0];
const HEAD_PUFF_VX: [f64; 2] = [20.0, 60.0];
const HEAD_PUFF_VY: [f64; 2] = [2.0, 10.0];
const HEAD_PUFF_LIFE: [f64; 2] = [0.4, 0.7];
const HEAD_PUFF_SIZE: [f64; 2] = [1.6, 2.8];
// a cluster bursting up: shards (fan, speed scaled by `0.45 + h / 44`, push, start across, physics, life, size), a
// puff, flakes, a glint and the lights
const ERUPT_FAN: [f64; 2] = [-1.1, 1.0];
const ERUPT_V: [f64; 2] = [60.0, 190.0];
const ERUPT_PUSH: f64 = 25.0;
const ERUPT_X: f64 = 3.0;
const ERUPT_PHYS: (f64, f64, f64) = (0.8, 0.6, 0.3);
const ERUPT_LIFE: [f64; 2] = [0.6, 1.1];
const ERUPT_S: [f64; 2] = [1.2, 3.0];
const BURST_PUFF_VX: [f64; 2] = [-10.0, 40.0];
const BURST_PUFF_VY: [f64; 2] = [2.0, 10.0];
const BURST_PUFF_LIFE: [f64; 2] = [0.5, 0.9];
const BURST_PUFF_SIZE: [f64; 2] = [2.2, 3.4];
const BURST_FLAKE_X: f64 = 4.0;
const BURST_FLAKE_VX: [f64; 2] = [-20.0, 40.0];
const BURST_FLAKE_VY: [f64; 2] = [20.0, 60.0];
const BURST_FLAKE_LIFE: [f64; 2] = [0.6, 1.1];
const BURST_GLINT_VY: f64 = 4.0;
const BURST_GLINT_LIFE: [f64; 2] = [0.3, 0.5];
const BURST_GLINT_SIZE: [f64; 2] = [1.4, 2.6];
const BIG_PUFF_X: f64 = 6.0;
const BIG_PUFF_Y: [f64; 2] = [0.0, 4.0];
const BIG_PUFF_VX: [f64; 2] = [-40.0, 60.0];
const BIG_PUFF_VY: [f64; 2] = [4.0, 16.0];
const BIG_PUFF_LIFE: [f64; 2] = [0.6, 1.0];
const BIG_PUFF_SIZE: [f64; 2] = [3.0, 4.5];
// a glint on a standing blade; the tremble's shards
const GLINT_VY: f64 = 3.0;
const GLINT_LIFE: [f64; 2] = [0.25, 0.5];
const GLINT_SIZE: [f64; 2] = [0.6, 2.0];
const SHAKE_X: f64 = 4.0;
const SHAKE_DOWN: f64 = 0.8;
const SHAKE_VX: f64 = 20.0;
const SHAKE_VY: f64 = 30.0;
const SHAKE_PHYS: (f64, f64, f64) = (0.8, 0.5, 0.3);
const SHAKE_LIFE: [f64; 2] = [0.3, 0.6];
const SHAKE_S: [f64; 2] = [1.0, 1.8];
// the shatter: the pieces (speed across, up scaled by `PANE_LOW + height / 40`, physics, crumble, life), the shards
// off the blade (start across, speed, physics, life, size), and the puff, glint and flakes of each cluster
const PANE_VX: [f64; 2] = [-25.0, 60.0];
const PANE_VY: [f64; 2] = [40.0, 130.0];
const PANE_LOW: f64 = 0.5;
const PANE_PHYS: (f64, f64, f64) = (0.9, 0.6, 0.3);
const PANE_CRUMBLE: [f64; 2] = [0.12, 0.4];
const PANE_BRITTLE: f64 = 2.0;
const PANE_LIFE: [f64; 2] = [1.0, 1.4];
const CHIP_X: f64 = 1.5;
const CHIP_VX: [f64; 2] = [-60.0, 90.0];
const CHIP_VY: [f64; 2] = [60.0, 230.0];
const CHIP_PHYS: (f64, f64, f64) = (0.9, 0.6, 0.3);
const CHIP_LIFE: [f64; 2] = [0.7, 1.3];
const CHIP_S: [f64; 2] = [1.2, 3.2];
const BREAK_PUFF_X: f64 = 6.0;
const BREAK_PUFF_Y: [f64; 2] = [1.0, 8.0];
const BREAK_PUFF_VX: [f64; 2] = [-30.0, 50.0];
const BREAK_PUFF_VY: [f64; 2] = [4.0, 18.0];
const BREAK_PUFF_LIFE: [f64; 2] = [0.6, 1.1];
const BREAK_PUFF_SIZE: [f64; 2] = [2.4, 4.0];
const BREAK_GLINT_VX: f64 = 10.0;
const BREAK_GLINT_VY: [f64; 2] = [6.0, 20.0];
const BREAK_GLINT_LIFE: [f64; 2] = [0.4, 0.8];
const BREAK_GLINT_SIZE: [f64; 2] = [1.0, 2.2];
const BREAK_FLAKE_VX: [f64; 2] = [-30.0, 60.0];
const BREAK_FLAKE_VY: [f64; 2] = [30.0, 90.0];
const BREAK_FLAKE_LIFE: [f64; 2] = [0.9, 1.5];
// what a landing or a crumbling piece sheds: splinters, vapour, a glint
const SPLINTER_X: f64 = 2.0;
const SPLINTER_KEEP: f64 = 0.5;
const SPLINTER_VX: f64 = 45.0;
const SPLINTER_VY: [f64; 2] = [30.0, 100.0];
const SPLINTER_PHYS: (f64, f64, f64) = (0.8, 0.6, 0.35);
const SPLINTER_LIFE: [f64; 2] = [0.4, 0.75];
const SPLINTER_S: [f64; 2] = [1.2, 2.4];
const CRUMBLE_VX: f64 = 12.0;
const CRUMBLE_VY: [f64; 2] = [2.0, 8.0];
const CRUMBLE_LIFE: [f64; 2] = [0.4, 0.7];
const CRUMBLE_SIZE: [f64; 2] = [1.4, 2.2];
const LAND_VX: f64 = 20.0;
const LAND_VY: [f64; 2] = [2.0, 8.0];
const LAND_LIFE: [f64; 2] = [0.4, 0.7];
const LAND_SIZE: [f64; 2] = [1.4, 2.4];
const LAND_GLINT: (f64, [f64; 2], [f64; 2]) = (2.0, [0.2, 0.4], [0.8, 1.6]);
// a glint off any flying bit (rise, life, size); the lights
const WINK: (f64, [f64; 2], [f64; 2]) = (3.0, [0.2, 0.4], [0.6, 1.5]);
const HAZE: f64 = 1.8;

// how tall a cluster stands along the reach (`q` of it): a bump round `ENV.2` of width `ENV.3` on a floor
const ENV: (f64, f64, f64, f64) = (0.28, 0.72, 0.64, 0.3);
fn envelope(q: f64) -> f64 {
    ENV.0 + ENV.1 * js::exp(-js::pow((q - ENV.2) / ENV.3, 2.0))
}
// the clusters are looked at in this many slices along the reach: each stands, bursts and sheds as tall as its
// tallest cluster
const BANDS: usize = 10;

// the blades of every cluster at their tallest, leaning furthest and overshooting as they grow, the frost along the
// reach, the washes of light over the field, the sparkles on the tips, the light the frost, blades and pieces throw,
// and what flies: the head's streaks, flakes and puffs, each cluster's shards, puff, flakes and glints, the tremble's shards, the shatter's pieces (their
// centres flown by the engine, plus a piece's longest reach from its centre) with their splinters, chips, puffs and
// glints, and the twinkles off every bit; the clusters in slices of the reach, as tall as the envelope lets them be
// there; reach, height, width and lean move them
fn extent(o: &Opts) -> Extent {
    let (rch, height, wk, lk) = (o.num("reach"), o.num("height"), o.num("width"), o.num("lean"));
    let (x0, x1) = (CLUSTER_X, rch - CLUSTER_END);
    let frost = Extent::new(4.0, js::round(FROST_UP * 1.0 + 1.0) + 1.0, rch + 2.0, FROST_DOWN[0] + FROST_DOWN[1] + 1.0);
    let mut e = frost;
    // the washes of light the shatter throws over the field have no source drawn there: raw lights at the spikes' strength
    if o.num("spikes_glow") > 0.0 {
        for i in 0..5 {
            e = e.union(reach(rch * (i as f64 + 0.5) / 5.0, -18.0, 40.0));
        }
    }
    // the head
    let sx = START_PUFF;
    let start = Fly::at(0.0, 0.0, sx.4[1]).x(sx.0[0], sx.0[1]).y(-sx.1[1], -sx.1[0]).speed(sx.2, [-sx.3[1], -sx.3[0]]);
    e = e.union(dust(&start, sx.5[1] * HAZE));
    let streak = Fly::at(0.0, 0.0, STREAK_LIFE[1]).x(-STREAK_BACK[1], rch - 1.0 - STREAK_BACK[0]).y(-STREAK_Y[1], -STREAK_Y[0]).speed(STREAK_VX, [-STREAK_VY[1], -STREAK_VY[0]]);
    let streaks = flight(&streak, 0.0, -3.0).grow(8.0);
    e = e.union(streaks);
    let head = |life: f64| Fly::at(0.0, 0.0, life).x(0.0, rch - 1.0);
    let hf = head(HEAD_FLAKE_LIFE[1]).y(-1.0, -1.0).speed(HEAD_FLAKE_VX, [-HEAD_FLAKE_VY[1], -HEAD_FLAKE_VY[0]]);
    e = e.union(flake(&hf));
    let hp = head(HEAD_PUFF_LIFE[1]).y(-HEAD_PUFF_Y[1], -HEAD_PUFF_Y[0]).speed(HEAD_PUFF_VX, [-HEAD_PUFF_VY[1], -HEAD_PUFF_VY[0]]);
    e = e.union(dust(&hp, HEAD_PUFF_SIZE[1] * HAZE));
    let mut debris = Extent::ZERO;
    let (mut spikes, mut pieces_lit) = (Extent::ZERO, Extent::ZERO);
    for band in 0..BANDS {
        let (xa, xb) = (x0 + (x1 - x0) * band as f64 / BANDS as f64, x0 + (x1 - x0) * (band + 1) as f64 / BANDS as f64);
        let (qa, qb) = (xa / rch, xb / rch);
        let peak = if qa <= ENV.2 && ENV.2 <= qb { 1.0 } else { envelope(qa).max(envelope(qb)) };
        let hmax = height * peak * HEIGHT_JIT[1];
        let w = clamp(hmax * W_CLAMP.0, W_CLAMP.1, W_CLAMP.2) * wk;
        // base and tip positions: the blades stand within `w` of the cluster, lean up to `lean` further, 1 px of tremble
        let lean_hi = BACK_LEAN[1] * hmax * lk * GROW_MAX;
        let lean_lo = -SIDE_LEAN[1] * hmax * lk * GROW_MAX;
        let (bx0, bx1) = (xa - SIDE_DX[1] * w, xb + BACK_DX[1] * w);
        let blades = blade_reach(bx0 + lean_lo - 1.0, 0.0, bx1 + lean_hi + 1.0, -hmax * GROW_MAX, w);
        e = e.union(blades);
        spikes = spikes.union(blades);
        let (lx0, lx1) = (xa, xb + MAIN_LEAN[1] * hmax * lk);
        for lx in [lx0, lx1] {
            let tip = reach(lx, -hmax, sparkle_r(6.0));
            e = e.union(tip);
            spikes = spikes.union(tip);
        }
        // each cluster's burst
        let k = 0.45 + hmax / 44.0;
        let cl = |life: f64, pad: f64| Fly::at(0.0, 0.0, life).x(xa - pad, xb + pad);
        let erupt = cl(ERUPT_LIFE[1], ERUPT_X).y(-1.0, -1.0).polar([-PI / 2.0 + ERUPT_FAN[0], -PI / 2.0 + ERUPT_FAN[1]], [ERUPT_V[0] * 0.45, ERUPT_V[1] * k]).push([ERUPT_PUSH; 2], [0.0; 2]);
        debris = debris.union(shard(&erupt, ERUPT_PHYS.0, ERUPT_PHYS.1, ERUPT_PHYS.2, ERUPT_S[1]));
        let pk = 0.6 + hmax / 60.0;
        let puff = cl(BURST_PUFF_LIFE[1], 0.0).y(-1.0, -1.0).speed(BURST_PUFF_VX, [-BURST_PUFF_VY[1], -BURST_PUFF_VY[0]]);
        e = e.union(dust(&puff, BURST_PUFF_SIZE[1] * pk * HAZE));
        let flakes = cl(BURST_FLAKE_LIFE[1], BURST_FLAKE_X).y(-hmax * 0.5, -2.0).speed(BURST_FLAKE_VX, [-BURST_FLAKE_VY[1], -BURST_FLAKE_VY[0]]);
        e = e.union(flake(&flakes));
        let glint = Fly::at(0.0, 0.0, BURST_GLINT_LIFE[1]).x(lx0, lx1).y(-hmax * 0.96, -hmax * 0.96).speed([0.0; 2], [-BURST_GLINT_VY; 2]);
        let wink = twinkle(&glint, BURST_GLINT_SIZE[1]);
        e = e.union(wink);
        pieces_lit = pieces_lit.union(wink);
        let big = cl(BIG_PUFF_LIFE[1], BIG_PUFF_X).y(-BIG_PUFF_Y[1], -BIG_PUFF_Y[0]).speed(BIG_PUFF_VX, [-BIG_PUFF_VY[1], -BIG_PUFF_VY[0]]);
        e = e.union(dust(&big, BIG_PUFF_SIZE[1] * HAZE));
        let shake = cl(SHAKE_LIFE[1], SHAKE_X).y(-hmax * SHAKE_DOWN, -4.0).speed([-SHAKE_VX, SHAKE_VX], [-SHAKE_VY, 0.0]);
        debris = debris.union(shard(&shake, SHAKE_PHYS.0, SHAKE_PHYS.1, SHAKE_PHYS.2, SHAKE_S[1]));
        let glint = Fly::at(0.0, 0.0, GLINT_LIFE[1]).speed([0.0; 2], [-GLINT_VY; 2]);
        e = e.union(blades.plus(twinkle(&glint, GLINT_SIZE[1])));
        // the shatter
        let flung = cl(BREAK_PUFF_LIFE[1], BREAK_PUFF_X).y(-hmax, -1.0);
        let bp = flung.speed(BREAK_PUFF_VX, [-BREAK_PUFF_VY[1], -BREAK_PUFF_VY[0]]);
        e = e.union(dust(&bp, BREAK_PUFF_SIZE[1] * (0.7 + hmax / 60.0) * HAZE));
        let bg = cl(BREAK_GLINT_LIFE[1], BREAK_PUFF_X).y(-hmax, -4.0).speed([-BREAK_GLINT_VX, BREAK_GLINT_VX], [-BREAK_GLINT_VY[1], -BREAK_GLINT_VY[0]]);
        let wink = twinkle(&bg, BREAK_GLINT_SIZE[1]);
        e = e.union(wink);
        pieces_lit = pieces_lit.union(wink);
        let bf = cl(BREAK_FLAKE_LIFE[1], BREAK_PUFF_X).y(-hmax, -4.0).speed(BREAK_FLAKE_VX, [-BREAK_FLAKE_VY[1], -BREAK_FLAKE_VY[0]]);
        e = e.union(flake(&bf));
        let chip = Fly::at(0.0, 0.0, CHIP_LIFE[1]).x(bx0 - CHIP_X, bx1 + lean_hi + CHIP_X).y(-hmax, 0.0).speed(CHIP_VX, [-CHIP_VY[1], -CHIP_VY[0]]);
        let (cg, cd, cb) = CHIP_PHYS;
        debris = debris.union(shard(&chip, cg, cd, cb, CHIP_S[1])).union(bits(B::CHUNK, &chip, cg, cd, cb, CHIP_S[1], CHIP_S[1].ceil() + 2.0));
        // the pieces: an upper bound on how big one gets is the blade cut at 0.4, then 0.72 (a blade under 22 is cut once)
        let len = js::hypot(hmax, lean_hi);
        let piece = js::max(0.4 * len, 0.6 * js::min(len, 22.0 * js::hypot(1.0, BACK_LEAN[1] * lk)));
        let launch = Fly::at(0.0, 0.0, PANE_LIFE[1]).x(bx0 + lean_lo, bx1 + lean_hi).y(-hmax, 0.0).speed(PANE_VX, [-PANE_VY[1] * (PANE_LOW + 1.0), -PANE_VY[0] * PANE_LOW]);
        let shed = |pvx: f64| {
            let k = pvx * SPLINTER_KEEP;
            shard(&Fly::at(0.0, -1.0, SPLINTER_LIFE[1]).x(-SPLINTER_X, SPLINTER_X).speed([k - SPLINTER_VX, k + SPLINTER_VX], [-SPLINTER_VY[1], -SPLINTER_VY[0]]), SPLINTER_PHYS.0, SPLINTER_PHYS.1, SPLINTER_PHYS.2, SPLINTER_S[1])
        };
        let (centres, events, splinters) = pane_centres(&launch, PANE_PHYS, 0.0, Some(PANE_CRUMBLE[1]), PANE_BRITTLE, shed);
        let lit = centres.grow(centroid_reach(js::hypot(piece, w)) + 1.0);
        e = e.union(lit);
        pieces_lit = pieces_lit.union(lit);
        debris = debris.union(splinters);
        let crumble = Fly::at(0.0, -1.0, CRUMBLE_LIFE[1]).speed([-CRUMBLE_VX, CRUMBLE_VX], [-CRUMBLE_VY[1], -CRUMBLE_VY[0]]);
        e = e.union(events.plus(dust(&crumble, CRUMBLE_SIZE[1] * HAZE)));
        let land = Fly::at(0.0, -1.0, LAND_LIFE[1]).speed([-LAND_VX, LAND_VX], [-LAND_VY[1], -LAND_VY[0]]);
        e = e.union(events.plus(dust(&land, LAND_SIZE[1] * HAZE)));
        let lg = Fly::at(0.0, -LAND_GLINT.0, LAND_GLINT.1[1]).speed([0.0; 2], [-5.0; 2]);
        let wink = events.plus(twinkle(&lg, LAND_GLINT.2[1]));
        e = e.union(wink);
        pieces_lit = pieces_lit.union(wink);
    }
    e = e.union(debris);
    let wink = Fly::at(0.0, -1.0, WINK.1[1]).speed([0.0; 2], [-WINK.0; 2]);
    let winks = debris.plus(twinkle(&wink, WINK.2[1]));
    e = e.union(winks);
    e = e.union(halo_reach(frost.union(streaks), WAVE_PX, o.num("wave_glow")));
    e = e.union(halo_reach(spikes, SPIKES_PX, o.num("spikes_glow")));
    e.union(halo_reach(pieces_lit.union(winks), DEBRIS_PX, o.num("debris_glow")))
}

struct BladeDef {
    dx: f64,
    h: f64,
    w: f64,
    lean: f64,
    back: bool,
    delay: f64,
    jag: f64,
    main: bool,
}
struct Cluster {
    x: f64,
    q: f64,
    h: f64,
    blades: Vec<BladeDef>,
    t0: f64,
    up: bool,
}
impl Cluster {
    fn main(&self) -> &BladeDef {
        &self.blades[1]
    }
}
struct BladePose {
    g: f64,
    x: f64,
    tx: f64,
    ty: f64,
    white: bool,
}

#[allow(clippy::too_many_arguments)]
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

struct Spikes {
    c: Vec<u32>,
    r: Rng,
    reach: f64,
    ps: Particles,
    bits: Bits,
    lights: Lights,
    glow: [f64; 3],
    panes: Panes,
    clusters: Vec<Cluster>,
    crest: usize,
    t: f64,
    broke: bool,
    trembled: bool,
    spray: f64,
    debris: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let reach = o.num("reach");
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[7], c[6], c[5], c[4]]), haze: Some(c[5]), ..Default::default() });
    let glow = [o.num("wave_glow"), o.num("spikes_glow"), o.num("debris_glow")];
    // the head's streaks are the wave's, the glints and the haze the debris'
    ps.glow[P::STREAK as usize] = glow[0];
    ps.glow[P::STAR as usize] = glow[2];
    ps.glow[P::VAPOUR as usize] = glow[2];
    let bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    let panes = Panes::new(Some(Box::new(|_| 0.0)));
    let env = envelope;
    let reached_at = |x: f64| START + RUN * (1.0 - js::pow(1.0 - clamp01(x / reach), 1.0 / 1.7));
    let mut clusters = Vec::new();
    let height = o.num("height");
    let (spacing, wk, lk) = (o.num("spacing"), o.num("width"), o.num("lean"));
    let mut x = CLUSTER_X;
    while x < reach - CLUSTER_END {
        let q = x / reach;
        let hh = height * env(q) * r.range(HEIGHT_JIT[0], HEIGHT_JIT[1]);
        let w = clamp(hh * W_CLAMP.0, W_CLAMP.1, W_CLAMP.2) * wk;
        let lean = hh * r.range(MAIN_LEAN[0], MAIN_LEAN[1]) * lk;
        let mut list = Vec::new();
        list.push(BladeDef {
            dx: w * r.range(BACK_DX[0], BACK_DX[1]),
            h: hh * r.range(BACK_H[0], BACK_H[1]),
            w: w * BACK_W,
            lean: hh * r.range(BACK_LEAN[0], BACK_LEAN[1]) * lk,
            back: true,
            delay: r.range(0.02, 0.05),
            jag: if r.chance(0.5) { r.range(0.35, 0.6) } else { -1.0 },
            main: false,
        });
        list.push(BladeDef { dx: 0.0, h: hh, w, lean, back: false, delay: 0.0, jag: if r.chance(0.7) { r.range(0.32, 0.58) } else { -1.0 }, main: true });
        if hh > 14.0 {
            list.push(BladeDef {
                dx: -w * r.range(SIDE_DX[0], SIDE_DX[1]),
                h: hh * r.range(SIDE_H[0], SIDE_H[1]),
                w: w * SIDE_W,
                lean: -hh * r.range(SIDE_LEAN[0], SIDE_LEAN[1]) * lk,
                back: false,
                delay: r.range(0.03, 0.07),
                jag: -1.0,
                main: false,
            });
        }
        clusters.push(Cluster { x, q, h: hh, blades: list, t0: reached_at(x) + 0.012, up: false });
        x += r.range(SPACING[0], SPACING[1]) * spacing;
    }
    let mut crest = 0;
    for (i, cl) in clusters.iter().enumerate() {
        if cl.h > clusters[crest].h {
            crest = i;
        }
    }
    Box::new(Spikes { c, r, reach, ps, bits, lights: Lights::new(), glow, panes, clusters, crest, t: 0.0, broke: false, trembled: false, spray: o.num("spray"), debris: o.num("break_shards") })
}

fn pose(t: f64, c: &Cluster, b: &BladeDef) -> BladePose {
    let g = ease::out_back_s(clamp01((t - c.t0 - b.delay) / 0.09), 2.2);
    let x = c.x + b.dx;
    BladePose { g, x, tx: x + b.lean * g, ty: -b.h * g, white: t - c.t0 - b.delay < 0.03 || (FLASH..SHATTER).contains(&t) }
}

impl Spikes {
    fn front(&self, t: f64) -> f64 {
        self.reach * (1.0 - js::pow(1.0 - seg(t, START, START + RUN), 1.7))
    }
    fn reached_at(&self, x: f64) -> f64 {
        START + RUN * (1.0 - js::pow(1.0 - clamp01(x / self.reach), 1.0 / 1.7))
    }
    fn draw_clusters(&self, p: &mut Painter) {
        let (t, c) = (self.t, &self.c);
        if t >= SHATTER {
            return;
        }
        for pass in 0..3 {
            for cl in &self.clusters {
                if t < cl.t0 {
                    continue;
                }
                let jx = if (TREMBLE..FLASH).contains(&t) { if ((t * 40.0).floor() + js::round(cl.x)) % 2.0 != 0.0 { 1.0 } else { 0.0 } } else { 0.0 };
                for b in &cl.blades {
                    if (pass == 0) != b.back || (pass == 1) != b.main {
                        continue;
                    }
                    let s = pose(t, cl, b);
                    if s.g <= 0.0 {
                        continue;
                    }
                    let gl = (t - SHIMMER - cl.q * 0.34) / 0.2;
                    p.glowing(self.glow[1], |p| blade(p, s.x + jx, 0.0, s.tx + jx, s.ty, b.w, c, &BladeOpts { white: s.white, jag: b.jag, dim: if b.back { 1.0 } else { 0.0 }, glint: if (0.0..=1.0).contains(&gl) { gl } else { -1.0 }, ..BladeOpts::default() }));
                }
            }
        }
    }
    fn draw_frost(&self, p: &mut Painter) {
        let (t, c, reach) = (self.t, &self.c, self.reach);
        let fr = self.front(t);
        let mut x = -3.0;
        while x <= js::min(fr, reach + 6.0) {
            let q = clamp01(x / reach);
            let age = t - self.reached_at(js::max(0.0, x));
            let a = 1.0 - smooth(MELT + q * 0.35, MELT + q * 0.35 + 0.6, t);
            if a <= 0.0 || age < 0.0 {
                x += 1.0;
                continue;
            }
            let h = rand!(x, 17);
            let grow = smooth(0.0, 0.3, age);
            let head = fr - x < 3.0 && fr < reach;
            p.dot(x, 0.0, if head || age < 0.06 || h < 0.3 { WHITE } else { c[6] }, a);
            let l = if h < 0.45 { js::round(grow * (1.0 + rand!(x, 5) * FROST_UP)) } else { 0.0 };
            let mut j = 1.0;
            while j <= l {
                p.dot(x, -j, if j == l { WHITE } else { c[5] }, a);
                j += 1.0;
            }
            if l > 1.0 && rand!(x, 9) < 0.5 {
                p.dot(x + 1.0, -l + 1.0, c[6], a);
            }
            let dd = grow * (FROST_DOWN[0] + rand!(x, 11) * FROST_DOWN[1]) * (1.0 - q * 0.3);
            let mut j = 1.0;
            while j <= dd {
                p.dot(x, j, if rand!(x * 31.0 + j, 7) < 0.06 { WHITE } else if j < 2.0 { c[5] } else if j < 4.0 { c[4] } else { c[3] }, a * (1.1 - j / (dd + 1.0)));
                j += 1.0;
            }
            if head {
                p.dot(x, -1.0, WHITE, 1.0);
            }
            x += 1.0;
        }
    }
    fn break_blade(&mut self, ci: usize, bi: usize) {
        let t = self.t;
        let (c, r) = (&self.c, &self.r);
        let cl = &self.clusters[ci];
        let b = &cl.blades[bi];
        let s = pose(t, cl, b);
        let ax = s.tx - s.x;
        let ay = s.ty;
        let hl = js::hypot(ax, ay);
        let l = if hl != 0.0 && !hl.is_nan() { hl } else { 1.0 };
        let nx = -ay / l;
        let ny = ax / l;
        let hw = b.w / 2.0;
        let tri = vec![[s.x - nx * hw, -ny * hw], [s.tx, s.ty], [s.x + nx * hw, ny * hw]];
        let ang = js::atan2(ay, ax) + PI / 2.0;
        let mut parts = vec![tri];
        if b.h > 9.0 {
            parts = parts.iter().flat_map(|poly| split_poly(poly, s.x + ax * 0.4, ay * 0.4, ang)).collect();
        }
        if b.h > 22.0 {
            parts = parts
                .into_iter()
                .flat_map(|poly| if poly.iter().any(|&[_, y]| y < ay * 0.5) { split_poly(&poly, s.x + ax * 0.72, ay * 0.72, ang) } else { vec![poly] })
                .collect();
        }
        for part in &parts {
            let (mut mx, mut my) = (0.0, 0.0);
            for &[x, y] in part {
                mx += x;
                my += y;
            }
            mx /= part.len() as f64;
            my /= part.len() as f64;
            let up = clamp01(-my / 40.0);
            self.panes.add(Pane {
                pts: part.iter().map(|&[x, y]| [x - mx, y - my]).collect(),
                x: mx,
                y: my,
                vx: r.range(PANE_VX[0], PANE_VX[1]),
                vy: -r.range(PANE_VY[0], PANE_VY[1]) * (PANE_LOW + up),
                a: 0.0,
                va: r.range(-8.0, 8.0),
                f: r.range(-0.7, 0.7),
                vf: r.range(-6.0, 6.0),
                lit: if b.back { 0.45 } else { 0.75 },
                g: PANE_PHYS.0,
                drag: PANE_PHYS.1,
                bounce: PANE_PHYS.2,
                solid: true,
                ridge: Some(js::atan2(ay, ax)),
                brittle: if b.h > 30.0 { PANE_BRITTLE } else { 1.0 },
                crumble: Some(r.range(PANE_CRUMBLE[0], PANE_CRUMBLE[1])),
                life: r.range(PANE_LIFE[0], PANE_LIFE[1]),
                ..Pane::DEFAULT
            });
        }
        let n = (2.0 + b.h / 7.0) * self.debris;
        let mut i = 0.0;
        while i < n {
            let u = r.next();
            self.bits.add(Bit {
                kind: if r.chance(0.15) { B::CHUNK } else { B::SHARD },
                x: s.x + ax * u + r.range(-CHIP_X, CHIP_X),
                y: ay * u,
                vx: r.range(CHIP_VX[0], CHIP_VX[1]),
                vy: -r.range(CHIP_VY[0], CHIP_VY[1]),
                g: CHIP_PHYS.0,
                drag: CHIP_PHYS.1,
                bounce: CHIP_PHYS.2,
                life: r.range(CHIP_LIFE[0], CHIP_LIFE[1]),
                a: r.range(0.0, TAU),
                va: r.range(-20.0, 20.0),
                s: r.range(CHIP_S[0], CHIP_S[1]),
                c: c[r.int(4.0, 7.0) as usize],
                ramp: Some(vec![c[1], c[3], c[4], c[6], c[7]]),
                ..Bit::default()
            });
            i += 1.0;
        }
    }
}

impl Sim for Spikes {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (reach, spray) = (self.reach, self.spray);
        {
            let (c, r) = (&self.c, &self.r);
            let ps = &mut self.ps;
            let bits = &mut self.bits;
            if t - dt <= START && t > START {
                for _ in 0..4 {
                    ps.spawn(P::VAPOUR, r.range(START_PUFF.0[0], START_PUFF.0[1]), -r.range(START_PUFF.1[0], START_PUFF.1[1]), r.range(START_PUFF.2[0], START_PUFF.2[1]), -r.range(START_PUFF.3[0], START_PUFF.3[1]), r.range(START_PUFF.4[0], START_PUFF.4[1]), c[6], r.range(START_PUFF.5[0], START_PUFF.5[1]), 0.0, 0);
                }
            }
            let fr = reach * (1.0 - js::pow(1.0 - seg(t, START, START + RUN), 1.7));
            if t > START && fr < reach - 1.0 {
                if r.chance(0.5) {
                    ps.spawn(P::STREAK, fr - r.range(STREAK_BACK[0], STREAK_BACK[1]), -r.range(STREAK_Y[0], STREAK_Y[1]), r.range(STREAK_VX[0], STREAK_VX[1]), -r.range(STREAK_VY[0], STREAK_VY[1]), r.range(STREAK_LIFE[0], STREAK_LIFE[1]), if r.chance(0.5) { c[6] } else { WHITE }, 1.0, 0.0, 0);
                }
                if r.chance(0.3) {
                    ps.spawn(P::FLAKE, fr, -1.0, r.range(HEAD_FLAKE_VX[0], HEAD_FLAKE_VX[1]), -r.range(HEAD_FLAKE_VY[0], HEAD_FLAKE_VY[1]), r.range(HEAD_FLAKE_LIFE[0], HEAD_FLAKE_LIFE[1]), if r.chance(0.5) { WHITE } else { c[6] }, r.range(0.5, 1.2), 0.0, 0);
                }
                if r.chance(0.12) {
                    ps.spawn(P::VAPOUR, fr, -r.range(HEAD_PUFF_Y[0], HEAD_PUFF_Y[1]), r.range(HEAD_PUFF_VX[0], HEAD_PUFF_VX[1]), -r.range(HEAD_PUFF_VY[0], HEAD_PUFF_VY[1]), r.range(HEAD_PUFF_LIFE[0], HEAD_PUFF_LIFE[1]), c[6], r.range(HEAD_PUFF_SIZE[0], HEAD_PUFF_SIZE[1]), 0.0, 0);
                }
            }
            for (ci, cl) in self.clusters.iter_mut().enumerate() {
                if cl.up || t < cl.t0 {
                    continue;
                }
                cl.up = true;
                let big = ci == self.crest;
                let n = (3.0 + js::round(cl.h / 8.0)) * spray;
                let mut i = 0.0;
                while i < n {
                    let a = -PI / 2.0 + r.range(ERUPT_FAN[0], ERUPT_FAN[1]);
                    let sp = r.range(ERUPT_V[0], ERUPT_V[1]) * (0.45 + cl.h / 44.0);
                    bits.add(Bit {
                        kind: B::SHARD,
                        x: cl.x + r.range(-ERUPT_X, ERUPT_X),
                        y: -1.0,
                        vx: js::cos(a) * sp + ERUPT_PUSH,
                        vy: js::sin(a) * sp,
                        g: ERUPT_PHYS.0,
                        drag: ERUPT_PHYS.1,
                        bounce: ERUPT_PHYS.2,
                        life: r.range(ERUPT_LIFE[0], ERUPT_LIFE[1]),
                        a: r.range(0.0, TAU),
                        va: r.range(-18.0, 18.0),
                        s: r.range(ERUPT_S[0], ERUPT_S[1]),
                        c: c[r.int(5.0, 7.0) as usize],
                        ..Bit::default()
                    });
                    i += 1.0;
                }
                ps.spawn(P::VAPOUR, cl.x, -1.0, r.range(BURST_PUFF_VX[0], BURST_PUFF_VX[1]), -r.range(BURST_PUFF_VY[0], BURST_PUFF_VY[1]), r.range(BURST_PUFF_LIFE[0], BURST_PUFF_LIFE[1]), c[6], r.range(BURST_PUFF_SIZE[0], BURST_PUFF_SIZE[1]) * (0.6 + cl.h / 60.0), 0.0, 0);
                for _ in 0..2 {
                    ps.spawn(P::FLAKE, cl.x + r.range(-BURST_FLAKE_X, BURST_FLAKE_X), -r.range(2.0, cl.h * 0.5), r.range(BURST_FLAKE_VX[0], BURST_FLAKE_VX[1]), -r.range(BURST_FLAKE_VY[0], BURST_FLAKE_VY[1]), r.range(BURST_FLAKE_LIFE[0], BURST_FLAKE_LIFE[1]), if r.chance(0.5) { WHITE } else { c[6] }, r.range(0.5, 1.3), 0.0, 0);
                }
                if cl.h > 16.0 {
                    ps.spawn(P::STAR, cl.x + cl.main().lean, -cl.h * 0.96, 0.0, -BURST_GLINT_VY, r.range(BURST_GLINT_LIFE[0], BURST_GLINT_LIFE[1]), WHITE, r.range(BURST_GLINT_SIZE[0], BURST_GLINT_SIZE[1]), 0.08, 0);
                }
                if big {
                    for _ in 0..4 {
                        ps.spawn(P::VAPOUR, cl.x + r.range(-BIG_PUFF_X, BIG_PUFF_X), -r.range(BIG_PUFF_Y[0], BIG_PUFF_Y[1]), r.range(BIG_PUFF_VX[0], BIG_PUFF_VX[1]), -r.range(BIG_PUFF_VY[0], BIG_PUFF_VY[1]), r.range(BIG_PUFF_LIFE[0], BIG_PUFF_LIFE[1]), c[6], r.range(BIG_PUFF_SIZE[0], BIG_PUFF_SIZE[1]), 0.0, 0);
                    }
                }
            }
            if t > START + RUN && t < TREMBLE && r.chance(0.09) {
                let cl = &self.clusters[r.pick_index(self.clusters.len())];
                let b = &cl.blades[r.pick_index(cl.blades.len())];
                let s = pose(t, cl, b);
                let u = r.range(0.3, 0.95);
                ps.spawn(P::STAR, s.x + (s.tx - s.x) * u, s.ty * u, 0.0, -GLINT_VY, r.range(GLINT_LIFE[0], GLINT_LIFE[1]), if r.chance(0.6) { WHITE } else { c[6] }, r.range(GLINT_SIZE[0], GLINT_SIZE[1]), 0.0, 0);
            }
            if !self.trembled && t >= TREMBLE {
                self.trembled = true;
                for cl in &self.clusters {
                    for _ in 0..2 {
                        bits.add(Bit {
                            kind: B::SHARD,
                            x: cl.x + r.range(-SHAKE_X, SHAKE_X),
                            y: -r.range(4.0, cl.h * SHAKE_DOWN),
                            vx: r.range(-SHAKE_VX, SHAKE_VX),
                            vy: -r.range(0.0, SHAKE_VY),
                            g: SHAKE_PHYS.0,
                            drag: SHAKE_PHYS.1,
                            bounce: SHAKE_PHYS.2,
                            life: r.range(SHAKE_LIFE[0], SHAKE_LIFE[1]),
                            a: r.range(0.0, TAU),
                            va: r.range(-18.0, 18.0),
                            s: r.range(SHAKE_S[0], SHAKE_S[1]),
                            c: c[r.int(5.0, 7.0) as usize],
                            ..Bit::default()
                        });
                    }
                }
            }
        }
        if !self.broke && t >= SHATTER {
            self.broke = true;
            for ci in 0..self.clusters.len() {
                for bi in 0..self.clusters[ci].blades.len() {
                    self.break_blade(ci, bi);
                }
                let (c, r) = (&self.c, &self.r);
                let cl = &self.clusters[ci];
                let ps = &mut self.ps;
                for _ in 0..2 {
                    ps.spawn(P::VAPOUR, cl.x + r.range(-BREAK_PUFF_X, BREAK_PUFF_X), -r.range(BREAK_PUFF_Y[0], BREAK_PUFF_Y[1]), r.range(BREAK_PUFF_VX[0], BREAK_PUFF_VX[1]), -r.range(BREAK_PUFF_VY[0], BREAK_PUFF_VY[1]), r.range(BREAK_PUFF_LIFE[0], BREAK_PUFF_LIFE[1]), c[6], r.range(BREAK_PUFF_SIZE[0], BREAK_PUFF_SIZE[1]) * (0.7 + cl.h / 60.0), 0.0, 0);
                }
                if r.chance(0.7) {
                    ps.spawn(P::STAR, cl.x + r.range(-BREAK_PUFF_X, BREAK_PUFF_X), -r.range(4.0, cl.h), r.range(-BREAK_GLINT_VX, BREAK_GLINT_VX), -r.range(BREAK_GLINT_VY[0], BREAK_GLINT_VY[1]), r.range(BREAK_GLINT_LIFE[0], BREAK_GLINT_LIFE[1]), if r.chance(0.5) { WHITE } else { c[6] }, r.range(BREAK_GLINT_SIZE[0], BREAK_GLINT_SIZE[1]), 0.0, 0);
                }
                for _ in 0..2 {
                    ps.spawn(P::FLAKE, cl.x + r.range(-BREAK_PUFF_X, BREAK_PUFF_X), -r.range(4.0, cl.h), r.range(BREAK_FLAKE_VX[0], BREAK_FLAKE_VX[1]), -r.range(BREAK_FLAKE_VY[0], BREAK_FLAKE_VY[1]), r.range(BREAK_FLAKE_LIFE[0], BREAK_FLAKE_LIFE[1]), if r.chance(0.6) { WHITE } else { c[6] }, r.range(0.5, 1.5), 0.0, 0);
                }
            }
            for i in 0..5 {
                self.lights.add((reach * (i as f64 + 0.5)) / 5.0, -18.0, 40.0, self.c[4], 0.4 * self.glow[1], 0.5);
            }
        }
        let (c, r) = (&self.c, &self.r);
        let ps = &mut self.ps;
        let bits = &mut self.bits;
        if self.broke && t < SHATTER + 0.8 && r.chance(0.1) && !bits.list.is_empty() {
            let b = &bits.list[r.pick_index(bits.list.len())];
            let (bx, by) = (b.x, b.y);
            ps.spawn(P::STAR, bx, by - 1.0, 0.0, -WINK.0, r.range(WINK.1[0], WINK.1[1]), if r.chance(0.5) { WHITE } else { c[6] }, r.range(WINK.2[0], WINK.2[1]), 0.0, 0);
        }
        ps.update(dt);
        bits.update(dt);
        self.panes.update(dt, |q, ev| match ev {
            PaneEv::Crumble => {
                splinter(bits, r, c, q.x, 0.0, 0.0, 3);
                ps.spawn(P::VAPOUR, q.x, -1.0, r.range(-CRUMBLE_VX, CRUMBLE_VX), -r.range(CRUMBLE_VY[0], CRUMBLE_VY[1]), r.range(CRUMBLE_LIFE[0], CRUMBLE_LIFE[1]), c[6], r.range(CRUMBLE_SIZE[0], CRUMBLE_SIZE[1]), 0.0, 0);
            }
            PaneEv::Land { x, y, v } => {
                if v < 110.0 {
                    return;
                }
                ps.spawn(P::VAPOUR, x, y - 1.0, r.range(-LAND_VX, LAND_VX), -r.range(LAND_VY[0], LAND_VY[1]), r.range(LAND_LIFE[0], LAND_LIFE[1]), c[6], r.range(LAND_SIZE[0], LAND_SIZE[1]), 0.0, 0);
                splinter(bits, r, c, x, y, q.vx, 3);
                if r.chance(0.3) {
                    ps.spawn(P::STAR, x, y - LAND_GLINT.0, 0.0, -5.0, r.range(LAND_GLINT.1[0], LAND_GLINT.1[1]), WHITE, r.range(LAND_GLINT.2[0], LAND_GLINT.2[1]), 0.0, 0);
                }
            }
            PaneEv::Skid { .. } => {}
        });
        self.lights.update(dt);
        end_by(t, D, &mut [ps, bits, &mut self.panes]);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        p.glowing(self.glow[0], |p| self.draw_frost(p));
        p.on(Layer::Base);
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Back)));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c) = (self.t, &self.c);
        self.draw_clusters(p);
        if (FLASH..SHATTER + 0.1).contains(&t) {
            p.glowing(self.glow[1], |p| {
                for cl in &self.clusters {
                    sparkle(p, cl.x + cl.main().lean, -cl.h, 6.0 * (1.0 - clamp01((t - FLASH) / 0.16)), c[6], c[4], 0.0);
                }
            });
        }
        p.glowing(self.glow[2], |p| self.panes.draw(p, c));
        self.bits.draw(p);
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Front)));
        self.lights.draw(p);
    }
}
