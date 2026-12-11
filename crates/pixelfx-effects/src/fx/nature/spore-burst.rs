// The lumpy cloud (puffs that drift off their push, rise, swell from small to large and thin out, lit caps,
// motes with light) is adapted from Sprite Fusion's open-source poison cloud (https://www.spritefusion.com/pixel-art-vfx/poison),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{gas_reach, Gas};
use pixelfx::core::bounds::{box_reach, dust, flake, glow_reach, grit, mote, reach, rect, times, trig_range, twinkle, Fly};
use pixelfx::core::fx::{Geometry, Step};
use pixelfx::core::js;
use pixelfx::core::*;

const DUR: f64 = 3.2;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Spore burst",
        desc: "A toadstool pushes up, swells and trembles as its gills glow, then squashes and puffs a lumpy cloud of glowing spores that billows up and drifts down twinkling.",
        tags: &["nature", "mushroom", "spores", "poison", "cloud", "ground", "one-shot"],
        geometry,
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#06141c", "#0c2a34", "#11484e", "#17706a", "#22a08a", "#4cd0a8", "#a8f4d0", "#f0fff6"],
            "cap": ["#1a0c1e", "#3a1438", "#62204e", "#8e3462", "#bc5276", "#e88a96"],
            "stem": ["#2a2230", "#5a4e5e", "#9a8e98", "#d8ccd0", "#f6eeee"],
            "lumps": 30,
            "lump_size": 1,
            "force": 1,
            "density": 0.62,
            "side_puffs": 6,
            "spores": 40,
            "falling": 0.12,
            "twinkles": 6,
            "seed": 9
        }"##,
        steps: &[("lump_size", Step::Num(0.05)), ("force", Step::Num(0.05)), ("density", Step::Num(0.02)), ("falling", Step::Num(0.01))],
        controls: &[
            Control { key: "lumps", label: "Cloud lumps", group: "Cloud", help: "Lumps of gas shoved up from under the cap.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "lump_size", label: "Lump size", group: "Cloud", help: "How big the lumps swell.", kind: ControlKind::Num { min: 0.5, max: 1.25, step: 0.05 } },
            Control { key: "force", label: "Puff force", group: "Cloud", help: "How hard the cloud is thrown out.", kind: ControlKind::Num { min: 0.5, max: 1.2, step: 0.05 } },
            Control { key: "density", label: "Cloud opacity", group: "Cloud", help: "How solid the cloud looks.", kind: ControlKind::Num { min: 0.2, max: 1.0, step: 0.02 } },
            Control { key: "side_puffs", label: "Side puffs", group: "Cloud", help: "Small puffs shot out sideways from under the cap.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "spores", label: "Spores", group: "Spores", help: "Glowing spores flung out with the cloud.", kind: ControlKind::Count { min: 0, max: 100 } },
            Control { key: "falling", label: "Falling spores", group: "Spores", help: "How often spores drift down afterwards.", kind: ControlKind::Num { min: 0.0, max: 0.4, step: 0.01 } },
            Control { key: "twinkles", label: "Twinkles", group: "Spores", help: "Stars that glint in the cloud.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "palette", label: "Spore colours", group: "Colour", help: "Ramp of the cloud and spores, dark to bright.", kind: ControlKind::Palette },
            Control { key: "cap", label: "Cap colours", group: "Colour", help: "Ramp of the toadstool cap.", kind: ControlKind::Palette },
            Control { key: "stem", label: "Stem colours", group: "Colour", help: "Ramp of the stem and gills.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const GROW: f64 = 0.32;
const PUFF: f64 = 0.8;
const SINK: f64 = 2.15;
const SPOTS: [[f64; 3]; 6] = [[-0.45, 0.45, 1.4], [0.1, 0.72, 1.8], [0.55, 0.38, 1.2], [-0.12, 0.25, 1.0], [0.3, 0.12, 0.9], [-0.7, 0.16, 0.8]];
// how long the stool takes to sink, and how deep
const SINK_FALL: f64 = 0.45;
const SINK_DEPTH: f64 = 20.0;
// the toadstool at full size (height, cap half-width, cap height), its stem and ring half-widths, its gills' glow
// (radius per px of cap, radius, strength, height below the gills)
const STOOL: [f64; 3] = [17.0, 17.0, 13.0];
const STEM_HALF: i32 = 4;
const RING_HALF: i32 = 5;
const GILL_GLOW: [f64; 4] = [1.5, 6.0, 0.5, 2.0];
// the glow on the floor round it (half-width, radius, height, strength), the puff's lights and flare, the cloud's glow
const FLOOR: [f64; 4] = [20.0, 30.0, -2.0, 0.25];
const LIGHT_A: [f64; 3] = [-22.0, 30.0, 0.6];
const LIGHT_B: [f64; 3] = [-28.0, 70.0, 0.55];
const FLARE: [f64; 3] = [-20.0, 10.0, 0.6];
const CLOUD_GLOW: [f64; 2] = [46.0, 0.32];
// the grit and dust the stem pushes up
const SPROUT_X: f64 = 4.0;
const SPROUT_VX: f64 = 50.0;
const SPROUT_VY: [f64; 2] = [40.0, 120.0];
const SPROUT_LIFE: [f64; 2] = [0.5, 0.8];
const SPROUT_DUST_VX: [f64; 2] = [10.0, 40.0];
const SPROUT_DUST_VY: [f64; 2] = [4.0, 12.0];
const SPROUT_DUST_LIFE: [f64; 2] = [0.4, 0.7];
const SPROUT_DUST_SIZE: [f64; 2] = [2.0, 3.0];
// the spores drawn in while it charges: their angle (in half turns), distance, height and squash; the longest trail
const STREAK_A: [f64; 2] = [1.05, 1.95];
const STREAK_D: [f64; 2] = [20.0, 38.0];
const STREAK_Y: f64 = -18.0;
const STREAK_SQUASH: f64 = 0.7;
const STREAK_TAIL: f64 = 7.0;
// the cloud's lumps: spread of their launch, speed, how hard they are pushed, lift, where they start, radii, life, rise
const LUMP_A: f64 = 1.1;
const LUMP_SP: [f64; 2] = [15.0, 95.0];
const LUMP_PUSH: f64 = 1.3;
const LUMP_LIFT: f64 = 10.0;
const LUMP_X: f64 = 8.0;
const LUMP_Y: f64 = -20.0;
const LUMP_JITTER: f64 = 3.0;
const LUMP_R0: [f64; 2] = [3.0, 5.0];
const LUMP_R1: [f64; 2] = [8.0, 14.0];
const LUMP_LIFE: [f64; 2] = [1.6, 2.2];
const LUMP_RISE: [f64; 2] = [5.0, 10.0];
// the side puffs
const SIDE_X: [f64; 2] = [6.0, 12.0];
const SIDE_Y: f64 = -5.0;
const SIDE_VX: [f64; 2] = [30.0, 70.0];
const SIDE_VY: [f64; 2] = [2.0, 14.0];
const SIDE_R0: [f64; 2] = [2.0, 3.0];
const SIDE_R1: [f64; 2] = [4.0, 6.0];
const SIDE_LIFE: [f64; 2] = [0.8, 1.1];
const SIDE_RISE: [f64; 2] = [4.0, 8.0];
// the spores: spread of their launch, speed, where they start, life, size, and how fast motes and flakes go of it
const SPORE_A: f64 = 1.4;
const SPORE_SP: [f64; 2] = [40.0, 160.0];
const SPORE_X: f64 = 5.0;
const SPORE_Y: f64 = -20.0;
const SPORE_LIFE: [f64; 2] = [1.0, 2.0];
const SPORE_SIZE: [f64; 2] = [0.6, 1.6];
const MOTE_K: f64 = 0.35;
const FLAKE_K: f64 = 0.7;
// the twinkles
const TWINKLE_X: f64 = 20.0;
const TWINKLE_Y: [f64; 2] = [12.0, 40.0];
const TWINKLE_LIFE: [f64; 2] = [0.3, 0.6];
const TWINKLE_SIZE: [f64; 2] = [1.0, 2.4];
const TWINKLE_VY: f64 = -6.0;
// the dust the puff kicks up at the foot
const PUFF_X: [f64; 2] = [4.0, 10.0];
const PUFF_VX: [f64; 2] = [30.0, 90.0];
const PUFF_VY: [f64; 2] = [2.0, 10.0];
const PUFF_LIFE: [f64; 2] = [0.5, 0.9];
const PUFF_SIZE: [f64; 2] = [2.0, 3.5];
// the spores that drift down after it, and the dust as it sinks
const FALL_X: f64 = 40.0;
const FALL_Y: [f64; 2] = [30.0, 70.0];
const FALL_VX: f64 = 8.0;
const FALL_VY: [f64; 2] = [4.0, 14.0];
const FALL_LIFE: [f64; 2] = [0.9, 1.5];
const FALL_SIZE: [f64; 2] = [0.6, 1.5];
const SINK_DUST_X: f64 = 5.0;
const SINK_DUST_VX: [f64; 2] = [10.0, 30.0];
const SINK_DUST_VY: [f64; 2] = [2.0, 8.0];
const SINK_DUST_LIFE: [f64; 2] = [0.3, 0.5];
const SINK_DUST_SIZE: [f64; 2] = [1.5, 2.5];

// the toadstool's size, how it sinks, how it charges, and how it squashes and springs back, at a time
fn growth(t: f64) -> f64 {
    ease::out_back_s(clamp01(t / GROW), 1.6) * (1.0 - ease::in_cubic(clamp01((t - SINK) / SINK_FALL)))
}
fn sinking(t: f64) -> f64 {
    ease::in_cubic(clamp01((t - SINK) / SINK_FALL)) * SINK_DEPTH
}
fn charge(t: f64) -> f64 {
    smooth(GROW, PUFF, t)
}
fn squash(t: f64) -> [f64; 2] {
    if t < PUFF {
        let k = charge(t);
        let j = js::sin(t * 70.0) * 0.04 * k;
        return [1.0 + 0.28 * k + j, 1.0 + 0.22 * k - j];
    }
    let e = t - PUFF;
    let sp = js::exp(-e * 7.0) * js::cos(e * 26.0);
    [1.0 + 0.25 * sp, 1.0 - 0.35 * sp]
}

// the stool through its whole life, the cloud's puffs, spores and twinkles, and the dust and lights round them
fn geometry(o: &Opts) -> Geometry {
    let (size, force, density) = (o.num("lump_size"), o.num("force"), o.num("density"));
    let mut e = Extent::ZERO;
    let half = STEM_HALF.max(RING_HALF) as f64;
    for i in 0..=(DUR * 240.0) as usize {
        let t = i as f64 / 240.0;
        let g = growth(t);
        if g < 0.05 {
            continue;
        }
        let [sx, sy] = squash(t);
        let (h, cw, ch) = (STOOL[0] * g, STOOL[1] * sx * g, STOOL[2] * sy * g);
        let (base, top) = (sinking(t), sinking(t) - h);
        e = e.union(box_reach(-cw - 1.0, top - ch - 1.0, cw + 1.0, (top + 1.0).min(0.0)));
        e = e.union(box_reach(-half, top.floor(), half, base.min(0.0)));
        e = e.union(glow_reach(0.0, top + 1.0 + GILL_GLOW[3], cw * GILL_GLOW[0] + GILL_GLOW[1], GILL_GLOW[2]));
    }
    e = e.union(rect([-FLOOR[0], FLOOR[0]], [0.0, 0.0]).grow(0.5)).union(glow_reach(0.0, FLOOR[2], FLOOR[1], FLOOR[3]));
    e = e.union(glow_reach(0.0, LIGHT_A[0], LIGHT_A[1], LIGHT_A[2])).union(glow_reach(0.0, LIGHT_B[0], LIGHT_B[1], LIGHT_B[2]));
    e = e.union(glow_reach(0.0, FLARE[0], 4.0 + 2.0 * js::round(FLARE[1]), FLARE[2]));
    // grit and dust from the stem, the spores drawn in
    let f = Fly::over([-SPROUT_X, SPROUT_X], [-1.0; 2], [-SPROUT_VX, SPROUT_VX], [-SPROUT_VY[1], -SPROUT_VY[0]], SPROUT_LIFE[1]);
    e = e.union(grit(&f, 0.0, 1.0));
    let f = Fly::over([-SPROUT_X, SPROUT_X], [-1.0; 2], [-SPROUT_DUST_VX[1], SPROUT_DUST_VX[1]], [-SPROUT_DUST_VY[1], -SPROUT_DUST_VY[0]], SPROUT_DUST_LIFE[1]);
    e = e.union(dust(&f, SPROUT_DUST_SIZE[1]));
    let (c, s) = trig_range([PI * STREAK_A[0], PI * STREAK_A[1]]);
    let (sx, sy) = (times(c, [0.0, STREAK_D[1]]), times(s, [0.0, STREAK_D[1]]));
    e = e.union(rect(sx, [STREAK_Y + sy[0] * STREAK_SQUASH, STREAK_Y]).plus(reach(0.0, 0.0, STREAK_TAIL + 1.0)));
    // the cloud and its glow riding its middle
    let mut cloud = Extent::ZERO;
    if o.num("lumps") > 0.0 {
        let (c, s) = trig_range([-PI / 2.0 - LUMP_A, -PI / 2.0 + LUMP_A]);
        let sp = [LUMP_SP[0] * force, LUMP_SP[1] * force];
        let vx = times(c, [sp[0] * LUMP_PUSH, sp[1] * LUMP_PUSH]);
        let vy = times(s, sp);
        let (x, y, vy) = ([-LUMP_X, LUMP_X], [LUMP_Y - LUMP_JITTER, LUMP_Y + LUMP_JITTER], [vy[0] - LUMP_LIFT, vy[1] - LUMP_LIFT]);
        e = e.union(gas_reach(x, y, vx, vy, LUMP_RISE, LUMP_R1[1] * size, LUMP_LIFE[1], density));
        cloud = cloud.union(gas_reach(x, y, vx, vy, LUMP_RISE, 0.0, LUMP_LIFE[1], 0.0));
    }
    if o.num("side_puffs") > 0.0 {
        let (x, y) = ([-SIDE_X[1], SIDE_X[1]], [SIDE_Y; 2]);
        let (vx, vy) = ([-SIDE_VX[1], SIDE_VX[1]], [-SIDE_VY[1], -SIDE_VY[0]]);
        e = e.union(gas_reach(x, y, vx, vy, SIDE_RISE, SIDE_R1[1], SIDE_LIFE[1], density));
        cloud = cloud.union(gas_reach(x, y, vx, vy, SIDE_RISE, 0.0, SIDE_LIFE[1], 0.0));
    }
    if o.num("lumps") > 0.0 || o.num("side_puffs") > 0.0 {
        e = e.union(cloud.plus(glow_reach(0.0, 0.0, CLOUD_GLOW[0], CLOUD_GLOW[1])));
    }
    // the spores flung out, the twinkles, the dust at the foot
    if o.num("spores") > 0.0 {
        let a = [-PI / 2.0 - SPORE_A, -PI / 2.0 + SPORE_A];
        let f = Fly::over([-SPORE_X, SPORE_X], [SPORE_Y; 2], [0.0; 2], [0.0; 2], SPORE_LIFE[1]);
        e = e.union(mote(&f.polar(a, [SPORE_SP[0] * MOTE_K, SPORE_SP[1] * MOTE_K]), SPORE_SIZE[1]));
        e = e.union(flake(&f.polar(a, [SPORE_SP[0] * FLAKE_K, SPORE_SP[1] * FLAKE_K])));
    }
    if o.num("twinkles") > 0.0 {
        let f = Fly::over([-TWINKLE_X, TWINKLE_X], [-TWINKLE_Y[1], -TWINKLE_Y[0]], [0.0; 2], [TWINKLE_VY; 2], TWINKLE_LIFE[1]);
        e = e.union(twinkle(&f, TWINKLE_SIZE[1]));
    }
    let f = Fly::over([-PUFF_X[1], PUFF_X[1]], [-1.0; 2], [-PUFF_VX[1], PUFF_VX[1]], [-PUFF_VY[1], -PUFF_VY[0]], PUFF_LIFE[1]);
    e = e.union(dust(&f, PUFF_SIZE[1]));
    if o.num("falling") > 0.0 {
        let f = Fly::over([-FALL_X, FALL_X], [-FALL_Y[1], -FALL_Y[0]], [-FALL_VX, FALL_VX], FALL_VY, FALL_LIFE[1]);
        e = e.union(flake(&f));
    }
    let f = Fly::over([-SINK_DUST_X, SINK_DUST_X], [-1.0; 2], [-SINK_DUST_VX[1], SINK_DUST_VX[1]], [-SINK_DUST_VY[1], -SINK_DUST_VY[0]], SINK_DUST_LIFE[1]);
    e = e.union(dust(&f, SINK_DUST_SIZE[1]));
    e.slack().geometry()
}

// the toadstool at its current squash
#[allow(clippy::too_many_arguments)]
fn toadstool(p: &mut Painter, k: &[u32], sm: &[u32], cs: &[u32], g: f64, sx: f64, sy: f64, glow: f64, sink: f64) {
    let h = STOOL[0] * g;
    let cw = STOOL[1] * sx * g;
    let ch = STOOL[2] * sy * g;
    let base = sink;
    let top = base - h;
    if g < 0.05 {
        return;
    }
    // stem
    let mut y = top.floor();
    while y <= js::min(0.0, base) {
        for xi in -STEM_HALF..=STEM_HALF {
            let x = xi as f64;
            let w = 3.0 + ((y - top) / h) * 1.0;
            if (x + 0.5).abs() > w {
                continue;
            }
            let q = (x + 0.5 + w) / (2.0 * w);
            p.px(x, y, if (x + 0.5).abs() > w - 0.8 { sm[1] } else if q < 0.4 { sm[4] } else if q < 0.7 { sm[3] } else { sm[2] });
        }
        y += 1.0;
    }
    let ring = top + h * 0.3;
    if ring <= 0.0 {
        for xi in -RING_HALF..=RING_HALF {
            let x = xi as f64;
            p.px(x, ring + if x.abs() > 3.0 { 1.0 } else { 0.0 }, if x.abs() > 4.0 { sm[1] } else { sm[3] });
        }
    }
    // gills: a glowing underside
    let gy = top + 1.0;
    if gy <= 0.0 {
        let mut x = (-cw).floor();
        while x <= cw.ceil() {
            let d = (x + 0.5).abs() / cw;
            if d <= 0.95 {
                let odd = js::i32(x) & 1 != 0;
                p.px(x, gy, if d < 0.3 { cs[0] } else if odd { sm[2] } else { sm[3] });
                if glow > 0.05 {
                    p.px(x, gy, if glow > 0.6 && odd { k[7] } else { k[5] });
                }
            }
            x += 1.0;
        }
    }
    if glow > 0.05 {
        p.glow(0.0, gy + GILL_GLOW[3], cw * GILL_GLOW[0] + GILL_GLOW[1], k[5], GILL_GLOW[2] * glow);
    }
    // the cap: a dome with a curled lip
    p.shade(-cw - 1.0, top - ch - 1.0, cw + 1.0, top + 1.0, |x, y, _| {
        let dx = x / cw;
        let dy = (top - y) / ch;
        let d = dx * dx + dy * dy;
        if dy < -0.12 || d > 1.12 || y > 0.0 {
            return 0;
        }
        if d > 1.0 {
            return cs[0];
        }
        let mut i = if dx < -0.35 && dy > 0.45 {
            5
        } else if dx < 0.05 && dy > 0.3 {
            4
        } else if dy < 0.18 || dx > 0.55 {
            2
        } else {
            3
        };
        for [sx0, sy0, r] in SPOTS {
            let ex = (dx - sx0) * cw;
            let ey = (dy - sy0) * ch;
            if ex * ex + ey * ey * 1.6 < r * r * g * g {
                i = if ex < 0.0 && ey > 0.0 { 9 } else { 8 };
            }
        }
        if i == 9 {
            sm[4]
        } else if i == 8 {
            sm[3]
        } else {
            cs[i]
        }
    });
    p.px(-cw * 0.45, top - ch * 0.8, cs[5]);
}

struct SporeBurst {
    k: Vec<u32>,
    cs: Vec<u32>,
    sm: Vec<u32>,
    r: Rng,
    ps: Particles,
    gas: Gas,
    lights: Lights,
    t: f64,
    puffed: bool,
    grown: bool,
    lumps: usize,
    lump_size: f64,
    force: f64,
    density: f64,
    side_puffs: usize,
    spores: usize,
    falling: f64,
    twinkles: usize,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let k = fit(&o.ramp("palette"), 8);
    let cs = fit(&o.ramp("cap"), 6);
    let sm = fit(&o.ramp("stem"), 5);
    let r = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![k[7], k[6], k[5], k[4]]), haze: Some(k[5]), ..Default::default() });
    Box::new(SporeBurst {
        k,
        cs,
        sm,
        r,
        ps,
        gas: Gas::new(),
        lights: Lights::new(),
        t: 0.0,
        puffed: false,
        grown: false,
        lumps: o.num("lumps") as usize,
        lump_size: o.num("lump_size"),
        force: o.num("force"),
        density: o.num("density"),
        side_puffs: o.num("side_puffs") as usize,
        spores: o.num("spores") as usize,
        falling: o.num("falling"),
        twinkles: o.num("twinkles") as usize,
    })
}

impl SporeBurst {
    fn g(&self) -> f64 {
        growth(self.t)
    }
    fn charge(&self) -> f64 {
        charge(self.t)
    }
    // squash and stretch: it swells as it charges, squashes flat as it puffs, springs back
    fn shape(&self) -> [f64; 2] {
        squash(self.t)
    }
}

impl Sim for SporeBurst {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (k, sm, r) = (self.k.clone(), self.sm.clone(), self.r.clone());
        let f = js::min(1.0, dt * 120.0);
        if !self.grown {
            self.grown = true;
            for _ in 0..10 {
                let x = r.range(-SPROUT_X, SPROUT_X);
                let vx = r.range(-SPROUT_VX, SPROUT_VX);
                let vy = -r.range(SPROUT_VY[0], SPROUT_VY[1]);
                let life = r.range(SPROUT_LIFE[0], SPROUT_LIFE[1]);
                let col = r.pick(&[sm[1], sm[2]]);
                self.ps.spawn(P::GRIT, x, -1.0, vx, vy, life, col, 1.0, 0.0, 0);
            }
            for _ in 0..4 {
                let x = r.range(-SPROUT_X, SPROUT_X);
                let vx = r.sign() * r.range(SPROUT_DUST_VX[0], SPROUT_DUST_VX[1]);
                let vy = -r.range(SPROUT_DUST_VY[0], SPROUT_DUST_VY[1]);
                let life = r.range(SPROUT_DUST_LIFE[0], SPROUT_DUST_LIFE[1]);
                let size = r.range(SPROUT_DUST_SIZE[0], SPROUT_DUST_SIZE[1]);
                self.ps.spawn(P::DUST, x, -1.0, vx, vy, life, sm[1], size, 0.0, 0);
            }
        }
        // charging: spores gather toward the gills
        if t > GROW && t < PUFF - 0.05 && r.chance(0.25 * f) {
            let a = r.range(PI * STREAK_A[0], PI * STREAK_A[1]);
            let d = r.range(STREAK_D[0], STREAK_D[1]);
            let x = js::cos(a) * d;
            let y = STREAK_Y + js::sin(a) * d * STREAK_SQUASH;
            let life = r.range(0.2, 0.3);
            self.ps.spawn(P::STREAK, x, y, -x * 3.0, (STREAK_Y - y) * 3.0, life, k[6], 1.0, 0.0, 0);
        }
        if !self.puffed && t >= PUFF {
            self.puffed = true;
            self.lights.add(0.0, LIGHT_A[0], LIGHT_A[1], WHITE, LIGHT_A[2], 0.1);
            self.lights.add(0.0, LIGHT_B[0], LIGHT_B[1], k[5], LIGHT_B[2], 0.9);
            // the cloud: lumps shoved up and out from under the cap, swelling as they go
            for _ in 0..self.lumps {
                let a = -PI / 2.0 + r.range(-LUMP_A, LUMP_A);
                let sp = r.range(LUMP_SP[0], LUMP_SP[1]) * self.force;
                let x = r.range(-LUMP_X, LUMP_X);
                let y = LUMP_Y + r.range(-LUMP_JITTER, LUMP_JITTER);
                let r0 = r.range(LUMP_R0[0], LUMP_R0[1]) * self.lump_size;
                let r1 = r.range(LUMP_R1[0], LUMP_R1[1]) * self.lump_size;
                let end = t + r.range(LUMP_LIFE[0], LUMP_LIFE[1]);
                let rise = r.range(LUMP_RISE[0], LUMP_RISE[1]);
                self.gas.add(t, x, y, js::cos(a) * sp * LUMP_PUSH, js::sin(a) * sp - LUMP_LIFT, r0, r1, end, rise);
            }
            for _ in 0..self.side_puffs {
                let sd = r.sign();
                let x = sd * r.range(SIDE_X[0], SIDE_X[1]);
                let vx = sd * r.range(SIDE_VX[0], SIDE_VX[1]);
                let vy = -r.range(SIDE_VY[0], SIDE_VY[1]);
                let r0 = r.range(SIDE_R0[0], SIDE_R0[1]);
                let r1 = r.range(SIDE_R1[0], SIDE_R1[1]);
                let end = t + r.range(SIDE_LIFE[0], SIDE_LIFE[1]);
                let rise = r.range(SIDE_RISE[0], SIDE_RISE[1]);
                self.gas.add(t, x, SIDE_Y, vx, vy, r0, r1, end, rise);
            }
            for _ in 0..self.spores {
                let a = -PI / 2.0 + r.range(-SPORE_A, SPORE_A);
                let sp = r.range(SPORE_SP[0], SPORE_SP[1]);
                let mote = r.chance(0.5);
                let kk = if mote { MOTE_K } else { FLAKE_K };
                let x = r.range(-SPORE_X, SPORE_X);
                let life = r.range(SPORE_LIFE[0], SPORE_LIFE[1]);
                let col = r.pick(&[k[7], k[6], k[6], k[5]]);
                let size = r.range(SPORE_SIZE[0], SPORE_SIZE[1]);
                self.ps.spawn(if mote { P::MOTE } else { P::FLAKE }, x, SPORE_Y, js::cos(a) * sp * kk, js::sin(a) * sp * kk, life, col, size, 0.0, 0);
            }
            for _ in 0..self.twinkles {
                let x = r.range(-TWINKLE_X, TWINKLE_X);
                let y = -r.range(TWINKLE_Y[0], TWINKLE_Y[1]);
                let life = r.range(TWINKLE_LIFE[0], TWINKLE_LIFE[1]);
                let size = r.range(TWINKLE_SIZE[0], TWINKLE_SIZE[1]);
                let delay = r.range(0.05, 0.4);
                self.ps.spawn(P::STAR, x, y, 0.0, TWINKLE_VY, life, k[7], size, delay, 0);
            }
            for _ in 0..8 {
                let x = r.sign() * r.range(PUFF_X[0], PUFF_X[1]);
                let vx = r.sign() * r.range(PUFF_VX[0], PUFF_VX[1]);
                let vy = -r.range(PUFF_VY[0], PUFF_VY[1]);
                let life = r.range(PUFF_LIFE[0], PUFF_LIFE[1]);
                let size = r.range(PUFF_SIZE[0], PUFF_SIZE[1]);
                self.ps.spawn(P::DUST, x, -1.0, vx, vy, life, k[3], size, 0.0, 0);
            }
        }
        // after it: spores keep drifting down out of the cloud, twinkling
        if self.puffed && t < 2.6 && r.chance(self.falling * f) {
            let x = r.range(-FALL_X, FALL_X);
            let y = -r.range(FALL_Y[0], FALL_Y[1]);
            let vx = r.range(-FALL_VX, FALL_VX);
            let vy = r.range(FALL_VY[0], FALL_VY[1]);
            let life = js::min(r.range(FALL_LIFE[0], FALL_LIFE[1]), DUR - 0.05 - t);
            let col = if r.chance(0.5) { k[7] } else { k[6] };
            let size = r.range(FALL_SIZE[0], FALL_SIZE[1]);
            self.ps.spawn(P::FLAKE, x, y, vx, vy, life, col, size, 0.0, 0);
        }
        if t > SINK && t < SINK + 0.4 && r.chance(0.15 * f) {
            let x = r.range(-SINK_DUST_X, SINK_DUST_X);
            let vx = r.sign() * r.range(SINK_DUST_VX[0], SINK_DUST_VX[1]);
            let vy = -r.range(SINK_DUST_VY[0], SINK_DUST_VY[1]);
            let life = r.range(SINK_DUST_LIFE[0], SINK_DUST_LIFE[1]);
            let size = r.range(SINK_DUST_SIZE[0], SINK_DUST_SIZE[1]);
            self.ps.spawn(P::DUST, x, -1.0, vx, vy, life, sm[1], size, 0.0, 0);
        }
        self.gas.prune(t);
        self.ps.update(dt);
        self.lights.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (k, t) = (&self.k, self.t);
        // a ring of glow on the floor round it while it charges and puffs
        let kk = self.charge() * (1.0 - smooth(PUFF + 0.2, PUFF + 1.2, t));
        if kk > 0.0 {
            for xi in -(FLOOR[0] as i32)..=(FLOOR[0] as i32) {
                let x = xi as f64;
                p.dot(x, 0.0, if x.abs() < 10.0 { k[5] } else { k[4] }, kk * (1.0 - x.abs() / 21.0));
            }
        }
        p.glow(0.0, FLOOR[2], FLOOR[1], k[4], FLOOR[3] * kk);
        self.ps.draw(p, Some(Pass::Back));
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (k, t) = (&self.k, self.t);
        let [sx, sy] = self.shape();
        let gl = if t < PUFF { self.charge() * (0.75 + 0.25 * js::sin(t * (20.0 + 30.0 * self.charge()))) } else { js::max(0.0, 1.0 - (t - PUFF) * 1.5) };
        toadstool(p, k, &self.sm, &self.cs, self.g(), sx, sy, gl, sinking(t));
        // the cloud: teal lumps lit along their tops, a cool light through them
        p.on(Layer::Front);
        self.gas.draw(p, t, k[2], k[4], k[6], k[7], self.density, k[6]);
        // the cloud glows from within: a soft light riding its middle
        if !self.gas.list.is_empty() {
            let (mut cx, mut cy, mut n) = (0.0, 0.0, 0.0);
            for q in &self.gas.list {
                let g2 = self.gas.at(q, t);
                cx += g2.x * g2.a;
                cy += g2.y * g2.a;
                n += g2.a;
            }
            if n > 0.2 {
                p.glow(cx / n, cy / n, CLOUD_GLOW[0], k[5], js::min(CLOUD_GLOW[1], 0.03 * n));
            }
        }
        p.on(Layer::Base);
        let e = t - PUFF;
        if e > 0.0 && e < 0.1 {
            sparkle(p, 0.0, FLARE[0], FLARE[1] * (1.0 - e / 0.1), k[7], k[6], FLARE[2]);
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
