// The droplet recipe (shaded beads with tails that fly, land and throw up a little crown of their own) is
// adapted from Sprite Fusion's open-source blood (https://www.spritefusion.com/pixel-art-vfx/blood),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bead, both, drops_reach, lace, pebble, puff_reach, rg, ring_reach, rock, thrown, up, Drop, Drops, Launch, Mist, Puff, RippleOpts, Ripples, Spray};
use pixelfx::core::bounds::{flake, glow_reach, halo_reach, rect, reach, sweep, twinkle, Fly};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;
use std::collections::HashMap;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Splash",
        desc: "A stone drops into still water: a white hit, a crown that tears into droplets arcing out to plink down with rings, a jet that bounces back, foam and drifting mist.",
        tags: &["water", "splash", "impact", "drop", "liquid", "one-shot"],
        canvas: reach!(extent),
        duration: 2.5,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        // palette: WATER
        options: r##"{
            "palette": ["#0a1630", "#123063", "#1b5596", "#2a7fc4", "#45a9e3", "#86d3f5", "#cdf1ff", "#ffffff"],
            "stone": true,
            "crown": 1,
            "fingers": 12,
            "jet": 1,
            "rings": 1,
            "spray": 20,
            "flakes": 20,
            "mist": 9,
            "impact_glow": 1,
            "crown_glow": 1,
            "rings_glow": 1,
            "spray_glow": 1,
            "seed": 3
        }"##,
        steps: &[("crown", Step::Num(0.05)), ("jet", Step::Num(0.05)), ("rings", Step::Num(0.05))],
        controls: &[
            Control { key: "stone", label: "Falling stone", group: "Impact", help: "Show the stone dropping in.", kind: ControlKind::Flag },
            Control { key: "crown", label: "Crown height", group: "Crown", help: "How high the crown of water leaps.", kind: ControlKind::Num { min: 0.5, max: 1.6, step: 0.05 } },
            Control { key: "fingers", label: "Crown fingers", group: "Crown", help: "Fingers of water tearing into droplets.", kind: ControlKind::Count { min: 4, max: 24 } },
            Control { key: "jet", label: "Rebound jet", group: "Crown", help: "How high the jet bounces back up the middle.", kind: ControlKind::Num { min: 0.0, max: 1.8, step: 0.05 } },
            Control::glow("crown_glow", "Crown"),
            Control { key: "rings", label: "Ring reach", group: "Rings", help: "How far the rings spread across the water.", kind: ControlKind::Num { min: 0.4, max: 1.3, step: 0.05 } },
            Control::glow("rings_glow", "Rings"),
            Control { key: "spray", label: "Spray drops", group: "Spray", help: "The first sheet of drops thrown up by the hit.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "flakes", label: "Spray flecks", group: "Spray", help: "Fine flecks of spray hanging in the air.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "mist", label: "Mist", group: "Spray", help: "Mist rolling out low along the water.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control::glow("spray_glow", "Spray"),
            Control { key: "palette", label: "Water colours", group: "Impact", help: "Ramp of the water, dark to bright.", kind: ControlKind::Palette },
            Control::glow("impact_glow", "Impact"),
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const SY: f64 = 0.22;
const HIT: f64 = 0.16;
const G: f64 = 820.0;
const JET: f64 = 0.3;
const TEAR: f64 = 0.11;
const DRAG: f64 = 0.35;
// the stone: how far above the water it starts, its streak, its size
const STONE_FALL: f64 = 70.0;
const STONE_STREAK: f64 = 12.0;
const STONE_R: f64 = 2.6;
// the crown's height (times `crown`), foot (base, growth) and lip (of its height, and a flare); the jet's height
// (times `jet`) and the moment its tip pinches off
const HEIGHT: f64 = 19.0;
const FOOT: [f64; 2] = [3.0, 7.5];
const LIP: [f64; 2] = [0.42, 3.0];
const JET_RISE: f64 = 26.0;
const PINCH: f64 = 0.12;
// the spikes: how long (of the crown's height), how far they lean out (of their length)
const SPIKE_L: [f64; 2] = [0.2, 0.36];
const LEAN: f64 = 0.45;
// the lights (y, radius, strength) on the water while it settles
const SETTLE: [(f64, f64, f64); 2] = [(-2.0, 34.0, 0.2), (2.0, 64.0, 0.16)];
// the pixels the crown, the jet, the hit's flash, the rings, a plink, a drop and the flecks and stars can put inside
// one block of the halo's cells
const CROWN_PX: f64 = 250.0;
const JET_PX: f64 = 40.0;
const FLASH_PX: f64 = 60.0;
const RINGS_PX: f64 = 60.0;
const PLINK_PX: f64 = 6.0;
const DROP_PX: f64 = 20.0;
const FLAKE_PX: f64 = 20.0;
const STAR_PX: f64 = 8.0;
// the rings: the main and the second (times `rings`), the slump's, a bubble's
const RING_MAIN: f64 = 56.0;
const RING_SECOND: f64 = 38.0;
const SLUMP_RING: f64 = 30.0;
const BUBBLE_RING: f64 = 7.0;
// the first sheet of spray: how far from the middle the drops start, their speed, height and speed up
const SPRAY_AT: f64 = 3.0;
const SPRAY_V: [f64; 2] = [50.0, 125.0];
const SPRAY_H: [f64; 2] = [1.0, 6.0];
const SPRAY_VH: [f64; 2] = [160.0, 270.0];
// the beads torn off the spikes (speed, speed up), the lip's drops (when, speed, of its height, speed up), the drops
// shed as the crown falls (when, speed, height, speed up)
const TEAR_V: [f64; 2] = [32.0, 88.0];
const TEAR_VH: [f64; 2] = [90.0, 190.0];
const LIP_SPAN: [f64; 2] = [0.13, 0.3];
const LIP_V: [f64; 2] = [15.0, 45.0];
const LIP_H: [f64; 2] = [0.6, 1.0];
const LIP_VH: [f64; 2] = [-10.0, 45.0];
const FALL_U: f64 = 0.3;
const FALL_V: [f64; 2] = [15.0, 40.0];
const FALL_H: [f64; 2] = [3.0, 7.0];
const FALL_VH: [f64; 2] = [30.0, 80.0];
// the bead off the jet's tip (where, speed across, speed up), the bubbles (where, their drops: vx, vz, vh, height)
const BEAD_Z: f64 = 0.2;
const BEAD_VX: [f64; 2] = [-6.0, 6.0];
const BEAD_VH: f64 = 55.0;
const BUBBLE_AT: [[f64; 2]; 2] = [[-5.0, 5.0], [-6.0, 6.0]];
const BUBBLE_DROP: [[f64; 2]; 3] = [[-20.0, 20.0], [-10.0, 10.0], [50.0, 90.0]];
const BUBBLE_H: f64 = 1.0;
const SMALL_LIFE: f64 = 1.0;
// where a drop lands: its ring (base, per size), its plink's light and height, the small drops it splits into
const LAND_R: (f64, f64) = (2.0, 1.8);
const SIZE_MAX: f64 = 3.0;
const PLINK_H: f64 = 3.0;
const SPLIT_V: [f64; 2] = [10.0, 34.0];
const SPLIT_VH: [f64; 2] = [55.0, 110.0];
const SPLIT_H: f64 = 0.5;
// the flecks: how far across they start, how high above the water, their speed across and up, their life
const FLAKE_AT: f64 = 9.0;
const FLAKE_UP: [f64; 2] = [6.0, 15.0];
const FLAKE_VX: [f64; 2] = [25.0, 90.0];
const FLAKE_VY: [f64; 2] = [30.0, 100.0];
const FLAKE_LIFE: [f64; 2] = [0.7, 1.3];
/// puffs (x and vx to either side, y and vy up the page): the sheet of mist at the hit; (y from the jet's tip) the jet's;
/// the slump's. Stars (y up the page).
const SHEET_A: [f64; 2] = [0.3, 0.42];
const SHEET: Puff = Puff { x: [4.0, 12.0], y: [1.0, 7.0], vx: [25.0, 70.0], vy: [4.0, 16.0], r1: [7.0, 11.0], life: [0.9, 1.5], a: SHEET_A[1] };
const PUFF_JET: Puff = Puff { x: [-3.0, 3.0], y: [2.0, 8.0], vx: [-14.0, 14.0], vy: [4.0, 12.0], r1: [4.0, 6.0], life: [0.6, 1.0], a: 0.3 };
const SLUMP: Puff = Puff { x: [-6.0, 6.0], y: [1.0, 4.0], vx: [-30.0, 30.0], vy: [3.0, 10.0], r1: [6.0, 9.0], life: [0.8, 1.2], a: 0.28 };
const STAR: Spray = Spray { x: [-13.0, 13.0], y: [6.0, 20.0], vx: [0.0, 0.0], vy: [-4.0, -4.0], life: [0.25, 0.55], size: [1.0, 2.4] };

// the crown over time u after the hit: it leaps up in a few frames, flares out, then falls back
fn height(u: f64, ch: f64) -> f64 {
    HEIGHT * ch * ease::out_cubic(clamp01(u / 0.09)) * (1.0 - ease::in_quad(clamp01((u - 0.12) / 0.3)))
}
fn foot(u: f64) -> f64 {
    FOOT[0] + FOOT[1] * ease::out_cubic(clamp01(u / 0.45))
}
fn lip(u: f64, ch: f64) -> f64 {
    foot(u) + height(u, ch) * LIP[0] + LIP[1] * ease::out_cubic(clamp01(u / 0.25))
}
// the jet that bounces back up the middle once the crown has fallen
fn jet_h(u: f64, k: f64) -> f64 {
    JET_RISE * k * (ease::out_cubic(clamp01(u / 0.12)) - ease::in_quad(clamp01((u - 0.15) / 0.28)))
}

// the stone, the crown over its life (its lip and its spikes, sampled over time), the jet, the rings, the lights on
// the water and what is thrown: drops (run through the sim, with the drops they split into and where they land),
// mist, flecks and stars. The bubbles, plinks, lace, cavity and flash lie inside the lights on the water.
fn extent(o: &Opts) -> Extent {
    let (ch, jk, rk) = (o.num("crown"), o.num("jet"), o.num("rings"));
    let (spray, flakes, mist, fingers) = (o.num("spray"), o.num("flakes"), o.num("mist"), o.num("fingers"));
    let (ig, cg, rgl, sg) = (o.num("impact_glow"), o.num("crown_glow"), o.num("rings_glow"), o.num("spray_glow"));
    let at = |lo: f64, hi: f64| (0..=200).map(move |i| lo + (hi - lo) * i as f64 / 200.0);
    let mut e = Extent::ZERO;
    let mut crown = Extent::ZERO;
    if o.flag("stone") {
        e = e.union(sweep(reach(0.0, 0.0, STONE_R), [0.0; 2], [-STONE_FALL - STONE_STREAK, 0.0]));
    }
    for u in at(0.0, 0.6) {
        let (h, rt) = (height(u, ch), lip(u, ch));
        if h < 0.7 {
            continue;
        }
        crown = crown.union(rect([-rt, rt], [-h, rt * SY]).grow(1.0));
        if fingers > 0.0 && u < TEAR + 0.1 {
            let l = h * SPIKE_L[1];
            crown = crown.union(rect([-rt - l * LEAN, rt + l * LEAN], [-h - l - 1.0, 0.0]).grow(3.0));
        }
    }
    e = e.union(crown).union(halo_reach(crown, CROWN_PX, cg));
    // the jet: the mound, the shade and the bulb
    let hj = at(0.0, 0.6).map(|u| jet_h(u, jk)).fold(0.0, f64::max);
    if hj >= 0.8 {
        let jet = rect([-5.0, 5.0], [-hj - 3.0, 2.4]);
        e = e.union(jet).union(halo_reach(jet, JET_PX, cg));
    }
    // the hit's flash on the surface, with its sparkle
    e = e.union(halo_reach(rect([-10.0, 10.0], [-9.0, 3.0]), FLASH_PX, ig));
    let mut rings = ring_reach(0.0, 0.0, RING_MAIN * rk, SY, 0.0).union(ring_reach(0.0, 0.0, RING_SECOND * rk, SY, 0.0)).union(ring_reach(0.0, 0.0, SLUMP_RING, SY, 0.0));
    rings = rings.union(sweep(ring_reach(0.0, 0.0, BUBBLE_RING, SY, 0.0), BUBBLE_AT[0], [BUBBLE_AT[1][0] * SY, BUBBLE_AT[1][1] * SY]));
    e = e.union(rings).union(halo_reach(rings, RINGS_PX, rgl));
    for (y, r, k) in SETTLE {
        e = e.union(glow_reach(0.0, y, r, k * rgl));
    }
    // the drops
    let long = Drop::DEFAULT.life;
    let (ht, rtt) = (height(TEAR, ch), lip(TEAR, ch));
    let lips: Vec<f64> = at(LIP_SPAN[0], LIP_SPAN[1]).collect();
    let lip_r = lips.iter().fold(0.0, |m, &u| f64::max(m, lip(u, ch)));
    let lip_h = lips.iter().fold(0.0, |m, &u| f64::max(m, height(u, ch)));
    let rl = lip(FALL_U, ch);
    let mut launches = vec![
        thrown([-SPRAY_AT, SPRAY_AT], [-SPRAY_AT, SPRAY_AT], SPRAY_H, SPRAY_V, SPRAY_VH, 2.0, long),
        thrown([-lip_r, lip_r], [-lip_r, lip_r], [0.0, lip_h], LIP_V, LIP_VH, 2.0, long),
        thrown([-rl, rl], [-rl, rl], FALL_H, FALL_V, FALL_VH, 2.0, long),
        Launch { x: [0.0; 2], z: [BEAD_Z; 2], h: [jet_h(PINCH, jk) + 1.0; 2], vx: BEAD_VX, vz: [0.0; 2], vh: [BEAD_VH; 2], s: 3.0, life: long },
        Launch { x: BUBBLE_AT[0], z: BUBBLE_AT[1], h: [BUBBLE_H; 2], vx: BUBBLE_DROP[0], vz: BUBBLE_DROP[1], vh: BUBBLE_DROP[2], s: 1.0, life: SMALL_LIFE },
    ];
    if fingers > 0.0 {
        let (across, high) = (rtt + SPIKE_L[1] * ht * LEAN, [ht + 1.0 + SPIKE_L[0] * ht, ht + 1.0 + SPIKE_L[1] * ht]);
        launches.push(thrown([-across, across], [-rtt, rtt], high, TEAR_V, TEAR_VH, 3.0, long));
    }
    let (mut lx, mut lz) = ([f64::MAX, f64::MIN], [f64::MAX, f64::MIN]);
    let hull = |a: [f64; 2], b: [f64; 2]| [a[0].min(b[0]), a[1].max(b[1])];
    for l in launches.iter().skip(if spray > 0.0 { 0 } else { 1 }) {
        let (fly, x, z) = drops_reach(SY, G, DRAG, l);
        e = e.union(fly).union(halo_reach(fly, DROP_PX, sg));
        (lx, lz) = (hull(lx, x), hull(lz, z));
    }
    // the big ones split into small ones where they land
    let (fly, x, z) = drops_reach(SY, G, DRAG, &thrown(lx, lz, [SPLIT_H; 2], SPLIT_V, SPLIT_VH, 1.0, SMALL_LIFE));
    e = e.union(fly).union(halo_reach(fly, DROP_PX, sg));
    (lx, lz) = (hull(lx, x), hull(lz, z));
    // and make a ring and a plink where they land
    let land_ring = sweep(ring_reach(0.0, 0.0, LAND_R.0 + LAND_R.1 * SIZE_MAX, SY, 0.0), lx, [lz[0] * SY, lz[1] * SY]);
    let plink = sweep(rect([0.0; 2], [-PLINK_H - 1.0, 0.0]).grow(0.5), lx, [lz[0] * SY, lz[1] * SY]);
    e = e.union(land_ring).union(halo_reach(land_ring, RINGS_PX, rgl)).union(plink).union(halo_reach(plink, PLINK_PX, sg));
    // the mist, flecks and stars
    let hp = jet_h(PINCH, jk);
    if mist > 0.0 {
        e = e.union(puff_reach(&SHEET, both(SHEET.x), up(SHEET.y), both(SHEET.vx), up(SHEET.vy)));
    }
    e = e.union(puff_reach(&PUFF_JET, PUFF_JET.x, [-hp + PUFF_JET.y[0], -hp + PUFF_JET.y[1]], PUFF_JET.vx, up(PUFF_JET.vy)));
    e = e.union(puff_reach(&SLUMP, SLUMP.x, up(SLUMP.y), SLUMP.vx, up(SLUMP.vy)));
    if flakes > 0.0 {
        let (x, y) = ([-FLAKE_AT, FLAKE_AT], [-FLAKE_UP[1] - FLAKE_AT * SY, -FLAKE_UP[0] + FLAKE_AT * SY]);
        let f = flake(&Fly::over(x, y, both(FLAKE_VX), up(FLAKE_VY), FLAKE_LIFE[1]));
        e = e.union(f).union(halo_reach(f, FLAKE_PX, sg));
    }
    let star = twinkle(&Fly::over(STAR.x, up(STAR.y), STAR.vx, STAR.vy, STAR.life[1]), STAR.size[1]);
    e.union(star).union(halo_reach(star, STAR_PX, sg))
}

struct Spike {
    a: f64,
    l: f64,
}
struct Plink {
    x: f64,
    y: f64,
    s: f64,
    age: f64,
}
struct Bubble {
    x: f64,
    z: f64,
    t0: f64,
    r: f64,
    popped: bool,
}
#[derive(Clone, Copy)]
struct Cell {
    x: f64,
    y: f64,
    c: u32,
    a: f64,
    r: u8,
}

struct Splash {
    c: Vec<u32>,
    r: Rng,
    st: Vec<u32>,
    phi: f64,
    seed: f64,
    stone: bool,
    ps: Particles,
    mist: Mist,
    rings: Ripples,
    plinks: Vec<Plink>,
    bubbles: Vec<Bubble>,
    spikes: Vec<Spike>,
    drops: Drops,
    t: f64,
    done: [bool; 9],
    ch: f64,
    jk: f64,
    rk: f64,
    n_spray: usize,
    n_flake: usize,
    n_mist: usize,
    // the glow of the impact, the crown, the rings and the spray
    ig: f64,
    cg: f64,
    rgl: f64,
    sg: f64,
}
const K_HIT: usize = 0;
const K_SPRAY: usize = 1;
const K_TEAR: usize = 2;
const K_FALL: usize = 3;
const K_BEAD: usize = 4;
const K_SLUMP: usize = 5;
const K_GLUG: usize = 6;

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let st = rock();
    let phi = r.range(0.0, TAU);
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ..Default::default() });
    let sg = o.num("spray_glow");
    ps.glow[P::FLAKE as usize] = sg;
    ps.glow[P::STAR as usize] = sg;
    let fingers = o.num("fingers") as usize;
    let spikes = (0..fingers).map(|k| Spike { a: ((k as f64 * TAU) / fingers as f64 + phi) % TAU, l: r.range(SPIKE_L[0], SPIKE_L[1]) }).collect();
    Box::new(Splash {
        c,
        r,
        st,
        phi,
        seed: o.num("seed"),
        stone: o.flag("stone"),
        ps,
        mist: Mist::new(),
        rings: Ripples::new(SY),
        plinks: Vec::new(),
        bubbles: Vec::new(),
        spikes,
        drops: Drops::new(SY, G, DRAG),
        t: 0.0,
        done: [false; 9],
        ch: o.num("crown"),
        jk: o.num("jet"),
        rk: o.num("rings"),
        n_spray: o.num("spray") as usize,
        n_flake: o.num("flakes") as usize,
        n_mist: o.num("mist") as usize,
        ig: o.num("impact_glow"),
        cg: o.num("crown_glow"),
        rgl: o.num("rings_glow"),
        sg,
    })
}

impl Splash {
    fn once(&mut self, key: usize, at: f64) -> bool {
        if !self.done[key] && self.t >= at {
            self.done[key] = true;
            true
        } else {
            false
        }
    }
    // the lip isn't level: it rises and dips round the crown
    fn scallop(&self, a: f64, h: f64) -> f64 {
        h * (0.86 + 0.14 * noise(js::cos(a) * 2.2 + js::sin(a) * 1.3 + self.phi * 3.0, self.seed))
    }

    // the crown: a thin sheet from its foot to a rolled lip
    fn crown(&self, p: &mut Painter, back: bool) {
        let t = self.t;
        let c = &self.c;
        let u = t - HIT;
        let h = height(u, self.ch);
        if u < 0.0 || h < 0.7 {
            return;
        }
        let r0 = foot(u);
        let rt = lip(u, self.ch);
        let white = u < 0.045;
        let mut cells: Vec<Cell> = Vec::new();
        let mut index: HashMap<i64, usize> = HashMap::new();
        let mut put = |x: f64, y: f64, col: u32, a: f64, rank: u8| {
            let xf = x.floor();
            let yf = y.floor();
            let key = ((yf + 4096.0) * 8192.0 + xf + 4096.0) as i64;
            match index.get(&key) {
                Some(&i) => {
                    if rank > cells[i].r {
                        cells[i] = Cell { x: xf, y: yf, c: col, a, r: rank };
                    }
                }
                None => {
                    index.insert(key, cells.len());
                    cells.push(Cell { x: xf, y: yf, c: col, a, r: rank });
                }
            }
        };
        let n = (rt * TAU * 1.6).ceil();
        let mut i = 0.0;
        while i < n {
            let a = (i / n) * TAU;
            i += 1.0;
            let s = js::sin(a);
            let cs = js::cos(a);
            if (s < 0.0) != back {
                continue;
            }
            let lane = (((a + self.phi) * rt) / 2.2).floor();
            let streak = rand!(lane, 31) < 0.3;
            let hh = self.scallop(a, h);
            // as it falls, each lane of the sheet gives way from the top at its own moment
            let keep = 1.0 - clamp01((u - 0.13 - 0.14 * rand!(lane, 7)) / 0.1);
            let steps = (hh * 1.4).ceil() + 2.0;
            let mut k = 0.0;
            while k <= steps * keep {
                let v = k / steps;
                let r = r0 + (rt - r0) * js::pow(v, 2.2);
                let x = cs * r;
                let y = s * r * SY - hh * v;
                if white {
                    put(x, y, WHITE, 1.0, 3);
                } else if back {
                    put(
                        x,
                        y,
                        if v > 0.72 {
                            if streak {
                                c[5]
                            } else {
                                c[4]
                            }
                        } else if streak {
                            c[3]
                        } else {
                            c[2]
                        },
                        1.0,
                        1,
                    );
                } else if cs.abs() > 0.9 {
                    put(
                        x,
                        y,
                        if cs < 0.0 {
                            if cs.abs() > 0.97 {
                                WHITE
                            } else {
                                c[6]
                            }
                        } else {
                            c[4]
                        },
                        1.0,
                        2,
                    );
                } else if v < 0.1 {
                    put(x, y, if v < 0.05 { WHITE } else { c[6] }, 1.0, 2);
                } else if streak {
                    put(x, y, if cs < -0.2 { c[6] } else { c[5] }, 1.0, 1);
                } else {
                    put(x, y, if cs < 0.0 { c[5] } else { c[4] }, 0.22, 0);
                }
                k += 1.0;
            }
            // the rolled lip: a hard white line on the near side, softer on the far, gone where the lane broke
            if !white && keep >= 1.0 {
                let x = cs * rt;
                let y = s * rt * SY - hh;
                put(
                    x,
                    y,
                    if back {
                        c[5]
                    } else if cs < 0.45 {
                        WHITE
                    } else {
                        c[6]
                    },
                    1.0,
                    3,
                );
                if !back && cs < 0.2 {
                    put(x, y + 1.0, c[6], 1.0, 2);
                }
            }
        }
        // the far side of the sheet throws no light
        let cg = if back { 0.0 } else { self.cg };
        p.glowing(cg, |p| {
            for q in &cells {
                if q.r == 0 {
                    p.blend(q.x, q.y, q.c, q.a);
                } else {
                    p.px(q.x, q.y, q.c);
                }
            }
        });
        // fingers: spikes running on up and out from the lip, a bead on each until it tears off
        let reach = 1.0 - smooth(TEAR, TEAR + 0.1, u);
        p.glowing(cg, |p| {
            for f in &self.spikes {
                if (js::sin(f.a) < 0.0) != back || reach <= 0.0 {
                    continue;
                }
                let hh = self.scallop(f.a, h);
                let l = h * f.l * reach;
                let x0 = js::cos(f.a) * rt;
                let y0 = js::sin(f.a) * rt * SY - hh;
                let x1 = x0 + js::cos(f.a) * l * LEAN;
                let y1 = y0 - l;
                if l >= 1.0 {
                    p.line(
                        x0,
                        y0,
                        x1,
                        y1,
                        if white {
                            WHITE
                        } else if back {
                            c[4]
                        } else {
                            c[6]
                        },
                        1.0,
                    );
                }
                if u > 0.04 && u < TEAR {
                    bead(p, x1 - (if back { 0.0 } else { 0.5 }), y1 - 1.0, 0.0, -1.0, if back { 1.0 } else { 2.0 }, c, 1.0);
                }
            }
        });
    }

    fn jet(&self, p: &mut Painter) {
        let c = &self.c;
        let u = self.t - HIT - JET;
        let h = jet_h(u, self.jk);
        if u < 0.0 || h < 0.8 {
            return;
        }
        let top = -h;
        // a mound of water heaves up under it
        let (c5, c6) = (c[5], c[6]);
        p.glowing(self.cg, |p| {
        p.ellipse(
            0.0,
            0.0,
            5.0,
            2.4,
            move |d: f64, a: f64| {
                if js::sin(a) > 0.0 {
                    0
                } else if d < 0.5 {
                    WHITE
                } else if js::cos(a) < 0.0 {
                    c6
                } else {
                    c5
                }
            },
            1.0,
        );
        p.shade(-3.0, top - 2.0, 3.0, 0.0, |x, y, out| {
            let v = clamp01((y - top) / h);
            let w = 1.15 + 1.5 * v * v * v;
            let q = x / w;
            if q.abs() > 1.0 {
                return 0;
            }
            out.c = if q < -0.5 {
                c[6]
            } else if q < 0.3 {
                WHITE
            } else if q < 0.72 {
                c[5]
            } else {
                c[4]
            };
            0
        });
        if u < PINCH {
            // the bulb at its tip, about to pinch off
            p.circle(0.0, top - 1.0, 1.7, c[5], 1.0);
            p.circle(-0.3, top - 1.3, 1.1, c[6], 1.0);
            p.px(-1.0, top - 2.0, WHITE);
        }
        });
    }
}

impl Sim for Splash {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let r = self.r.clone();
        let c = self.c.clone();
        if self.once(K_HIT, HIT) {
            self.rings.add(0.0, 0.0, 8.0, RING_MAIN * self.rk, 2.0, &RippleOpts { n: 2.0, gap: 3.4, k: 1.35, hot: 0.16, glint: 1.0, ..RippleOpts::DEFAULT });
            self.rings.add(0.0, 0.0, 5.0, RING_SECOND * self.rk, 1.7, &RippleOpts { n: 1.0, k: 0.9, delay: 0.14, ..RippleOpts::DEFAULT });
            // the first sheet of spray, thrown up fast and fine
            for _ in 0..self.n_spray {
                let a = r.range(0.0, TAU);
                let v = rg(&r, SPRAY_V);
                let h = rg(&r, SPRAY_H);
                let vh = rg(&r, SPRAY_VH);
                let sz = if r.chance(0.25) { 2.0 } else { 1.0 };
                let delay = r.range(0.0, 0.04);
                self.drops.add(Drop { x: js::cos(a) * SPRAY_AT, z: js::sin(a) * SPRAY_AT, h, vx: js::cos(a) * v, vz: js::sin(a) * v, vh, s: sz, delay, ..Drop::DEFAULT });
            }
            // mist rolls out low along the water
            for i in 0..self.n_mist {
                let s = if i % 2 != 0 { 1.0 } else { -1.0 };
                let x = s * rg(&r, SHEET.x);
                let y = -rg(&r, SHEET.y);
                let vx = s * rg(&r, SHEET.vx);
                let vy = -rg(&r, SHEET.vy);
                let r0 = r.range(2.5, 4.0);
                let r1 = rg(&r, SHEET.r1);
                let life = rg(&r, SHEET.life);
                let col = if r.chance(0.5) { c[6] } else { c[5] };
                let a = rg(&r, SHEET_A);
                let delay = r.range(0.0, 0.1);
                self.mist.add(x, y, vx, vy, r0, r1, life, col, a, delay);
            }
        }
        if self.once(K_SPRAY, HIT + 0.04) {
            for _ in 0..self.n_flake {
                let a = r.range(0.0, TAU);
                let y = js::sin(a) * FLAKE_AT * SY - rg(&r, FLAKE_UP);
                let vx = js::cos(a) * rg(&r, FLAKE_VX);
                let vy = -rg(&r, FLAKE_VY);
                let life = rg(&r, FLAKE_LIFE);
                let col = if r.chance(0.5) { WHITE } else { c[6] };
                let size = r.range(0.6, 1.5);
                self.ps.spawn(P::FLAKE, js::cos(a) * FLAKE_AT, y, vx, vy, life, col, size, 0.0, 0);
            }
            for _ in 0..5 {
                let x = rg(&r, STAR.x);
                let y = -rg(&r, STAR.y);
                let life = rg(&r, STAR.life);
                let size = rg(&r, STAR.size);
                let delay = r.range(0.0, 0.15);
                self.ps.spawn(P::STAR, x, y, 0.0, STAR.vy[0], life, c[6], size, delay, 0);
            }
        }
        if self.once(K_TEAR, HIT + TEAR) {
            // the beads on the finger tips tear off and arc away
            let h = height(TEAR, self.ch);
            let rt = lip(TEAR, self.ch);
            for f in &self.spikes {
                let a = f.a + r.range(-0.08, 0.08);
                let v = rg(&r, TEAR_V);
                let l = h * f.l;
                let vh = rg(&r, TEAR_VH);
                let sz = if r.chance(0.3) { 3.0 } else { 2.0 };
                self.drops.add(Drop { x: js::cos(f.a) * (rt + l * LEAN), z: js::sin(f.a) * rt, h: h + l + 1.0, vx: js::cos(a) * v, vz: js::sin(a) * v, vh, s: sz, ..Drop::DEFAULT });
            }
        }
        // as the crown gives way its lip comes apart into drops
        let u = t - HIT;
        if u > LIP_SPAN[0] && u < LIP_SPAN[1] && r.chance(0.3) {
            let a = r.range(0.0, TAU);
            let rt = lip(u, self.ch);
            let v = rg(&r, LIP_V);
            let h = self.scallop(a, height(u, self.ch)) * rg(&r, LIP_H);
            let vh = rg(&r, LIP_VH);
            let sz = if r.chance(0.3) { 2.0 } else { 1.0 };
            self.drops.add(Drop { x: js::cos(a) * rt, z: js::sin(a) * rt, h, vx: js::cos(a) * v, vz: js::sin(a) * v, vh, s: sz, ..Drop::DEFAULT });
        }
        if self.once(K_FALL, HIT + FALL_U) {
            // the crown falls back, shedding a few heavy drops close in
            for _ in 0..8 {
                let a = r.range(0.0, TAU);
                let rl = lip(FALL_U, self.ch);
                let v = rg(&r, FALL_V);
                let h = rg(&r, FALL_H);
                let vh = rg(&r, FALL_VH);
                let sz = if r.chance(0.4) { 2.0 } else { 1.0 };
                self.drops.add(Drop { x: js::cos(a) * rl, z: js::sin(a) * rl, h, vx: js::cos(a) * v, vz: js::sin(a) * v, vh, s: sz, ..Drop::DEFAULT });
            }
        }
        if self.once(K_BEAD, HIT + JET + PINCH) {
            // the jet's tip pinches off into a bead that hangs, then drops back
            let vx = rg(&r, BEAD_VX);
            self.drops.add(Drop { x: 0.0, z: BEAD_Z, h: jet_h(PINCH, self.jk) + 1.0, vx, vz: 0.0, vh: BEAD_VH, s: 3.0, ..Drop::DEFAULT });
            for _ in 0..3 {
                let x = rg(&r, PUFF_JET.x);
                let y = -jet_h(PINCH, self.jk) + rg(&r, PUFF_JET.y);
                let vx = rg(&r, PUFF_JET.vx);
                let vy = -rg(&r, PUFF_JET.vy);
                let r1 = rg(&r, PUFF_JET.r1);
                let life = rg(&r, PUFF_JET.life);
                self.mist.add(x, y, vx, vy, 2.0, r1, life, c[6], PUFF_JET.a, 0.0);
            }
        }
        if self.once(K_SLUMP, HIT + JET + 0.38) {
            self.rings.add(0.0, 0.0, 3.0, SLUMP_RING, 1.5, &RippleOpts { n: 2.0, gap: 2.6, k: 0.9, ..RippleOpts::DEFAULT });
            for _ in 0..4 {
                let x = rg(&r, SLUMP.x);
                let y = -rg(&r, SLUMP.y);
                let vx = rg(&r, SLUMP.vx);
                let vy = -rg(&r, SLUMP.vy);
                let r1 = rg(&r, SLUMP.r1);
                let life = rg(&r, SLUMP.life);
                self.mist.add(x, y, vx, vy, 2.5, r1, life, c[5], SLUMP.a, 0.0);
            }
        }
        // the stone sinks and lets go of its air: a few bubbles come up and pop
        for (i, at) in [(0, 0.95), (1, 1.2), (2, 1.5)] {
            if self.once(K_GLUG + i, HIT + at) {
                let x = rg(&r, BUBBLE_AT[0]);
                let z = rg(&r, BUBBLE_AT[1]);
                let br = r.range(1.3, 2.3);
                self.bubbles.push(Bubble { x, z, t0: t, r: br, popped: false });
            }
        }
        for b in &mut self.bubbles {
            if !b.popped && t - b.t0 > 0.2 {
                b.popped = true;
                self.rings.add(b.x, b.z, 1.0, BUBBLE_RING, 0.6, &RippleOpts { n: 1.0, k: 0.9, ..RippleOpts::DEFAULT });
                self.plinks.push(Plink { x: b.x, y: b.z * SY, s: 1.0, age: 0.0 });
                for _ in 0..2 {
                    let vx = rg(&r, BUBBLE_DROP[0]);
                    let vz = rg(&r, BUBBLE_DROP[1]);
                    let vh = rg(&r, BUBBLE_DROP[2]);
                    self.drops.add(Drop { x: b.x, z: b.z, h: BUBBLE_H, vx, vz, vh, s: 1.0, small: true, life: SMALL_LIFE, ..Drop::DEFAULT });
                }
            }
        }
        let mut i = self.plinks.len();
        while i > 0 {
            i -= 1;
            self.plinks[i].age += dt;
            if self.plinks[i].age > 0.14 {
                self.plinks.remove(i);
            }
        }
        let rings = &mut self.rings;
        let plinks = &mut self.plinks;
        self.drops.update_with(dt, |drops, d| {
            // every drop that comes down plinks: a white fleck, a ring, and the bigger ones throw up a tiny crown
            rings.add(d.x, d.z, 0.6, LAND_R.0 + d.s * LAND_R.1, 0.34 + d.s * 0.1, &RippleOpts { n: 1.0, k: 0.95, hot: 0.06, ..RippleOpts::DEFAULT });
            plinks.push(Plink { x: d.x, y: d.z * SY, s: d.s, age: 0.0 });
            if d.s > 1.0 && !d.small {
                let mut i = 0.0;
                while i < d.s {
                    let a = r.range(0.0, TAU);
                    let v = rg(&r, SPLIT_V);
                    let vh = rg(&r, SPLIT_VH);
                    drops.add(Drop { x: d.x, z: d.z, h: SPLIT_H, vx: js::cos(a) * v, vz: js::sin(a) * v, vh, s: 1.0, small: true, life: SMALL_LIFE, ..Drop::DEFAULT });
                    i += 1.0;
                }
            }
        });
        self.rings.update(dt);
        self.mist.update(dt);
        self.ps.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }

    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let c = &self.c;
        let u = self.t - HIT;
        // the cavity the stone punches, dark inside the foot of the crown
        if u > 0.0 && u < 0.26 {
            let r = foot(u) * 0.85 * (1.0 - smooth(0.12, 0.26, u));
            let (c1, c2) = (c[1], c[2]);
            p.ellipse(0.0, 0.0, r, r * SY + 0.6, move |_: f64, a: f64| if js::sin(a) < 0.0 { c1 } else { c2 }, 1.0);
        }
        p.glowing(self.rgl, |p| self.rings.draw(p, c, -1.0));
        p.on(Layer::Base);
        self.crown(p, true);
        p.glowing(0.0, |p| self.drops.draw(p, c, Some(Pass::Back)));
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let t = self.t;
        let c = &self.c;
        let u = t - HIT;
        p.glowing(self.rgl, |p| self.rings.draw(p, c, 1.0));
        if u > 0.2 {
            let rx = 4.0 + 11.0 * ease::out_cubic(clamp01((u - 0.2) / 0.7));
            let k = smooth(0.2, 0.32, u) * (1.0 - smooth(0.5, 2.0, u)) * 0.9;
            lace(p, 0.0, 0.0, rx, rx * SY + 0.5, k, c, t, self.seed);
        }
        self.crown(p, false);
        self.jet(p);
        for b in &self.bubbles {
            let g = (t - b.t0) / 0.2;
            if g > 1.0 {
                continue;
            }
            let r = b.r * ease::out_back(g);
            let x = b.x;
            let y = b.z * SY;
            p.glowing(self.rgl, |p| {
                let mut a = PI;
                while a <= TAU + 0.01 {
                    p.dot(x + js::cos(a) * r, y + js::sin(a) * r, c[6], 1.0);
                    a += 0.5 / js::max(1.0, r);
                }
                p.px(x - r * 0.4, y - r * 0.6, WHITE);
            });
        }
        for q in &self.plinks {
            let k = q.age / 0.14;
            p.glowing(self.sg * (1.0 - k), |p| {
                if k < 0.5 {
                    p.px(q.x, q.y, WHITE);
                }
                if q.s > 1.0 {
                    p.line(q.x, q.y - 1.0, q.x, q.y - 1.0 - 3.0 * (1.0 - k), if k < 0.4 { WHITE } else { c[6] }, 1.0);
                }
            });
        }
        p.glowing(self.sg, |p| self.drops.draw(p, c, Some(Pass::Front)));
        // the hit: a flat white flash on the surface for two frames
        if (0.0..0.07).contains(&u) {
            let c6 = c[6];
            p.glowing(self.ig, |p| {
                p.ellipse(0.0, 0.0, 10.0, 2.4, move |d: f64, _: f64| if d < 0.6 { WHITE } else { c6 }, 1.0);
                sparkle(p, 0.0, -3.0, 5.0 * (1.0 - u / 0.07), c[6], c[5], 0.0);
            });
        }
        // the stone, falling fast with a streak of air off it
        if self.stone && t < HIT {
            let v = t / HIT;
            let y = -STONE_FALL + STONE_FALL * (0.4 * v + 0.6 * v * v);
            p.line(0.0, y - STONE_STREAK, 0.0, y - 3.0, self.st[4], |w: f64| w * 0.8);
            pebble(p, 0.0, y, STONE_R, &self.st);
        }
        self.mist.draw(p, c[5], self.sg);
        // spray and glints
        p.on(Layer::Front);
        p.glowing(1.0, |p| self.ps.draw(p, None));
        // the disturbed water keeps a cool light on it while it settles
        if u > 0.0 {
            p.glow(0.0, SETTLE[0].0, SETTLE[0].1, c[4], SETTLE[0].2 * (1.0 - smooth(0.0, 1.6, u)) * self.rgl);
            p.glow(0.0, SETTLE[1].0, SETTLE[1].1, c[3], SETTLE[1].2 * (1.0 - smooth(0.1, 2.1, u)) * self.rgl);
        }
    }
}
