// The tint that floods the character and the gas round it are adapted from Sprite Fusion's open-source poison
// aura (https://www.spritefusion.com/pixel-art-vfx/poison), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{attract, lit, puff_reach, ring_fast, unlight, vapour, PuffLight, Puffs, PuffsOpts, PK};
use pixelfx::core::bounds::{self, box_reach, halo_reach, rect, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Curse",
        desc: "Wisps gather over the head, a skull stamps down with a flash, its eyes burn as the curse floods the body violet, then it cracks and crumbles.",
        tags: &["shadow", "curse", "debuff", "skull", "status", "dark", "magic", "one-shot"],
        canvas: reach!(extent),
        duration: 3.4,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        // palette: VOID
        options: r##"{ "palette": ["#06040b", "#150c26", "#2a1150", "#461a84", "#6f2cc0", "#9d5cec", "#cfa6ff", "#f6eaff"], "bone": ["#170f26", "#4a3a6e", "#7f6ea6", "#b3a4d4", "#e2d8f6"], "gather": 1, "gathering_glow": 1, "stamp_sparks": 22, "embers": 1, "skull_glow": 1, "haze": 1, "drip": 1, "tint": 0.6, "curse_glow": 1, "chunks": 24, "grit": 26, "dust": 7, "seed": 9 }"##,
        controls: &[
            Control { key: "gather", label: "Gathering motes", group: "Gathering", help: "How many wisps and motes gather over the head before the skull lands.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control::glow("gathering_glow", "Gathering"),
            Control { key: "stamp_sparks", label: "Stamp sparks", group: "Skull", help: "Sparks thrown off when the skull stamps down.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control { key: "embers", label: "Eye embers", group: "Skull", help: "How many embers and wisps rise off the burning eyes.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control::glow("skull_glow", "Skull"),
            Control { key: "haze", label: "Violet haze", group: "Curse", help: "How much violet haze swirls round the skull.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "drip", label: "Curse drip", group: "Curse", help: "How much of the curse runs down into the head.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "tint", label: "Body tint", group: "Curse", help: "How strongly the curse floods the body violet.", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control::glow("curse_glow", "Curse"),
            Control { key: "chunks", label: "Bone chunks", group: "Break", help: "Chunks of bone that tumble when the skull breaks.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control { key: "grit", label: "Grit", group: "Break", help: "Grit that rains down when the skull breaks.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "dust", label: "Dust puffs", group: "Break", help: "Dust that rises when the skull breaks.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
            Control { key: "bone", label: "Bone colours", group: "Colour", help: "Colours of the skull, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let cower = pose! { turn: 1, crouch: 6, lean: 2, hy: 1, fx: -6, fy: -38, bx: 7, by: -38, ffx: -4, fbx: 5 };
    Act {
        on_body: true,
        poses: Some(vec![
            key(-0.2, READY.clone()),
            key(0.3, pose! { turn: 0.9, hy: -1, fx: -9, fy: -19, bx: 10, by: -19, ffx: -3, fbx: 4 }),
            key_how(0.55, cower.clone(), "snap"),
            key(0.8, pose! { ..cower, crouch: 7 }),
            key(1.2, pose! { ..cower, crouch: 6, lean: 3 }),
            key(1.72, pose! { ..cower, crouch: 7, lean: 2 }),
            key(2.1, pose! { turn: 1, crouch: 4, lean: 3, hy: 2, fx: -8, fy: -15, bx: 9, by: -15, ffx: -4, fbx: 5 }),
            key(2.9, pose! { turn: 1, crouch: 3, lean: 1, fx: -8, fy: -16, bx: 9, by: -16, ffx: -3, fbx: 4 }),
            key(3.4, READY.clone()),
        ]),
        hits: vec![Hit { t: 0.55, stop: Some(0.09), shake: Some(0.2), amp: Some(2.0), ..Hit::DEFAULT }],
        ..Act::DEFAULT
    }
}

// where the skull hangs, and the beats: it stamps in, burns, cracks, breaks
// a range: low and high
type Rg = (f64, f64);
const SY: f64 = -60.0;
const STAMP: f64 = 0.55;
const CRACK: f64 = 1.72;
const BREAK: f64 = 1.98;

// the gathering: where the motes start (distance from the skull, squashed in y, speed round it) and the wisps
// (distance, size); the ring (radius, growth); the stamp's light on the head (how far below it, radius, strength),
// sparks (speed from, to, life from, to, lift) and soot (speed from, to, life from, to, size from, to, lift)
const GATHER_D: Rg = (22.0, 44.0);
const GATHER_FLAT: f64 = 0.8;
const GATHER_V: f64 = 60.0;
const WISP_D: Rg = (20.0, 34.0);
const WISP_SIZE: Rg = (3.0, 5.5);
const GATHER_RING: Rg = (4.0, 30.0);
// the pull inward outweighs the tangential speed, so what gathers stays within this much of where it starts
const GATHER_SLACK: f64 = 12.0;
const HEAD_LIGHT: (f64, f64, f64) = (12.0, 40.0, 0.6);
const STAMP_SPARK: (f64, f64, f64, f64, f64) = (80.0, 160.0, 0.2, 0.5, 30.0);
const STAMP_SOOT: (f64, f64, f64, f64, f64, f64, f64) = (20.0, 45.0, 0.6, 0.9, 2.5, 4.5, 10.0);
// the burning: embers (sideways speed, rise, life, how far above the eye), the eyes' smoke (spread, sideways speed,
// rise, life, size), the haze (x, y, sideways speed, vertical speed, life, size), the drip's motes (x, sideways speed,
// speed, life) and soot (x, sideways speed, speed, life, size), where they start below the skull's middle, and the
// stars on the head (box width and height with no actor, how far in from its edge, life, size, rise)
const EMBERS: (f64, Rg, Rg, f64) = (10.0, (20.0, 45.0), (0.5, 0.9), 3.0);
const EYE_SMOKE: (f64, f64, Rg, Rg, Rg) = (1.0, 5.0, (14.0, 26.0), (0.5, 0.8), (1.4, 2.4));
const SMOKE_HAZE: (f64, f64, f64, Rg, Rg, Rg) = (7.0, 6.0, 12.0, (-12.0, 4.0), (0.5, 0.8), (5.0, 8.0));
const DRIP: (f64, f64, Rg, Rg) = (4.0, 6.0, (40.0, 70.0), (0.25, 0.4));
const DRIP_SOOT: (f64, f64, Rg, Rg, Rg) = (3.5, 3.0, (14.0, 26.0), (0.45, 0.7), (1.2, 2.2));
const DRIP_AT: f64 = 9.0;
const STAR_BOX: Rg = (20.0, 30.0);
const STAR_INSET: f64 = 4.0;
const STAR_LIFE: Rg = (0.3, 0.5);
const STAR_SIZE: Rg = (1.0, 2.0);
const STAR_RISE: f64 = -6.0;
// the head's height when there's no actor
const HEAD: f64 = -38.0;
// the break: chunks (start x, y; push on the sideways speed by how far out, from, to, and a spread; vertical speed;
// gravity, drag, bounce; life; size), grit (x, y, sideways speed, vertical speed, life), dust (x, y, sideways speed,
// vertical speed, life, size, delay), what a landed chunk kicks up (sideways speed, rise, life, size), the eyes' last
// fire (sideways speed, rise, life, size) and the break's light (radius, strength), which has no drawn source and
// follows the skull's glow
const CHUNK_AT: Rg = (8.5, 9.0);
const CHUNK_PUSH: (f64, f64, f64) = (2.5, 6.0, 12.0);
const CHUNK_VY: Rg = (-70.0, 10.0);
const CHUNK_G: (f64, f64, f64) = (0.85, 0.4, 0.35);
const CHUNK_LIFE: Rg = (0.8, 1.2);
const CHUNK_S: Rg = (1.0, 2.4);
const FALL_GRIT: (f64, f64, f64, Rg, Rg) = (7.0, 8.0, 32.0, (-60.0, 20.0), (0.8, 1.3));
const FALL_DUST: (f64, Rg, f64, Rg, Rg, Rg, f64) = (7.0, (-8.0, 6.0), 25.0, (-20.0, 5.0), (0.5, 0.8), (2.0, 4.0), 0.1);
const LANDED: (f64, Rg, Rg, Rg) = (12.0, (4.0, 10.0), (0.35, 0.6), (1.5, 2.5));
const FLAME_PUFF: (f64, f64, f64, f64) = (6.0, -30.0, 0.5, 2.6);
const BREAK_LIGHT: Rg = (40.0, 0.5);
// the skull's slam (the scale it falls from and sheds), squash, shake and bob, and the eyes' fire swelling as it
// cracks; its sparkle's size and the stamp's shock ring (radius, growth)
const SLAM: Rg = (1.7, 0.7);
const SQUASH: f64 = 0.16;
const SHAKE: f64 = 4.0;
const BOB: f64 = 1.2;
const EYE_BURN: f64 = 0.4;
const SPARKLE: f64 = 14.0;
const SHOCK: Rg = (10.0, 26.0);
// the lit pixels that can sit within one block of the halo's cells: the skull's, a stamp spark's, an ember's, a gathered
// mote's, the ring's and a drip's, and a pixel of the cursed body
const SKULL_PX: f64 = 250.0;
const SPARK_PX: f64 = 2.5;
const EMBER_PX: f64 = 6.0;
const GATHER_PX: f64 = 40.0;
const RING_PX: f64 = 60.0;
const DRIP_PX: f64 = 4.0;
const BODY_PX: f64 = 0.5;

// the skull, the gathering and the stamp's sparks and soot, what burns off it, the break's
// chunks, grit and dust, the cursed body when there's an actor, and the light they throw
fn extent(o: &Opts) -> Extent {
    let (sg, gg, cg) = (o.num("skull_glow"), o.num("gathering_glow"), o.num("curse_glow"));
    let (head, body) = match o.actor() {
        Some(a) => (a.y, Some((a.x, a.y, a.w, a.h))),
        None => (HEAD, None),
    };
    let skull = Extent::point(0.0, SY);
    let fly = |x: [f64; 2], y: [f64; 2], vx: [f64; 2], vy: [f64; 2], life: f64| Fly::over(x, y, vx, vy, life);
    // the shaded box: scale up to SLAM.0, squash up to SQUASH, shaken by SHAKE * (BREAK - CRACK) and bobbing by BOB
    let (hw, hh) = (SW / 2.0 * SLAM.0 + 1.0, SH / 2.0 * SLAM.0 * (1.0 + SQUASH) + 1.0);
    let shake = SHAKE * (BREAK - CRACK) + 1.0;
    let body_skull = rect([-hw - shake, hw + shake], [SY - hh - BOB - 1.0, SY + hh + BOB + 1.0]).union(skull.grow(SPARKLE + 4.0));
    let eyes = rect([EYES[0][0] - 2.0 * shake, EYES[1][0] + 2.0 * shake], [SY + EYES[0][1] - 9.0, SY + EYES[0][1] + 1.0]);
    // the light with no drawn source: the stamp's on the head and the break's flash
    let lights = lit(Extent::point(0.0, head + HEAD_LIGHT.0), HEAD_LIGHT.1, HEAD_LIGHT.2 * sg).union(lit(skull, BREAK_LIGHT.0, BREAK_LIGHT.1 * sg));
    let ring = skull.grow(GATHER_RING.0 + GATHER_RING.1 + 1.0);
    let shock = Extent::point(0.0, SY + 2.0).grow(SHOCK.0 + SHOCK.1 + 3.0);
    let gather = rect([-GATHER_D.1, GATHER_D.1], [SY - GATHER_D.1 * GATHER_FLAT, SY + GATHER_D.1 * GATHER_FLAT]).grow(GATHER_SLACK + 4.0).union(ring);
    let gathering = halo_reach(gather, GATHER_PX * o.num("gather") + RING_PX, gg);
    let stamp = fly([-6.0, 6.0], [SY - 6.0, SY + 6.0], [0.0; 2], [0.0; 2], STAMP_SPARK.3).polar([0.0, TAU], [STAMP_SPARK.0, STAMP_SPARK.1]).push([0.0; 2], [-STAMP_SPARK.4; 2]);
    let soot = fly([-8.0, 8.0], [SY - 6.0, SY + 6.0], [-STAMP_SOOT.1, STAMP_SOOT.1], [-STAMP_SOOT.1 * 0.6 - STAMP_SOOT.6, STAMP_SOOT.1 * 0.6 - STAMP_SOOT.6], STAMP_SOOT.3);
    let puffs = puff_reach(PK::SOOT, &soot, STAMP_SOOT.5);
    let sparks = bounds::spark(&stamp, 0.0);
    // burning: embers and smoke off the eyes, haze, and the drips down into the head
    let eye_x = [EYES[0][0] - EYE_SMOKE.0, EYES[1][0] + EYE_SMOKE.0];
    let embers = bounds::ember(&fly([EYES[0][0], EYES[1][0]], [SY + EYES[0][1] - EMBERS.3; 2], [-EMBERS.0, EMBERS.0], [-(EMBERS.1).1, -(EMBERS.1).0], (EMBERS.2).1), 1.0);
    let smoke = puff_reach(PK::SOOT, &fly(eye_x, [SY + EYES[0][1] - EMBERS.3; 2], [-EYE_SMOKE.1, EYE_SMOKE.1], [-(EYE_SMOKE.2).1, -(EYE_SMOKE.2).0], (EYE_SMOKE.3).1), (EYE_SMOKE.4).1);
    let haze = vapour(&fly([-SMOKE_HAZE.0, SMOKE_HAZE.0], [SY - SMOKE_HAZE.1, SY + SMOKE_HAZE.1], [-SMOKE_HAZE.2, SMOKE_HAZE.2], [(SMOKE_HAZE.3).0, (SMOKE_HAZE.3).1], (SMOKE_HAZE.4).1), (SMOKE_HAZE.5).1, cg);
    let drip = bounds::mote(&fly([-DRIP.0, DRIP.0], [SY + DRIP_AT; 2], [-DRIP.1, DRIP.1], [(DRIP.2).0, (DRIP.2).1], (DRIP.3).1), 0.8).union(puff_reach(PK::SOOT, &fly([-DRIP_SOOT.0, DRIP_SOOT.0], [SY + DRIP_AT; 2], [-DRIP_SOOT.1, DRIP_SOOT.1], [(DRIP_SOOT.2).0, (DRIP_SOOT.2).1], (DRIP_SOOT.3).1), (DRIP_SOOT.4).1));
    let (sw, sh) = body.map_or((STAR_BOX.0, STAR_BOX.1 + head), |a| (a.2, a.3 - STAR_INSET + head));
    let stars = bounds::twinkle(&fly([-sw / 2.0, sw / 2.0], [head + STAR_INSET, sh], [0.0; 2], [STAR_RISE; 2], STAR_LIFE.1), STAR_SIZE.1);
    // the break
    let push = CHUNK_AT.0 * CHUNK_PUSH.1 + CHUNK_PUSH.2;
    let chunks = bounds::bits(B::CHUNK, &fly([-CHUNK_AT.0, CHUNK_AT.0], [SY - CHUNK_AT.1, SY + CHUNK_AT.1], [-push, push], [CHUNK_VY.0, CHUNK_VY.1], CHUNK_LIFE.1), CHUNK_G.0, CHUNK_G.1, CHUNK_G.2, CHUNK_S.1, CHUNK_S.1 + 1.0);
    let grit = bounds::grit(&fly([-FALL_GRIT.0, FALL_GRIT.0], [SY - FALL_GRIT.1, SY + FALL_GRIT.1], [-FALL_GRIT.2, FALL_GRIT.2], [(FALL_GRIT.3).0, (FALL_GRIT.3).1], (FALL_GRIT.4).1), 0.0, 2.0);
    let dust = puff_reach(PK::SOOT, &fly([-FALL_DUST.0, FALL_DUST.0], [SY + (FALL_DUST.1).0, SY + (FALL_DUST.1).1], [-FALL_DUST.2, FALL_DUST.2], [(FALL_DUST.3).0, (FALL_DUST.3).1], (FALL_DUST.4).1 + FALL_DUST.6), (FALL_DUST.5).1);
    let landed = puff_reach(PK::SOOT, &fly([-chunks.l, chunks.r], [-1.5; 2], [-LANDED.0, LANDED.0], [-(LANDED.1).1, -(LANDED.1).0], (LANDED.2).1), (LANDED.3).1);
    let flames = puff_reach(PK::FLAME, &fly([EYES[0][0], EYES[1][0]], [SY + EYES[0][1]; 2], [-FLAME_PUFF.0, FLAME_PUFF.0], [FLAME_PUFF.1; 2], FLAME_PUFF.2), FLAME_PUFF.3);
    // the cursed body: its box, outlined
    let tint = body.map_or(Extent::ZERO, |(x, y, w, h)| box_reach(x - 1.0, y - 1.0, x + w + 1.0, y + h + 1.0));
    let tint_px = body.map_or(0.0, |(_, _, w, h)| w * h * BODY_PX) * o.num("tint").min(1.0).ceil();
    // what throws light: the skull and what it burns and throws off, what drifts off the curse and the body it floods
    let skull_lit = halo_reach(body_skull.union(eyes.grow(2.0)).union(flames), SKULL_PX, sg)
        .union(halo_reach(sparks, SPARK_PX * o.num("stamp_sparks"), sg))
        .union(halo_reach(embers, EMBER_PX * o.num("embers"), sg));
    let curse_lit = halo_reach(drip, DRIP_PX * o.num("drip"), cg).union(halo_reach(stars, 2.0, cg)).union(halo_reach(tint, tint_px, cg));
    body_skull.union(eyes.grow(2.0)).union(lights).union(shock).union(gather).union(puffs).union(sparks).union(embers).union(smoke).union(haze).union(drip).union(stars).union(chunks).union(grit).union(dust).union(landed).union(flames).union(tint).union(skull_lit).union(gathering).union(curse_lit)
}

const SKULL: [&[u8]; 18] = [
    b"......kkkkk......",
    b"....kkhhhhlkk....",
    b"...khhhhhhlllk...",
    b"..khhhhhllllllk..",
    b".khhhhlllllllmmk.",
    b".khhhllllllllmmk.",
    b"khhllllllllllmmdk",
    b"khlldddllldddmmdk",
    b"khleeeeelleeeeedk",
    b"kleeeeeelleeeeedk",
    b"kleeeeeemleeeeedk",
    b"kmleeeelmmleeedkk",
    b".kmmlllmnnmlmddk.",
    b"..kmmlmnnnnmddk..",
    b"..kdmlllmmlmddk..",
    b"...kgtgtgtgtgk...",
    b"...kdgtgtgtgdk...",
    b"....kkkkkkkkk....",
];
const SW: f64 = 17.0;
const SH: f64 = 18.0;
const EYES: [[f64; 2]; 2] = [[-3.5, 1.5], [3.5, 1.5]];
fn in_skull(u: f64, v: f64) -> bool {
    u >= 0.0 && v >= 0.0 && u < SW && v < SH && SKULL[v as usize][u as usize] != b'.'
}
// cracks: jagged paths from the crown down to the sockets and out to the temple, each pixel with its turn to split
fn cracks() -> Vec<Option<f64>> {
    let mut out: Vec<Option<f64>> = vec![None; (SW * SH) as usize];
    let paths: [&[[f64; 2]]; 4] = [
        &[[8.0, 1.0], [7.0, 3.0], [8.0, 5.0], [6.0, 6.0], [5.0, 7.0]],
        &[[9.0, 1.0], [10.0, 3.0], [10.0, 4.0], [12.0, 6.0], [12.0, 7.0]],
        &[[4.0, 3.0], [3.0, 5.0], [2.0, 6.0]],
        &[[13.0, 4.0], [14.0, 6.0]],
    ];
    for path in paths {
        let len = (path.len() - 1) as f64;
        for k in 0..path.len() - 1 {
            let [x0, y0] = path[k];
            let [x1, y1] = path[k + 1];
            let steps = js::max((x1 - x0).abs(), (y1 - y0).abs());
            let mut s = 0.0;
            while s <= steps {
                let x = js::round(x0 + ((x1 - x0) * s) / steps);
                let y = js::round(y0 + ((y1 - y0) * s) / steps);
                let key = (y * SW + x) as usize;
                if out[key].is_none() {
                    out[key] = Some((k as f64 + s / js::max(1.0, steps)) / len);
                }
                s += 1.0;
            }
        }
    }
    out
}

// the skull at scale s (squashed by sq as it lands), shaken by (ox, oy)
#[allow(clippy::too_many_arguments)]
fn skull(p: &mut Painter, c: &[u32], k: &[u32], ck: &[Option<f64>], s: f64, sq: f64, ox: f64, oy: f64, white: bool, crack: f64, glow: f64) {
    let pal = |ch: u8| -> u32 {
        match ch {
            b'k' => k[0],
            b'd' => k[1],
            b'm' => k[2],
            b'l' => k[3],
            b'h' => k[4],
            b'e' => c[0],
            b'n' => c[0],
            b't' => k[3],
            b'g' => k[0],
            _ => 0,
        }
    };
    let cx = ox;
    let cy = SY + oy;
    let hw = (SW / 2.0) * s + 1.0;
    let hh = (SH / 2.0) * s * sq + 1.0;
    let tone = |x: f64, y: f64| -> u32 {
        let u = ((x - cx) / s + SW / 2.0).floor();
        let v = ((y - cy) / (s * sq) + SH / 2.0).floor();
        if !in_skull(u, v) {
            return 0;
        }
        let ch = SKULL[v as usize][u as usize];
        if white {
            return if ch == b'e' || ch == b'n' { c[5] } else { WHITE };
        }
        if let Some(q) = ck[(v * SW + u) as usize] {
            if q < crack {
                return if crack > 0.55 && (u + v) % 2.0 != 0.0 { c[6] } else { k[0] };
            }
        }
        pal(ch)
    };
    // the bone throws light, the black of its outline and sockets none
    let dark = |col: u32| col == k[0] || col == c[0];
    p.glowing(glow, |p| {
        p.shade(cx - hw, cy - hh, cx + hw, cy + hh, |x, y, _| {
            let col = tone(x, y);
            if dark(col) { 0 } else { col }
        })
    });
    p.shade(cx - hw, cy - hh, cx + hw, cy + hh, |x, y, _| {
        let col = tone(x, y);
        if dark(col) { col } else { 0 }
    });
}

// a socket burning: tongues of violet flame from a white root, licking up out of the eye
#[allow(clippy::too_many_arguments)]
fn eye_fire(p: &mut Painter, c: &[u32], x: f64, y: f64, t: f64, k: f64, i: usize) {
    if k <= 0.0 {
        return;
    }
    let i = i as f64;
    for j in [-0.6, 0.7] {
        let h = (1.5 + 3.0 * (0.5 + 0.5 * noise(t * 8.0 + j * 3.1 + i * 7.0, 4.0))) * k;
        let sw = noise(t * 4.0 + j * 2.0 + i * 3.0, 8.0) * 1.2;
        let mut d = 1.0;
        while d <= h {
            let u = d / h;
            p.dot(x + j + sw * u * u, y - d, if u < 0.3 { c[7] } else if u < 0.6 { c[6] } else if u < 0.85 { c[5] } else { c[4] }, if u < 0.75 { 1.0 } else { (1.0 - u) * 4.0 });
            d += 0.5;
        }
    }
    // the pupil: a hard white point in the dark
    p.px(x, y, WHITE);
    p.px(x - 1.0, y, c[6]);
}

struct Curse {
    c: Vec<u32>,
    k: Vec<u32>,
    r: Rng,
    a: Option<Actor>,
    ps: Particles,
    puffs: Puffs,
    dust: Puffs,
    bits: Bits,
    dusted: Vec<bool>,
    lights: Vec<Light>,
    cracks: Vec<Option<f64>>,
    t: f64,
    stamped: bool,
    broke: bool,
    acc: f64,
    head: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let k = fit(&o.ramp("bone"), 5);
    let r = Rng::new(o.num("seed"));
    let a = o.actor().cloned();
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![WHITE, c[7], c[6], c[5]]), haze: Some(c[4]), ..Default::default() });
    let puffs = Puffs::new(PuffsOpts {
        rng: r.clone(),
        flame: vec![WHITE, c[7], c[6], c[5], c[4], c[3], c[2], c[1], c[0]],
        soot: vec![mix(c[3], c[2], 0.5), mix(c[1], c[0], 0.3)],
        cap: mix(c[4], c[2], 0.5),
        rim: vec![c[6], c[5], c[4]],
        floor: Some(Box::new(|_| 0.0)),
    });
    let dust = Puffs::new(PuffsOpts {
        rng: r.clone(),
        flame: vec![WHITE; 9],
        soot: vec![mix(k[2], k[1], 0.4), mix(k[1], k[0], 0.5)],
        cap: k[3],
        rim: vec![k[4], k[3], k[2]],
        floor: Some(Box::new(|_| 0.0)),
    });
    let bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    let head = match &a {
        Some(a) => a.y,
        None => -38.0,
    };
    Box::new(Curse { c, k, r, a, ps, puffs, dust, bits, dusted: Vec::new(), lights: Vec::new(), cracks: cracks(), t: 0.0, stamped: false, broke: false, acc: 0.0, head })
}

impl Curse {
    // what each particle kind throws, as a share of its group's glow: the skull's sparks and embers, the gathering's
    // motes (the drip's once the skull has landed), the curse's haze and stars
    fn set_glows(&mut self, o: &Opts) {
        let (sg, gg, cg) = (o.num("skull_glow"), o.num("gathering_glow"), o.num("curse_glow"));
        self.ps.glow[P::SPARK as usize] = sg;
        self.ps.glow[P::EMBER as usize] = sg;
        self.ps.glow[P::MOTE as usize] = if self.stamped { cg } else { gg };
        self.ps.glow[P::VAPOUR as usize] = cg;
        self.ps.glow[P::STAR as usize] = cg;
    }
    fn light(&mut self, x: f64, y: f64, r: f64, c: u32, k: f64, life: f64) {
        self.lights.push(Light { x, y, r, color: c, k, life, max: life });
    }
}

impl Sim for Curse {
    fn update(&mut self, dt: f64, o: &Opts) {
        self.t += dt;
        let t = self.t;
        let c = self.c.clone();
        let k = self.k.clone();
        let r = self.r.clone();
        let (gather, embers, haze, drip) = (o.num("gather"), o.num("embers"), o.num("haze"), o.num("drip"));
        // wisps and motes gather over the head, spiralling in
        if t < STAMP - 0.05 {
            let kk = t / STAMP;
            self.acc += dt * (40.0 + 60.0 * kk) * gather;
            while self.acc > 1.0 {
                let a = r.range(0.0, TAU);
                let d = r.range(GATHER_D.0, GATHER_D.1);
                let col = r.pick(&[WHITE, c[7], c[6], c[5]]);
                let size = r.range(0.6, 1.0);
                self.ps.spawn(P::MOTE, js::cos(a) * d, SY + js::sin(a) * d * GATHER_FLAT, -js::sin(a) * GATHER_V, js::cos(a) * GATHER_V, 0.8, col, size, 0.0, 0);
                self.acc -= 1.0;
            }
            if r.chance(dt * 14.0) {
                let a = r.range(0.0, TAU);
                let d = r.range(WISP_D.0, WISP_D.1);
                let life = r.range(0.5, 0.7);
                let size = r.range(WISP_SIZE.0, WISP_SIZE.1);
                self.puffs.spawn(PK::SOOT, js::cos(a) * d, SY + js::sin(a) * d * 0.7, -js::sin(a) * 40.0, js::cos(a) * 30.0, life, size, 0.0, false);
            }
            attract(&mut self.ps.list, 0.0, SY, 9e5 * (0.4 + kk), 70.0, 0.6, 2.5, dt, |q| if q.k == P::MOTE { 1.0 } else { 0.0 }, 300.0);
            attract(&mut self.puffs.list, 0.0, SY, 5e5 * (0.4 + kk), 60.0, 0.7, 3.5, dt, |_| 1.0, 120.0);
        }
        if t >= STAMP && !self.stamped {
            self.stamped = true;
            self.ps.list.clear();
            self.puffs.list.clear();
            self.light(0.0, self.head + HEAD_LIGHT.0, HEAD_LIGHT.1, c[4], HEAD_LIGHT.2, 0.5);
            for _ in 0..o.num("stamp_sparks") as usize {
                let a = r.range(0.0, TAU);
                let sp = r.range(STAMP_SPARK.0, STAMP_SPARK.1);
                let life = r.range(STAMP_SPARK.2, STAMP_SPARK.3);
                self.ps.spawn(P::SPARK, js::cos(a) * 6.0, SY + js::sin(a) * 6.0, js::cos(a) * sp, js::sin(a) * sp - STAMP_SPARK.4, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..6 {
                let a = r.range(0.0, TAU);
                let sp = r.range(STAMP_SOOT.0, STAMP_SOOT.1);
                let life = r.range(STAMP_SOOT.2, STAMP_SOOT.3);
                let size = r.range(STAMP_SOOT.4, STAMP_SOOT.5);
                self.puffs.spawn(PK::SOOT, js::cos(a) * 8.0, SY + js::sin(a) * 6.0, js::cos(a) * sp, js::sin(a) * sp * 0.6 - STAMP_SOOT.6, life, size, 0.0, false);
            }
        }
        // it burns: embers and thin smoke off the eyes, a violet haze round it, the curse dripping onto the head
        if self.stamped && !self.broke {
            for [ex, ey] in EYES {
                if r.chance(dt * 9.0 * embers) {
                    let vx = r.range(-EMBERS.0, EMBERS.0);
                    let vy = -r.range(EMBERS.1.0, EMBERS.1.1);
                    let life = r.range(EMBERS.2.0, EMBERS.2.1);
                    self.ps.spawn(P::EMBER, ex, SY + ey - EMBERS.3, vx, vy, life, c[6], 1.0, 0.0, 0);
                }
                if r.chance(dt * 7.0) {
                    let x = ex + r.range(-EYE_SMOKE.0, EYE_SMOKE.0);
                    let vx = r.range(-EYE_SMOKE.1, EYE_SMOKE.1);
                    let vy = -r.range(EYE_SMOKE.2.0, EYE_SMOKE.2.1);
                    let life = r.range(EYE_SMOKE.3.0, EYE_SMOKE.3.1);
                    let size = r.range(EYE_SMOKE.4.0, EYE_SMOKE.4.1);
                    self.puffs.spawn(PK::SOOT, x, SY + ey - EMBERS.3, vx, vy, life, size, 0.0, false);
                }
            }
            if r.chance(dt * 8.0 * haze) {
                let x = r.range(-SMOKE_HAZE.0, SMOKE_HAZE.0);
                let y = SY + r.range(-SMOKE_HAZE.1, SMOKE_HAZE.1);
                let vx = r.range(-SMOKE_HAZE.2, SMOKE_HAZE.2);
                let vy = r.range(SMOKE_HAZE.3.0, SMOKE_HAZE.3.1);
                let life = r.range(SMOKE_HAZE.4.0, SMOKE_HAZE.4.1);
                let col = if r.chance(0.5) { c[3] } else { c[4] };
                let size = r.range(SMOKE_HAZE.5.0, SMOKE_HAZE.5.1);
                self.ps.spawn(P::VAPOUR, x, y, vx, vy, life, col, size, 0.0, 0);
            }
            // the curse runs down from the skull into the head
            if r.chance(dt * 12.0 * drip) {
                let x = r.range(-DRIP.0, DRIP.0);
                let vx = r.range(-DRIP.1, DRIP.1);
                let vy = r.range(DRIP.2.0, DRIP.2.1);
                let life = r.range(DRIP.3.0, DRIP.3.1);
                let col = if r.chance(0.5) { c[6] } else { c[5] };
                self.ps.spawn(P::MOTE, x, SY + DRIP_AT, vx, vy, life, col, 0.8, 0.0, 0);
            }
            if r.chance(dt * 10.0) {
                let x = r.range(-DRIP_SOOT.0, DRIP_SOOT.0);
                let vx = r.range(-DRIP_SOOT.1, DRIP_SOOT.1);
                let vy = r.range(DRIP_SOOT.2.0, DRIP_SOOT.2.1);
                let life = r.range(DRIP_SOOT.3.0, DRIP_SOOT.3.1);
                let size = r.range(DRIP_SOOT.4.0, DRIP_SOOT.4.1);
                self.puffs.spawn(PK::SOOT, x, SY + DRIP_AT, vx, vy, life, size, 0.0, false);
            }
            if t > STAMP + 0.3 && r.chance(dt * 5.0) {
                let (aw, ah) = match &self.a {
                    Some(a) => (Some(a.w), Some(a.h)),
                    None => (None, None),
                };
                let x = r.range(-1.0, 1.0) * (match aw {
                    Some(w) => w / 2.0,
                    None => STAR_BOX.0 / 2.0,
                });
                let y = self.head
                    + r.range(
                        STAR_INSET,
                        match ah {
                            Some(h) => h - STAR_INSET,
                            None => STAR_BOX.1,
                        },
                    );
                let life = r.range(STAR_LIFE.0, STAR_LIFE.1);
                let size = r.range(STAR_SIZE.0, STAR_SIZE.1);
                self.ps.spawn(P::STAR, x, y, 0.0, STAR_RISE, life, c[6], size, 0.0, 0);
            }
        }
        if t >= BREAK && !self.broke {
            self.broke = true;
            // the skull breaks: chunks of bone tumble and bounce, grit rains, dust and the last of the fire rise
            for _ in 0..o.num("chunks") as usize {
                let mut x;
                let mut y;
                loop {
                    x = r.range(-CHUNK_AT.0, CHUNK_AT.0);
                    y = r.range(-CHUNK_AT.1, CHUNK_AT.1);
                    if in_skull((x + SW / 2.0).floor(), (y + SH / 2.0).floor()) {
                        break;
                    }
                }
                self.bits.add(Bit {
                    kind: B::CHUNK,
                    x,
                    y: SY + y,
                    vx: x * r.range(CHUNK_PUSH.0, CHUNK_PUSH.1) + r.range(-CHUNK_PUSH.2, CHUNK_PUSH.2),
                    vy: r.range(CHUNK_VY.0, CHUNK_VY.1),
                    g: CHUNK_G.0,
                    drag: CHUNK_G.1,
                    bounce: CHUNK_G.2,
                    life: r.range(CHUNK_LIFE.0, CHUNK_LIFE.1),
                    a: r.range(0.0, TAU),
                    va: r.range(-14.0, 14.0),
                    s: r.range(CHUNK_S.0, CHUNK_S.1),
                    ramp: Some(vec![k[0], k[1], k[2], k[3], k[4]]),
                    ..Bit::default()
                });
                self.dusted.push(false);
            }
            for _ in 0..o.num("grit") as usize {
                let x = r.range(-FALL_GRIT.0, FALL_GRIT.0);
                let y = SY + r.range(-FALL_GRIT.1, FALL_GRIT.1);
                let vx = r.range(-FALL_GRIT.2, FALL_GRIT.2);
                let vy = r.range(FALL_GRIT.3.0, FALL_GRIT.3.1);
                let life = r.range(FALL_GRIT.4.0, FALL_GRIT.4.1);
                let col = r.pick(&[k[2], k[3], k[3], k[4]]);
                let size = if r.chance(0.3) { 2.0 } else { 1.0 };
                self.ps.spawn(P::GRIT, x, y, vx, vy, life, col, size, 0.0, 0);
            }
            for _ in 0..o.num("dust") as usize {
                let x = r.range(-FALL_DUST.0, FALL_DUST.0);
                let y = SY + r.range(FALL_DUST.1.0, FALL_DUST.1.1);
                let vx = r.range(-FALL_DUST.2, FALL_DUST.2);
                let vy = r.range(FALL_DUST.3.0, FALL_DUST.3.1);
                let life = r.range(FALL_DUST.4.0, FALL_DUST.4.1);
                let size = r.range(FALL_DUST.5.0, FALL_DUST.5.1);
                let delay = r.range(0.0, FALL_DUST.6);
                self.dust.spawn(PK::SOOT, x, y, vx, vy, life, size, delay, false);
            }
            for [ex, ey] in EYES {
                self.puffs.spawn(PK::FLAME, ex, SY + ey, js::sign(ex) * FLAME_PUFF.0, FLAME_PUFF.1, FLAME_PUFF.2, FLAME_PUFF.3, 0.0, false);
            }
            self.light(0.0, SY, BREAK_LIGHT.0, c[5], BREAK_LIGHT.1, 0.25);
        }
        let mut i = self.lights.len();
        while i > 0 {
            i -= 1;
            self.lights[i].life -= dt;
            if self.lights[i].life <= 0.0 {
                self.lights.remove(i);
            }
        }
        // chunks that land kick up a little dust (JS marks them b.dusted; core Bits drop the same ones we drop here)
        let mut i = self.bits.list.len();
        while i > 0 {
            i -= 1;
            if self.bits.list[i].life - dt <= 0.0 {
                self.dusted.remove(i);
            }
        }
        self.bits.update(dt);
        for (i, b) in self.bits.list.iter().enumerate() {
            if b.rest && !self.dusted[i] {
                self.dusted[i] = true;
                let vx = r.range(-LANDED.0, LANDED.0);
                let vy = -r.range(LANDED.1.0, LANDED.1.1);
                let life = r.range(LANDED.2.0, LANDED.2.1);
                let size = r.range(LANDED.3.0, LANDED.3.1);
                self.dust.spawn(PK::SOOT, b.x, -1.5, vx, vy, life, size, 0.0, false);
            }
        }
        self.ps.update(dt);
        self.puffs.update(dt);
        self.dust.update(dt);
        self.set_glows(o);
    }

    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        p.on(Layer::Front);
        self.puffs.draw(p, PK::SOOT, Some(PuffLight { x: 0.0, y: SY, k: if self.stamped && !self.broke { 0.8 } else { 0.3 }, reach: 50.0 }));
        self.dust.draw(p, PK::SOOT, None);
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Back)));
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let (c, k, t) = (&self.c, &self.k, self.t);
        let tint = o.num("tint");
        // the curse floods down the body from the head, a bright front ahead of it, then ebbs
        let flood = smooth(STAMP + 0.04, STAMP + 0.42, t);
        let ebb = 1.0 - smooth(BREAK + 0.15, BREAK + 0.75, t);
        if let Some(a) = &self.a {
            if flood > 0.0 && ebb > 0.0 {
                let kk = ebb;
                let pulse = 0.85 + 0.15 * js::sin(t * 9.0);
                let pixels = a.pixels.as_deref().unwrap_or(&[]);
                let (aw, ah) = (a.w as usize, a.h as usize);
                p.glowing(o.num("curse_glow"), |p| {
                    for my in 0..ah {
                        let u = my as f64 / a.h;
                        if u > flood + 0.06 {
                            break;
                        }
                        let edge = flood < 1.0 && (u - flood).abs() < 0.05;
                        let band = flood >= 1.0 && (u - (((t - STAMP) * 1.3) % 1.4) + 0.2).abs() < 0.06;
                        for mx in 0..aw {
                            let c0 = pixels[my * aw + mx];
                            if c0 == 0 {
                                continue;
                            }
                            let l = luma(c0);
                            let cc = if l > 0.72 {
                                c[6]
                            } else if l > 0.5 {
                                c[5]
                            } else if l > 0.33 {
                                c[4]
                            } else if l > 0.18 {
                                c[3]
                            } else {
                                c[2]
                            };
                            p.blend(
                                a.x + mx as f64,
                                a.y + my as f64,
                                if edge { c[7] } else if band { c[6] } else { cc },
                                if edge { 0.85 } else if band { 0.7 * kk } else { tint * kk * pulse },
                            );
                        }
                    }
                    // a crawling violet edge round the cursed body
                    let (c6, c4, h) = (c[6], c[4], a.h);
                    p.outline(
                        &a.mask,
                        a.x,
                        a.y,
                        |mx: f64, my: f64| if js::sin(my * 0.7 - t * 14.0 + mx * 0.3) > 0.2 { c6 } else { c4 },
                        |_mx: f64, my: f64| if my / h <= flood { kk } else { 0.0 },
                    );
                });
            }
        }
        // the gathering: a ring closing in on where the skull will be
        if t < STAMP {
            let q = t / STAMP;
            if q > 0.15 {
                p.glowing(o.num("gathering_glow"), |p| ring_fast(p, 0.0, SY, GATHER_RING.0 + GATHER_RING.1 * (1.0 - ease::in_quad(q)), 1.0, if q > 0.7 { c[5] } else if q > 0.4 { c[4] } else { c[3] }, 1.0));
            }
        }
        // the skull: it slams down from big and pale, squashes, bobs while it burns, shakes as it cracks
        if (STAMP..BREAK).contains(&t) {
            let u = (t - STAMP) / 0.1;
            let s = if u < 1.0 { SLAM.0 - SLAM.1 * ease::in_quad(u) } else { 1.0 };
            let land = t - STAMP - 0.1;
            let sq = if land > 0.0 { 1.0 - SQUASH * js::exp(-land * 18.0) * js::cos(land * 40.0) } else { 1.0 };
            let shake = if t > CRACK { (t - CRACK) * SHAKE } else { 0.0 };
            let ox = js::round(js::sin(t * 61.0) * shake);
            let oy = if land > 0.0 { js::round(js::sin(t * 3.4) * BOB) } else { 0.0 };
            let sg = o.num("skull_glow");
            skull(p, c, k, &self.cracks, s, sq, ox, oy, t < STAMP + 0.067, smooth(CRACK, BREAK, t), sg);
            let burn = smooth(STAMP + 0.1, STAMP + 0.25, t);
            p.glowing(sg, |p| {
                if u >= 1.0 {
                    for (i, [ex, ey]) in EYES.iter().enumerate() {
                        eye_fire(p, c, ox + ex, SY + oy + ey, t, burn * (1.0 + EYE_BURN * smooth(CRACK, BREAK, t)), i);
                    }
                }
                if u < 1.2 {
                    sparkle(p, 0.0, SY, SPARKLE * (1.0 - u / 1.2), c[7], c[5], 0.0);
                }
            });
        }
        // the stamp's shock ring
        let ru = (t - STAMP - 0.08) / 0.3;
        if ru > 0.0 && ru < 1.0 {
            let c6 = c[6];
            ring_fast(p, 0.0, SY + 2.0, SHOCK.0 + SHOCK.1 * ease::out_cubic(ru), js::max(1.0, 2.5 * (1.0 - ru)), |v: f64, _: f64| if v > 0.5 { WHITE } else { c6 }, 1.2 - ru);
        }
        self.bits.draw(p);
        // the eyes' last fire throws light with the skull's
        p.glowing(o.num("skull_glow"), |p| self.puffs.draw(p, PK::FLAME, None));
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Front)));
        // the lights with no drawn source follow the skull's glow
        for l in &self.lights {
            let q = l.life / l.max;
            p.glow(l.x, l.y, l.r * (0.6 + 0.4 * q), l.color, l.k * q * q * o.num("skull_glow"));
        }
        // bone keeps its own colours under the glow (all but the stamp's white frame)
        if (STAMP + 0.067..BREAK).contains(&t) {
            unlight(
                p,
                -10.0,
                SY - 10.0,
                10.0,
                SY + 10.0,
                |x, y| {
                    let u = (x + SW / 2.0).floor();
                    let v = (y - SY + SH / 2.0).floor();
                    in_skull(u, v) && SKULL[v as usize][u as usize] != b'e'
                },
                0.2,
            );
        }
    }
}
