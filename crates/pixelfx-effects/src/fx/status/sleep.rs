// The shaded, outlined letters are
// adapted from Sprite Fusion's open-source heal (https://www.spritefusion.com/pixel-art-vfx/heal),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{actor_box, bitmap, eyes, icon, icon_reach, sparkle_reach};
use pixelfx::core::bounds::{self, glow_reach, halo_reach, sweep};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 2.4;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Sleep",
        desc: "Fast asleep: eyes shut, soft outlined Zs float up off the head one after another, swaying and growing as they rise, dream motes drift, a slow breathing glow.",
        tags: &["status", "sleep", "zzz", "rest", "debuff", "loop"],
        canvas: reach!(extent),
        duration: D,
        loop_: true,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#1a1636", "#3c3a7a", "#6f78c8", "#a9b8f0", "#dfe6ff", "#ffffff"],
            "zs": 3,
            "rise": 32,
            "drift": 13,
            "pop": 7,
            "motes": 14,
            "dreams": 5,
            "zs_glow": 1,
            "dream_glow": 1,
            "seed": 3
        }"##,
        controls: &[
            Control { key: "zs", label: "Zs", group: "Zs", help: "Zs floating up per cycle.", kind: ControlKind::Count { min: 1, max: 5 } },
            Control { key: "rise", label: "Z rise", group: "Zs", help: "How high the Zs float, in pixels.", kind: ControlKind::Num { min: 20.0, max: 40.0, step: 1.0 } },
            Control { key: "drift", label: "Z drift", group: "Zs", help: "How far the Zs drift sideways as they rise.", kind: ControlKind::Num { min: 5.0, max: 16.0, step: 1.0 } },
            Control { key: "pop", label: "Pop motes", group: "Zs", help: "Motes a Z bursts into when it pops.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control::glow("zs_glow", "Zs"),
            Control { key: "motes", label: "Dream motes", group: "Dream", help: "Sparkling motes drifting up.", kind: ControlKind::Count { min: 0, max: 28 } },
            Control { key: "dreams", label: "Dream light", group: "Dream", help: "Soft patches of dream light drifting about the head.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control::glow("dream_glow", "Dream"),
            Control { key: "palette", label: "Dream colours", group: "Colour", help: "Night ramp, dark to light.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    draw: Some(draw),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let nod = pose! { turn: 0.9, crouch: 1, lean: 1, hy: 2, fx: -6, fy: -14, bx: 7, by: -14, ffx: -2, fbx: 3 };
    Act {
        on_body: true,
        poses: Some(vec![key(0.0, nod.clone()), key(1.2, pose! { ..nod, crouch: 2, lean: 2, hy: 3 }), key(2.4, nod)]),
        ..Act::DEFAULT
    }
}

// the letter at four sizes: it grows a step at a time as it rises
const ZS: [&[&str]; 4] = [
    &["#####", "...#.", "..#..", ".#...", "#####"],
    &["#######", ".....#.", "....#..", "...#...", "..#....", ".#.....", "#######"],
    &[".#######.", "#########", "......##.", ".....##..", "....##...", "...##....", "..##.....", "#########", ".#######."],
    &[".#########.", "###########", ".......###.", "......###..", ".....###...", "....###....", "...###.....", "..###......", ".###.......", "###########", ".#########."],
];

// a Z: where it starts on the body (across as a part of the width, down), how far it sways, the rise's ease, the
// drift's side factors (odd, even)
const Z_AT: (f64, f64) = (0.78, 7.0);
const Z_SWAY: f64 = 2.5;
const Z_EASE: f64 = 1.35;
const Z_SIDE: (f64, f64) = (1.0, 0.6);
// its icon, trail dot offset (back, down) and the pop: motes (start, out, flatten)
const Z_ICON: f64 = 7.0;
const Z_SIZES: f64 = 3.0;
const TRAIL: (f64, f64) = (1.0, 4.0);
const POP_D: (f64, f64, f64) = (3.0, 6.0, 0.8);
// the dream's lights have no pixels of their own, so the dream glow scales them: the breathing glow (radius, height,
// strength) and the dream light: across (parts of the width), sway, height, rise, size, swell, glow (per radius,
// strength); dream motes: across, sway, height, rise speed, life, sparkle arm
const BREATH_GLOW: (f64, f64, f64) = (24.0, 10.0, 0.1);
const DREAM_X: (f64, f64) = (0.3, 1.1);
const DREAM_SWAY: f64 = 3.0;
const DREAM_Y: (f64, f64) = (-6.0, 8.0);
const DREAM_RISE: f64 = 10.0;
const DREAM_R: (f64, f64) = (3.0, 5.0);
const DREAM_SWELL: (f64, f64) = (0.8, 0.4);
const DREAM_GLOW: (f64, f64) = (2.4, 0.1);
const MOTE_X: (f64, f64) = (0.4, 1.1);
const MOTE_SWAY: f64 = 2.0;
const MOTE_Y: (f64, f64) = (0.0, 10.0);
const MOTE_V: (f64, f64) = (10.0, 18.0);
const MOTE_LIFE: (f64, f64) = (1.2, 2.0);
const MOTE_SPARK: f64 = 1.0;
// the emitting pixels that size the halo's reach (fitted to `check --extremes`): a mote, a Z with its pop
const MOTE_PX: f64 = 1.2;
const Z_PX: f64 = 27.0;

// the breathing glow, dream light and motes drifting about the head, and the Zs rising off it (with their dotted
// trail and the motes they pop into)
fn extent(o: &Opts) -> Extent {
    let a = o.actor().unwrap();
    let (rise, drift) = (o.num("rise"), o.num("drift"));
    let glow = o.num("dream_glow");
    let dream = sweep(glow_reach(0.0, 0.0, DREAM_R.1 * (DREAM_SWELL.0 + DREAM_SWELL.1) * DREAM_GLOW.0, DREAM_GLOW.1 * glow), [a.x + a.w * DREAM_X.0 - DREAM_SWAY, a.x + a.w * DREAM_X.1 + DREAM_SWAY], [a.y + DREAM_Y.0 - DREAM_RISE, a.y + DREAM_Y.1]);
    let motes = sweep(sparkle_reach(0.0, 0.0, MOTE_SPARK), [a.x + a.w * MOTE_X.0 - MOTE_SWAY, a.x + a.w * MOTE_X.1 + MOTE_SWAY], [a.y + MOTE_Y.0 - MOTE_V.1 * MOTE_LIFE.1, a.y + MOTE_Y.1]);
    // a Z sways about a line `drift` wide and `rise` high; its trail drops below it
    let z = icon_reach(0.0, 0.0, Z_ICON).union(bounds::reach(0.0, 0.0, POP_D.0 + POP_D.1)).union(bounds::reach(-TRAIL.0, TRAIL.1 + Z_SIZES, 0.0));
    let x0 = a.x + a.w * Z_AT.0;
    let zs = sweep(z, [x0 - Z_SWAY, x0 + drift * Z_SIDE.0.max(Z_SIDE.1) + Z_SWAY], [a.y + Z_AT.1 - rise, a.y + Z_AT.1]);
    actor_box(a)
        .union(glow_reach(0.0, a.y + BREATH_GLOW.1, BREATH_GLOW.0, 2.0 * BREATH_GLOW.2 * glow))
        .union(dream)
        .union(motes)
        .union(halo_reach(motes, MOTE_PX * o.num("motes"), glow))
        .union(zs)
        .union(halo_reach(zs, Z_PX * o.num("zs") + o.num("pop"), o.num("zs_glow")))
}

struct Z {
    x: f64,
    y: f64,
    size: f64,
    k: f64,
}

// a Z at age u (0..1): where it is, how big, how solid
fn z_at(a: &Actor, i: usize, u: f64, [rise, drift]: [f64; 2]) -> Z {
    let side = if !i.is_multiple_of(2) { Z_SIDE.0 } else { Z_SIDE.1 };
    let x0 = a.x + a.w * Z_AT.0;
    let y0 = a.y + Z_AT.1;
    let x = x0 + drift * side * u + Z_SWAY * js::sin(TAU * 1.1 * u + i as f64 * 2.1);
    let y = y0 - rise * (1.0 - js::pow(1.0 - u, Z_EASE));
    let size = if u < 0.18 {
        0.0
    } else if u < 0.42 {
        1.0
    } else if u < 0.68 {
        2.0
    } else {
        3.0
    };
    Z { x, y, size, k: js::min(1.0, u / 0.06) }
}

// shut the eyes: paint them over with skin and draw a soft lid line
fn shut(p: &mut Painter, a: &Actor) {
    for e in eyes(a) {
        for &[x, y] in &e.px {
            p.px(a.x + x, a.y + y, e.skin);
        }
        let y = a.y + e.y1 - 1.0;
        let mut x = e.x0;
        while x <= e.x1 {
            p.px(a.x + x, y, 0xff1f1726);
            x += 1.0;
        }
        p.px(a.x + e.x0 - 1.0, y - 1.0, 0xff1f1726);
        p.px(a.x + e.x1 + 1.0, y - 1.0, 0xff1f1726);
    }
}

pub fn draw(p: &mut Painter, t: f64, o: &Opts) {
    let c = fit(&o.ramp("palette"), 6);
    let a = o.actor().unwrap();
    let seed = o.num("seed");
    let breath = 0.5 + 0.5 * js::sin((t / D) * TAU * 2.0);
    let nz = o.num("zs") as usize;
    let rd = [o.num("rise"), o.num("drift")];
    let (pop, glow) = (o.num("pop") as usize, o.num("dream_glow"));
    shut(p, a);
    // a slow breathing glow round the head, and soft dream light drifting about it
    p.glow(0.0, a.y + BREATH_GLOW.1, BREATH_GLOW.0, c[3], BREATH_GLOW.2 * glow * (1.0 + breath));
    cycle(t, D, o.num("dreams") as usize, seed + 6.0, D, |age, life, r, _| {
        let u = age / life;
        let x0 = a.x + a.w * r.range(DREAM_X.0, DREAM_X.1);
        let x = x0 + js::sin(u * TAU + r.next() * TAU) * DREAM_SWAY;
        let y = a.y + r.range(DREAM_Y.0, DREAM_Y.1) - u * DREAM_RISE;
        let rad = r.range(DREAM_R.0, DREAM_R.1) * (DREAM_SWELL.0 + DREAM_SWELL.1 * u);
        let k = js::sin(PI * u);
        p.glow(x, y, rad * DREAM_GLOW.0, c[3], DREAM_GLOW.1 * k * glow);
    });
    // dream motes drifting up
    p.glowing(glow, |p| {
        cycle(t, D, o.num("motes") as usize, seed + 4.0, |r: &Rng| r.range(MOTE_LIFE.0, MOTE_LIFE.1), |age, life, r, _| {
            let u = age / life;
            let x0 = a.x + a.w * r.range(MOTE_X.0, MOTE_X.1);
            let x = x0 + js::sin(age * 2.0 + r.next() * TAU) * MOTE_SWAY;
            let y0 = a.y + r.range(MOTE_Y.0, MOTE_Y.1);
            let y = y0 - age * r.range(MOTE_V.0, MOTE_V.1);
            let tw = js::sin(PI * u) * (0.6 + 0.4 * js::sin(age * 9.0 + r.next() * TAU));
            if tw < 0.15 {
                return;
            }
            sparkle(p, x, y, if tw > 0.7 && r.next() < 0.4 { MOTE_SPARK } else { 0.0 }, c[4], c[3], 0.0);
            p.dot(x, y, if tw > 0.6 { c[5] } else { c[4] }, tw * 1.3);
        });
    });
    // the Zs, oldest (biggest) first so the young ones sit on top
    let mut zs: Vec<(usize, f64)> = (0..nz).map(|i| (i, ((((t - (i as f64 * D) / nz as f64) % D) + D) % D) / D)).collect();
    zs.sort_by(|p1, p2| (p2.1 - p1.1).partial_cmp(&0.0).unwrap());
    p.glowing(o.num("zs_glow"), |p| {
        for (i, u) in zs {
            let z = z_at(a, i, u, rd);
            if u > 0.9 {
                // it pops into motes
                let k = (u - 0.9) / 0.1;
                for j in 0..pop {
                    let an = (j as f64 / pop as f64) * TAU + i as f64;
                    let d = POP_D.0 + POP_D.1 * k.sqrt();
                    p.dot(z.x + js::cos(an) * d, z.y + js::sin(an) * d * POP_D.2, if j % 2 != 0 { c[4] } else { c[5] }, 1.2 - k);
                }
                continue;
            }
            // a dotted trail where it has been
            for j in 1..=6 {
                let jf = j as f64;
                let q = z_at(a, i, js::max(0.0, u - jf * 0.025), rd);
                if j % 2 == 0 || u - jf * 0.025 < 0.05 {
                    continue;
                }
                p.glowing(0.0, |p| p.dot(q.x - TRAIL.0, q.y + TRAIL.1 + q.size, c[3], (1.0 - jf / 7.0) * 0.9));
            }
            // it dims down the ramp as it gets old
            let old = u > 0.78;
            let rr = if old { [c[0], c[1], c[2], c[3]] } else { [c[1], c[2], c[3], c[4]] };
            icon(p, z.x, z.y, Z_ICON, bitmap(ZS[z.size as usize], 1.0, false), &rr, z.k, None);
            if !old {
                p.px(z.x - 2.0 - z.size, z.y - 2.0 - z.size * 0.8, c[5]);
            }
        }
    });
}
