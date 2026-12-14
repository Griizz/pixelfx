// The crack-and-burst recipe (cracks walking out from the point of impact, a white frame, the ice flung apart
// as shards with ice dust and glints) is adapted from Sprite Fusion's open-source ice
// (https://www.spritefusion.com/pixel-art-vfx/ice), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{centroid, centroid_reach, draw_fractures, end_by, fractures, in_poly, pane_centres, sparkle_r, split_poly, DrawFracOpts, FracOpts, Pane, PaneEv, Panes};
use pixelfx::core::bounds::{bits, dust, flake, halo_reach, reach, shard, spark, twinkle, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 2.8;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Ice shatter",
        desc: "A block of ice takes a hit from the left: it jolts, cracks race over its faces, it flashes white and bursts into chunks that tumble, bounce and skid off in a roll of ice dust.",
        tags: &["ice", "shatter", "break", "destroy", "impact", "directional", "one-shot"],
        canvas: reach!(extent),
        duration: D,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{ "palette": ["#151a3d", "#212f6b", "#2c58aa", "#3a8bd8", "#62c8f4", "#a6ecff", "#dcfbff", "#ffffff"], "chunk_size": 1, "force": 1, "shards": 46, "dust": 9, "flurry": 16, "glints": 7, "hit_sparks": 12, "cracks": 4, "long_cracks": 6, "bubbles": 5, "block_glow": 1, "cracks_glow": 1, "sparks_glow": 1, "debris_glow": 1, "seed": 6 }"##,
        controls: &[
            Control { key: "chunk_size", label: "Chunk size", group: "Block", help: "How big the large chunks are when the block bursts (bigger means fewer).", kind: ControlKind::Num { min: 0.4, max: 2.0, step: 0.05 } },
            Control { key: "force", label: "Burst force", group: "Block", help: "How hard the chunks and shards are flung.", kind: ControlKind::Num { min: 0.5, max: 1.2, step: 0.05 } },
            Control::glow("block_glow", "Block"),
            Control { key: "cracks", label: "Impact cracks", group: "Cracks", help: "Short cracks around the point of impact.", kind: ControlKind::Count { min: 1, max: 8 } },
            Control { key: "long_cracks", label: "Long cracks", group: "Cracks", help: "Long cracks racing across the faces.", kind: ControlKind::Count { min: 1, max: 10 } },
            Control { key: "bubbles", label: "Air bubbles", group: "Cracks", help: "Bubbles trapped in the ice.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control::glow("cracks_glow", "Cracks"),
            Control { key: "hit_sparks", label: "Hit sparks", group: "Sparks", help: "Sparks thrown off at the moment of impact.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control::glow("sparks_glow", "Sparks"),
            Control { key: "shards", label: "Ice shards", group: "Debris", help: "Small shards flung out of the block.", kind: ControlKind::Count { min: 0, max: 100 } },
            Control { key: "dust", label: "Ice dust", group: "Debris", help: "Puffs of ice dust rolling out.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "flurry", label: "Snow flurry", group: "Debris", help: "Flakes of snow thrown up by the burst.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "glints", label: "Glints", group: "Debris", help: "Glints that wink in the burst.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control::glow("debris_glow", "Debris"),
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const HIT: f64 = 0.26;
const CRACK2: f64 = 0.4;
const SHIVER: f64 = 0.54;
const FLASH: f64 = 0.62;
const BURST: f64 = 0.68;
const FRONT: [[f64; 2]; 4] = [[-16.0, 0.0], [-16.0, -28.0], [12.0, -28.0], [12.0, 0.0]];
const TOP: [[f64; 2]; 4] = [[-16.0, -28.0], [-8.0, -34.0], [20.0, -34.0], [12.0, -28.0]];
const SIDE: [[f64; 2]; 4] = [[12.0, 0.0], [12.0, -28.0], [20.0, -34.0], [20.0, -6.0]];
const SIL: [[f64; 2]; 6] = [[-16.0, 0.0], [-16.0, -28.0], [-8.0, -34.0], [20.0, -34.0], [20.0, -6.0], [12.0, 0.0]];
const HIT_AT: [f64; 2] = [-16.0, -15.0];
const PLANE: [[f64; 2]; 4] = [[-16.0, -21.0], [-5.0, -28.0], [3.0, -13.0], [-16.0, -9.0]];
const SHADE: [[f64; 2]; 3] = [[5.0, -28.0], [12.0, -28.0], [12.0, -10.0]];

fn inside(x: f64, y: f64) -> bool {
    in_poly(&SIL, x, y)
}

// the block's outline (a pixel outside the faces) and how far a jolt shoves it
const OUTLINE: [[f64; 2]; 6] = [[-17.0, 1.0], [-17.0, -28.5], [-8.3, -35.2], [21.0, -35.2], [21.0, -5.6], [12.5, 1.0]];
const JOLT: f64 = 2.0;
// the splinters a piece sheds: start spread, share of the piece's speed, spread, up, physics, life, size
const SPLINTER_X: f64 = 2.0;
const SPLINTER_KEEP: f64 = 0.6;
const SPLINTER_VX: [f64; 2] = [-35.0, 45.0];
const SPLINTER_VY: [f64; 2] = [30.0, 100.0];
const SPLINTER_PHYS: (f64, f64, f64) = (0.8, 0.6, 0.35);
const SPLINTER_LIFE: [f64; 2] = [0.4, 0.8];
const SPLINTER_S: [f64; 2] = [1.2, 2.4];
// the floor frost along the block (`FROST_X` from, to), its height scale
const FROST_X: [i32; 2] = [-22, 26];
const FROST_H: f64 = 3.0;
// the hit: sparks (fan about the left, speed, lift, life), shards (fan, speed, lift, start spread, physics, life, size)
const HIT_SPARK_FAN: f64 = 0.9;
const HIT_SPARK_V: [f64; 2] = [50.0, 120.0];
const HIT_SPARK_LIFT: f64 = 40.0;
const HIT_SPARK_LIFE: [f64; 2] = [0.15, 0.4];
const HIT_SHARD_FAN: [f64; 2] = [-1.0, 0.8];
const HIT_SHARD_V: [f64; 2] = [40.0, 100.0];
const HIT_SHARD_LIFT: f64 = 60.0;
const HIT_SHARD_Y: f64 = 2.0;
const HIT_SHARD_PHYS: (f64, f64, f64) = (0.85, 0.6, 0.3);
const HIT_SHARD_LIFE: [f64; 2] = [0.5, 0.9];
const HIT_SHARD_S: [f64; 2] = [1.2, 2.4];
// the second crack wave's shards: start x, up; speed across, up; physics, life, size
const WAVE_X: [f64; 2] = [-14.0, 18.0];
const WAVE_Y: [f64; 2] = [4.0, 30.0];
const WAVE_VX: f64 = 30.0;
const WAVE_VY: [f64; 2] = [10.0, 50.0];
const WAVE_PHYS: (f64, f64, f64) = (0.85, 0.6, 0.3);
const WAVE_LIFE: [f64; 2] = [0.4, 0.7];
const WAVE_S: [f64; 2] = [1.0, 2.0];
// the burst: pieces leave the point of impact at `PANE_SP` (eased by `PANE_NEAR` of distance, `PANE_AIM` of it across
// and up), pushed `PANE_PUSH` right and `PANE_LIFT` up; physics, crumble, life
const PANE_SP: [f64; 2] = [50.0, 150.0];
const PANE_NEAR: f64 = 40.0;
const PANE_AIM: (f64, f64) = (0.9, 0.4);
const PANE_PUSH: [f64; 2] = [40.0, 110.0];
const PANE_LIFT: [f64; 2] = [60.0, 200.0];
const PANE_PHYS: (f64, f64, f64) = (0.9, 0.5, 0.38);
const PANE_BRITTLE: f64 = 3.0;
const PANE_CRUMBLE: [f64; 2] = [0.25, 0.6];
const PANE_LIFE: [f64; 2] = [1.5, 1.9];
// shards out of the block: start (x, up), speed, the same aim and push, physics, life, size
const SHARD_X: [f64; 2] = [-15.0, 19.0];
const SHARD_Y: [f64; 2] = [1.0, 33.0];
const SHARD_SP: [f64; 2] = [60.0, 200.0];
const SHARD_AIM: (f64, f64) = (0.8, 0.4);
const SHARD_PUSH: [f64; 2] = [20.0, 90.0];
const SHARD_LIFT: [f64; 2] = [60.0, 240.0];
const SHARD_PHYS: (f64, f64, f64) = (0.85, 0.6, 0.32);
const SHARD_LIFE: [f64; 2] = [0.8, 1.4];
const SHARD_S: [f64; 2] = [1.2, 3.4];
// ice dust (vapour), ground dust, high vapour, flurry, glints: start x, up; speed; life; size
const DUST_X: [f64; 2] = [-6.0, 18.0];
const DUST_Y: [f64; 2] = [1.0, 6.0];
const DUST_VX: [f64; 2] = [10.0, 130.0];
const DUST_VY: [f64; 2] = [2.0, 12.0];
const DUST_LIFE: [f64; 2] = [0.6, 1.1];
const DUST_SIZE: [f64; 2] = [2.2, 3.8];
const GROUND_X: [f64; 2] = [-6.0, 16.0];
const GROUND_Y: [f64; 2] = [1.0, 4.0];
const GROUND_VX: [f64; 2] = [30.0, 110.0];
const GROUND_VY: [f64; 2] = [2.0, 8.0];
const GROUND_LIFE: [f64; 2] = [0.5, 0.9];
const GROUND_SIZE: [f64; 2] = [1.6, 2.8];
const HIGH_X: [f64; 2] = [-8.0, 18.0];
const HIGH_Y: [f64; 2] = [8.0, 28.0];
const HIGH_VX: [f64; 2] = [-10.0, 50.0];
const HIGH_VY: [f64; 2] = [8.0, 24.0];
const HIGH_LIFE: [f64; 2] = [0.6, 1.0];
const HIGH_SIZE: [f64; 2] = [2.6, 4.0];
const FLURRY_X: [f64; 2] = [-8.0, 16.0];
const FLURRY_Y: [f64; 2] = [6.0, 28.0];
const FLURRY_FAN: [f64; 2] = [-PI * 0.9, -0.1];
const FLURRY_V: [f64; 2] = [40.0, 140.0];
const FLURRY_PUSH: f64 = 20.0;
const FLURRY_LIFE: [f64; 2] = [1.0, 1.6];
const GLINT_X: [f64; 2] = [-14.0, 40.0];
const GLINT_Y: [f64; 2] = [4.0, 40.0];
const GLINT_VX: [f64; 2] = [-8.0, 16.0];
const GLINT_VY: [f64; 2] = [4.0, 16.0];
const GLINT_LIFE: [f64; 2] = [0.4, 0.8];
const GLINT_SIZE: [f64; 2] = [1.0, 2.4];
// where a piece lands: vapour (speed share of the piece's, spread, up, life, size); where it crumbles: vapour
const LAND_KEEP: f64 = 0.3;
const LAND_SPREAD: f64 = 15.0;
const LAND_VY: [f64; 2] = [2.0, 10.0];
const LAND_LIFE: [f64; 2] = [0.4, 0.7];
const LAND_SIZE: [f64; 2] = [1.6, 2.8];
const CRUMBLE_VX: [f64; 2] = [-10.0, 14.0];
const CRUMBLE_VY: [f64; 2] = [2.0, 6.0];
const CRUMBLE_LIFE: [f64; 2] = [0.4, 0.7];
const CRUMBLE_SIZE: [f64; 2] = [1.2, 2.0];
// a twinkle off a landing piece (up, life, size) and off any bit (rise, life, size)
const LAND_WINK: (f64, [f64; 2], [f64; 2]) = (3.0, [0.2, 0.4], [0.8, 1.6]);
const WINK: (f64, [f64; 2], [f64; 2]) = (3.0, [0.2, 0.4], [0.6, 1.5]);
// the sparkle's arm and the flare's radius at the hit and at the white flash
const HIT_SPARKLE: f64 = 9.0;
const OVERSHOOT: f64 = 1.2;
const HIT_FLARE: f64 = 14.0;
const FLASH_FLARE: f64 = 26.0;
// the pixels of each light source that can sit within one block of the halo's cells: the block and its pieces, the
// cracks, the hit's sparkle and sparks, the glints
const BLOCK_PX: f64 = 600.0;
const CRACKS_PX: f64 = 150.0;
const SPARKS_PX: f64 = 60.0;
const DEBRIS_PX: f64 = 20.0;

// the block (jolted), its floor frost and the scuffs, the hit's sparkle, flare, sparks and shards, the light they
// throw, the second wave's shards, and what the burst throws: the pieces (centres flown by the engine; a piece reaches
// at most a face's diameter from its centre) with what they shed where they land and crumble, the shards and chunks,
// the dust, flurry and glints, and the twinkles off every bit; force and chunk size... only force moves them
fn extent(o: &Opts) -> Extent {
    let force = o.num("force");
    let mut e = reach(0.0, -17.0, 0.0);
    for p in OUTLINE {
        e = e.union(reach(p[0] + JOLT, p[1], 0.0)).union(reach(p[0], p[1], 0.0));
    }
    e = e.grow(1.0);
    let block = e;
    e = e.union(Extent::new(-FROST_X[0] as f64 + 1.0, 2.0, FROST_X[1] as f64 + 1.0, 2.0 + js::round(FROST_H) + 1.0));
    let hit_flash = reach(HIT_AT[0] - 1.0, HIT_AT[1], sparkle_r(HIT_SPARKLE * OVERSHOOT)).union(reach(HIT_AT[0] - 1.0, HIT_AT[1], HIT_FLARE + 1.5));
    let flash = reach(2.0, -17.0, FLASH_FLARE + 1.5);
    e = e.union(hit_flash).union(flash);
    // the hit
    let sparks = Fly::at(HIT_AT[0] - 1.0, HIT_AT[1], HIT_SPARK_LIFE[1]).polar([PI - HIT_SPARK_FAN, PI + HIT_SPARK_FAN], HIT_SPARK_V).push([0.0; 2], [-HIT_SPARK_LIFT; 2]);
    let hit = Fly::at(HIT_AT[0] - 1.0, HIT_AT[1], HIT_SHARD_LIFE[1]).y(-HIT_SHARD_Y, HIT_SHARD_Y).polar([PI + HIT_SHARD_FAN[0], PI + HIT_SHARD_FAN[1]], HIT_SHARD_V).push([0.0; 2], [-HIT_SHARD_LIFT; 2]);
    let wave = Fly::at(0.0, 0.0, WAVE_LIFE[1]).x(WAVE_X[0], WAVE_X[1]).y(-WAVE_Y[1], -WAVE_Y[0]).speed([-WAVE_VX, WAVE_VX], [-WAVE_VY[1], -WAVE_VY[0]]);
    let mut debris = shard(&hit, HIT_SHARD_PHYS.0, HIT_SHARD_PHYS.1, HIT_SHARD_PHYS.2, HIT_SHARD_S[1]).union(shard(&wave, WAVE_PHYS.0, WAVE_PHYS.1, WAVE_PHYS.2, WAVE_S[1]));
    let sparks = spark(&sparks, 0.0);
    e = e.union(sparks);
    // the burst's shards and chunks
    let sp = SHARD_SP[1] * force;
    // everything starts right of the hit, so the aim never points left of the push
    let flung = Fly::at(0.0, 0.0, SHARD_LIFE[1]).x(SHARD_X[0], SHARD_X[1]).y(-SHARD_Y[1], -SHARD_Y[0]).speed([SHARD_PUSH[0], sp * SHARD_AIM.0 + SHARD_PUSH[1]], [-sp * SHARD_AIM.1 - SHARD_LIFT[1], sp * SHARD_AIM.1 - SHARD_LIFT[0]]);
    let (g, d, b) = SHARD_PHYS;
    debris = debris.union(shard(&flung, g, d, b, SHARD_S[1])).union(bits(B::CHUNK, &flung, g, d, b, SHARD_S[1], SHARD_S[1].ceil() + 2.0));
    // the pieces
    let pp = PANE_SP[1] * force;
    let launch = Fly::at(0.0, 0.0, PANE_LIFE[1]).x(-16.0, 20.0).y(-34.0, 0.0).speed([PANE_PUSH[0], pp * PANE_AIM.0 + PANE_PUSH[1]], [-pp * PANE_AIM.1 - PANE_LIFT[1], pp * PANE_AIM.1 - PANE_LIFT[0]]);
    let shed = |pvx: f64| {
        let (k, s) = (pvx * LAND_KEEP, pvx * SPLINTER_KEEP);
        let land = Fly::at(0.0, -1.0, LAND_LIFE[1]).speed([k - LAND_SPREAD, k + LAND_SPREAD], [-LAND_VY[1], -LAND_VY[0]]);
        let splinter = Fly::at(0.0, -1.0, SPLINTER_LIFE[1]).x(-SPLINTER_X, SPLINTER_X).speed([s + SPLINTER_VX[0], s + SPLINTER_VX[1]], [-SPLINTER_VY[1], -SPLINTER_VY[0]]);
        dust(&land, LAND_SIZE[1] * HAZE).union(shard(&splinter, SPLINTER_PHYS.0, SPLINTER_PHYS.1, SPLINTER_PHYS.2, SPLINTER_S[1]))
    };
    let (centres, events, sheds) = pane_centres(&launch, PANE_PHYS, 0.0, Some(PANE_CRUMBLE[1]), PANE_BRITTLE, shed);
    let diameter = [&FRONT[..], &TOP[..], &SIDE[..]].iter().map(|f| f.iter().flat_map(|a| f.iter().map(move |b| js::hypot(a[0] - b[0], a[1] - b[1]))).fold(0.0, f64::max)).fold(0.0, f64::max);
    let pieces = centres.grow(centroid_reach(diameter) + 1.0);
    e = e.union(pieces).union(Extent::new(centres.l + 1.0, 0.0, centres.r + 1.0, 2.0));
    debris = debris.union(sheds);
    let crumble = Fly::at(0.0, -1.0, CRUMBLE_LIFE[1]).speed(CRUMBLE_VX, [-CRUMBLE_VY[1], -CRUMBLE_VY[0]]);
    e = e.union(events.plus(dust(&crumble, CRUMBLE_SIZE[1] * HAZE)));
    let land_wink = Fly::at(0.0, -LAND_WINK.0, LAND_WINK.1[1]).speed([0.0; 2], [-5.0; 2]);
    e = e.union(events.plus(twinkle(&land_wink, LAND_WINK.2[1])));
    // the dust, flurry and glints
    e = e.union(dust(&Fly::at(0.0, 0.0, DUST_LIFE[1]).x(DUST_X[0], DUST_X[1]).y(-DUST_Y[1], -DUST_Y[0]).speed(DUST_VX, [-DUST_VY[1], -DUST_VY[0]]), DUST_SIZE[1] * HAZE));
    e = e.union(dust(&Fly::at(0.0, 0.0, GROUND_LIFE[1]).x(GROUND_X[0], GROUND_X[1]).y(-GROUND_Y[1], -GROUND_Y[0]).speed(GROUND_VX, [-GROUND_VY[1], -GROUND_VY[0]]), GROUND_SIZE[1]));
    e = e.union(dust(&Fly::at(0.0, 0.0, HIGH_LIFE[1]).x(HIGH_X[0], HIGH_X[1]).y(-HIGH_Y[1], -HIGH_Y[0]).speed(HIGH_VX, [-HIGH_VY[1], -HIGH_VY[0]]), HIGH_SIZE[1] * HAZE));
    e = e.union(flake(&Fly::at(0.0, 0.0, FLURRY_LIFE[1]).x(FLURRY_X[0], FLURRY_X[1]).y(-FLURRY_Y[1], -FLURRY_Y[0]).polar(FLURRY_FAN, FLURRY_V).push([FLURRY_PUSH; 2], [0.0; 2])));
    let glints = twinkle(&Fly::at(0.0, 0.0, GLINT_LIFE[1]).x(GLINT_X[0], GLINT_X[1]).y(-GLINT_Y[1], -GLINT_Y[0]).speed(GLINT_VX, [-GLINT_VY[1], -GLINT_VY[0]]), GLINT_SIZE[1]);
    e = e.union(glints);
    e = e.union(debris);
    let wink = Fly::at(0.0, -1.0, WINK.1[1]).speed([0.0; 2], [-WINK.0; 2]);
    let winks = debris.plus(twinkle(&wink, WINK.2[1]));
    e = e.union(winks);
    e = e.union(halo_reach(block.union(pieces).union(flash), BLOCK_PX, o.num("block_glow")));
    e = e.union(halo_reach(block, CRACKS_PX, o.num("cracks_glow")));
    e = e.union(halo_reach(hit_flash.union(sparks), SPARKS_PX, o.num("sparks_glow")));
    e.union(halo_reach(glints.union(winks), DEBRIS_PX, o.num("debris_glow")))
}
/// The haze of a vapour puff reaches `1.8 r` (`Particles::draw`): `dust` of a size grown by it.
const HAZE: f64 = 1.8;

#[allow(clippy::too_many_arguments)]
fn splinter(bits: &mut Bits, r: &Rng, c: &[u32], x: f64, y: f64, vx: f64, n: usize) {
    for _ in 0..n {
        bits.add(Bit {
            kind: B::SHARD,
            x: x + r.range(-SPLINTER_X, SPLINTER_X),
            y: y - 1.0,
            vx: vx * SPLINTER_KEEP + r.range(SPLINTER_VX[0], SPLINTER_VX[1]),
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

fn chop(r: &Rng, pts: Vec<[f64; 2]>, max: f64, depth: u32) -> Vec<Vec<[f64; 2]>> {
    let c = centroid(&pts);
    if c.area < max || depth > 4 {
        return vec![pts];
    }
    let x = c.x + r.range(-1.0, 1.0);
    let y = c.y + r.range(-1.0, 1.0);
    let a = r.range(0.0, PI);
    split_poly(&pts, x, y, a).into_iter().flat_map(|q| chop(r, q, max, depth + 1)).collect()
}

struct Scuff {
    x: f64,
    t: f64,
}

struct Shatter {
    c: Vec<u32>,
    r: Rng,
    ps: Particles,
    bits: Bits,
    glow: [f64; 4],
    panes: Panes,
    scuffs: Vec<Scuff>,
    veins: Vec<[f64; 2]>,
    bubbles: Vec<[f64; 3]>,
    cracks: Vec<Vec<[f64; 3]>>,
    cracks2: Vec<Vec<[f64; 3]>>,
    t: f64,
    struck: bool,
    burst: bool,
    wave2: bool,
    white: bool,
    chunk: f64,
    force: f64,
    shards: usize,
    dust: usize,
    flurry: usize,
    glints: usize,
    sparks: usize,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[7], c[6], c[5], c[4]]), haze: Some(c[5]), ..Default::default() });
    let glow = [o.num("block_glow"), o.num("cracks_glow"), o.num("sparks_glow"), o.num("debris_glow")];
    // the hit's sparks are the sparks', the glints and the haze the debris'
    ps.glow[P::SPARK as usize] = glow[2];
    ps.glow[P::STAR as usize] = glow[3];
    ps.glow[P::VAPOUR as usize] = glow[3];
    let bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    let panes = Panes::new(Some(Box::new(|_| 0.0)));
    let mut veins = Vec::new();
    let mut bubbles = Vec::new();
    for _ in 0..3 {
        let mut x = r.range(-12.0, 8.0);
        let mut y = r.range(-24.0, -6.0);
        let mut a = r.range(0.0, TAU);
        for _ in 0..9 {
            a += r.range(-0.6, 0.6);
            x += js::cos(a) * 1.5;
            y += js::sin(a) * 1.2;
            if !(-14.0..=10.0).contains(&x) || !(-26.0..=-2.0).contains(&y) {
                break;
            }
            veins.push([x.floor(), y.floor()]);
        }
    }
    for _ in 0..o.num("bubbles") as usize {
        let bx = r.int(-12.0, 8.0);
        let by = r.int(-23.0, -4.0);
        let big = if r.chance(0.4) { 1.0 } else { 0.0 };
        bubbles.push([bx, by, big]);
    }
    let cracks = fractures(&r, &inside, HIT_AT[0] + 1.0, HIT_AT[1], o.num("cracks") as usize, FracOpts { len: 8.0, a0: Some(-0.9), spread: 1.9, ..FracOpts::default() });
    let cracks2 = fractures(&r, &inside, HIT_AT[0] + 1.0, HIT_AT[1], o.num("long_cracks") as usize, FracOpts { len: 18.0, a0: Some(-1.3), spread: 2.7, fork: 0.16, ..FracOpts::default() });
    Box::new(Shatter { c, r, ps, bits, glow, panes, scuffs: Vec::new(), veins, bubbles, cracks, cracks2, t: 0.0, struck: false, burst: false, wave2: false, white: false, chunk: o.num("chunk_size"), force: o.num("force"), shards: o.num("shards") as usize, dust: o.num("dust") as usize, flurry: o.num("flurry") as usize, glints: o.num("glints") as usize, sparks: o.num("hit_sparks") as usize })
}

impl Shatter {
    fn jolt(&self) -> f64 {
        let t = self.t;
        if (HIT..HIT + 0.05).contains(&t) {
            JOLT
        } else if (HIT + 0.05..HIT + 0.12).contains(&t) {
            1.0
        } else if (SHIVER..FLASH).contains(&t) {
            if (t * 40.0).floor() % 2.0 != 0.0 { 1.0 } else { 0.0 }
        } else {
            0.0
        }
    }
    fn draw_block(&self, p: &mut Painter) {
        let (t, c) = (self.t, &self.c);
        if t >= BURST {
            return;
        }
        let jx = self.jolt();
        let wh = t >= FLASH;
        let sweep = -40.0 + 70.0 * seg(t, 0.04, 0.3);
        let sh = |pts: &[[f64; 2]]| -> Vec<[f64; 2]> { pts.iter().map(|&[x, y]| [x + jx, y]).collect() };
        p.poly(&sh(&[[-17.0, 1.0], [-17.0, -28.5], [-8.3, -35.2], [21.0, -35.2], [21.0, -5.6], [12.5, 1.0]]), c[0], 1.0);
        if wh {
            p.poly(&sh(&SIL), WHITE, 1.0);
            return;
        }
        p.poly(
            &sh(&FRONT),
            |x: f64, y: f64| {
                let lx = x - jx;
                let d = lx + y * 0.8;
                if (d - sweep).abs() < 1.3 && y < -6.0 {
                    return WHITE;
                }
                if y < -9.0 && ((d + 21.0).abs() < 1.1 || (d + 16.5).abs() < 0.6) {
                    return c[6];
                }
                if (((lx + 7.5).abs() < 0.5 && y < -6.0) || ((y + 5.5).abs() < 0.5 && lx > -8.0)) && (lx.floor() + y.floor()) % 2.0 == 0.0 {
                    return c[5];
                }
                if in_poly(&PLANE, lx, y) {
                    return if y < -25.5 { c[6] } else { c[5] };
                }
                if in_poly(&SHADE, lx, y) {
                    return c[3];
                }
                if y < -25.5 {
                    c[5]
                } else if y < -8.0 {
                    c[4]
                } else if y < -2.5 {
                    c[3]
                } else {
                    c[2]
                }
            },
            1.0,
        );
        p.poly(&sh(&TOP), |x: f64, y: f64| if y > -29.5 { c[7] } else if y < -32.5 { c[5] } else if rand!(x.floor(), y.floor(), 3) < 0.08 { c[7] } else { c[6] }, 1.0);
        p.poly(
            &sh(&SIDE),
            |x: f64, y: f64| {
                let lx = x - jx;
                if lx < 13.5 || ((lx - 16.5).abs() < 0.6 && y < -8.0) {
                    c[3]
                } else if y > (lx - 12.0) * -0.75 - 3.0 {
                    c[1]
                } else {
                    c[2]
                }
            },
            1.0,
        );
        for &[x, y] in &self.veins {
            p.px(x + jx, y, c[5]);
        }
        for &[x, y, big] in &self.bubbles {
            p.px(x + jx, y, c[6]);
            if big != 0.0 {
                p.px(x + jx + 1.0, y, c[5]);
                p.px(x + jx, y + 1.0, c[5]);
            }
        }
        let mut e = |a: [f64; 2], b: [f64; 2], col: u32| p.line(a[0] + jx, a[1], b[0] + jx, b[1], col, 1.0);
        e([-16.0, -28.0], [12.0, -28.0], WHITE);
        e([-16.0, -28.0], [-8.0, -34.0], c[6]);
        e([-8.0, -34.0], [20.0, -34.0], c[5]);
        e([12.0, -28.0], [20.0, -34.0], c[7]);
        e([-16.0, -1.0], [-16.0, -28.0], c[5]);
        e([12.0, -1.0], [12.0, -28.0], c[6]);
        e([20.0, -6.0], [20.0, -34.0], c[3]);
        e([13.0, -1.0], [20.0, -6.0], c[1]);
    }
    /// The cracks racing over the block: they light themselves.
    fn draw_cracks(&self, p: &mut Painter) {
        let (t, c) = (self.t, &self.c);
        if t >= BURST {
            return;
        }
        let jx = self.jolt();
        p.glowing(self.glow[1], |p| {
            if t >= HIT {
                draw_fractures(p, &self.cracks, (t - HIT) * 170.0, c, &DrawFracOpts { ox: jx, ..DrawFracOpts::default() });
            }
            if t >= CRACK2 {
                draw_fractures(p, &self.cracks2, (t - CRACK2) * 200.0, c, &DrawFracOpts { ox: jx, ..DrawFracOpts::default() });
            }
        });
    }
    fn draw_floor(&self, p: &mut Painter) {
        let (t, c) = (self.t, &self.c);
        let out = 1.0 - smooth(BURST + 0.6, BURST + 1.5, t);
        if out > 0.0 {
            for x in FROST_X[0]..=FROST_X[1] {
                let x = x as f64;
                let d = (x - 2.0).abs() / 24.0;
                let h = rand!(x, 41);
                let a = out * clamp01((1.1 - d) / 0.25);
                if a <= 0.0 {
                    continue;
                }
                p.dot(x, 0.0, if h < 0.35 { WHITE } else { c[6] }, a);
                if h < 0.4 && (x < -16.0 || x > 20.0) {
                    p.dot(x, -1.0, c[5], a);
                }
                let mut j = 1.0;
                while j <= 1.0 + js::round(rand!(x, 7) * FROST_H * (1.0 - d)) {
                    p.dot(x, j, if j < 2.0 { c[5] } else { c[4] }, a * (1.0 - j / 5.0));
                    j += 1.0;
                }
            }
        }
        for s in &self.scuffs {
            let a = 1.0 - s.t / 0.9;
            if a > 0.0 {
                p.dot(s.x, 0.0, if s.t < 0.15 { WHITE } else { c[6] }, a);
                p.dot(s.x, 1.0, c[4], a * 0.6);
            }
        }
    }
    fn explode(&mut self) {
        let (c, r, ck, force) = (&self.c, &self.r, self.chunk, self.force);
        for (face, tone, max) in [(&FRONT, 0.6, 46.0 * ck), (&TOP, 1.0, 40.0 * ck), (&SIDE, 0.3, 46.0 * ck)] {
            for part in chop(r, face.to_vec(), max, 0) {
                let m = centroid(&part);
                let dx = m.x - HIT_AT[0];
                let dy = m.y - HIT_AT[1];
                let h = js::hypot(dx, dy);
                let d = if h != 0.0 && !h.is_nan() { h } else { 1.0 };
                let sp = r.range(PANE_SP[0], PANE_SP[1]) * (0.7 + 0.3 * (1.0 - d / PANE_NEAR)) * force;
                self.panes.add(Pane {
                    pts: part.iter().map(|&[x, y]| [x - m.x, y - m.y]).collect(),
                    x: m.x,
                    y: m.y,
                    vx: (dx / d) * sp * PANE_AIM.0 + r.range(PANE_PUSH[0], PANE_PUSH[1]),
                    vy: (dy / d) * sp * PANE_AIM.1 - r.range(PANE_LIFT[0], PANE_LIFT[1]),
                    a: 0.0,
                    va: r.range(-10.0, 10.0),
                    f: r.range(-0.9, 0.9),
                    vf: r.range(-7.0, 7.0),
                    tone: Some(tone),
                    lit: tone,
                    g: PANE_PHYS.0,
                    drag: PANE_PHYS.1,
                    bounce: PANE_PHYS.2,
                    solid: true,
                    brittle: PANE_BRITTLE,
                    crumble: Some(r.range(PANE_CRUMBLE[0], PANE_CRUMBLE[1])),
                    life: r.range(PANE_LIFE[0], PANE_LIFE[1]),
                    ..Pane::DEFAULT
                });
            }
        }
        let ps = &mut self.ps;
        for _ in 0..self.shards {
            let x = r.range(SHARD_X[0], SHARD_X[1]);
            let y = -r.range(SHARD_Y[0], SHARD_Y[1]);
            let dx = x - HIT_AT[0];
            let dy = y - HIT_AT[1];
            let h = js::hypot(dx, dy);
            let d = if h != 0.0 && !h.is_nan() { h } else { 1.0 };
            let sp = r.range(SHARD_SP[0], SHARD_SP[1]) * force;
            if !inside(x, y) {
                continue;
            }
            self.bits.add(Bit {
                kind: if r.chance(0.15) { B::CHUNK } else { B::SHARD },
                x,
                y,
                vx: (dx / d) * sp * SHARD_AIM.0 + r.range(SHARD_PUSH[0], SHARD_PUSH[1]),
                vy: (dy / d) * sp * SHARD_AIM.1 - r.range(SHARD_LIFT[0], SHARD_LIFT[1]),
                g: SHARD_PHYS.0,
                drag: SHARD_PHYS.1,
                bounce: SHARD_PHYS.2,
                life: r.range(SHARD_LIFE[0], SHARD_LIFE[1]),
                a: r.range(0.0, TAU),
                va: r.range(-22.0, 22.0),
                s: r.range(SHARD_S[0], SHARD_S[1]),
                c: c[r.int(4.0, 7.0) as usize],
                ramp: Some(vec![c[1], c[3], c[4], c[6], c[7]]),
                ..Bit::default()
            });
        }
        for _ in 0..self.dust {
            ps.spawn(P::VAPOUR, r.range(DUST_X[0], DUST_X[1]), -r.range(DUST_Y[0], DUST_Y[1]), r.range(DUST_VX[0], DUST_VX[1]), -r.range(DUST_VY[0], DUST_VY[1]), r.range(DUST_LIFE[0], DUST_LIFE[1]), c[6], r.range(DUST_SIZE[0], DUST_SIZE[1]), 0.0, 0);
        }
        for _ in 0..5 {
            ps.spawn(P::DUST, r.range(GROUND_X[0], GROUND_X[1]), -r.range(GROUND_Y[0], GROUND_Y[1]), r.range(GROUND_VX[0], GROUND_VX[1]), -r.range(GROUND_VY[0], GROUND_VY[1]), r.range(GROUND_LIFE[0], GROUND_LIFE[1]), c[5], r.range(GROUND_SIZE[0], GROUND_SIZE[1]), 0.0, 0);
        }
        for _ in 0..4 {
            ps.spawn(P::VAPOUR, r.range(HIGH_X[0], HIGH_X[1]), -r.range(HIGH_Y[0], HIGH_Y[1]), r.range(HIGH_VX[0], HIGH_VX[1]), -r.range(HIGH_VY[0], HIGH_VY[1]), r.range(HIGH_LIFE[0], HIGH_LIFE[1]), c[6], r.range(HIGH_SIZE[0], HIGH_SIZE[1]), 0.0, 0);
        }
        for _ in 0..self.flurry {
            let a = r.range(FLURRY_FAN[0], FLURRY_FAN[1]);
            let sp = r.range(FLURRY_V[0], FLURRY_V[1]);
            ps.spawn(P::FLAKE, r.range(FLURRY_X[0], FLURRY_X[1]), -r.range(FLURRY_Y[0], FLURRY_Y[1]), js::cos(a) * sp + FLURRY_PUSH, js::sin(a) * sp, r.range(FLURRY_LIFE[0], FLURRY_LIFE[1]), if r.chance(0.6) { WHITE } else { c[6] }, r.range(0.5, 1.6), 0.0, 0);
        }
        for _ in 0..self.glints {
            ps.spawn(P::STAR, r.range(GLINT_X[0], GLINT_X[1]), -r.range(GLINT_Y[0], GLINT_Y[1]), r.range(GLINT_VX[0], GLINT_VX[1]), -r.range(GLINT_VY[0], GLINT_VY[1]), r.range(GLINT_LIFE[0], GLINT_LIFE[1]), if r.chance(0.5) { WHITE } else { c[6] }, r.range(GLINT_SIZE[0], GLINT_SIZE[1]), 0.0, 0);
        }
    }
}

impl Sim for Shatter {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        if !self.struck && t >= HIT {
            self.struck = true;
            let (c, r) = (&self.c, &self.r);
            for _ in 0..self.sparks {
                let a = PI + r.range(-HIT_SPARK_FAN, HIT_SPARK_FAN);
                let sp = r.range(HIT_SPARK_V[0], HIT_SPARK_V[1]);
                self.ps.spawn(P::SPARK, HIT_AT[0] - 1.0, HIT_AT[1], js::cos(a) * sp, js::sin(a) * sp - HIT_SPARK_LIFT, r.range(HIT_SPARK_LIFE[0], HIT_SPARK_LIFE[1]), WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..6 {
                let a = PI + r.range(HIT_SHARD_FAN[0], HIT_SHARD_FAN[1]);
                let sp = r.range(HIT_SHARD_V[0], HIT_SHARD_V[1]);
                self.bits.add(Bit {
                    kind: B::SHARD,
                    x: HIT_AT[0] - 1.0,
                    y: HIT_AT[1] + r.range(-HIT_SHARD_Y, HIT_SHARD_Y),
                    vx: js::cos(a) * sp,
                    vy: js::sin(a) * sp - HIT_SHARD_LIFT,
                    g: HIT_SHARD_PHYS.0,
                    drag: HIT_SHARD_PHYS.1,
                    bounce: HIT_SHARD_PHYS.2,
                    life: r.range(HIT_SHARD_LIFE[0], HIT_SHARD_LIFE[1]),
                    a: r.range(0.0, TAU),
                    va: r.range(-20.0, 20.0),
                    s: r.range(HIT_SHARD_S[0], HIT_SHARD_S[1]),
                    c: c[r.int(5.0, 7.0) as usize],
                    ..Bit::default()
                });
            }
        }
        if !self.wave2 && t >= CRACK2 {
            self.wave2 = true;
            let (c, r) = (&self.c, &self.r);
            for _ in 0..3 {
                self.bits.add(Bit {
                    kind: B::SHARD,
                    x: r.range(WAVE_X[0], WAVE_X[1]),
                    y: -r.range(WAVE_Y[0], WAVE_Y[1]),
                    vx: r.range(-WAVE_VX, WAVE_VX),
                    vy: -r.range(WAVE_VY[0], WAVE_VY[1]),
                    g: WAVE_PHYS.0,
                    drag: WAVE_PHYS.1,
                    bounce: WAVE_PHYS.2,
                    life: r.range(WAVE_LIFE[0], WAVE_LIFE[1]),
                    a: r.range(0.0, TAU),
                    va: r.range(-20.0, 20.0),
                    s: r.range(WAVE_S[0], WAVE_S[1]),
                    c: c[r.int(5.0, 7.0) as usize],
                    ..Bit::default()
                });
            }
        }
        if !self.white && t >= FLASH {
            self.white = true;
        }
        if !self.burst && t >= BURST {
            self.burst = true;
            self.explode();
        }
        let (c, r) = (&self.c, &self.r);
        let ps = &mut self.ps;
        let bits = &mut self.bits;
        let scuffs = &mut self.scuffs;
        if self.burst && t < BURST + 1.0 && r.chance(0.08) && !bits.list.is_empty() {
            let b = &bits.list[r.pick_index(bits.list.len())];
            let (bx, by) = (b.x, b.y);
            ps.spawn(P::STAR, bx, by - 1.0, 0.0, -WINK.0, r.range(WINK.1[0], WINK.1[1]), if r.chance(0.5) { WHITE } else { c[6] }, r.range(WINK.2[0], WINK.2[1]), 0.0, 0);
        }
        let mut i = scuffs.len();
        while i > 0 {
            i -= 1;
            scuffs[i].t += dt;
            if scuffs[i].t > 0.9 {
                scuffs.remove(i);
            }
        }
        ps.update(dt);
        bits.update(dt);
        self.panes.update(dt, |q, ev| match ev {
            PaneEv::Land { x, y, v } => {
                if v < 100.0 {
                    return;
                }
                ps.spawn(P::VAPOUR, x, y - 1.0, q.vx * LAND_KEEP + r.range(-LAND_SPREAD, LAND_SPREAD), -r.range(LAND_VY[0], LAND_VY[1]), r.range(LAND_LIFE[0], LAND_LIFE[1]), c[6], r.range(LAND_SIZE[0], LAND_SIZE[1]), 0.0, 0);
                splinter(bits, r, c, x, y, q.vx, 2);
                if r.chance(0.3) {
                    ps.spawn(P::STAR, x, y - LAND_WINK.0, 0.0, -5.0, r.range(LAND_WINK.1[0], LAND_WINK.1[1]), WHITE, r.range(LAND_WINK.2[0], LAND_WINK.2[1]), 0.0, 0);
                }
            }
            PaneEv::Skid { x, .. } => {
                if r.chance(0.5) {
                    scuffs.push(Scuff { x: js::round(x + r.range(-1.0, 1.0)), t: 0.0 });
                }
            }
            PaneEv::Crumble => {
                splinter(bits, r, c, q.x, 0.0, q.vx, 3);
                ps.spawn(P::VAPOUR, q.x, -1.0, r.range(CRUMBLE_VX[0], CRUMBLE_VX[1]), -r.range(CRUMBLE_VY[0], CRUMBLE_VY[1]), r.range(CRUMBLE_LIFE[0], CRUMBLE_LIFE[1]), c[6], r.range(CRUMBLE_SIZE[0], CRUMBLE_SIZE[1]), 0.0, 0);
            }
        });
        end_by(t, D, &mut [ps, bits, &mut self.panes]);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        self.draw_floor(p);
        p.on(Layer::Base);
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Back)));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c) = (self.t, &self.c);
        p.glowing(self.glow[0], |p| self.draw_block(p));
        self.draw_cracks(p);
        let h = t - HIT;
        if (0.0..0.2).contains(&h) {
            p.glowing(self.glow[2], |p| {
                sparkle(p, HIT_AT[0] - 1.0, HIT_AT[1], HIT_SPARKLE * ease::out_back(js::min(1.0, h / 0.04)) * (1.0 - h / 0.2), c[6], c[4], 0.0);
                if h < 0.08 {
                    flare(p, HIT_AT[0] - 1.0, HIT_AT[1], HIT_FLARE * (1.0 - h / 0.08), 1.0 - h / 0.08, c);
                }
            });
        }
        p.glowing(self.glow[0], |p| {
            if (FLASH..BURST + 0.12).contains(&t) {
                flare(p, 2.0, -17.0, FLASH_FLARE * (1.0 - clamp01((t - FLASH) / 0.18)), 1.0 - clamp01((t - FLASH) / 0.18), c);
            }
            self.panes.draw(p, c);
        });
        self.bits.draw(p);
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Front)));
    }
}
