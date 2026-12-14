// The pull that swirls motes into the core and the collapse burst are adapted from Sprite Fusion's open-source
// black-hole (https://www.spritefusion.com/pixel-art-vfx/black-hole), the sparks, rings and smoke from his explosion,
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{attract, black_star, puff_reach, ring_fast, shard, unlight, PuffLight, Puffs, PuffsOpts, PK};
use pixelfx::core::bounds::{self, halo_reach, reach, rect, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Dark explosion",
        desc: "Motes swirl into a pulsing core, a black star cuts across a violet-white flash, and a black sphere burns at the rim, throws lit shards and smoke, then collapses.",
        tags: &["shadow", "explosion", "void", "dark", "magic", "impact", "one-shot"],
        canvas: reach!(extent),
        duration: 3.8,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        // palette: VOID
        options: r##"{ "palette": ["#06040b", "#150c26", "#2a1150", "#461a84", "#6f2cc0", "#9d5cec", "#cfa6ff", "#f6eaff"], "size": 16, "wave": 1, "charge": 1, "shards": 34, "sparks": 84, "embers": 28, "smoke": 24, "floor_smoke": 12, "flames": 10, "pop_sparks": 26, "dust": 1, "blast_glow": 1, "debris_glow": 1, "collapse_glow": 1, "seed": 6 }"##,
        controls: &[
            Control { key: "size", label: "Sphere size", group: "Blast", help: "Radius of the black sphere.", kind: ControlKind::Num { min: 10.0, max: 22.0, step: 0.5 } },
            Control { key: "wave", label: "Shockwave reach", group: "Blast", help: "How far the shock rings race out.", kind: ControlKind::Num { min: 0.6, max: 1.1, step: 0.05 } },
            Control { key: "charge", label: "Charge motes", group: "Blast", help: "How many motes swirl into the core before the blast.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control::glow("blast_glow", "Blast"),
            Control { key: "shards", label: "Shards", group: "Debris", help: "Shards of the void tumbling out and raining onto the floor.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "sparks", label: "Sparks", group: "Debris", help: "Sparks thrown by the blast.", kind: ControlKind::Count { min: 0, max: 180 } },
            Control { key: "embers", label: "Embers", group: "Debris", help: "Slow embers thrown by the blast.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "flames", label: "Flame puffs", group: "Debris", help: "Puffs of violet flame thrown upward.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control::glow("debris_glow", "Debris"),
            Control { key: "smoke", label: "Smoke puffs", group: "Smoke", help: "Billows of smoke thrown by the blast.", kind: ControlKind::Count { min: 0, max: 50 } },
            Control { key: "floor_smoke", label: "Floor smoke", group: "Smoke", help: "Smoke shoved out along the floor.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "dust", label: "Floor dust", group: "Smoke", help: "How much dust rolls out under the shock ring.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "pop_sparks", label: "Collapse sparks", group: "Collapse", help: "Sparks thrown when the sphere collapses.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control::glow("collapse_glow", "Collapse"),
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const Y: f64 = -54.0;
const REL: f64 = 0.52;
const BURN: f64 = 1.62;
const POP: f64 = 1.84;
// how far past the shove a puff still drifts on its own speed
const PUSH_OWN: f64 = 25.0;

// the blast: the rings' reach, the shards (speeds big and small, lift, gravity,
// drag big and small, bounce, life, sizes big and small), sparks, embers and smoke (speed, life, ...), the floor smoke,
// the flames, and the pop's ring, sparks, embers, puffs and the shove it gives what is near
const RING_R: [f64; 3] = [104.0, 62.0, 124.0];
const SHARD_BIG: [f64; 2] = [80.0, 170.0];
const SHARD_SMALL: [f64; 2] = [130.0, 220.0];
const SHARD_LIFT: [f64; 2] = [40.0, 110.0];
const SHARD_G: f64 = 0.75;
const SHARD_DRAG: [f64; 2] = [1.3, 1.7];
const SHARD_BOUNCE: f64 = 0.35;
const SHARD_LIFE: [f64; 2] = [1.6, 2.6];
const SHARD_SIZE: [f64; 4] = [6.0, 11.0, 3.0, 4.5];
const RIM_SHARD: f64 = 0.7;
const RIM_SPARK: f64 = 0.8;
const RIM_EMBER: f64 = 0.9;
const RIM_SMOKE: f64 = 0.9;
const SPARK: [f64; 5] = [120.0, 235.0, 0.2, 0.7, 50.0];
const EMBER: [f64; 5] = [30.0, 130.0, 1.3, 2.5, 40.0];
const SMOKE: [f64; 7] = [15.0, 70.0, 2.0, 2.8, 7.0, 12.0, 14.0];
const FLOOR_SMOKE: [f64; 11] = [10.0, 40.0, 2.0, 5.0, 50.0, 120.0, 10.0, 1.6, 2.4, 5.0, 9.0];
const FLAMES: [f64; 7] = [1.6, 30.0, 80.0, 0.3, 0.6, 2.0, 3.6];
const FLAME_LIFT: f64 = 30.0;
const POP_RING: f64 = 40.0;
const POP_SPARK: [f64; 5] = [120.0, 250.0, 0.2, 0.6, 40.0];
const POP_EMBER: [f64; 5] = [20.0, 90.0, 0.9, 1.6, 30.0];
const POP_PUFF: [f64; 8] = [20.0, 70.0, 1.1, 1.7, 3.0, 6.0, 3.0, 15.0];
const COLUMN: [f64; 10] = [6.0, -4.0, 6.0, 10.0, 20.0, 55.0, 1.3, 1.8, 7.0, 12.0];
// the pop shoves what is within PUSH[1] of the core by up to PUSH[0] px/s, and a little up
const PUSH: [f64; 2] = [90.0, 70.0];
// the charge: motes (start distance, tangential and inward speed), streaks, the dark wisps (distance, size, speed), the
// collapse's streaks and the contracting ring
const CHARGE_D: [f64; 2] = [36.0, 84.0];
const CHARGE_VT: [f64; 2] = [50.0, 110.0];
const CHARGE_VI: [f64; 2] = [10.0, 40.0];
const STREAK_D: [f64; 2] = [28.0, 70.0];
const WISP_D: [f64; 2] = [34.0, 60.0];
const WISP_SIZE: [f64; 2] = [3.0, 6.0];
const WISP_V: f64 = 40.0;
const COLLAPSE_D: [f64; 2] = [26.0, 48.0];
const CHARGE_RING: [f64; 2] = [3.0, 74.0];
const FLASH: f64 = 36.0;
const STAR_L: f64 = 60.0;
const SPHERE_FLAME: f64 = 12.0;
// the lit pixels that can sit within one block of the halo's cells: the sphere's rim and flames, the flash, a shock
// ring, the charge's ring and core, a charge mote, the star's edge; a shard, a spark, an ember and a flame puff of the
// debris; a pop spark and ember
const SPHERE_PX: f64 = 450.0;
const FLASH_PX: f64 = 3500.0;
const RING_PX: f64 = 400.0;
const CHARGE_PX: f64 = 120.0;
const MOTE_PX: f64 = 80.0;
const STAR_PX: f64 = 120.0;
const SHARD_PX: f64 = 5.0;
const SPARK_PX: f64 = 3.0;
const EMBER_PX: f64 = 1.0;
const FLAME_PX: f64 = 20.0;
// the burn: flames (speed, lift, life, size), soot (rise, life, size, sideways speed), sparks and embers (rise, life,
// sideways speed), and the dust under the shock ring, and the wisps shards shed
const BURN_FLAME: [f64; 8] = [10.0, 35.0, 10.0, 30.0, 0.25, 0.45, 1.2, 2.2];
const BURN_SOOT: [f64; 7] = [15.0, 35.0, 1.2, 1.7, 5.0, 9.0, 20.0];
const BURN_SPARK: [f64; 5] = [110.0, 200.0, 0.2, 0.5, 40.0];
const BURN_EMBER: [f64; 5] = [20.0, 50.0, 0.9, 1.6, 30.0];
const DUST_Y: [f64; 2] = [1.0, 3.0];
const DUST_V: [f64; 2] = [20.0, 50.0];
const DUST_VY: [f64; 2] = [4.0, 14.0];
const DUST_LIFE: [f64; 2] = [0.4, 0.8];
const DUST_SIZE: [f64; 2] = [1.5, 3.0];
const WISP: [f64; 7] = [4.0, 8.0, 16.0, 0.6, 0.9, 1.4, 2.4];
// the motes that gather drift this far past where they start (the pull outweighs the swirl)
const GATHER_SLACK: f64 = 16.0;

// how big the sphere gets: its pop-in overshoots (`out_back_s`) and it swells
fn sphere_max(rs: f64) -> f64 {
    let mut peak: f64 = 1.0;
    for i in 0..=100 {
        peak = peak.max(ease::out_back_s(i as f64 / 100.0, 2.4));
    }
    rs * peak.max(1.0) * 1.08
}

// the sphere with its flame, the star, the flash, the charge, the rings in the air and on the floor, every light, and
// what the blast throws: shards, sparks, embers, smoke, flames, dust, the collapse's and the pop's
fn extent(o: &Opts) -> Extent {
    let (rs, wave) = (o.num("size"), o.num("wave"));
    let big = sphere_max(rs);
    let core = Extent::point(0.0, Y);
    let body = reach(0.0, Y, big + SPHERE_FLAME * 1.5 + 2.0 + 1.0).union(reach(0.0, Y, STAR_L + 3.0)).union(reach(0.0, Y, FLASH + 1.5));
    let charge = reach(0.0, Y, CHARGE_RING[0] + CHARGE_RING[1] + 1.5).union(reach(0.0, Y, 13.0));
    let r_air = RING_R.iter().fold(0.0f64, |m, r| m.max(r * wave)).max(rs) + 1.0;
    let rf = ((RING_R[0] * wave).powi(2) - Y * Y).max(0.0).sqrt();
    let floor = if rf > 0.0 {
        rect([-rf - 1.0, rf + 1.0], [0.5 - rf * 0.16 - 4.0, 0.5 + rf * 0.16 + 4.0])
    } else {
        core
    };
    // the rings in the air are cut off at the floor
    let mut air = reach(0.0, Y, r_air);
    air.b = air.b.min(2.0);
    let rings = air.union(floor);
    // what the charge pulls in
    let motes = rect([-(CHARGE_D[1] + GATHER_SLACK + 20.0), CHARGE_D[1] + GATHER_SLACK + 20.0], [Y - (CHARGE_D[1] + GATHER_SLACK + 20.0), 1.0]);
    let streaks = reach(0.0, Y, STREAK_D[1] + 4.0);
    let wisps = reach(0.0, Y, WISP_D[1] + GATHER_SLACK + WISP_SIZE[1] * 1.7 + 1.0);
    let fly = |k: f64, life: f64| Fly::over([-k, k], [Y - k, Y + k], [0.0; 2], [0.0; 2], life);
    let spray = |k: f64, v: [f64; 2], lift: f64, life: f64| fly(k, life).polar([0.0, TAU], v).push([0.0; 2], [-lift; 2]);
    let sparks = bounds::spark(&spray(rs * RIM_SPARK, [SPARK[0], SPARK[1]], SPARK[4], SPARK[3]), 0.0)
        .union(bounds::spark(&spray(big, [BURN_SPARK[0], BURN_SPARK[1]], BURN_SPARK[4], BURN_SPARK[3]), 0.0))
        .union(bounds::spark(&spray(0.0, [POP_SPARK[0], POP_SPARK[1]], POP_SPARK[4], POP_SPARK[3]), 0.0));
    let embers = bounds::ember(&spray(rs * RIM_EMBER, [EMBER[0], EMBER[1]], EMBER[4], EMBER[3]), 1.0)
        .union(bounds::ember(&spray(0.0, [POP_EMBER[0], POP_EMBER[1]], POP_EMBER[4] + PUSH[0] * 0.3, POP_EMBER[3]), 1.0))
        .union(bounds::ember(&fly(big, BURN_EMBER[3]).push([-BURN_EMBER[4], BURN_EMBER[4]], [-BURN_EMBER[1], -BURN_EMBER[0]]), 1.0));
    let shards = bounds::shard(&spray(rs * RIM_SHARD, SHARD_BIG, SHARD_LIFT[1], SHARD_LIFE[1]), SHARD_G, SHARD_DRAG[0], SHARD_BOUNCE, SHARD_SIZE[1])
        .union(bounds::shard(&spray(rs * RIM_SHARD, SHARD_SMALL, SHARD_LIFT[1], SHARD_LIFE[1]), SHARD_G, SHARD_DRAG[1], SHARD_BOUNCE, SHARD_SIZE[3]))
        .grow(0.5);
    let wisp = puff_reach(PK::SOOT, &Fly::over([-shards.l, shards.r], [-shards.t, shards.b], [-WISP[0], WISP[0]], [-WISP[2], -WISP[1]], WISP[4]), WISP[6]);
    let flames = puff_reach(PK::FLAME, &spray(rs, [FLAMES[1], FLAMES[2]], FLAME_LIFT, FLAMES[4]), FLAMES[6])
        .union(puff_reach(PK::FLAME, &spray(big + 1.0, [BURN_FLAME[0], BURN_FLAME[1]], BURN_FLAME[3], BURN_FLAME[5]), BURN_FLAME[7]));
    // a flame that smoulders ends as soot a quarter bigger that keeps half its speed
    let ends = puff_reach(
        PK::SOOT,
        &Fly::over([-flames.l, flames.r], [-flames.t, flames.b], [-FLAMES[2] * 0.5, FLAMES[2] * 0.5], [-(FLAMES[2] + FLAME_LIFT) * 0.5 - 6.0, (FLAMES[2] + FLAME_LIFT) * 0.5], 1.6),
        FLAMES[6] * 1.25,
    );
    let smoke = puff_reach(PK::SOOT, &spray(rs * RIM_SMOKE, [SMOKE[0], SMOKE[1]], SMOKE[6], SMOKE[3]), SMOKE[5])
        .union(puff_reach(PK::SOOT, &Fly::over([-FLOOR_SMOKE[1], FLOOR_SMOKE[1]], [-FLOOR_SMOKE[3], -FLOOR_SMOKE[2]], [-FLOOR_SMOKE[5], FLOOR_SMOKE[5]], [-FLOOR_SMOKE[6], 0.0], FLOOR_SMOKE[8]), FLOOR_SMOKE[10]))
        .union(puff_reach(PK::SOOT, &Fly::over([-big, big], [Y - big, Y + big], [-BURN_SOOT[6], BURN_SOOT[6]], [-BURN_SOOT[1], -BURN_SOOT[0]], BURN_SOOT[3]), BURN_SOOT[5]))
        .union(puff_reach(PK::SOOT, &spray(POP_PUFF[6], [POP_PUFF[0], POP_PUFF[1]], POP_PUFF[7], POP_PUFF[3]), POP_PUFF[5]))
        .union(puff_reach(PK::SOOT, &Fly::over([-COLUMN[0], COLUMN[0]], [Y + COLUMN[1], Y + COLUMN[2]], [-COLUMN[3], COLUMN[3]], [-COLUMN[5], -COLUMN[4]], COLUMN[7]), COLUMN[9]))
        // what the pop shoves ends within PUSH[1] of the core (a puff at distance d is shoved by 90 (1 - d / 70) / drag,
        // under 70 - d), plus the little speed it still has
        .union(puff_reach(PK::SOOT, &Fly::over([-PUSH[1] - PUSH_OWN, PUSH[1] + PUSH_OWN], [Y - PUSH[1] - PUSH_OWN, Y + PUSH[1] + PUSH_OWN], [0.0; 2], [0.0; 2], 0.0), COLUMN[9]));
    let dust = bounds::dust(&Fly::over([-rf - 2.0, rf + 2.0], [-DUST_Y[1], -DUST_Y[0]], [-DUST_V[1], DUST_V[1]], [-DUST_VY[1], -DUST_VY[0]], DUST_LIFE[1]), DUST_SIZE[1]);
    let (bg, dg, cg) = (o.num("blast_glow"), o.num("debris_glow"), o.num("collapse_glow"));
    let pop_sparks = bounds::spark(&spray(0.0, [POP_SPARK[0], POP_SPARK[1]], POP_SPARK[4], POP_SPARK[3]), 0.0);
    let pop_embers = bounds::ember(&spray(0.0, [POP_EMBER[0], POP_EMBER[1]], POP_EMBER[4] + PUSH[0] * 0.3, POP_EMBER[3]), 1.0);
    let thrown_sparks = bounds::spark(&spray(rs * RIM_SPARK, [SPARK[0], SPARK[1]], SPARK[4], SPARK[3]), 0.0).union(bounds::spark(&spray(big, [BURN_SPARK[0], BURN_SPARK[1]], BURN_SPARK[4], BURN_SPARK[3]), 0.0));
    let lit_by = halo_reach(reach(0.0, Y, big + SPHERE_FLAME * 1.5 + 3.0), SPHERE_PX, bg)
        .union(halo_reach(reach(0.0, Y, FLASH + 1.5), FLASH_PX, bg))
        .union(halo_reach(rings, RING_PX, bg))
        .union(halo_reach(charge, CHARGE_PX, bg))
        .union(halo_reach(motes, MOTE_PX * o.num("charge"), bg))
        .union(halo_reach(streaks, STAR_PX, bg))
        .union(halo_reach(flames, FLAME_PX * (o.num("flames") + 12.0), bg))
        .union(halo_reach(shards, SHARD_PX * o.num("shards"), dg))
        .union(halo_reach(thrown_sparks, SPARK_PX * o.num("sparks"), dg))
        .union(halo_reach(embers, EMBER_PX * o.num("embers"), dg))
        .union(halo_reach(pop_sparks, SPARK_PX * o.num("pop_sparks"), cg))
        .union(halo_reach(pop_embers, EMBER_PX * 14.0, cg));
    body.union(charge).union(rings).union(motes).union(streaks).union(wisps).union(sparks).union(embers).union(shards).union(wisp).union(flames).union(ends).union(smoke).union(dust).union(lit_by)
}

// a black sphere with a white rim and pointed tongues of violet flame
// `body` draws the black ball, otherwise its rim and flames, the part that throws light
fn sphere(p: &mut Painter, c: &[u32], r: f64, t: f64, heat: f64, body: bool) {
    if r < 0.6 {
        return;
    }
    let e0 = r + SPHERE_FLAME * heat + 2.0;
    p.shade(-e0, Y - e0, e0, Y + e0, |x, y, out| {
        let dx = x;
        let dy = y - Y;
        let d = (dx * dx + dy * dy).sqrt();
        if d > e0 {
            return 0;
        }
        if d < r - 0.5 {
            if !body {
                return 0;
            }
            let e = r - d;
            let ang = js::atan2(dy, dx);
            if e < 1.4 && js::cos(ang - 0.8) > 0.55 {
                return c[2];
            }
            if r > 8.0 && js::pow(dx + r * 0.45, 2.0) + js::pow(dy + r * 0.45, 2.0) < 1.6 {
                return c[3];
            }
            return c[0];
        }
        if body {
            return 0;
        }
        let e = d - (r - 0.5);
        if e < 1.0 {
            out.c = if js::sin(js::atan2(dy, dx) * 7.0 + t * 9.0) > -0.6 { WHITE } else { c[7] };
            return 0;
        }
        // the further out, the lower the angle it's sampled at: tongues bend upward like flame
        let ang = js::atan2(dy + e * 0.6, dx);
        let top = js::max(0.0, -js::sin(ang));
        let a1 = ang - t * 0.9;
        let a2 = ang + t * 1.7;
        let i1 = js::round((a1 * 9.0) / TAU);
        let i2 = js::round((a2 * 15.0) / TAU);
        let t1 = js::pow(0.5 + 0.5 * js::cos(a1 * 9.0), 3.0) * (0.55 + 0.45 * noise(t * 7.0 + i1 * 3.7, 1.0));
        let t2 = js::pow(0.5 + 0.5 * js::cos(a2 * 15.0), 4.0) * (0.5 + 0.5 * noise(t * 11.0 + i2 * 5.1, 2.0));
        let h = heat * (0.3 + 0.95 * top) * (1.5 + 12.0 * js::max(0.0, t1) + 6.0 * js::max(0.0, t2));
        if e > h + 1.0 {
            return 0;
        }
        let u = (e - 1.0) / h;
        out.c = if u < 0.18 {
            WHITE
        } else if u < 0.4 {
            c[7]
        } else if u < 0.62 {
            c[6]
        } else if u < 0.84 {
            c[5]
        } else {
            c[4]
        };
        out.a = if u < 0.8 { 1.0 } else { (1.0 - u) * 5.0 };
        0
    });
}

fn core_r(tt: f64) -> f64 {
    if tt < REL - 0.07 {
        1.5 + 5.0 * ease::in_quad(tt / REL)
    } else {
        1.0
    }
}
fn sphere_r(tt: f64, rs: f64) -> f64 {
    if tt < REL {
        return 0.0;
    }
    if tt < BURN {
        return rs * ease::out_back_s(clamp01((tt - REL) / 0.14), 2.4) * (1.0 + 0.06 * smooth(REL + 0.3, BURN, tt) + 0.02 * js::sin(tt * 11.0));
    }
    if tt < POP {
        return rs * 1.08 * (1.0 - ease::in_quad((tt - BURN) / (POP - BURN)));
    }
    0.0
}
fn star_l(tt: f64) -> f64 {
    if tt < REL || tt > REL + 0.26 {
        0.0
    } else {
        STAR_L * (1.0 - ease::in_quad(clamp01((tt - REL - 0.05) / 0.21)))
    }
}
fn star_rot(tt: f64) -> f64 {
    0.32 + (tt - REL) * 2.2
}
// how hard the sphere lights what's round it
fn burning(tt: f64) -> f64 {
    if tt < REL {
        clamp01(tt / REL) * 0.7
    } else if tt < BURN {
        1.0
    } else if tt < POP {
        1.2
    } else {
        js::max(0.0, 1.0 - (tt - POP) / 0.35)
    }
}
fn rim(a: f64, r: f64) -> [f64; 2] {
    [js::cos(a) * r, Y + js::sin(a) * r]
}

struct Ring {
    r0: f64,
    r1: f64,
    life: f64,
    max: f64,
    th: f64,
    hot: bool,
    delay: f64,
}

// where the shock meets the floor: its cross-section with the floor plane, a flat ring racing out
fn floor_ring(p: &mut Painter, c: &[u32], r: &Ring, back: bool, glow: f64) {
    if r.delay > 0.0 || !r.hot || r.th < 3.0 {
        return;
    }
    let q = r.life / r.max;
    let rr = r.r0 + (r.r1 - r.r0) * (1.0 - q * q * q);
    if rr <= -Y {
        return;
    }
    let rf = (rr * rr - Y * Y).sqrt();
    p.glowing(glow, |p| band(p, 0.0, 0.5, rf, 0.16, js::max(1.0, 3.0 * q), js::min(1.0, q * 1.5), &[c[3], c[4], c[5], c[6]], |g| (js::sin(g) < 0.0) == back, false));
}

struct DarkExplosion {
    c: Vec<u32>,
    r: Rng,
    ps: Particles,
    embers: Particles,
    // the collapse's sparks and embers, apart from the blast's so each throws the light of its own group
    pop_ps: Particles,
    pop_embers: Particles,
    puffs: Puffs,
    bits: Bits,
    // JS sets b.flat / b.wisp on the bits; kept alongside, dropped with them
    flags: Vec<(bool, bool)>,
    rings: Vec<Ring>,
    t: f64,
    released: bool,
    collapsing: bool,
    popped: bool,
    acc: f64,
    dust_acc: f64,
    flick: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let smoke = hex("#5d5468");
    let spark_sys = || Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![WHITE, c[7], c[6], c[5]]), ..Default::default() });
    let ember_sys = || Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[7], c[6], c[5], c[4]]), ..Default::default() });
    let (ps, pop_ps, embers, pop_embers) = (spark_sys(), spark_sys(), ember_sys(), ember_sys());
    let puffs = Puffs::new(PuffsOpts {
        rng: r.clone(),
        flame: vec![WHITE, c[7], c[6], c[5], c[5], c[4], c[4], c[3], c[2]],
        soot: vec![mix(mix(c[3], c[1], 0.3), smoke, 0.45), mix(c[1], smoke, 0.3)],
        cap: mix(mix(c[4], c[2], 0.5), smoke, 0.4),
        rim: vec![c[6], c[5], c[4]],
        floor: Some(Box::new(|_| 0.0)),
    });
    let bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    Box::new(DarkExplosion {
        c,
        r,
        ps,
        embers,
        pop_ps,
        pop_embers,
        puffs,
        bits,
        flags: Vec::new(),
        rings: Vec::new(),
        t: 0.0,
        released: false,
        collapsing: false,
        popped: false,
        acc: 0.0,
        dust_acc: 0.0,
        flick: 1.0,
    })
}

impl DarkExplosion {
    fn release(&mut self, o: &Opts) {
        let r = self.r.clone();
        let (rs, wave) = (o.num("size"), o.num("wave"));
        self.rings.push(Ring { r0: rs, r1: RING_R[0] * wave, life: 0.46, max: 0.46, th: 3.6, hot: true, delay: 0.0 });
        self.rings.push(Ring { r0: rs * 0.8, r1: RING_R[1] * wave, life: 0.3, max: 0.3, th: 1.6, hot: true, delay: 0.02 });
        self.rings.push(Ring { r0: rs, r1: RING_R[2] * wave, life: 0.62, max: 0.62, th: 1.2, hot: false, delay: 0.07 });
        // shards of the void: big slivers tumbling out and raining onto the floor, fine splinters faster
        let n_shards = o.num("shards") as usize;
        for i in 0..n_shards {
            let big = i < n_shards * 20 / 34;
            let a = r.range(0.0, TAU);
            let [x, y] = rim(a, rs * RIM_SHARD);
            let sp = if big { r.range(SHARD_BIG[0], SHARD_BIG[1]) } else { r.range(SHARD_SMALL[0], SHARD_SMALL[1]) };
            self.bits.add(Bit {
                kind: B::SHARD,
                x,
                y,
                vx: js::cos(a) * sp,
                vy: js::sin(a) * sp - r.range(SHARD_LIFT[0], SHARD_LIFT[1]),
                g: SHARD_G,
                drag: if big { SHARD_DRAG[0] } else { SHARD_DRAG[1] },
                bounce: SHARD_BOUNCE,
                life: r.range(SHARD_LIFE[0], SHARD_LIFE[1]),
                a: r.range(0.0, TAU),
                va: r.range(-16.0, 16.0),
                s: if big { r.range(SHARD_SIZE[0], SHARD_SIZE[1]) } else { r.range(SHARD_SIZE[2], SHARD_SIZE[3]) },
                ..Bit::default()
            });
            self.flags.push((false, false));
        }
        for _ in 0..o.num("sparks") as usize {
            let a = r.range(0.0, TAU);
            let [x, y] = rim(a, rs * RIM_SPARK);
            let sp = r.range(SPARK[0], SPARK[1]);
            let life = r.range(SPARK[2], SPARK[3]);
            self.ps.spawn(P::SPARK, x, y, js::cos(a) * sp, js::sin(a) * sp - SPARK[4], life, WHITE, 1.0, 0.0, 0);
        }
        for _ in 0..o.num("embers") as usize {
            let a = r.range(0.0, TAU);
            let [x, y] = rim(a, rs * RIM_EMBER);
            let sp = r.range(EMBER[0], EMBER[1]);
            let life = r.range(EMBER[2], EMBER[3]);
            self.embers.spawn(P::EMBER, x, y, js::cos(a) * sp, js::sin(a) * sp - EMBER[4], life, WHITE, 1.0, 0.0, 0);
        }
        for _ in 0..o.num("smoke") as usize {
            let a = r.range(0.0, TAU);
            let [x, y] = rim(a, rs * RIM_SMOKE);
            let sp = r.range(SMOKE[0], SMOKE[1]);
            let life = r.range(SMOKE[2], SMOKE[3]);
            let size = r.range(SMOKE[4], SMOKE[5]);
            let delay = r.range(0.02, 0.3);
            self.puffs.spawn(PK::SOOT, x, y, js::cos(a) * sp, js::sin(a) * sp * 0.8 - SMOKE[6], life, size, delay, false);
        }
        // the shock flattens on the floor and shoves smoke out along it
        for i in 0..o.num("floor_smoke") as usize {
            let s = if i % 2 != 0 { 1.0 } else { -1.0 };
            let x = s * r.range(FLOOR_SMOKE[0], FLOOR_SMOKE[1]);
            let y = -r.range(FLOOR_SMOKE[2], FLOOR_SMOKE[3]);
            let vx = s * r.range(FLOOR_SMOKE[4], FLOOR_SMOKE[5]);
            let vy = -r.range(0.0, FLOOR_SMOKE[6]);
            let life = r.range(FLOOR_SMOKE[7], FLOOR_SMOKE[8]);
            let size = r.range(FLOOR_SMOKE[9], FLOOR_SMOKE[10]);
            let delay = r.range(0.08, 0.2);
            self.puffs.spawn(PK::SOOT, x, y, vx, vy, life, size, delay, false);
        }
        for _ in 0..o.num("flames") as usize {
            let a = -PI / 2.0 + r.range(-FLAMES[0], FLAMES[0]);
            let [x, y] = rim(a, rs);
            let sp = r.range(FLAMES[1], FLAMES[2]);
            let life = r.range(FLAMES[3], FLAMES[4]);
            let size = r.range(FLAMES[5], FLAMES[6]);
            let smokes = r.chance(0.5);
            self.puffs.spawn(PK::FLAME, x, y, js::cos(a) * sp, js::sin(a) * sp - FLAME_LIFT, life, size, 0.0, smokes);
        }
        // what was still falling in is swallowed by the blast
        self.ps.list.clear();
        self.puffs.list.retain(|q| q.delay > 0.0);
    }

    fn pop(&mut self, o: &Opts) {
        let r = self.r.clone();
        self.rings.push(Ring { r0: 2.0, r1: POP_RING, life: 0.28, max: 0.28, th: 2.0, hot: true, delay: 0.0 });
        for _ in 0..o.num("pop_sparks") as usize {
            let a = r.range(0.0, TAU);
            let sp = r.range(POP_SPARK[0], POP_SPARK[1]);
            let life = r.range(POP_SPARK[2], POP_SPARK[3]);
            self.pop_ps.spawn(P::SPARK, 0.0, Y, js::cos(a) * sp, js::sin(a) * sp - POP_SPARK[4], life, WHITE, 1.0, 0.0, 0);
        }
        for _ in 0..14 {
            let a = r.range(0.0, TAU);
            let sp = r.range(POP_EMBER[0], POP_EMBER[1]);
            let life = r.range(POP_EMBER[2], POP_EMBER[3]);
            self.pop_embers.spawn(P::EMBER, 0.0, Y, js::cos(a) * sp, js::sin(a) * sp - POP_EMBER[4], life, WHITE, 1.0, 0.0, 0);
        }
        for _ in 0..10 {
            let a = r.range(0.0, TAU);
            let sp = r.range(POP_PUFF[0], POP_PUFF[1]);
            let life = r.range(POP_PUFF[2], POP_PUFF[3]);
            let size = r.range(POP_PUFF[4], POP_PUFF[5]);
            let delay = r.range(0.0, 0.08);
            self.puffs.spawn(PK::SOOT, js::cos(a) * POP_PUFF[6], Y + js::sin(a) * POP_PUFF[6], js::cos(a) * sp, js::sin(a) * sp - POP_PUFF[7], life, size, delay, false);
        }
        let push = |x: f64, y: f64, vx: &mut f64, vy: &mut f64| {
            let dx = x;
            let dy = y - Y;
            let d = js::hypot(dx, dy);
            let d = if d != 0.0 && !d.is_nan() { d } else { 1.0 };
            let f = PUSH[0] * js::max(0.0, 1.0 - d / PUSH[1]);
            *vx += (dx / d) * f;
            *vy += (dy / d) * f - f * 0.3;
        };
        for q in self.embers.list.iter_mut().chain(self.pop_embers.list.iter_mut()) {
            push(q.x, q.y, &mut q.vx, &mut q.vy);
        }
        for q in self.puffs.list.iter_mut() {
            push(q.x, q.y, &mut q.vx, &mut q.vy);
        }
        // what's left of it climbs away as a column of smoke
        for _ in 0..12 {
            let x = r.range(-COLUMN[0], COLUMN[0]);
            let y = Y + r.range(COLUMN[1], COLUMN[2]);
            let vx = r.range(-COLUMN[3], COLUMN[3]);
            let vy = -r.range(COLUMN[4], COLUMN[5]);
            let life = r.range(COLUMN[6], COLUMN[7]);
            let size = r.range(COLUMN[8], COLUMN[9]);
            let delay = r.range(0.02, 0.2);
            self.puffs.spawn(PK::SOOT, x, y, vx, vy, life, size, delay, false);
        }
    }
}

impl Sim for DarkExplosion {
    fn update(&mut self, dt: f64, o: &Opts) {
        self.t += dt;
        let t = self.t;
        let c = self.c.clone();
        let r = self.r.clone();
        self.flick = 0.88 + 0.12 * js::sin(t * 37.0) * js::sin(t * 23.0);
        // the charge: motes swirl in from all round, streaks shoot straight at the core, darkness gathers
        if t < REL - 0.06 {
            let k = t / REL;
            self.acc += dt * (90.0 + 150.0 * k) * o.num("charge");
            while self.acc > 1.0 {
                let a = r.range(0.0, TAU);
                let d = r.range(CHARGE_D[0], CHARGE_D[1]);
                let x = js::cos(a) * d;
                let y = js::min(-3.0, Y + js::sin(a) * d);
                let vt = r.range(CHARGE_VT[0], CHARGE_VT[1]);
                let vi = r.range(CHARGE_VI[0], CHARGE_VI[1]);
                let col = r.pick(&[WHITE, c[6], c[6], c[5]]);
                let size = r.range(0.7, 1.2);
                self.ps.spawn(P::MOTE, x, y, -js::sin(a) * vt - js::cos(a) * vi, js::cos(a) * vt - js::sin(a) * vi, 0.9, col, size, 0.0, 0);
                self.acc -= 1.0;
            }
            if r.chance(0.75) {
                let a = r.range(0.0, TAU);
                let d = r.range(STREAK_D[0], STREAK_D[1]);
                let tt = r.range(0.18, 0.28);
                let v = (d * 3.0) / (js::exp(3.0 * tt) - 1.0);
                let col = if r.chance(0.5) { c[7] } else { c[6] };
                self.ps.spawn(P::STREAK, js::cos(a) * d, Y + js::sin(a) * d, -js::cos(a) * v, -js::sin(a) * v, tt, col, 1.0, 0.0, 0);
            }
            if t < REL - 0.2 && r.chance(0.16) {
                let a = r.range(0.0, TAU);
                let d = r.range(WISP_D[0], WISP_D[1]);
                let life = r.range(0.6, 0.9);
                let size = r.range(WISP_SIZE[0], WISP_SIZE[1]);
                self.puffs.spawn(PK::SOOT, js::cos(a) * d, Y + js::sin(a) * d, -js::sin(a) * WISP_V, js::cos(a) * WISP_V, life, size, 0.0, false);
            }
            attract(&mut self.ps.list, 0.0, Y, 2.2e6 * (0.3 + k), 110.0, 0.55, 2.5, dt, |q| if q.k == P::MOTE { 1.0 } else { 0.0 }, 420.0);
            attract(&mut self.puffs.list, 0.0, Y, 1.2e6 * (0.3 + k), 90.0, 0.7, 4.0, dt, |_| 1.0, 160.0);
        }
        if t >= REL && !self.released {
            self.released = true;
            self.release(o);
        }
        // the sphere burns: flame licks off its rim, the odd spark and ember
        if self.released && t < BURN {
            let sr = sphere_r(t, o.num("size"));
            self.acc += dt * 34.0;
            while self.acc > 1.0 {
                let a = -PI / 2.0 + r.gauss() * 1.1;
                let [x, y] = rim(a, sr + 1.0);
                let sp = r.range(BURN_FLAME[0], BURN_FLAME[1]);
                let vy = js::sin(a) * sp - r.range(BURN_FLAME[2], BURN_FLAME[3]);
                let life = r.range(BURN_FLAME[4], BURN_FLAME[5]);
                let size = r.range(BURN_FLAME[6], BURN_FLAME[7]);
                let smokes = r.chance(0.2);
                self.puffs.spawn(PK::FLAME, x, y, js::cos(a) * sp, vy, life, size, 0.0, smokes);
                self.acc -= 1.0;
            }
            if r.chance(dt * 10.0) {
                let a = -PI / 2.0 + r.range(-1.4, 1.4);
                let [x, y] = rim(a, sr * 0.9);
                let vy = -r.range(BURN_SOOT[0], BURN_SOOT[1]);
                let life = r.range(BURN_SOOT[2], BURN_SOOT[3]);
                let size = r.range(BURN_SOOT[4], BURN_SOOT[5]);
                self.puffs.spawn(PK::SOOT, x, y, js::cos(a) * BURN_SOOT[6], vy, life, size, 0.0, false);
            }
            if r.chance(dt * 8.0) {
                let a = r.range(0.0, TAU);
                let [x, y] = rim(a, sr);
                let sp = r.range(BURN_SPARK[0], BURN_SPARK[1]);
                let life = r.range(BURN_SPARK[2], BURN_SPARK[3]);
                self.ps.spawn(P::SPARK, x, y, js::cos(a) * sp, js::sin(a) * sp - BURN_SPARK[4], life, WHITE, 1.0, 0.0, 0);
            }
            if r.chance(dt * 7.0) {
                let a = -PI / 2.0 + r.range(-1.2, 1.2);
                let [x, y] = rim(a, sr);
                let vy = -r.range(BURN_EMBER[0], BURN_EMBER[1]);
                let life = r.range(BURN_EMBER[2], BURN_EMBER[3]);
                self.embers.spawn(P::EMBER, x, y, js::cos(a) * BURN_EMBER[4], vy, life, WHITE, 1.0, 0.0, 0);
            }
        }
        // the collapse: the sphere draws its own flame back in, streaks race to the heart
        if t >= BURN && !self.collapsing {
            self.collapsing = true;
            for _ in 0..14 {
                let a = r.range(0.0, TAU);
                let d = r.range(COLLAPSE_D[0], COLLAPSE_D[1]);
                let tt = r.range(0.14, 0.2);
                let v = (d * 3.0) / (js::exp(3.0 * tt) - 1.0);
                let col = if r.chance(0.5) { WHITE } else { c[6] };
                self.ps.spawn(P::STREAK, js::cos(a) * d, Y + js::sin(a) * d, -js::cos(a) * v, -js::sin(a) * v, tt, col, 1.0, 0.0, 0);
            }
        }
        if self.collapsing && !self.popped {
            attract(&mut self.puffs.list, 0.0, Y, 1.4e6, 64.0, 0.6, 3.0, dt, |q| if q.k == PK::FLAME { 1.0 } else { 0.35 }, 200.0);
        }
        if t >= POP && !self.popped {
            self.popped = true;
            self.pop(o);
        }
        // the shock reaches the floor: dust rolls out under the ring
        for ring in &self.rings {
            if ring.delay > 0.0 || !ring.hot || ring.th < 3.0 {
                continue;
            }
            let rr = ring.r0 + (ring.r1 - ring.r0) * (1.0 - js::pow(ring.life / ring.max, 3.0));
            let rf = if rr > -Y { (rr * rr - Y * Y).sqrt() } else { 0.0 };
            if rf > 0.0 {
                self.dust_acc += dt * 60.0 * o.num("dust");
                while self.dust_acc > 1.0 {
                    let s = r.sign();
                    let x = s * rf + r.range(-2.0, 2.0);
                    let y = -r.range(DUST_Y[0], DUST_Y[1]);
                    let vx = s * r.range(DUST_V[0], DUST_V[1]);
                    let vy = -r.range(DUST_VY[0], DUST_VY[1]);
                    let life = r.range(DUST_LIFE[0], DUST_LIFE[1]);
                    let col = mix(c[2], c[3], r.next());
                    let size = r.range(DUST_SIZE[0], DUST_SIZE[1]);
                    self.ps.spawn(P::DUST, x, y, vx, vy, life, col, size, 0.0, 0);
                    self.dust_acc -= 1.0;
                }
            }
        }
        let mut i = self.rings.len();
        while i > 0 {
            i -= 1;
            let q = &mut self.rings[i];
            if q.delay > 0.0 {
                q.delay -= dt;
            } else {
                q.life -= dt;
                if q.life <= 0.0 {
                    self.rings.remove(i);
                }
            }
        }
        let mut i = self.bits.list.len();
        while i > 0 {
            i -= 1;
            if self.bits.list[i].life - dt <= 0.0 {
                self.flags.remove(i);
            }
        }
        self.bits.update(dt);
        for (i, b) in self.bits.list.iter_mut().enumerate() {
            let f = &mut self.flags[i];
            // a shard that comes to rest lies flat on the floor
            if b.rest && !f.0 {
                f.0 = true;
                b.a = js::round(b.a / PI) * PI + r.range(-0.2, 0.2);
                b.y = -1.0;
            }
            // and once it has lain a while, it dissolves into a wisp
            if b.life < 0.45 && !f.1 {
                f.1 = true;
                let vx = r.range(-WISP[0], WISP[0]);
                let vy = -r.range(WISP[1], WISP[2]);
                let life = r.range(WISP[3], WISP[4]);
                let size = r.range(WISP[5], WISP[6]);
                self.puffs.spawn(PK::SOOT, b.x, b.y - 1.0, vx, vy, life, size, 0.0, false);
            }
        }
        self.puffs.update(dt);
        self.ps.update(dt);
        self.embers.update(dt);
        self.pop_ps.update(dt);
        self.pop_embers.update(dt);
        let (bg, dg, cg) = (o.num("blast_glow"), o.num("debris_glow"), o.num("collapse_glow"));
        self.ps.glow[P::MOTE as usize] = bg;
        self.ps.glow[P::STREAK as usize] = bg;
        self.ps.glow[P::SPARK as usize] = dg;
        self.embers.glow[P::EMBER as usize] = dg;
        self.pop_ps.glow[P::SPARK as usize] = cg;
        self.pop_embers.glow[P::EMBER as usize] = cg;
    }

    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let (c, t, flick) = (&self.c, self.t, self.flick);
        let k = burning(t);
        for ring in &self.rings {
            floor_ring(p, c, ring, true, o.num("blast_glow"));
        }
        p.on(Layer::Front);
        self.puffs.draw(p, PK::SOOT, Some(PuffLight { x: 0.0, y: Y, k: k * flick, reach: 84.0 }));
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Back)));
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let (c, t) = (&self.c, self.t);
        let (bg, dg, cg) = (o.num("blast_glow"), o.num("debris_glow"), o.num("collapse_glow"));
        let sr = sphere_r(t, o.num("size"));
        let k = burning(t);
        let l = star_l(t);
        for ring in &self.rings {
            floor_ring(p, c, ring, false, bg);
        }
        // the charge: a contracting ring and a black core that beats
        let mut cr = 0.0;
        if t < REL {
            let q = t / REL;
            let ring = CHARGE_RING[0] + CHARGE_RING[1] * (1.0 - ease::in_quad(q));
            let beat = 1.0 + 0.3 * js::exp(-js::pow(t - REL * 0.5, 2.0) / 0.0015) + 0.4 * js::exp(-js::pow(t - REL * 0.8, 2.0) / 0.0015);
            cr = core_r(t) * beat;
            p.glowing(bg, |p| {
                ring_fast(p, 0.0, Y, ring, 1.0, if q > 0.7 { c[6] } else { c[5] }, 0.2 + 0.7 * q);
                if t > REL - 0.07 {
                    p.circle(0.0, Y, 1.6, WHITE, 1.0);
                } else {
                    sphere(p, c, cr, t, 0.3 + 0.3 * q, false);
                }
            });
            if t <= REL - 0.07 {
                sphere(p, c, cr, t, 0.3 + 0.3 * q, true);
            }
        }
        // the release: a violet-white flash with a black star cut across it
        let fu = (t - REL) / 0.12;
        if (0.0..1.0).contains(&fu) {
            let r = FLASH * (1.0 - 0.3 * fu);
            p.glowing(bg, |p| {
                p.circle(0.0, Y, r + 1.5, c[5], 1.2 - fu);
                p.circle(0.0, Y, r, if fu < 0.35 { WHITE } else { c[6] }, 1.1 - fu);
                if fu < 0.6 {
                    p.circle(0.0, Y, r * 0.62, WHITE, 1.0);
                }
            });
        }
        // the shock rings in the air
        for ring in &self.rings {
            if ring.delay > 0.0 {
                continue;
            }
            let q = ring.life / ring.max;
            let rr = ring.r0 + (ring.r1 - ring.r0) * (1.0 - q * q * q);
            let th = js::max(1.0, ring.th * q + 0.4);
            let hot = ring.hot;
            let (c4, c5, c6) = (c[4], c[5], c[6]);
            p.glowing(if hot { bg } else { 0.0 }, |p| ring_fast(
                p,
                0.0,
                Y,
                rr,
                th,
                |v: f64, _: f64| {
                    if hot {
                        if v > 0.6 {
                            WHITE
                        } else if v > 0.3 {
                            c6
                        } else {
                            c5
                        }
                    } else if v > 0.5 {
                        c5
                    } else {
                        c4
                    }
                },
                |_v: f64, g: f64| if Y + js::sin(g) * rr > 0.5 { 0.0 } else { js::min(1.0, q * 1.6) },
            ));
        }
        let heat = if t < BURN { 1.0 } else { 1.0 + 0.5 * clamp01((t - BURN) / (POP - BURN)) };
        p.glowing(bg, |p| sphere(p, c, sr, t, heat, false));
        sphere(p, c, sr, t, heat, true);
        // the black star, burning at the edge where its arms leave the flash
        let star = if l > 0.0 { Some(black_star(Y, l, star_rot(t), 0.5, 0.4)) } else { None };
        if let Some(star) = &star {
            let age = t - REL;
            let fr = if age < 0.12 { 36.0 * (1.0 - 0.3 * (age / 0.12)) + 1.5 } else { 0.0 };
            let cut = js::max(fr, sr);
            star.fill(p, c[0]);
            p.glowing(bg, |p| star.rim(p, if age < 0.1 { c[5] } else { c[4] }, |x, y| x * x + js::pow(y - Y, 2.0) < cut * cut));
        }
        // the sphere's flames, and the ones it throws, all light as the blast
        p.glowing(bg, |p| self.puffs.draw(p, PK::FLAME, None));
        p.glowing(dg, |p| {
            for b in &self.bits.list {
                shard(p, b, c, 0.0, Y, js::min(1.0, k) * 0.9);
            }
        });
        p.glowing(1.0, |p| {
            self.ps.draw(p, Some(Pass::Front));
            self.embers.draw(p, Some(Pass::Front));
            self.pop_ps.draw(p, None);
            self.pop_embers.draw(p, None);
        });
        // the pop as it goes: a glint and a last hard light
        let pu = (t - POP) / 0.2;
        if (0.0..1.0).contains(&pu) {
            p.glowing(cg, |p| sparkle(p, 0.0, Y, 12.0 * (1.0 - pu), c[6], c[5], 0.0));
        }
        // black takes its light back: the sphere and the core, then the star's own cells
        let b0 = js::max(sr, cr) + 1.0;
        if b0 > 2.0 {
            let m = js::max(sr, cr) - 0.5;
            unlight(p, -b0, Y - b0, b0, Y + b0, |x, y| x * x + js::pow(y - Y, 2.0) < js::pow(m, 2.0), 0.0);
        }
        if let Some(star) = &star {
            star.unlight(p);
        }
    }
}
