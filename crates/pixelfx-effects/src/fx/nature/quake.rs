// The ground's part (grit thrown up that bounces and settles, stones that tumble and kick up dust where they land,
// dust rolling out along the floor and climbing) is adapted from Sprite Fusion's open-source explosion
// (https://www.spritefusion.com/pixel-art-vfx/explosion), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{draw_rock, rock_r, stone_shape};
use pixelfx::core::bounds::{bits, box_reach, dust, ember, grit, halo_reach, rect, smoke, spark, Fly};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

const DUR: f64 = 3.1;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Quake",
        desc: "The ground jolts three times: a rift tears out along the floor glowing deep inside, slabs of floor heave up and drop back askew, pebbles hop and dust bursts out of the split.",
        tags: &["nature", "earth", "quake", "rift", "aoe", "ground", "one-shot"],
        canvas: reach!(extent),
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#0e0c14", "#1a1724", "#211d2d", "#2b2639", "#3a3450", "#4a4263", "#6a6088", "#8e86a8"],
            "glow": ["#4a1a0c", "#a8401a", "#ff8a2a", "#ffd27a", "#fff4d0"],
            "reach": 118,
            "rift_width": 1,
            "shake": 1,
            "slab_spacing": 1,
            "grit": 70,
            "stones": 8,
            "dust": 14,
            "sparks": 10,
            "rift_glow": 1,
            "debris_glow": 1,
            "seed": 12
        }"##,
        steps: &[("rift_width", Step::Num(0.05)), ("shake", Step::Num(0.1)), ("slab_spacing", Step::Num(0.05))],
        controls: &[
            Control { key: "reach", label: "Reach", group: "Rift", help: "How far the rift tears out along the floor, each way.", kind: ControlKind::Num { min: 40.0, max: 130.0, step: 1.0 } },
            Control { key: "rift_width", label: "Rift width", group: "Rift", help: "How wide the split gapes open.", kind: ControlKind::Num { min: 0.5, max: 2.0, step: 0.05 } },
            Control { key: "glow", label: "Rift glow colours", group: "Rift", help: "Ramp of the glow deep in the rift.", kind: ControlKind::Palette },
            Control::glow("rift_glow", "Rift"),
            Control { key: "shake", label: "Shake", group: "Jolts", help: "How hard the ground jolts sideways.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "slab_spacing", label: "Slab spacing", group: "Slabs", help: "How far apart the slabs of floor that heave up are.", kind: ControlKind::Num { min: 0.5, max: 2.0, step: 0.05 } },
            Control { key: "stones", label: "Stones", group: "Debris", help: "Stones thrown up that tumble and bounce.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "grit", label: "Grit", group: "Debris", help: "Grit thrown up on each jolt.", kind: ControlKind::Count { min: 0, max: 150 } },
            Control { key: "dust", label: "Dust", group: "Debris", help: "Dust bursting out of the split.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "sparks", label: "Sparks", group: "Debris", help: "Sparks struck off the rift.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control::glow("debris_glow", "Debris"),
            Control { key: "palette", label: "Stone colours", group: "Colour", help: "Ramp of the stone, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const JOLTS: [f64; 3] = [0.06, 0.5, 0.92];
const CLOSE: f64 = 2.2;

// how hard each jolt shakes (the first, and how much less each next one), the rift's depth into the floor and how
// wide it gapes at the middle (at the ends it is a third of that)
const SHAKE: [f64; 2] = [1.6, 0.3];
const RIFT_DEPTH: f64 = 2.0;
const RIFT_STEP: [f64; 2] = [2.5, 5.0];
const GAP_MID: f64 = 2.6;
const GAP_OPEN: [f64; 2] = [0.6, 0.4];
// how far past the rift's open end things are thrown from
const SPAN: f64 = 10.0;
// the pixels that can sit within one block of the halo's cells: the lit seam along the rift, a spark's line
const SEAM_PX: f64 = 100.0;
const SPARK_PX: f64 = 8.0;
// the slabs of floor: where they start and stop along the rift, how far they stray, their size, how fast they are
// thrown up, gravity, how far they sit above the floor, how far they sink as the rift closes
const SLAB_EDGE: [f64; 2] = [8.0, 6.0];
const SLAB_STRAY: f64 = 2.0;
const SLAB_GAP: [f64; 2] = [12.0, 17.0];
const SLAB_S: [f64; 2] = [4.5, 6.0];
const SLAB_VY: [f64; 2] = [70.0, 170.0];
const SLAB_G: f64 = 950.0;
const SLAB_LIFT: f64 = 1.5;
const SLAB_SINK: f64 = 4.0;
const SLAB_DUST_X: f64 = 5.0;
const SLAB_DUST_VX: [f64; 2] = [10.0, 40.0];
const SLAB_DUST_VY: [f64; 2] = [2.0, 12.0];
const SLAB_DUST_LIFE: [f64; 2] = [0.4, 0.7];
const SLAB_DUST_SIZE: [f64; 2] = [1.5, 3.0];
// grit thrown up each jolt: spread, speed, life
const GRIT_A: f64 = 0.6;
const GRIT_SP: [f64; 2] = [40.0, 200.0];
const GRIT_LIFE: [f64; 2] = [0.6, 1.2];
// stones: share of the span they start in, their start height, spread, speed, how they fall (gravity, drag,
// bounce), life, size, and the dust where they land
const STONE_X: f64 = 0.8;
const STONE_Y: f64 = -2.0;
const STONE_A: f64 = 0.9;
const STONE_SP: [f64; 2] = [100.0, 230.0];
const STONE_PHYS: [f64; 3] = [1.0, 0.5, 0.3];
const STONE_LIFE: [f64; 2] = [1.1, 1.6];
const STONE_S: [f64; 2] = [1.6, 3.2];
const LAND_VX: [f64; 2] = [8.0, 30.0];
const LAND_VY: [f64; 2] = [2.0, 10.0];
const LAND_LIFE: [f64; 2] = [0.3, 0.6];
const LAND_SIZE: [f64; 2] = [1.3, 2.4];
// the dust out of the split: share of the span, start height, sideways speed, rise, life, size
const DUST_X: f64 = 0.9;
const DUST_Y: [f64; 2] = [1.0, 4.0];
const DUST_VX: f64 = 40.0;
const DUST_VY: [f64; 2] = [15.0, 55.0];
const DUST_LIFE: [f64; 2] = [1.0, 1.7];
const DUST_SIZE: [f64; 2] = [4.0, 7.0];
// sparks: share of the span, spread, speed, life
const SPARK_X: f64 = 0.7;
const SPARK_A: f64 = 1.0;
const SPARK_SP: [f64; 2] = [120.0, 300.0];
const SPARK_LIFE: [f64; 2] = [0.12, 0.3];
// between jolts: grit (sideways speed, rise, life), embers, dust
const BREATH_GRIT: [f64; 5] = [20.0, 20.0, 70.0, 0.5, 0.8];
const BREATH_EMBER: [f64; 5] = [10.0, 20.0, 45.0, 0.6, 1.2];
const BREATH_DUST: [f64; 7] = [15.0, 4.0, 14.0, 0.5, 0.8, 2.0, 3.5];

// each jolt throws a bit less than the one before; the sim steps this often, so a jolt lands at most this long after its time
const JOLT_FADE: f64 = 0.2;
const JOLT_LAG: f64 = SIM_STEP;

// how far the rift is open to each side at a time
fn open_at(reach: f64, t: f64) -> f64 {
    ease::out_cubic(clamp01((t - JOLTS[0]) / 0.45)) * reach * (0.55 + 0.45 * smooth(JOLTS[1], JOLTS[1] + 0.3, t))
}

// the rift, the slabs heaved up, and everything thrown out, with the jolts' shake either way
fn extent(o: &Opts) -> Extent {
    let (reach, width, shake) = (o.num("reach"), o.num("rift_width"), o.num("shake"));
    let jx = shake * (0..JOLTS.len()).map(|i| SHAKE[0] - i as f64 * SHAKE[1]).sum::<f64>();
    let gap = (1.0 + GAP_MID) * (GAP_OPEN[0] + GAP_OPEN[1]) * width;
    let mut e = box_reach(-reach - jx, -1.0, reach + jx, RIFT_DEPTH + gap.ceil());
    let mut rift = e;
    let mut sparks = Extent::ZERO;
    // slabs
    let sx = reach - SLAB_EDGE[1] + SLAB_STRAY;
    let apex = SLAB_VY[1] * SLAB_VY[1] / (2.0 * SLAB_G);
    e = e.union(rect([-sx - jx, sx + jx], [-apex - SLAB_LIFT, SLAB_SINK - SLAB_LIFT]).grow(rock_r(SLAB_S[1])));
    let f = Fly::over([-sx, sx], [-0.5; 2], [-SLAB_DUST_VX[1], SLAB_DUST_VX[1]], [-SLAB_DUST_VY[1], -SLAB_DUST_VY[0]], SLAB_DUST_LIFE[1]);
    e = e.union(dust(&f, SLAB_DUST_SIZE[1]).plus(box_reach(-SLAB_DUST_X, 0.0, SLAB_DUST_X, 0.0)));
    // thrown up on each jolt, from anywhere along the rift as far open as it is then
    for (j, &tj) in JOLTS.iter().enumerate() {
        let k = 1.0 - j as f64 * JOLT_FADE;
        let l = open_at(reach, tj + JOLT_LAG) + SPAN;
        if o.num("grit") > 0.0 {
            let f = Fly::over([-l, l], [-1.0; 2], [0.0; 2], [0.0; 2], GRIT_LIFE[1]).polar([-PI / 2.0 - GRIT_A, -PI / 2.0 + GRIT_A], [GRIT_SP[0] * k, GRIT_SP[1] * k]);
            e = e.union(grit(&f, 0.0, 2.0));
        }
        if o.num("stones") > 0.0 {
            let f = Fly::over([-l * STONE_X, l * STONE_X], [STONE_Y; 2], [0.0; 2], [0.0; 2], STONE_LIFE[1]).polar([-PI / 2.0 - STONE_A, -PI / 2.0 + STONE_A], [STONE_SP[0] * k, STONE_SP[1] * k]);
            let flung = bits(B::CHUNK, &f, STONE_PHYS[0], STONE_PHYS[1], STONE_PHYS[2], STONE_S[1], 0.0);
            e = e.union(flung.grow(rock_r(STONE_S[1])));
            let landed = Fly::over([-flung.l, flung.r], [-0.5; 2], [-LAND_VX[1], LAND_VX[1]], [-LAND_VY[1], -LAND_VY[0]], LAND_LIFE[1]);
            e = e.union(dust(&landed, LAND_SIZE[1]));
        }
        if o.num("dust") > 0.0 {
            let f = Fly::over([-l * DUST_X, l * DUST_X], [-DUST_Y[1], -DUST_Y[0]], [-DUST_VX, DUST_VX], [-DUST_VY[1] * k, -DUST_VY[0] * k], DUST_LIFE[1]);
            e = e.union(smoke(&f, DUST_SIZE[1] * k, true));
        }
        if o.num("sparks") > 0.0 {
            let f = Fly::over([-l * SPARK_X, l * SPARK_X], [-1.0; 2], [0.0; 2], [0.0; 2], SPARK_LIFE[1]).polar([-PI / 2.0 - SPARK_A, -PI / 2.0 + SPARK_A], SPARK_SP);
            let part = spark(&f, 0.0);
            sparks = sparks.union(part);
            e = e.union(part);
        }
    }
    // the split's own breath, from anywhere along it
    let (g, m, d) = (BREATH_GRIT, BREATH_EMBER, BREATH_DUST);
    e = e.union(grit(&Fly::over([-reach, reach], [-1.0; 2], [-g[0], g[0]], [-g[2], -g[1]], g[4]), 0.0, 1.0));
    let breath = ember(&Fly::over([-reach, reach], [-1.0; 2], [-m[0], m[0]], [-m[2], -m[1]], m[4]), 1.0);
    rift = rift.union(breath);
    e = e.union(breath);
    e = e.union(dust(&Fly::over([-reach, reach], [-1.0; 2], [-d[0], d[0]], [-d[2], -d[1]], d[4]), d[6]));
    e = e.union(halo_reach(rift, SEAM_PX, o.num("rift_glow")));
    e.union(halo_reach(sparks, SPARK_PX * o.num("sparks"), o.num("debris_glow")))
}

struct Slab {
    x: f64,
    y: f64,
    vy: f64,
    a: f64,
    va: f64,
    rest: bool,
    s: f64,
    side: f64,
}

struct Quake {
    s: Vec<u32>,
    g: Vec<u32>,
    r: Rng,
    reach: f64,
    dust: u32,
    dust2: u32,
    ps: Particles,
    bits: Bits,
    // JS puts `pts` and `dusted` on each bit; kept alongside, dropped with them
    extra: Vec<(Vec<[f64; 2]>, bool)>,
    glow: [f64; 2],
    rift: Vec<[f64; 2]>,
    slabs: Vec<Slab>,
    slab_pts: Vec<[f64; 2]>,
    t: f64,
    j: usize,
    rift_w: f64,
    shake_amp: f64,
    grit: f64,
    stones: f64,
    dust_n: f64,
    sparks: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let s = fit(&o.ramp("palette"), 8);
    let g = fit(&o.ramp("glow"), 5);
    let r = Rng::new(o.num("seed"));
    let reach = o.num("reach");
    let dust = mix(s[6], hex("#8c8494"), 0.4);
    let dust2 = mix(s[5], hex("#6c6474"), 0.35);
    let glow = [o.num("rift_glow"), o.num("debris_glow")];
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![g[4], g[3], g[2], g[1]]), ..Default::default() });
    // the split's breath of embers is the rift's, the sparks are debris
    ps.glow[P::EMBER as usize] = glow[0];
    ps.glow[P::SPARK as usize] = glow[1];
    let bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    // the rift: a jagged line out both ways, its depth into the floor at each step
    let mut rift = Vec::new();
    let mut x = -reach;
    while x <= reach {
        rift.push([x, r.int(0.0, RIFT_DEPTH)]);
        x += r.range(RIFT_STEP[0], RIFT_STEP[1]);
    }
    let mut slabs = Vec::new();
    let mut x = -reach + SLAB_EDGE[0];
    while x < reach - SLAB_EDGE[1] {
        let sx = x + r.range(-SLAB_STRAY, SLAB_STRAY);
        let ss = r.range(SLAB_S[0], SLAB_S[1]);
        let side = r.sign();
        slabs.push(Slab { x: sx, y: 0.0, vy: 0.0, a: 0.0, va: 0.0, rest: true, s: ss, side });
        x += r.range(SLAB_GAP[0], SLAB_GAP[1]) * o.num("slab_spacing");
    }
    let slab_pts = vec![[-1.0, -0.38], [1.0, -0.42], [1.02, 0.4], [-0.98, 0.38]];
    Box::new(Quake { s, g, r, reach, dust, dust2, ps, bits, extra: Vec::new(), glow, rift, slabs, slab_pts, t: 0.0, j: 0, rift_w: o.num("rift_width"), shake_amp: o.num("shake"), grit: o.num("grit"), stones: o.num("stones"), dust_n: o.num("dust"), sparks: o.num("sparks") })
}

impl Quake {
    fn open(&self) -> f64 {
        open_at(self.reach, self.t)
    }
    fn gap(&self, x: f64) -> f64 {
        let t = self.t;
        (1.0 - smooth(CLOSE, CLOSE + 0.5, t)) * (1.0 + GAP_MID * (1.0 - x.abs() / self.reach)) * (GAP_OPEN[0] + GAP_OPEN[1] * smooth(JOLTS[1], JOLTS[2] + 0.2, t)) * self.rift_w
    }
    fn heat(&self) -> f64 {
        let t = self.t;
        smooth(0.0, 0.3, t) * (1.0 - smooth(1.4, CLOSE + 0.3, t)) * (0.8 + 0.2 * js::sin(t * 17.0))
    }
    fn shake(&self) -> f64 {
        let t = self.t;
        JOLTS.iter().enumerate().fold(0.0, |s, (i, &tj)| if t > tj { s + js::exp(-(t - tj) * 9.0) * js::sin((t - tj) * 80.0) * (SHAKE[0] - i as f64 * SHAKE[1]) } else { s }) * self.shake_amp
    }
}

impl Sim for Quake {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let s = self.s.clone();
        let g = self.g.clone();
        let r = self.r.clone();
        let (dust, dust2, reach) = (self.dust, self.dust2, self.reach);
        let f = js::min(1.0, dt * 120.0);
        while self.j < JOLTS.len() && t >= JOLTS[self.j] {
            let k = 1.0 - self.j as f64 * JOLT_FADE;
            let l = self.open() + SPAN;
            self.j += 1;
            // the floor heaves
            for sl in self.slabs.iter_mut() {
                let d = sl.x.abs() / reach;
                if sl.x.abs() > l || r.chance(0.25 + d * 0.3) {
                    continue;
                }
                sl.rest = false;
                sl.vy = -r.range(SLAB_VY[0], SLAB_VY[1]) * k * (1.0 - d * 0.5);
                sl.va = sl.side * r.range(3.0, 8.0);
            }
            let mut i = 0.0;
            while i < self.grit * k {
                let x = r.range(-l, l);
                let a = -PI / 2.0 + r.range(-GRIT_A, GRIT_A);
                let sp = r.range(GRIT_SP[0], GRIT_SP[1]) * k;
                let life = r.range(GRIT_LIFE[0], GRIT_LIFE[1]);
                let col = r.pick(&[s[7], s[6], s[5], s[4]]);
                let size = if r.chance(0.35) { 2.0 } else { 1.0 };
                self.ps.spawn(P::GRIT, x, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, col, size, 0.0, 0);
                i += 1.0;
            }
            let mut i = 0.0;
            while i < self.stones * k {
                let x = r.range(-l, l) * STONE_X;
                let a = -PI / 2.0 + r.range(-STONE_A, STONE_A);
                let sp = r.range(STONE_SP[0], STONE_SP[1]) * k;
                let b = Bit {
                    kind: B::CHUNK,
                    x,
                    y: STONE_Y,
                    vx: js::cos(a) * sp,
                    vy: js::sin(a) * sp,
                    g: STONE_PHYS[0],
                    drag: STONE_PHYS[1],
                    bounce: STONE_PHYS[2],
                    life: js::min(r.range(STONE_LIFE[0], STONE_LIFE[1]), DUR - 0.1 - t),
                    a: r.range(0.0, TAU),
                    va: r.range(-14.0, 14.0),
                    s: r.range(STONE_S[0], STONE_S[1]),
                    ..Bit::default()
                };
                let pts = stone_shape(&r, None);
                self.bits.add(b);
                self.extra.push((pts, false));
                i += 1.0;
            }
            let mut i = 0.0;
            while i < self.dust_n * k {
                let x = r.range(-l, l) * DUST_X;
                let y = -r.range(DUST_Y[0], DUST_Y[1]);
                let vx = r.range(-DUST_VX, DUST_VX);
                let vy = -r.range(DUST_VY[0], DUST_VY[1]) * k;
                let life = r.range(DUST_LIFE[0], DUST_LIFE[1]);
                let col = if r.chance(0.5) { dust } else { dust2 };
                let size = r.range(DUST_SIZE[0], DUST_SIZE[1]) * k;
                let delay = r.range(0.0, 0.15);
                self.ps.spawn(P::SMOKE, x, y, vx, vy, life, col, size, delay, PF::BIG);
                i += 1.0;
            }
            let mut i = 0.0;
            while i < self.sparks * k {
                let x = r.range(-l, l) * SPARK_X;
                let a = -PI / 2.0 + r.range(-SPARK_A, SPARK_A);
                let sp = r.range(SPARK_SP[0], SPARK_SP[1]);
                let life = r.range(SPARK_LIFE[0], SPARK_LIFE[1]);
                self.ps.spawn(P::SPARK, x, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
                i += 1.0;
            }
        }
        // between jolts the split keeps breathing grit and wisps of dust, embers float up out of it
        if t > JOLTS[0] && t < CLOSE && r.chance(0.3 * f) {
            let x = r.range(-1.0, 1.0) * self.open();
            let vx = r.range(-BREATH_GRIT[0], BREATH_GRIT[0]);
            let vy = -r.range(BREATH_GRIT[1], BREATH_GRIT[2]);
            let life = r.range(BREATH_GRIT[3], BREATH_GRIT[4]);
            let col = r.pick(&[s[6], s[5]]);
            self.ps.spawn(P::GRIT, x, -1.0, vx, vy, life, col, 1.0, 0.0, 0);
            if r.chance(0.3) {
                let vx = r.range(-BREATH_EMBER[0], BREATH_EMBER[0]);
                let vy = -r.range(BREATH_EMBER[1], BREATH_EMBER[2]);
                let life = js::min(r.range(BREATH_EMBER[3], BREATH_EMBER[4]), DUR - 0.1 - t);
                self.ps.spawn(P::EMBER, x, -1.0, vx, vy, life, g[3], 1.0, 0.0, 0);
            }
            if r.chance(0.25) {
                let vx = r.range(-BREATH_DUST[0], BREATH_DUST[0]);
                let vy = -r.range(BREATH_DUST[1], BREATH_DUST[2]);
                let life = r.range(BREATH_DUST[3], BREATH_DUST[4]);
                let size = r.range(BREATH_DUST[5], BREATH_DUST[6]);
                self.ps.spawn(P::DUST, x, -1.0, vx, vy, life, dust2, size, 0.0, 0);
            }
        }
        for sl in self.slabs.iter_mut() {
            if sl.rest {
                continue;
            }
            sl.vy += SLAB_G * dt;
            sl.y += sl.vy * dt;
            sl.a += sl.va * dt;
            if sl.y >= 0.0 && sl.vy > 0.0 {
                sl.y = 0.0;
                sl.a = clamp(sl.a, -0.45, 0.45);
                if sl.vy > 160.0 {
                    sl.vy *= -0.25;
                    sl.va *= -0.4;
                } else {
                    sl.rest = true;
                    for _ in 0..3 {
                        let x = sl.x + r.range(-SLAB_DUST_X, SLAB_DUST_X);
                        let vx = r.sign() * r.range(SLAB_DUST_VX[0], SLAB_DUST_VX[1]);
                        let vy = -r.range(SLAB_DUST_VY[0], SLAB_DUST_VY[1]);
                        let life = r.range(SLAB_DUST_LIFE[0], SLAB_DUST_LIFE[1]);
                        let size = r.range(SLAB_DUST_SIZE[0], SLAB_DUST_SIZE[1]);
                        self.ps.spawn(P::DUST, x, -0.5, vx, vy, life, dust2, size, 0.0, 0);
                    }
                }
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
        for (i, b) in self.bits.list.iter().enumerate() {
            if b.rest && !self.extra[i].1 {
                self.extra[i].1 = true;
                let vx = r.sign() * r.range(LAND_VX[0], LAND_VX[1]);
                let vy = -r.range(LAND_VY[0], LAND_VY[1]);
                let life = js::min(r.range(LAND_LIFE[0], LAND_LIFE[1]), DUR - 0.1 - t);
                let size = r.range(LAND_SIZE[0], LAND_SIZE[1]);
                self.ps.spawn(P::DUST, b.x, -0.5, vx, vy, life, dust2, size, 0.0, 0);
            }
        }
        self.ps.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (s, g, t) = (&self.s, &self.g, self.t);
        // the rift: lit along its upper lip, dark inside with a deep glow, opening out from the middle
        let l = self.open();
        let hk = self.heat();
        let jx = self.shake();
        let fade = 1.0 - smooth(CLOSE + 0.3, CLOSE + 0.7, t);
        if t > JOLTS[0] {
            // only the hot seam deep in it throws light
            p.glowing(self.glow[0], |p| {
                for i in 1..self.rift.len() {
                    let [x0, d0] = self.rift[i - 1];
                    let [x1, d1] = self.rift[i];
                    if x0.abs() > l {
                        continue;
                    }
                    let mut x = x0.ceil();
                    while x < x1 {
                        let u = (x - x0) / (x1 - x0);
                        let d = js::round(d0 + (d1 - d0) * u);
                        let w = self.gap(x);
                        let xx = x + jx;
                        if w < 0.4 {
                            p.glowing(0.0, |p| p.dot(xx, d, s[1], fade));
                            x += 1.0;
                            continue;
                        }
                        p.glowing(0.0, |p| p.dot(xx, d - 1.0, s[6], fade));
                        let deep = rand!((x / 3.0).floor(), 41) + (w - 1.5) * 0.35;
                        let hot = hk * clamp(deep - 0.35, 0.0, 1.0) * 1.6;
                        let mut y = 0.0;
                        while y < w {
                            let (col, lit) = if y > w / 2.0 - 1.0 && hot > 0.25 {
                                (if hot > 0.9 && rand!(x, (t * 12.0).floor()) < 0.6 { g[3] } else { g[2] }, true)
                            } else if y > w / 2.0 - 1.0 && hot > 0.08 {
                                (g[1], true)
                            } else {
                                (s[0], false)
                            };
                            p.glowing(if lit { 1.0 } else { 0.0 }, |p| p.dot(xx, d + y, col, fade));
                            y += 1.0;
                        }
                        p.glowing(0.0, |p| p.dot(xx, d + w.ceil(), s[2], fade));
                        x += 1.0;
                    }
                }
            });
        }
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Back)));
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (s, t) = (&self.s, self.t);
        // slabs of floor heaved up out of it, tilted, sinking back as it closes
        let jx = self.shake();
        let sink = smooth(CLOSE, CLOSE + 0.6, t);
        for sl in &self.slabs {
            if !(sl.rest && sl.a == 0.0 && sl.y == 0.0) && sink < 1.0 {
                draw_rock(p, sl.x + jx, sl.y - SLAB_LIFT + sink * SLAB_SINK, sl.s, sl.a, &self.slab_pts, s, 1.0 - sink, false);
            }
        }
        for (i, b) in self.bits.list.iter().enumerate() {
            draw_rock(p, b.x, b.y, b.s, b.a, &self.extra[i].0, s, js::min(1.0, b.life / 0.4), false);
        }
        p.glowing(1.0, |p| self.ps.draw(p, Some(Pass::Front)));
    }
}
