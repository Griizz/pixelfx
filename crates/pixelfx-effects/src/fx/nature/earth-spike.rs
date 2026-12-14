// The eruption (a spike punching up with overshoot and a white frame, a burst of debris, mist and glints, then
// breaking into tumbling pieces) is adapted from Sprite Fusion's open-source ice spikes, and the grit and
// rolling dust from his explosion (https://www.spritefusion.com/pixel-art-vfx/ice), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{draw_rock, draw_spike, floor_crack, rock_r, spike_crack, spike_look, stone_shape, SpikeLook, SpikeOpts, FLOOR_STEP};
use pixelfx::core::bounds::{bits, box_reach, dust, glow_radius, glow_reach, grit, halo_reach, rect, reach, smoke, spark, twinkle, Fly};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

const DUR: f64 = 3.4;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Earth spike",
        desc: "The floor cracks with light and heaves, a faceted stone spike rams up with two side shards in a burst of chips, grit and dust; rubble rains, then it splits and crumbles.",
        tags: &["nature", "earth", "stone", "spike", "ground", "attack", "one-shot"],
        canvas: reach!(extent),
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#120c0c", "#251917", "#3b2a24", "#553d31", "#715440", "#8f6e52", "#b8966e", "#e6d0a8"],
            "glow": ["#4a1a0c", "#a8401a", "#ff8a2a", "#ffd27a", "#fff4d0"],
            "height": 62,
            "girth": 1,
            "shards": true,
            "debris": 1,
            "rain": 14,
            "spike_glow": 1,
            "debris_glow": 1,
            "seed": 5
        }"##,
        steps: &[("girth", Step::Num(0.05)), ("debris", Step::Num(0.1))],
        controls: &[
            Control { key: "height", label: "Spike height", group: "Spike", help: "How tall the main spike rams up.", kind: ControlKind::Num { min: 30.0, max: 90.0, step: 1.0 } },
            Control { key: "girth", label: "Spike width", group: "Spike", help: "How thick the spike is at its base.", kind: ControlKind::Num { min: 0.6, max: 1.5, step: 0.05 } },
            Control { key: "shards", label: "Side shards", group: "Spike", help: "Whether two smaller shards ram up beside it.", kind: ControlKind::Flag },
            Control::glow("spike_glow", "Spike"),
            Control { key: "debris", label: "Debris amount", group: "Debris", help: "Scales the chips, grit and dust thrown up.", kind: ControlKind::Num { min: 0.2, max: 2.5, step: 0.1 } },
            Control { key: "rain", label: "Falling rubble", group: "Debris", help: "Bits of rubble raining back down.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control::glow("debris_glow", "Debris"),
            Control { key: "palette", label: "Stone colours", group: "Colour", help: "Ramp of the stone, dark to bright.", kind: ControlKind::Palette },
            Control { key: "glow", label: "Crack glow colours", group: "Colour", help: "Ramp of the glowing cracks and sparks.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const UP: f64 = 0.34;
const RISE: f64 = 0.09;
const CRACK: f64 = 1.18;
const SPLIT: f64 = 1.5;
const PART: f64 = 0.1;
const FALL: f64 = 0.42;
const SINK: f64 = 0.55;

// the spikes as fractions of the height: x, height and width at the base; how far each leans; the main one's lean
const BACK: [f64; 3] = [-0.17, 0.52, 0.22];
const SIDE: [f64; 3] = [0.18, 0.4, 0.2];
const MAIN_W: f64 = 0.36;
const LEAN_BACK: [f64; 2] = [0.13, 0.18];
const LEAN_SIDE: [f64; 2] = [0.11, 0.15];
const LEAN_MAIN: f64 = 2.0;
// how far past its height a spike rams up, how far its halves part (main, shard) and tip away
const RAM: f64 = 2.2;
const GAP: [f64; 2] = [3.0, 2.0];
const TIP: f64 = 0.12;
// where along a spike (as a fraction of its height) the crumbling stops
const CUT: [f64; 2] = [0.24, 0.32];
// the floor: cracks (side, shortest, longest), slabs, the mound and the light over the cracks
const CRACKS: [(f64, f64, f64); 4] = [(-1.0, 34.0, 44.0), (1.0, 34.0, 44.0), (-1.0, 14.0, 20.0), (1.0, 14.0, 20.0)];
const GROUND_GLOW: [f64; 3] = [-3.0, 26.0, 0.35];
const SLAB_X: [f64; 2] = [13.0, 16.0];
const SLAB_S: [f64; 2] = [5.5, 7.0];
const SLAB_SINK: f64 = 7.0;
const MOUND: [f64; 2] = [16.0, 8.0];
const MOUND_JIT: f64 = 0.8;
// the light of an eruption with no pixels of its own (raw, at the spike's glow): the warm bloom round its foot (radius
// and strength at k = 1), what leaks out of it, the line up it at the hero frame
const LIGHT_G: [f64; 3] = [60.0, 20.0, 0.34];
const LEAK: [f64; 2] = [20.0, 0.22];
const HERO_ARM: f64 = 10.0;
const HERO_LINE: [f64; 2] = [10.0, 0.3];
// the pixels that can sit within one block of the halo's cells: a spark's line, a crack's seam
const SPARK_PX: f64 = 8.0;
const SEAM_PX: f64 = 120.0;
// an eruption's chunks, grit, sparks, dust skirt, dust, mist and the main spike's stars and rubble rain
const CHUNK_A: f64 = 1.1;
const CHUNK_SP: [f64; 2] = [140.0, 360.0];
const CHUNK_Y: [f64; 2] = [1.0, 6.0];
const CHUNK_LIFE: [f64; 2] = [1.4, 2.4];
const CHUNK_S: [f64; 2] = [1.6, 3.8];
const CHUNK_PHYS: [f64; 3] = [1.0, 0.35, 0.32];
const GRIT_A: f64 = 0.9;
const GRIT_SP: [f64; 2] = [90.0, 330.0];
const GRIT_DAMP: f64 = 0.35;
const GRIT_LIFE: [f64; 2] = [1.0, 2.0];
const GRIT_X: f64 = 0.4;
const SPARK_A: f64 = 1.2;
const SPARK_SP: [f64; 2] = [160.0, 380.0];
const SPARK_Y: [f64; 2] = [2.0, 10.0];
const SPARK_LIFE: [f64; 2] = [0.15, 0.4];
const SKIRT_X: [f64; 2] = [2.0, 10.0];
const SKIRT_Y: [f64; 2] = [1.0, 4.0];
const SKIRT_VX: [f64; 2] = [50.0, 170.0];
const SKIRT_VY: [f64; 2] = [3.0, 16.0];
const SKIRT_LIFE: [f64; 2] = [0.9, 1.6];
const SKIRT_SIZE: [f64; 2] = [3.0, 5.5];
const PUFF_X: [f64; 2] = [0.0, 8.0];
const PUFF_Y: [f64; 2] = [0.0, 3.0];
const PUFF_VX: [f64; 2] = [40.0, 160.0];
const PUFF_VY: [f64; 2] = [2.0, 20.0];
const PUFF_LIFE: [f64; 2] = [0.5, 1.0];
const PUFF_SIZE: [f64; 2] = [1.5, 3.2];
const MIST_X: [f64; 2] = [-6.0, 6.0];
const MIST_Y: [f64; 2] = [2.0, 12.0];
const MIST_VX: [f64; 2] = [-20.0, 20.0];
const MIST_VY: [f64; 2] = [15.0, 45.0];
const MIST_LIFE: [f64; 2] = [1.0, 1.6];
const MIST_SIZE: [f64; 2] = [4.0, 6.0];
const STAR_X: [f64; 2] = [-5.0, 5.0];
const STAR_Y: f64 = 10.0;
const STAR_LIFE: [f64; 2] = [0.25, 0.5];
const STAR_SIZE: [f64; 2] = [1.0, 2.2];
const STAR_VY: f64 = -3.0;
const RAIN_X: [f64; 2] = [-60.0, 60.0];
const RAIN_Y: [f64; 2] = [110.0, 125.0];
const RAIN_VX: [f64; 2] = [-15.0, 15.0];
const RAIN_VY: [f64; 2] = [10.0, 60.0];
const RAIN_LIFE: [f64; 2] = [1.2, 1.8];
// the pieces a crumbling spike drops: chunks, grit and a dust
const CR_VX: [f64; 2] = [8.0, 40.0];
const CR_VY: [f64; 2] = [0.0, 50.0];
const CR_LIFE: [f64; 2] = [1.1, 1.6];
const CR_PHYS: [f64; 2] = [0.3, 0.3];
const CR_S: [f64; 2] = [1.6, 4.8];
const CR_GRIT_XY: [f64; 2] = [-2.0, 2.0];
const CR_GRIT_VX: [f64; 2] = [5.0, 45.0];
const CR_GRIT_VY: [f64; 2] = [10.0, 70.0];
const CR_GRIT_LIFE: [f64; 2] = [0.9, 1.6];
const CR_DUST_X: [f64; 2] = [-4.0, 4.0];
const CR_DUST_VX: [f64; 2] = [15.0, 45.0];
const CR_DUST_VY: [f64; 2] = [20.0, 60.0];
const CR_DUST_LIFE: [f64; 2] = [0.35, 0.6];
const CR_DUST_SIZE: [f64; 2] = [2.0, 3.5];
// the floor's grit and dust as it opens, the mound's dust, a standing spike's dribbles, trickle, glints and stump dust
const OPEN_GRIT_VX: [f64; 2] = [-20.0, 20.0];
const OPEN_GRIT_VY: [f64; 2] = [30.0, 110.0];
const OPEN_GRIT_LIFE: [f64; 2] = [0.5, 1.0];
const OPEN_DUST_VX: [f64; 2] = [-15.0, 15.0];
const OPEN_DUST_VY: [f64; 2] = [4.0, 14.0];
const OPEN_DUST_LIFE: [f64; 2] = [0.3, 0.6];
const OPEN_DUST_SIZE: [f64; 2] = [1.5, 3.0];
const MOUND_X: [f64; 2] = [10.0, 16.0];
const MOUND_Y: [f64; 2] = [1.0, 4.0];
const MOUND_VX: [f64; 2] = [10.0, 30.0];
const MOUND_VY: [f64; 2] = [4.0, 12.0];
const MOUND_LIFE: [f64; 2] = [0.4, 0.7];
const MOUND_SIZE: [f64; 2] = [2.0, 3.5];
const DRIB_U: [f64; 2] = [0.1, 0.7];
const DRIB_X: [f64; 2] = [-2.0, 2.0];
const DRIB_VX: [f64; 2] = [-15.0, 15.0];
const DRIB_VY: [f64; 2] = [0.0, 20.0];
const DRIB_LIFE: [f64; 2] = [0.6, 1.1];
const DRIB_DUST_VX: [f64; 2] = [-10.0, 10.0];
const DRIB_DUST_VY: [f64; 2] = [2.0, 8.0];
const DRIB_DUST_LIFE: [f64; 2] = [0.4, 0.7];
const DRIB_DUST_SIZE: [f64; 2] = [1.5, 2.5];
const TRICKLE_U: [f64; 2] = [0.2, 0.8];
const TRICKLE_VX: [f64; 2] = [10.0, 30.0];
const TRICKLE_VY: [f64; 2] = [0.0, 15.0];
const TRICKLE_LIFE: [f64; 2] = [0.7, 1.2];
const GLINT_X: [f64; 2] = [-4.0, 2.0];
const GLINT_Y: [f64; 2] = [8.0, 0.85];
const GLINT_LIFE: [f64; 2] = [0.25, 0.45];
const GLINT_SIZE: [f64; 2] = [0.8, 2.0];
const STUMP_VX: [f64; 2] = [20.0, 60.0];
const STUMP_VY: [f64; 2] = [0.0, 5.0];
const STUMP_Y: [f64; 2] = [0.0, 2.0];
const STUMP_LIFE: [f64; 2] = [0.4, 0.7];
const STUMP_SIZE: [f64; 2] = [1.5, 3.0];
const REST_X: [f64; 2] = [-1.5, 1.5];
const REST_VX: [f64; 2] = [8.0, 35.0];
const REST_VY: [f64; 2] = [2.0, 14.0];
const REST_LIFE: [f64; 2] = [0.3, 0.6];
const REST_SIZE: [f64; 2] = [1.3, 2.6];

// the three spikes `(x, height, width, lean)`, whatever the lean turns out
fn spikes_of(hh: f64, girth: f64) -> [(f64, f64, f64, [f64; 2]); 3] {
    [
        (hh * BACK[0], hh * BACK[1], hh * BACK[2] * girth, [-hh * LEAN_BACK[1], -hh * LEAN_BACK[0]]),
        (hh * SIDE[0], hh * SIDE[1], hh * SIDE[2] * girth, [hh * LEAN_SIDE[0], hh * LEAN_SIDE[1]]),
        (0.0, hh, hh * MAIN_W * girth, [-LEAN_MAIN, LEAN_MAIN]),
    ]
}

// the spikes with their halves parted, what each throws up, the floor's cracks, slabs and mound, and the light over them
fn extent(o: &Opts) -> Extent {
    let (hh, girth, shards, rain) = (o.num("height"), o.num("girth"), o.flag("shards"), o.num("rain") > 0.0);
    let up = -PI / 2.0;
    let ram = (0..=200).map(|i| ease::out_back_s(i as f64 / 200.0, RAM)).fold(0.0, f64::max);
    let mut e = Extent::ZERO;
    let (gs, gd) = (o.num("spike_glow"), o.num("debris_glow"));
    let (mut spike, mut sparks, mut lit_px) = (Extent::ZERO, Extent::ZERO, SEAM_PX);
    for (i, (x, h, w, lean)) in spikes_of(hh, girth).into_iter().enumerate() {
        let main = i == 2;
        if !main && !shards {
            continue;
        }
        let k = h / hh;
        let (gap, tip) = (if main { GAP[0] } else { GAP[1] } / 2.0, TIP * h);
        // the body: its centre line leans one way or, once split, both
        let wide = w / 2.0 + 2.0;
        let (l, r) = (x + (lean[0] - tip).min(0.0) - gap - wide, x + (lean[1] + tip).max(0.0) + gap + wide);
        let body = rect([l, r], [-(h * ram + 2.0), 1.0]);
        e = e.union(body);
        spike = spike.union(body);
        lit_px = lit_px.max(0.5 * w * h);
        // the bloom round its foot
        e = e.union(glow_reach(x, -10.0, LIGHT_G[0] * k + LIGHT_G[1], LIGHT_G[2] * k * gs));
        e = e.union(twinkle(&Fly::over([x + lean[0] * 0.5, x + lean[1] * 0.5], [-h * 0.55; 2], [0.0; 2], [-2.0; 2], 0.3), 2.5));
        // what the eruption throws
        let scale = 0.6 + 0.4 * k;
        let f = Fly::over([x - w / 3.0, x + w / 3.0], [-CHUNK_Y[1], -CHUNK_Y[0]], [0.0; 2], [0.0; 2], CHUNK_LIFE[1]).polar([up - CHUNK_A, up + CHUNK_A], [CHUNK_SP[0] * scale, CHUNK_SP[1] * scale]);
        let size = CHUNK_S[1] * scale;
        let flung = bits(B::CHUNK, &f, CHUNK_PHYS[0], CHUNK_PHYS[1], CHUNK_PHYS[2], size, 0.0);
        e = e.union(flung.grow(rock_r(size)));
        let rested = Fly::over([-flung.l + REST_X[0], flung.r + REST_X[1]], [-0.5; 2], [-REST_VX[1], REST_VX[1]], [-REST_VY[1], -REST_VY[0]], REST_LIFE[1]);
        e = e.union(dust(&rested, REST_SIZE[1]));
        let f = Fly::over([x - w * GRIT_X, x + w * GRIT_X], [-1.0; 2], [0.0; 2], [0.0; 2], GRIT_LIFE[1]).polar([up - GRIT_A, up + GRIT_A], [GRIT_SP[0] * (1.0 - GRIT_DAMP), GRIT_SP[1]]);
        e = e.union(grit(&f, 0.0, 2.0));
        let f = Fly::over([x; 2], [-SPARK_Y[1], -SPARK_Y[0]], [0.0; 2], [0.0; 2], SPARK_LIFE[1]).polar([up - SPARK_A, up + SPARK_A], SPARK_SP);
        let part = spark(&f, 0.0);
        sparks = sparks.union(part);
        e = e.union(part);
        let roll = 0.5 + 0.5 * k;
        let f = Fly::over([x - SKIRT_X[1], x + SKIRT_X[1]], [-SKIRT_Y[1], -SKIRT_Y[0]], [-SKIRT_VX[1] * roll, SKIRT_VX[1] * roll], [-SKIRT_VY[1], -SKIRT_VY[0]], SKIRT_LIFE[1]);
        e = e.union(smoke(&f, SKIRT_SIZE[1] * scale, true));
        let f = Fly::over([x - PUFF_X[1], x + PUFF_X[1]], [-PUFF_Y[1], -PUFF_Y[0]], [-PUFF_VX[1], PUFF_VX[1]], [-PUFF_VY[1], -PUFF_VY[0]], PUFF_LIFE[1]);
        e = e.union(dust(&f, PUFF_SIZE[1]));
        let f = Fly::over([x + MIST_X[0], x + MIST_X[1]], [-MIST_Y[1], -MIST_Y[0]], MIST_VX, [-MIST_VY[1], -MIST_VY[0]], MIST_LIFE[1]);
        e = e.union(smoke(&f, MIST_SIZE[1] * k + 2.0, true));
        // the spike crumbling from the top, the standing spike's dribbles and trickle
        let (px0, px1) = (x + lean[0].min(0.0) - gap - w * 0.225 - tip, x + lean[1].max(0.0) + gap + w * 0.225 + tip);
        let bit_vx = CR_VX[1] + 0.6 * lean[0].abs().max(lean[1].abs());
        let f = Fly::over([px0, px1], [-h, 0.0], [-bit_vx, bit_vx], [-CR_VY[1], -CR_VY[0]], CR_LIFE[1]);
        let fell = bits(B::CHUNK, &f, 1.0, CR_PHYS[0], CR_PHYS[1], CR_S[1], 0.0);
        e = e.union(fell.grow(rock_r(CR_S[1])));
        let rested = Fly::over([-fell.l + REST_X[0], fell.r + REST_X[1]], [-0.5; 2], [-REST_VX[1], REST_VX[1]], [-REST_VY[1], -REST_VY[0]], REST_LIFE[1]);
        e = e.union(dust(&rested, REST_SIZE[1]));
        let f = Fly::over([px0 + CR_GRIT_XY[0], px1 + CR_GRIT_XY[1]], [-h + CR_GRIT_XY[0], -CUT[0] * h + CR_GRIT_XY[1]], [-CR_GRIT_VX[1], CR_GRIT_VX[1]], [-CR_GRIT_VY[1], -CR_GRIT_VY[0]], CR_GRIT_LIFE[1]);
        e = e.union(grit(&f, 0.0, 2.0));
        let f = Fly::over([px0 + CR_DUST_X[0], px1 + CR_DUST_X[1]], [-h, -CUT[0] * h], [-CR_DUST_VX[1], CR_DUST_VX[1]], [CR_DUST_VY[0], CR_DUST_VY[1]], CR_DUST_LIFE[1]);
        e = e.union(dust(&f, CR_DUST_SIZE[1]));
        let (dx0, dx1) = (x + lean[0].min(0.0) * DRIB_U[1] + DRIB_X[0], x + lean[1].max(0.0) * DRIB_U[1] + DRIB_X[1]);
        let f = Fly::over([dx0, dx1], [-h * DRIB_U[1], -h * DRIB_U[0]], DRIB_VX, [-DRIB_VY[1], -DRIB_VY[0]], DRIB_LIFE[1]);
        e = e.union(grit(&f, 0.0, 1.0));
        let f = Fly::over([dx0 + DRIB_X[1], dx1 + DRIB_X[0]], [-h * DRIB_U[1], -h * DRIB_U[0]], DRIB_DUST_VX, [-DRIB_DUST_VY[1], -DRIB_DUST_VY[0]], DRIB_DUST_LIFE[1]);
        e = e.union(dust(&f, DRIB_DUST_SIZE[1]));
        let f = Fly::over([dx0 - w / 2.0, dx1 + w / 2.0], [-h * TRICKLE_U[1], -h * TRICKLE_U[0]], [-TRICKLE_VX[1], TRICKLE_VX[1]], [-TRICKLE_VY[1], -TRICKLE_VY[0]], TRICKLE_LIFE[1]);
        e = e.union(grit(&f, 0.0, 1.0));
        let f = Fly::over([x - w / 2.0, x + w / 2.0], [-STUMP_Y[1], -STUMP_Y[0]], [-STUMP_VX[1], STUMP_VX[1]], [-STUMP_VY[1], -STUMP_VY[0]], STUMP_LIFE[1]);
        e = e.union(dust(&f, STUMP_SIZE[1]));
        if main {
            let f = Fly::over([x + STAR_X[0], x + STAR_X[1]], [-h * 0.9, -STAR_Y], [0.0; 2], [STAR_VY; 2], STAR_LIFE[1]);
            e = e.union(twinkle(&f, STAR_SIZE[1]));
            let f = Fly::over([x + GLINT_X[0], x + GLINT_X[1]], [-h * GLINT_Y[1], -GLINT_Y[0]], [0.0; 2], [-2.0; 2], GLINT_LIFE[1]);
            e = e.union(twinkle(&f, GLINT_SIZE[1]));
            if rain {
                let f = Fly::over(RAIN_X, [-RAIN_Y[1], -RAIN_Y[0]], RAIN_VX, RAIN_VY, RAIN_LIFE[1]);
                e = e.union(grit(&f, 0.0, 2.0));
            }
            // the hero frame: a flare on the tip and a line of light up the spike, and the glow leaking out of it
            let tipx = [x + lean[0], x + lean[1]];
            let flare = reach(tipx[0], -h * ram, HERO_ARM + 1.0).union(reach(tipx[1], -h * ram, HERO_ARM + 1.0));
            spike = spike.union(flare);
            e = e.union(flare);
            let hl = glow_radius(HERO_LINE[0], HERO_LINE[1] * gs) + 0.5;
            e = e.union(rect([tipx[0] - hl, tipx[1] + hl], [-(h * ram + hl), hl]));
            let lk = glow_radius(LEAK[0], LEAK[1] * gs) + 0.5;
            e = e.union(rect([x + lean[0] * 0.6 - lk, x + lean[1] * 0.6 + lk], [-(h * 0.6 + lk), -4.0 + lk]));
        }
    }
    // the cracks open in the floor and the mound heaves; the slabs round the base; the pebbles of the open floor
    let cx = CRACKS.iter().fold(0.0, |m, c| f64::max(m, c.2)) + FLOOR_STEP[1];
    let seams = box_reach(-cx, 0.0, cx, 3.0);
    spike = spike.union(seams);
    e = e.union(seams).union(glow_reach(0.0, GROUND_GLOW[0], GROUND_GLOW[1], GROUND_GLOW[2] * gs));
    e = e.union(box_reach(-(MOUND[0] + MOUND_JIT), -(MOUND[1] + 1.0), MOUND[0] + MOUND_JIT, 1.0));
    for y in [-1.5, -1.5 + SLAB_SINK] {
        e = e.union(reach(-SLAB_X[1], y, rock_r(SLAB_S[1]))).union(reach(SLAB_X[1], y, rock_r(SLAB_S[1])));
    }
    let f = Fly::over([-cx, cx], [-1.0; 2], OPEN_GRIT_VX, [-OPEN_GRIT_VY[1], -OPEN_GRIT_VY[0]], OPEN_GRIT_LIFE[1]);
    e = e.union(grit(&f, 0.0, 1.0));
    let f = Fly::over([-cx, cx], [-1.0; 2], OPEN_DUST_VX, [-OPEN_DUST_VY[1], -OPEN_DUST_VY[0]], OPEN_DUST_LIFE[1]);
    e = e.union(dust(&f, OPEN_DUST_SIZE[1]));
    let f = Fly::over([-MOUND_X[1], MOUND_X[1]], [-MOUND_Y[1], -MOUND_Y[0]], [-MOUND_VX[1], MOUND_VX[1]], [-MOUND_VY[1], -MOUND_VY[0]], MOUND_LIFE[1]);
    e = e.union(dust(&f, MOUND_SIZE[1]));
    e = e.union(halo_reach(spike, lit_px, gs));
    e.union(halo_reach(sparks, SPARK_PX * 16.0 * o.num("debris"), gd))
}

struct Spike {
    x: f64,
    h: f64,
    w: f64,
    lean: f64,
    at: f64,
    split: f64,
    back: bool,
    main: bool,
    look: SpikeLook,
    cracks: Vec<Vec<[f64; 2]>>,
    up: bool,
    split0: bool,
    cut: f64,
    top: f64,
}

struct Slab {
    x: f64,
    pts: Vec<[f64; 2]>,
    s: f64,
    a: f64,
}

struct EarthSpike {
    s: Vec<u32>,
    g: Vec<u32>,
    r: Rng,
    hh: f64,
    debris: f64,
    rain: usize,
    dust: u32,
    dust2: u32,
    ps: Particles,
    bits: Bits,
    // JS spreads `pts` and sets `dusted` on each bit; kept alongside, dropped with them
    extra: Vec<(Vec<[f64; 2]>, bool)>,
    glow: [f64; 2],
    lights: Lights,
    spikes: Vec<Spike>,
    cracks: Vec<Vec<[f64; 2]>>,
    slabs: Vec<Slab>,
    t: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let s = fit(&o.ramp("palette"), 8);
    let g = fit(&o.ramp("glow"), 5);
    let r = Rng::new(o.num("seed"));
    let hh = o.num("height");
    let (girth, shards, debris, rain) = (o.num("girth"), o.flag("shards"), o.num("debris"), o.num("rain") as usize);
    let dust = mix(s[6], hex("#8c8494"), 0.45);
    let dust2 = mix(s[5], hex("#6c6474"), 0.4);
    let glow = [o.num("spike_glow"), o.num("debris_glow")];
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![g[4], g[3], g[2], g[1]]), ..Default::default() });
    // its sparks are the eruption's debris, its twinkles the spike's
    ps.glow[P::SPARK as usize] = glow[1];
    ps.glow[P::STAR as usize] = glow[0];
    let bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    // the spike and two side shards leaning away from it, each with its own chips, strata and cracks
    let l0 = -hh * r.range(LEAN_BACK[0], LEAN_BACK[1]);
    let l1 = hh * r.range(LEAN_SIDE[0], LEAN_SIDE[1]);
    let l2 = r.range(-LEAN_MAIN, LEAN_MAIN);
    let defs = [
        (hh * BACK[0], hh * BACK[1], hh * BACK[2] * girth, l0, UP + 0.045, SPLIT - 0.1, true, false),
        (hh * SIDE[0], hh * SIDE[1], hh * SIDE[2] * girth, l1, UP + 0.085, SPLIT + 0.08, false, false),
        (0.0, hh, hh * MAIN_W * girth, l2, UP, SPLIT, false, true),
    ];
    let mut spikes = Vec::new();
    for (x, h, w, lean, at, split, back, main) in defs {
        if !main && !shards {
            continue;
        }
        let look = spike_look(&r);
        let (a0, b0) = (r.range(0.04, 0.16), r.range(-0.6, -0.1));
        let c0 = spike_crack(&r, a0, b0, 1.0);
        let (a1, b1) = (r.range(0.22, 0.4), r.range(0.1, 0.6));
        let c1 = spike_crack(&r, a1, b1, -1.0);
        let (a2, b2, d2) = (r.range(0.42, 0.58), r.range(-0.4, 0.4), r.sign());
        let c2 = spike_crack(&r, a2, b2, d2);
        let cut = r.range(CUT[0], CUT[1]);
        spikes.push(Spike { x, h, w, lean, at, split, back, main, look, cracks: vec![c0, c1, c2], up: false, split0: false, cut, top: 1.0 });
    }
    let mut cracks = Vec::new();
    for (side, a, b) in CRACKS {
        let len = r.range(a, b);
        cracks.push(floor_crack(&r, side, len));
    }
    let slabs = [-1.0, 1.0]
        .iter()
        .map(|&sd| {
            let x = sd * r.range(SLAB_X[0], SLAB_X[1]);
            let ss = r.range(SLAB_S[0], SLAB_S[1]);
            let a = sd * r.range(0.45, 0.65);
            Slab { x, pts: vec![[-1.2, -0.32], [1.1, -0.42], [1.2, 0.36], [-1.1, 0.4]], s: ss, a }
        })
        .collect();
    Box::new(EarthSpike { s, g, r, hh, debris, rain, dust, dust2, ps, bits, extra: Vec::new(), glow, lights: Lights::new(), spikes, cracks, slabs, t: 0.0 })
}

impl EarthSpike {
    fn rock(&mut self, b: Bit) {
        let pts = stone_shape(&self.r, None);
        self.bits.add(b);
        self.extra.push((pts, false));
    }
    fn grown(&self, s: &Spike) -> f64 {
        if self.t < s.at {
            0.0
        } else {
            ease::out_back_s(clamp01((self.t - s.at) / RISE), RAM)
        }
    }
    fn open(&self) -> f64 {
        ease::out_cubic(clamp01((self.t - 0.02) / 0.24))
    }
    fn heat(&self) -> f64 {
        let t = self.t;
        if t < UP {
            smooth(0.0, UP, t)
        } else {
            1.0 - smooth(UP, UP + 0.9, t)
        }
    }
    // after the split the halves part, tip outwards and come down from the top as rubble
    fn gap(&self, s: &Spike) -> f64 {
        smooth(s.split, s.split + PART, self.t) * (if s.main { GAP[0] } else { GAP[1] })
    }
    fn tip(&self, s: &Spike) -> f64 {
        smooth(s.split, s.split + PART + FALL, self.t) * TIP * s.h
    }
    fn top_at(&self, s: &Spike) -> f64 {
        lerp(1.0, s.cut, ease::in_quad(clamp01((self.t - s.split - 0.04) / FALL)))
    }

    fn erupt(&mut self, si: usize) {
        let (sx, sh, sw, main) = (self.spikes[si].x, self.spikes[si].h, self.spikes[si].w, self.spikes[si].main);
        let (s, g, r) = (self.s.clone(), self.g.clone(), self.r.clone());
        let (dust, dust2) = (self.dust, self.dust2);
        let k = sh / self.hh;
        let deb = self.debris;
        self.lights.add(sx, -10.0, LIGHT_G[0] * k + LIGHT_G[1], g[2], LIGHT_G[2] * k * self.glow[0], 0.5);
        let mut i = 0.0;
        while i < js::round(16.0 * k * deb) + 3.0 {
            let a = -PI / 2.0 + r.range(-CHUNK_A, CHUNK_A);
            let sp = r.range(CHUNK_SP[0], CHUNK_SP[1]) * (0.6 + 0.4 * k);
            let b = Bit {
                kind: B::CHUNK,
                x: sx + r.range(-sw / 3.0, sw / 3.0),
                y: -r.range(CHUNK_Y[0], CHUNK_Y[1]),
                vx: js::cos(a) * sp,
                vy: js::sin(a) * sp,
                g: CHUNK_PHYS[0],
                drag: CHUNK_PHYS[1],
                bounce: CHUNK_PHYS[2],
                life: r.range(CHUNK_LIFE[0], CHUNK_LIFE[1]),
                a: r.range(0.0, TAU),
                va: r.range(-14.0, 14.0),
                s: r.range(CHUNK_S[0], CHUNK_S[1]) * (0.6 + 0.4 * k),
                ..Bit::default()
            };
            self.rock(b);
            i += 1.0;
        }
        let mut i = 0.0;
        while i < js::round(55.0 * k * deb) + 10.0 {
            let u = r.range(-1.0, 1.0);
            let a = -PI / 2.0 + u * GRIT_A;
            let sp = r.range(GRIT_SP[0], GRIT_SP[1]) * (1.0 - GRIT_DAMP * u.abs());
            let life = r.range(GRIT_LIFE[0], GRIT_LIFE[1]);
            let col = r.pick(&[s[6], s[5], s[4], s[4], s[3]]);
            let size = if r.chance(0.4) { 2.0 } else { 1.0 };
            self.ps.spawn(P::GRIT, sx + u * sw * GRIT_X, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, col, size, 0.0, 0);
            i += 1.0;
        }
        let mut i = 0.0;
        while i < js::round(9.0 * k) + 2.0 {
            let a = -PI / 2.0 + r.range(-SPARK_A, SPARK_A);
            let sp = r.range(SPARK_SP[0], SPARK_SP[1]);
            let y = -r.range(SPARK_Y[0], SPARK_Y[1]);
            let life = r.range(SPARK_LIFE[0], SPARK_LIFE[1]);
            self.ps.spawn(P::SPARK, sx, y, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            i += 1.0;
        }
        // dust: a low skirt rolling out both ways, a few puffs hanging round the base
        let mut i = 0.0;
        while i < js::round(10.0 * k * deb) + 3.0 {
            let sd = r.sign();
            let x = sx + sd * r.range(SKIRT_X[0], SKIRT_X[1]);
            let y = -r.range(SKIRT_Y[0], SKIRT_Y[1]);
            let vx = sd * r.range(SKIRT_VX[0], SKIRT_VX[1]) * (0.5 + 0.5 * k);
            let vy = -r.range(SKIRT_VY[0], SKIRT_VY[1]);
            let life = r.range(SKIRT_LIFE[0], SKIRT_LIFE[1]);
            let col = if r.chance(0.5) { dust } else { dust2 };
            let size = r.range(SKIRT_SIZE[0], SKIRT_SIZE[1]) * (0.6 + 0.4 * k);
            let delay = r.range(0.0, 0.05);
            self.ps.spawn(P::SMOKE, x, y, vx, vy, life, col, size, delay, PF::BIG);
            i += 1.0;
        }
        let mut i = 0.0;
        while i < js::round(14.0 * k * deb) + 4.0 {
            let sd = r.sign();
            let x = sx + sd * r.range(PUFF_X[0], PUFF_X[1]);
            let y = -r.range(PUFF_Y[0], PUFF_Y[1]);
            let vx = sd * r.range(PUFF_VX[0], PUFF_VX[1]);
            let vy = -r.range(PUFF_VY[0], PUFF_VY[1]);
            let life = r.range(PUFF_LIFE[0], PUFF_LIFE[1]);
            let col = if r.chance(0.5) { dust } else { dust2 };
            let size = r.range(PUFF_SIZE[0], PUFF_SIZE[1]);
            self.ps.spawn(P::DUST, x, y, vx, vy, life, col, size, 0.0, 0);
            i += 1.0;
        }
        let mut i = 0.0;
        while i < js::round(3.0 * k) + 1.0 {
            let x = sx + r.range(MIST_X[0], MIST_X[1]);
            let y = -r.range(MIST_Y[0], MIST_Y[1]);
            let vx = r.range(MIST_VX[0], MIST_VX[1]);
            let vy = -r.range(MIST_VY[0], MIST_VY[1]);
            let life = r.range(MIST_LIFE[0], MIST_LIFE[1]);
            let size = r.range(MIST_SIZE[0], MIST_SIZE[1]) * k + 2.0;
            let delay = r.range(0.02, 0.12);
            self.ps.spawn(P::SMOKE, x, y, vx, vy, life, dust, size, delay, PF::BIG);
            i += 1.0;
        }
        if main {
            for _ in 0..3 {
                let x = sx + r.range(STAR_X[0], STAR_X[1]);
                let y = -r.range(STAR_Y, sh * 0.9);
                let life = r.range(STAR_LIFE[0], STAR_LIFE[1]);
                let size = r.range(STAR_SIZE[0], STAR_SIZE[1]);
                let delay = r.range(0.1, 0.4);
                self.ps.spawn(P::STAR, x, y, 0.0, STAR_VY, life, s[7], size, delay, 0);
            }
            // rubble that went up high comes raining back down
            for _ in 0..self.rain {
                let x = r.range(RAIN_X[0], RAIN_X[1]);
                let y = -r.range(RAIN_Y[0], RAIN_Y[1]);
                let vx = r.range(RAIN_VX[0], RAIN_VX[1]);
                let vy = r.range(RAIN_VY[0], RAIN_VY[1]);
                let life = r.range(RAIN_LIFE[0], RAIN_LIFE[1]);
                let col = r.pick(&[s[5], s[4], s[3]]);
                let size = if r.chance(0.35) { 2.0 } else { 1.0 };
                let delay = r.range(0.25, 0.9);
                self.ps.spawn(P::GRIT, x, y, vx, vy, life, col, size, delay, 0);
            }
        }
    }

    // one band of a spike, u0..u1, breaks off both halves into rubble that drops and tumbles
    fn crumble(&mut self, si: usize, u0: f64, u1: f64) {
        let t = self.t;
        let (s, r) = (self.s.clone(), self.r.clone());
        let dust = self.dust;
        let g = self.gap(&self.spikes[si]);
        let tp = self.tip(&self.spikes[si]);
        let (sx, sh, sw, lean) = (self.spikes[si].x, self.spikes[si].h, self.spikes[si].w, self.spikes[si].lean);
        for half in [-1.0, 1.0] {
            let u = (u0 + u1) / 2.0;
            let hw = (sw / 2.0) * js::pow(1.0 - u, 0.85);
            let x = sx + lean * u + half * (g / 2.0 + hw * 0.45 + tp * u);
            let y = -u * sh;
            if hw < 0.8 && half > 0.0 {
                continue;
            }
            let b = Bit {
                kind: B::CHUNK,
                x,
                y,
                vx: half * r.range(CR_VX[0], CR_VX[1]) + lean * 0.6,
                vy: -r.range(CR_VY[0], CR_VY[1]),
                g: 1.0,
                drag: CR_PHYS[0],
                bounce: CR_PHYS[1],
                life: js::min(r.range(CR_LIFE[0], CR_LIFE[1]), DUR - 0.15 - t),
                a: r.range(0.0, TAU),
                va: r.range(-8.0, 8.0),
                s: clamp(hw * 0.62, CR_S[0], CR_S[1]),
                ..Bit::default()
            };
            self.rock(b);
            for _ in 0..3 {
                let px = x + r.range(CR_GRIT_XY[0], CR_GRIT_XY[1]);
                let py = y + r.range(CR_GRIT_XY[0], CR_GRIT_XY[1]);
                let vx = half * r.range(CR_GRIT_VX[0], CR_GRIT_VX[1]);
                let vy = -r.range(CR_GRIT_VY[0], CR_GRIT_VY[1]);
                let life = r.range(CR_GRIT_LIFE[0], CR_GRIT_LIFE[1]);
                let col = r.pick(&[s[6], s[5], s[4], s[3]]);
                let size = if r.chance(0.35) { 2.0 } else { 1.0 };
                self.ps.spawn(P::GRIT, px, py, vx, vy, life, col, size, 0.0, 0);
            }
        }
        if r.chance(0.5) {
            let x = sx + lean * u1 + r.range(CR_DUST_X[0], CR_DUST_X[1]);
            let vx = r.sign() * r.range(CR_DUST_VX[0], CR_DUST_VX[1]);
            let vy = r.range(CR_DUST_VY[0], CR_DUST_VY[1]);
            let life = r.range(CR_DUST_LIFE[0], CR_DUST_LIFE[1]);
            let size = r.range(CR_DUST_SIZE[0], CR_DUST_SIZE[1]);
            self.ps.spawn(P::DUST, x, -u1 * sh, vx, vy, life, dust, size, 0.0, 0);
        }
    }

    fn draw_shard(&self, p: &mut Painter, s: &Spike) {
        let t = self.t;
        let gr = self.grown(s);
        if gr <= 0.0 {
            return;
        }
        if t < s.split {
            let white = t - s.at < 0.04 || t > s.split - 0.045;
            let crack = smooth(CRACK + (if s.main { 0.0 } else { 0.05 }), s.split - 0.03, t);
            let sw = (t - s.at) * 0.9 - 0.15;
            let glint = if sw > 0.0 && sw % 1.2 < 0.55 { (sw % 1.2) / 0.55 } else { -1.0 };
            // a white-hot spike throws light whole, a stone one only from its cracks
            let draw = |p: &mut Painter| {
                draw_spike(
                p,
                s.x,
                0.0,
                s.h * gr,
                s.w,
                s.lean * js::min(1.0, gr),
                &s.look,
                &self.s,
                &SpikeOpts { white, glint, cracks: Some(&s.cracks), crack, heat: smooth(CRACK, s.split, t), glow_ramp: Some(&self.g), glow: self.glow[0], ..SpikeOpts::default() },
                )
            };
            if white {
                p.glowing(self.glow[0], draw);
            } else {
                draw(p);
            }
            return;
        }
        // split: two halves part along the ridge and tip away, crumbling from the top; the stump sinks
        let top = self.top_at(s);
        let gp = self.gap(s);
        let tp = self.tip(s);
        let sink = smooth(s.split + FALL, s.split + FALL + SINK, t) * s.h * (s.cut + 0.06);
        if sink >= s.h * (s.cut + 0.05) {
            return;
        }
        for half in [-1.0, 1.0] {
            draw_spike(
                p,
                s.x + (half * gp) / 2.0,
                sink,
                s.h,
                s.w,
                s.lean + half * tp,
                &s.look,
                &self.s,
                &SpikeOpts {
                    half,
                    clip: top,
                    floor: 0.0,
                    cracks: Some(&s.cracks),
                    crack: 1.0,
                    heat: 1.0 - smooth(s.split, s.split + 0.45, t),
                    glow_ramp: Some(&self.g),
                    glow: self.glow[0],
                    ..SpikeOpts::default()
                },
            );
        }
    }
}

impl Sim for EarthSpike {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (s, g, r) = (self.s.clone(), self.g.clone(), self.r.clone());
        let (dust, dust2) = (self.dust, self.dust2);
        let f = js::min(1.0, dt * 120.0);
        // the floor splits open: grit hops out of the cracks as they run, dust puffs from them
        if t < UP {
            let l = self.open();
            for c in &self.cracks {
                if r.chance(0.35 * f) {
                    let idx = js::min((c.len() - 1) as f64, (r.range(0.0, l) * c.len() as f64).floor()) as usize;
                    let q = c[idx];
                    let vx = r.range(OPEN_GRIT_VX[0], OPEN_GRIT_VX[1]);
                    let vy = -r.range(OPEN_GRIT_VY[0], OPEN_GRIT_VY[1]);
                    let life = r.range(OPEN_GRIT_LIFE[0], OPEN_GRIT_LIFE[1]);
                    let col = r.pick(&[s[5], s[4]]);
                    self.ps.spawn(P::GRIT, q[0], -1.0, vx, vy, life, col, 1.0, 0.0, 0);
                    if r.chance(0.25) {
                        let vx = r.range(OPEN_DUST_VX[0], OPEN_DUST_VX[1]);
                        let vy = -r.range(OPEN_DUST_VY[0], OPEN_DUST_VY[1]);
                        let life = r.range(OPEN_DUST_LIFE[0], OPEN_DUST_LIFE[1]);
                        let size = r.range(OPEN_DUST_SIZE[0], OPEN_DUST_SIZE[1]);
                        self.ps.spawn(P::DUST, q[0], -1.0, vx, vy, life, dust2, size, 0.0, 0);
                    }
                }
            }
            if t > 0.12 && r.chance(0.2 * f) {
                let x = r.sign() * r.range(MOUND_X[0], MOUND_X[1]);
                let y = -r.range(MOUND_Y[0], MOUND_Y[1]);
                let vx = r.sign() * r.range(MOUND_VX[0], MOUND_VX[1]);
                let vy = -r.range(MOUND_VY[0], MOUND_VY[1]);
                let life = r.range(MOUND_LIFE[0], MOUND_LIFE[1]);
                let size = r.range(MOUND_SIZE[0], MOUND_SIZE[1]);
                self.ps.spawn(P::DUST, x, y, vx, vy, life, dust2, size, 0.0, 0);
            }
        }
        for si in 0..self.spikes.len() {
            if !self.spikes[si].up && t >= self.spikes[si].at {
                self.spikes[si].up = true;
                self.erupt(si);
            }
            if !self.spikes[si].split0 && t >= self.spikes[si].split {
                self.spikes[si].split0 = true;
                let sp = &self.spikes[si];
                let (x, h, lean) = (sp.x, sp.h, sp.lean);
                self.ps.spawn(P::STAR, x + lean * 0.5, -h * 0.55, 0.0, -2.0, 0.3, s[7], 2.5, 0.0, 0);
            }
            // crumbling from the top: each band that goes turns to rubble
            if t >= self.spikes[si].split {
                let top = self.top_at(&self.spikes[si]);
                while self.spikes[si].top - top > 0.045 || (top <= self.spikes[si].cut + 1e-6 && self.spikes[si].top > self.spikes[si].cut + 1e-6) {
                    let u1 = self.spikes[si].top;
                    let u0 = js::max(top, self.spikes[si].top - 0.11);
                    self.crumble(si, u0, u1);
                    self.spikes[si].top = u0;
                    if u0 <= self.spikes[si].cut + 1e-6 {
                        break;
                    }
                }
            }
            let sp = &self.spikes[si];
            let (sx, sh, sw, lean, at, split, up, main) = (sp.x, sp.h, sp.w, sp.lean, sp.at, sp.split, sp.up, sp.main);
            // cracking: grit and dust dribble out of the cracks
            if t < split && t > CRACK && r.chance(0.12 * f) {
                let u = r.range(DRIB_U[0], DRIB_U[1]);
                let x = sx + lean * u + r.range(DRIB_X[0], DRIB_X[1]);
                let vx = r.range(DRIB_VX[0], DRIB_VX[1]);
                let vy = -r.range(DRIB_VY[0], DRIB_VY[1]);
                let life = r.range(DRIB_LIFE[0], DRIB_LIFE[1]);
                let col = r.pick(&[s[5], s[4]]);
                self.ps.spawn(P::GRIT, x, -u * sh, vx, vy, life, col, 1.0, 0.0, 0);
                if r.chance(0.3) {
                    let vx = r.range(DRIB_DUST_VX[0], DRIB_DUST_VX[1]);
                    let vy = -r.range(DRIB_DUST_VY[0], DRIB_DUST_VY[1]);
                    let life = r.range(DRIB_DUST_LIFE[0], DRIB_DUST_LIFE[1]);
                    let size = r.range(DRIB_DUST_SIZE[0], DRIB_DUST_SIZE[1]);
                    self.ps.spawn(P::DUST, sx + lean * u, -u * sh, vx, vy, life, dust, size, 0.0, 0);
                }
            }
            // while it stands, pebbles trickle off its flanks and light glints off its edges
            if up && t < split && t > at + 0.2 && r.chance(0.05 * f) {
                let u = r.range(TRICKLE_U[0], TRICKLE_U[1]);
                let sd = r.sign();
                let vx = sd * r.range(TRICKLE_VX[0], TRICKLE_VX[1]);
                let vy = -r.range(TRICKLE_VY[0], TRICKLE_VY[1]);
                let life = r.range(TRICKLE_LIFE[0], TRICKLE_LIFE[1]);
                let col = r.pick(&[s[6], s[5]]);
                self.ps.spawn(P::GRIT, sx + lean * u + sd * (sw / 2.0) * (1.0 - u), -u * sh, vx, vy, life, col, 1.0, 0.0, 0);
            }
            if main && up && t < split && t > at + 0.25 && r.chance(0.03 * f) {
                let x = sx + r.range(GLINT_X[0], GLINT_X[1]);
                let y = -r.range(GLINT_Y[0], sh * GLINT_Y[1]);
                let life = r.range(GLINT_LIFE[0], GLINT_LIFE[1]);
                let col = if r.chance(0.5) { s[7] } else { g[3] };
                let size = r.range(GLINT_SIZE[0], GLINT_SIZE[1]);
                self.ps.spawn(P::STAR, x, y, 0.0, -2.0, life, col, size, 0.0, 0);
            }
            // the stump sinking pushes up a last puff of dust
            if t > split + FALL && t < split + FALL + SINK * 0.8 && r.chance(0.15 * f) {
                let x = sx + r.range(-sw / 2.0, sw / 2.0);
                let y = -r.range(STUMP_Y[0], STUMP_Y[1]);
                let vx = r.sign() * r.range(STUMP_VX[0], STUMP_VX[1]);
                let vy = -r.range(STUMP_VY[0], STUMP_VY[1]);
                let life = r.range(STUMP_LIFE[0], STUMP_LIFE[1]);
                let size = r.range(STUMP_SIZE[0], STUMP_SIZE[1]);
                self.ps.spawn(P::DUST, x, y, vx, vy, life, dust2, size, 0.0, 0);
            }
        }
        let mut i = self.bits.list.len();
        while i > 0 {
            i -= 1;
            if self.bits.list[i].life - dt <= 0.0 {
                self.extra.remove(i);
            }
        }
        self.bits.update(dt);
        // stones that land hard kick up a little dust
        for (i, b) in self.bits.list.iter().enumerate() {
            if b.rest && !self.extra[i].1 {
                self.extra[i].1 = true;
                for _ in 0..2 {
                    let x = b.x + r.range(REST_X[0], REST_X[1]);
                    let vx = r.sign() * r.range(REST_VX[0], REST_VX[1]);
                    let vy = -r.range(REST_VY[0], REST_VY[1]);
                    let life = r.range(REST_LIFE[0], REST_LIFE[1]);
                    let size = r.range(REST_SIZE[0], REST_SIZE[1]);
                    self.ps.spawn(P::DUST, x, -0.5, vx, vy, life, dust2, size, 0.0, 0);
                }
            }
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (s, g, t) = (&self.s, &self.g, self.t);
        // the cracks in the floor: a glowing seam that cools to a dark scar, then fades
        let l = self.open();
        let hk = self.heat();
        let fade = 1.0 - smooth(DUR - 1.1, DUR - 0.3, t);
        p.glowing(self.glow[0] * hk, |p| {
            for c in &self.cracks {
                let m = js::max(2.0, (c.len() as f64 * l).ceil()) as usize;
                for k in 1..m {
                    let [x0, y0] = c[k - 1];
                    let [x1, y1] = c[k];
                    p.glowing(0.0, |p| p.line(x0, y0 + 1.0, x1, y1 + 1.0, s[0], fade));
                    p.line(x0, y0, x1, y1, if hk > 0.65 { g[4] } else if hk > 0.35 { g[3] } else if hk > 0.12 { g[2] } else if hk > 0.03 { g[1] } else { s[1] }, fade);
                }
            }
        });
        if hk > 0.0 {
            // the light over the cracks has no pixels of its own
            p.glow(0.0, GROUND_GLOW[0], GROUND_GLOW[1], g[2], GROUND_GLOW[2] * hk * self.glow[0]);
        }
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Back)));
        p.on(Layer::Base);
        for sp in &self.spikes {
            if sp.back {
                self.draw_shard(p, sp);
            }
        }
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (s, g, t) = (&self.s, &self.g, self.t);
        // before it breaks through, the floor heaves into a trembling mound
        if t < UP + 0.02 {
            let k = smooth(0.06, UP, t);
            let hm = MOUND[1] * k;
            let jx = js::sin(t * 95.0) * MOUND_JIT * k;
            if hm > 0.6 {
                p.shade(-MOUND[0], -hm - 1.0, MOUND[0], 1.0, |x, y, out| {
                    let dx = (x - jx) / 15.0;
                    let dy = y / hm;
                    let d = dx * dx + dy * dy;
                    if y > 0.5 || d > 1.18 {
                        return 0;
                    }
                    out.c = if d > 1.0 {
                        s[0]
                    } else if dy < -0.72 {
                        s[6]
                    } else if dx < -0.3 {
                        s[5]
                    } else if dx > 0.35 {
                        s[3]
                    } else {
                        s[4]
                    };
                    0
                });
            }
        }
        // slabs of floor shoved up around the base, sinking back as the spike crumbles
        if t >= UP {
            let sink = smooth(SPLIT + FALL, SPLIT + FALL + SINK, t) * 7.0;
            let a = 1.0 - smooth(SPLIT + FALL, SPLIT + FALL + SINK, t);
            for sl in &self.slabs {
                let gg = ease::out_back_s(clamp01((t - UP) / 0.1), 2.0);
                if a > 0.0 {
                    draw_rock(p, sl.x, -1.5 + sink, sl.s * js::min(1.0, gg), sl.a * gg, &sl.pts, s, a, t - UP < 0.04);
                }
            }
        }
        for sp in &self.spikes {
            if !sp.back {
                self.draw_shard(p, sp);
            }
        }
        // the main spike is always the last
        let m0 = &self.spikes[self.spikes.len() - 1];
        let leak = smooth(CRACK, SPLIT, t) * (1.0 - smooth(SPLIT, SPLIT + 0.5, t));
        if leak > 0.0 {
            p.glow_line(m0.x, -4.0, m0.x + m0.lean * 0.6, -m0.h * 0.6, LEAK[0], g[2], LEAK[1] * leak * self.glow[0]);
        }
        for (i, b) in self.bits.list.iter().enumerate() {
            draw_rock(p, b.x, b.y, b.s, b.a, &self.extra[i].0, s, js::min(1.0, b.life / 0.4), false);
        }
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Front)));
        // the hero frame: a flare where the tip breaks through, light running up the spike
        let m = m0;
        let e = t - m.at;
        if e > 0.0 && e < 0.2 {
            let gg = ease::out_back_s(clamp01(e / RISE), RAM);
            p.glowing(self.glow[0], |p| sparkle(p, m.x + m.lean, -m.h * gg, HERO_ARM * (1.0 - e / 0.2), s[7], g[3], 0.0));
            p.glow_line(m.x, 0.0, m.x + m.lean, -m.h * gg, HERO_LINE[0], g[3], HERO_LINE[1] * (1.0 - e / 0.2) * self.glow[0]);
        }
        self.lights.draw(p);
    }
}
