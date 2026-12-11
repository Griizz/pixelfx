// The healing light (a soft column of glow, a lit ring on the floor, motes and bevelled crosses drifting up and
// glinting) is adapted from Sprite Fusion's open-source heal (https://www.spritefusion.com/pixel-art-vfx/heal),
// MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{draw_leaf, leaf_reach};
use pixelfx::core::bounds::{drift, dust, ellipse_reach, ember, glow_reach, grit, mote, reach, rect, twinkle, Fly};
use pixelfx::core::fx::{Geometry, Step};
use pixelfx::core::js;
use pixelfx::core::*;

const DUR: f64 = 3.3;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Healing bloom",
        desc: "A sprout pushes up and unfurls, a bud swells and opens round a glowing golden heart in a flare of healing light; its petals lift away one by one as motes.",
        tags: &["nature", "heal", "flower", "plant", "buff", "ground", "one-shot"],
        geometry,
        duration: DUR,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#0c1a10", "#173a1a", "#24582a", "#357a34", "#52a03e", "#86c84e", "#c4ec7a", "#f4ffd0"],
            "petal": ["#4a1a3a", "#a8406e", "#ec8ab0", "#ffd8e8"],
            "heart": ["#a8641a", "#f0b42e", "#ffe680", "#fffbe0"],
            "height": 36,
            "petals": 6,
            "burst": 16,
            "crosses": 0.13,
            "motes": 0.35,
            "glow": 1,
            "seed": 4
        }"##,
        steps: &[("crosses", Step::Num(0.01)), ("motes", Step::Num(0.01)), ("glow", Step::Num(0.1))],
        controls: &[
            Control { key: "height", label: "Stem height", group: "Plant", help: "How tall the stem grows.", kind: ControlKind::Num { min: 20.0, max: 56.0, step: 1.0 } },
            Control { key: "petals", label: "Petals", group: "Plant", help: "Petals round the heart, each lifting away in turn.", kind: ControlKind::Count { min: 3, max: 12 } },
            Control { key: "petal", label: "Petal colours", group: "Plant", help: "Ramp of the petals.", kind: ControlKind::Palette },
            Control { key: "heart", label: "Heart colours", group: "Plant", help: "Ramp of the glowing golden heart.", kind: ControlKind::Palette },
            Control { key: "burst", label: "Opening burst", group: "Healing light", help: "Motes thrown out when the bud opens.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "crosses", label: "Light crosses", group: "Healing light", help: "How often crosses of light drift up.", kind: ControlKind::Num { min: 0.0, max: 0.5, step: 0.01 } },
            Control { key: "motes", label: "Drifting motes", group: "Healing light", help: "How often motes of light drift up.", kind: ControlKind::Num { min: 0.0, max: 0.8, step: 0.01 } },
            Control { key: "glow", label: "Glow", group: "Healing light", help: "Strength of the healing glow and light column.", kind: ControlKind::Num { min: 0.0, max: 1.5, step: 0.1 } },
            Control { key: "palette", label: "Leaf colours", group: "Colour", help: "Ramp of the stem, leaves and light, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const STEM: f64 = 0.42;
const BUD: f64 = 0.75;
const OPEN: f64 = 1.05;
const LIFT: f64 = 1.7;
const WILT: f64 = 2.4;
// how long the stem takes to fade once it wilts, and how long past that the heart is drawn
const WILT_FADE: f64 = 0.6;
const HEART_TAIL: f64 = 0.3;
// the stem: how far its S bends, how far it sways and how far under the ground it starts
const BEND: f64 = 2.2;
const SWAY: f64 = 1.4;
const STEM_LOW: f64 = 1.1;
// the leaves on it (length, how far their centre sits off the stem, how far they overshoot)
const LEAF: [f64; 2] = [12.0, 6.0];
const LEAF_BACK: f64 = 1.6;
// what hangs on the tip: the core's height above it, the bud (width, height; rise; glow), the petals, the heart
const CORE: f64 = 3.0;
const BUD_W: [f64; 2] = [2.0, 2.5];
const BUD_H: [f64; 2] = [3.5, 5.0];
const BUD_RISE: f64 = 0.6;
const BUD_GLOW: [f64; 3] = [8.0, 8.0, 0.25];
const PETAL_E: [f64; 2] = [0.15, 0.2];
const PETAL_L: [f64; 2] = [8.0, 12.0];
const HEART_Y: f64 = 4.0;
const HEART_R: f64 = 3.3;
const HEART_GLOW: [f64; 2] = [16.0, 0.5];
const HEART_HALO: [f64; 2] = [34.0, 0.2];
const FLARE: [f64; 2] = [10.0, 0.6];
// the column of light (glow, step, height, fade), the ring on the floor (start, growth, flatness, width), the floor line
const COLUMN: [f64; 2] = [22.0, 0.12];
const COLUMN_STEP: f64 = 7.0;
const COLUMN_TOP: f64 = 70.0;
const COLUMN_FADE: f64 = 80.0;
const RING: [f64; 2] = [6.0, 30.0];
const RING_FLAT: f64 = 0.18;
const RING_W: f64 = 3.0;
const FLOOR_W: [f64; 2] = [6.0, 16.0];
const FLOOR_GLOW: [f64; 2] = [8.0, 0.2];
const FLOOR_EVERY: f64 = 5.0;
// the lights of the opening
const LIGHT_A: [f64; 2] = [22.0, 0.45];
const LIGHT_B: [f64; 2] = [70.0, 0.5];
// the sprout's grit and dust
const SPROUT_X: f64 = 3.0;
const SPROUT_VX: f64 = 40.0;
const SPROUT_VY: [f64; 2] = [40.0, 100.0];
const SPROUT_LIFE: [f64; 2] = [0.5, 0.8];
const SPROUT_DUST_VX: [f64; 2] = [10.0, 30.0];
const SPROUT_DUST_VY: [f64; 2] = [4.0, 10.0];
const SPROUT_DUST_LIFE: [f64; 2] = [0.4, 0.6];
const SPROUT_DUST_SIZE: [f64; 2] = [1.5, 2.5];
// the streaks drawn into the bud (how far they start, how long the longest trails)
const STREAK_D: [f64; 2] = [14.0, 26.0];
const STREAK_TAIL: f64 = 7.0;
// the opening's motes (speed, lift, life, size) and stars (spread, height, life, size, rise)
const BURST_SP: [f64; 2] = [40.0, 120.0];
const BURST_LIFT: f64 = 20.0;
const BURST_LIFE: [f64; 2] = [0.4, 0.8];
const BURST_SIZE: f64 = 0.7;
const BURST_STAR_X: f64 = 10.0;
const BURST_STAR_Y: f64 = 14.0;
const BURST_STAR_LIFE: [f64; 2] = [0.3, 0.6];
const BURST_STAR_SIZE: [f64; 2] = [1.0, 2.4];
const BURST_STAR_VY: f64 = -6.0;
// the crosses of light: where they start, how far they rise and wobble, their arm, their glow
const GLYPH_X: f64 = 22.0;
const GLYPH_Y: [f64; 2] = [2.0, 36.0];
const GLYPH_RISE: f64 = 24.0;
const GLYPH_WOBBLE: f64 = 2.0;
const GLYPH_L: [f64; 2] = [2.0, 3.0];
const CROSS_GLOW: [f64; 3] = [5.0, 2.0, 0.35];
// the drifting motes
const MOTE_X: f64 = 20.0;
const MOTE_Y: f64 = 8.0;
const MOTE_VX: f64 = 6.0;
const MOTE_VY: [f64; 2] = [25.0, 55.0];
const MOTE_LIFE: [f64; 2] = [0.6, 1.1];
const MOTE_SIZE: f64 = 2.0;
// the petals lifting away: size, start, speed, life, drag, lift and sway; the star they leave
const FLY_LEAF: [f64; 2] = [6.0, 2.2];
const FLY_L: f64 = 10.0;
const FLY_E: f64 = 0.15;
const FLY_VX: [f64; 2] = [30.0, 10.0];
const FLY_VY: [f64; 2] = [25.0, 45.0];
const FLY_LIFE: [f64; 2] = [0.75, 1.0];
const FLY_DRAG: [f64; 2] = [1.5, 0.8];
const FLY_LIFT: f64 = 10.0;
const FLY_SWAY: f64 = 12.0;
const FLY_STAR: [f64; 3] = [-8.0, 0.35, 1.8];

// the tip of the stem, where the flower sits, and everything that is lit, thrown or lifted off it or the floor
fn geometry(o: &Opts) -> Geometry {
    let h = o.num("height");
    let (light, crosses, motes, burst) = (o.num("glow"), o.num("crosses") > 0.0, o.num("motes") > 0.0, o.num("burst") > 0.0);
    let xb = BEND + SWAY;
    // the tip when things leave it, and as the wilting stem lowers it while the heart still shows
    let tip = rect([-xb, xb], [-h, -h]);
    let top = rect([-xb, xb], [-h, -h + STEM_LOW * ease::in_cubic(HEART_TAIL / WILT_FADE) * h]);
    let mut e = Extent::ZERO;
    // the stem, its leaves and the bud
    let stem = rect([-xb, xb + 1.0], [-h, 0.0]);
    let back = (0..=100).map(|i| ease::out_back_s(i as f64 / 100.0, LEAF_BACK)).fold(0.0, f64::max);
    e = e.union(stem).union(stem.plus(reach(0.0, 0.0, LEAF[1] * back + leaf_reach(LEAF[0] * back))));
    let (bud_w, bud_h) = (BUD_W[0] + BUD_W[1], BUD_H[0] + BUD_H[1]);
    e = e.union(top.plus(ellipse_reach(0.0, -BUD_RISE * bud_h, bud_w, bud_h)));
    e = e.union(top.plus(glow_reach(0.0, -BUD_RISE * bud_h, BUD_GLOW[0] + BUD_GLOW[1], BUD_GLOW[2])));
    // the petals, the heart and its flare
    e = e.union(top.plus(reach(0.0, -CORE, PETAL_L[1] * 0.5 + leaf_reach(PETAL_L[1] + 1.0))));
    e = e.union(top.plus(reach(0.0, -HEART_Y, HEART_R + 1.0)));
    e = e.union(top.plus(glow_reach(0.0, -HEART_Y, HEART_GLOW[0], HEART_GLOW[1] * light)));
    e = e.union(top.plus(glow_reach(0.0, -HEART_Y, HEART_HALO[0], HEART_HALO[1] * light)));
    e = e.union(top.plus(glow_reach(0.0, -CORE, 4.0 + 2.0 * js::round(FLARE[0]), FLARE[1])));
    e = e.union(tip.plus(glow_reach(0.0, -CORE, LIGHT_A[0], LIGHT_A[1])));
    e = e.union(tip.plus(glow_reach(0.0, -CORE, LIGHT_B[0], LIGHT_B[1])));
    // the column of light, the ring and the line on the floor
    let mut y = 0.0;
    while y < COLUMN_TOP {
        e = e.union(glow_reach(0.0, -y, COLUMN[0], COLUMN[1] * light * (1.0 - y / COLUMN_FADE)));
        y += COLUMN_STEP;
    }
    let ring = RING[0] + RING[1];
    e = e.union(ellipse_reach(0.0, 0.5, ring + RING_W, ring * RING_FLAT + RING_W));
    let fw = FLOOR_W[0] + FLOOR_W[1];
    let gx = (fw / FLOOR_EVERY).floor() * FLOOR_EVERY;
    e = e.union(rect([-fw, fw], [0.0, 0.0])).union(glow_reach(-gx, 0.0, FLOOR_GLOW[0], FLOOR_GLOW[1])).union(glow_reach(gx, 0.0, FLOOR_GLOW[0], FLOOR_GLOW[1]));
    // the sprout's grit and dust
    let f = Fly::over([-SPROUT_X, SPROUT_X], [-1.0; 2], [-SPROUT_VX, SPROUT_VX], [-SPROUT_VY[1], -SPROUT_VY[0]], SPROUT_LIFE[1]);
    e = e.union(grit(&f, 0.0, 1.0));
    let f = Fly::over([-SPROUT_X, SPROUT_X], [-1.0; 2], [-SPROUT_DUST_VX[1], SPROUT_DUST_VX[1]], [-SPROUT_DUST_VY[1], -SPROUT_DUST_VY[0]], SPROUT_DUST_LIFE[1]);
    e = e.union(dust(&f, SPROUT_DUST_SIZE[1]));
    // the light drawn into the bud, the opening's motes and stars
    e = e.union(tip.plus(reach(0.0, -CORE, STREAK_D[1] + STREAK_TAIL + 1.0)));
    if burst {
        let f = Fly::at(0.0, -CORE, BURST_LIFE[1]).polar([0.0, TAU], BURST_SP).push([0.0; 2], [-BURST_LIFT; 2]);
        e = e.union(tip.plus(mote(&f, BURST_SIZE)));
    }
    let f = Fly::over([-BURST_STAR_X, BURST_STAR_X], [-BURST_STAR_Y, 0.0], [0.0; 2], [BURST_STAR_VY; 2], BURST_STAR_LIFE[1]);
    e = e.union(tip.plus(twinkle(&f, BURST_STAR_SIZE[1])));
    // the crosses and motes that drift up round it
    if crosses {
        let arm = glow_reach(0.0, 0.0, CROSS_GLOW[0] + GLYPH_L[1] * CROSS_GLOW[1], CROSS_GLOW[2]).union(reach(0.0, 0.0, GLYPH_L[1] + 1.0));
        e = e.union(rect([-GLYPH_X - GLYPH_WOBBLE, GLYPH_X + GLYPH_WOBBLE], [-(GLYPH_Y[1] + GLYPH_RISE), -GLYPH_Y[0]]).plus(arm));
    }
    if motes {
        let f = Fly::over([-MOTE_X, MOTE_X], [-MOTE_Y, 0.0], [-MOTE_VX, MOTE_VX], [-MOTE_VY[1], -MOTE_VY[0]], MOTE_LIFE[1]);
        e = e.union(ember(&f, MOTE_SIZE));
    }
    // the petals that let go, and the star each leaves
    let sin = js::sin(PI / 2.0 - FLY_E);
    let f = Fly::over([-FLY_L * 0.6 * sin, FLY_L * 0.6 * sin], [-CORE - FLY_L * 0.6, -CORE], [-(FLY_VX[0] * sin + FLY_VX[1]), FLY_VX[0] * sin + FLY_VX[1]], [-FLY_VY[1], -FLY_VY[0]], FLY_LIFE[1]);
    let sway = FLY_SWAY * FLY_LIFE[1];
    let path = drift(&f, [0.0; 2], [-FLY_LIFT; 2], FLY_DRAG[0], FLY_DRAG[1]).plus(Extent::new(sway, 0.0, sway, 0.0));
    let star = twinkle(&Fly::at(0.0, 0.0, FLY_STAR[1]).speed([0.0; 2], [FLY_STAR[0]; 2]), FLY_STAR[2]);
    e = e.union(tip.plus(path.plus(star.union(reach(0.0, 0.0, leaf_reach(FLY_LEAF[0]))))));
    e.slack().geometry()
}

// a bevelled cross of light
#[allow(clippy::too_many_arguments)]
fn cross(p: &mut Painter, x: f64, y: f64, l: f64, c: &[u32], a: f64, glint: bool) {
    let xx = js::round(x);
    let yy = js::round(y);
    let ins = |dx: f64, dy: f64| (dx == 0.0 && dy.abs() <= l) || (dy == 0.0 && dx.abs() <= l);
    let mut dy = -l - 1.0;
    while dy <= l + 1.0 {
        let mut dx = -l - 1.0;
        while dx <= l + 1.0 {
            if ins(dx, dy) {
                p.dot(xx + dx, yy + dy, if glint && dx == 0.0 && dy == 0.0 { WHITE } else if dy < 0.0 || dx < 0.0 { c[6] } else { c[5] }, a);
            } else if l > 1.0 && (ins(dx - 1.0, dy) || ins(dx + 1.0, dy) || ins(dx, dy - 1.0) || ins(dx, dy + 1.0)) {
                p.dot(xx + dx, yy + dy, c[2], a * 0.8);
            }
            dx += 1.0;
        }
        dy += 1.0;
    }
    p.glow(x, y, CROSS_GLOW[0] + l * CROSS_GLOW[1], c[6], CROSS_GLOW[2] * a);
}

struct Petal {
    az: f64,
    gone: bool,
    at: f64,
}
struct Flying {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    a: f64,
    va: f64,
    fl: f64,
    vf: f64,
    life: f64,
}
struct Glyph {
    x: f64,
    y: f64,
    t0: f64,
    life: f64,
    l: f64,
    seed: f64,
}

struct HealingBloom {
    c: Vec<u32>,
    pt: Vec<u32>,
    ht: Vec<u32>,
    r: Rng,
    ps: Particles,
    lights: Lights,
    flying: Vec<Flying>,
    glyphs: Vec<Glyph>,
    petals: Vec<Petal>,
    t: f64,
    popped: bool,
    sprouted: bool,
    h: f64,
    burst: usize,
    crosses: f64,
    motes: f64,
    light: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let pt = fit(&o.ramp("petal"), 4);
    let ht = fit(&o.ramp("heart"), 4);
    let r = Rng::new(o.num("seed"));
    let ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![ht[3], ht[2], ht[1], ht[0]]), ..Default::default() });
    let n_petals = o.num("petals") as usize;
    let petals = (0..n_petals)
        .map(|i| {
            let i = i as f64;
            Petal { az: (i / n_petals as f64) * TAU + 0.3, gone: false, at: LIFT + ((i * 0.37) % 1.0) * 0.55 }
        })
        .collect();
    Box::new(HealingBloom { c, pt, ht, r, ps, lights: Lights::new(), flying: Vec::new(), glyphs: Vec::new(), petals, t: 0.0, popped: false, sprouted: false, h: o.num("height"), burst: o.num("burst") as usize, crosses: o.num("crosses"), motes: o.num("motes"), light: o.num("glow") })
}

impl HealingBloom {
    fn grow(&self) -> f64 {
        let t = self.t;
        ease::out_cubic(clamp01(t / STEM)) * (1.0 - ease::in_cubic(clamp01((t - WILT) / 0.6)))
    }
    fn sway(&self) -> f64 {
        let t = self.t;
        js::sin(t * 2.6) * SWAY * smooth(0.2, 0.6, t)
    }
    // the stem's points, base to tip: a gentle S that sways
    fn stem(&self) -> Vec<[f64; 2]> {
        let g = self.grow();
        let mut pts = Vec::new();
        for i in 0..=12 {
            let s = i as f64 / 12.0;
            pts.push([js::sin(s * 3.2) * BEND * s + self.sway() * s * s, (1.0 - g) * self.h * STEM_LOW - s * self.h]);
        }
        pts
    }
    fn open(&self) -> f64 {
        ease::out_back_s(clamp01((self.t - BUD) / (OPEN - BUD)), 1.4)
    }
    // a petal: from closed round the bud to splayed open round the heart, foreshortened by where it points
    fn petal(&self, p: &mut Painter, q: &Petal, top: [f64; 2]) {
        let pt = &self.pt;
        let op = self.open();
        let e = lerp(PETAL_E[0], PI / 2.0 - PETAL_E[1], op);
        let dx = js::sin(e) * js::cos(q.az);
        let dz = js::sin(e) * js::sin(q.az);
        let dy = -js::cos(e);
        let l = lerp(PETAL_L[0], PETAL_L[1], op);
        let len = l * js::hypot(dx, dy);
        let ang = js::atan2(dy, dx);
        let back = dz < 0.0;
        let cy = top[1] - CORE;
        if len < 1.5 {
            return;
        }
        let pal = if back { [pt[0], pt[0], pt[1], pt[2]] } else { [pt[0], pt[1], pt[2], pt[3]] };
        draw_leaf(p, top[0] + dx * l * 0.5, cy + dy * l * 0.5, len + 1.0, 3.0 + (1.0 - dz.abs()) * 0.8, ang, if back { 0.9 } else { 0.2 }, &pal, 1.0);
    }
}

impl Sim for HealingBloom {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let (c, pt, ht, r) = (self.c.clone(), self.pt.clone(), self.ht.clone(), self.r.clone());
        let f = js::min(1.0, dt * 120.0);
        let top = self.stem()[12];
        if !self.sprouted {
            self.sprouted = true;
            for _ in 0..8 {
                let x = r.range(-SPROUT_X, SPROUT_X);
                let vx = r.range(-SPROUT_VX, SPROUT_VX);
                let vy = -r.range(SPROUT_VY[0], SPROUT_VY[1]);
                let life = r.range(SPROUT_LIFE[0], SPROUT_LIFE[1]);
                let col = r.pick(&[c[2], c[3]]);
                self.ps.spawn(P::GRIT, x, -1.0, vx, vy, life, col, 1.0, 0.0, 0);
            }
            for _ in 0..3 {
                let x = r.range(-SPROUT_X, SPROUT_X);
                let vx = r.sign() * r.range(SPROUT_DUST_VX[0], SPROUT_DUST_VX[1]);
                let vy = -r.range(SPROUT_DUST_VY[0], SPROUT_DUST_VY[1]);
                let life = r.range(SPROUT_DUST_LIFE[0], SPROUT_DUST_LIFE[1]);
                let size = r.range(SPROUT_DUST_SIZE[0], SPROUT_DUST_SIZE[1]);
                self.ps.spawn(P::DUST, x, -1.0, vx, vy, life, c[3], size, 0.0, 0);
            }
        }
        // the bud draws light in as it swells
        if t > STEM && t < BUD && r.chance(0.3 * f) {
            let a = r.range(0.0, TAU);
            let d = r.range(STREAK_D[0], STREAK_D[1]);
            let x = top[0] + js::cos(a) * d;
            let y = top[1] - CORE + js::sin(a) * d * 0.8;
            let life = r.range(0.18, 0.26);
            let col = if r.chance(0.5) { ht[2] } else { c[6] };
            self.ps.spawn(P::STREAK, x, y, (top[0] - x) * 3.4, (top[1] - CORE - y) * 3.4, life, col, 1.0, 0.0, 0);
        }
        if !self.popped && t >= OPEN - 0.12 {
            self.popped = true;
            self.lights.add(top[0], top[1] - CORE, LIGHT_A[0], WHITE, LIGHT_A[1], 0.08);
            self.lights.add(top[0], top[1] - CORE, LIGHT_B[0], ht[2], LIGHT_B[1], 0.8);
            for _ in 0..self.burst {
                let a = r.range(0.0, TAU);
                let sp = r.range(BURST_SP[0], BURST_SP[1]);
                let life = r.range(BURST_LIFE[0], BURST_LIFE[1]);
                let col = if r.chance(0.5) { ht[3] } else { c[7] };
                self.ps.spawn(P::MOTE, top[0], top[1] - CORE, js::cos(a) * sp, js::sin(a) * sp - BURST_LIFT, life, col, BURST_SIZE, 0.0, 0);
            }
            for _ in 0..5 {
                let x = top[0] + r.range(-BURST_STAR_X, BURST_STAR_X);
                let y = top[1] - r.range(0.0, BURST_STAR_Y);
                let life = r.range(BURST_STAR_LIFE[0], BURST_STAR_LIFE[1]);
                let size = r.range(BURST_STAR_SIZE[0], BURST_STAR_SIZE[1]);
                let delay = r.range(0.0, 0.3);
                self.ps.spawn(P::STAR, x, y, 0.0, BURST_STAR_VY, life, ht[3], size, delay, 0);
            }
        }
        // while it blooms: crosses and motes of light drift up round it
        if t > OPEN && t < WILT && r.chance(self.crosses * f) {
            let x = r.range(-GLYPH_X, GLYPH_X);
            let y = -r.range(GLYPH_Y[0], GLYPH_Y[1]);
            let life = js::min(r.range(0.7, 1.1), DUR - 0.05 - t);
            let l = if r.chance(0.35) { GLYPH_L[1] } else { GLYPH_L[0] };
            let seed = r.next() * 9.0;
            self.glyphs.push(Glyph { x, y, t0: t, life, l, seed });
        }
        if t > OPEN - 0.1 && t < WILT && r.chance(self.motes * f) {
            let x = r.range(-MOTE_X, MOTE_X);
            let y = -r.range(0.0, MOTE_Y);
            let vx = r.range(-MOTE_VX, MOTE_VX);
            let vy = -r.range(MOTE_VY[0], MOTE_VY[1]);
            let life = js::min(r.range(MOTE_LIFE[0], MOTE_LIFE[1]), DUR - 0.05 - t);
            let col = if r.chance(0.6) { c[6] } else { ht[2] };
            let size = if r.chance(0.3) { MOTE_SIZE } else { 1.0 };
            self.ps.spawn(P::EMBER, x, y, vx, vy, life, col, size, 0.0, 0);
        }
        self.glyphs.retain(|g| !(t - g.t0 > g.life));
        // petals let go one by one and lift away, turning, until they twinkle out
        for q in self.petals.iter_mut() {
            if !q.gone && t >= q.at {
                q.gone = true;
                let e = PI / 2.0 - FLY_E;
                let dx = js::sin(e) * js::cos(q.az);
                let l = FLY_L;
                let vx = dx * FLY_VX[0] + r.range(-FLY_VX[1], FLY_VX[1]);
                let vy = -r.range(FLY_VY[0], FLY_VY[1]);
                let va = r.range(-5.0, 5.0);
                let vf = r.range(5.0, 9.0);
                let life = js::min(r.range(FLY_LIFE[0], FLY_LIFE[1]), DUR - 0.45 - t);
                self.flying.push(Flying { x: top[0] + dx * l * 0.6, y: top[1] - CORE - js::cos(e) * l * 0.6, vx, vy, a: js::atan2(-js::cos(e), dx), va, fl: 0.0, vf, life });
            }
        }
        let mut i = self.flying.len();
        while i > 0 {
            i -= 1;
            let q = &mut self.flying[i];
            q.life -= dt;
            if q.life <= 0.0 {
                let (x, y) = (q.x, q.y);
                self.ps.spawn(P::STAR, x, y, 0.0, FLY_STAR[0], js::min(FLY_STAR[1], DUR - 0.05 - t), pt[3], FLY_STAR[2], 0.0, 0);
                self.flying.remove(i);
                continue;
            }
            q.vx -= q.vx * FLY_DRAG[0] * dt;
            q.vy -= q.vy * FLY_DRAG[1] * dt + FLY_LIFT * dt;
            q.x += q.vx * dt + js::sin(q.fl) * FLY_SWAY * dt;
            q.y += q.vy * dt;
            q.a += q.va * dt;
            q.fl += q.vf * dt;
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }

    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, ht, t) = (&self.c, &self.ht, self.t);
        let bloom = smooth(OPEN - 0.15, OPEN + 0.2, t) * (1.0 - smooth(WILT - 0.2, WILT + 0.5, t));
        let top = self.stem()[12];
        // a column of soft healing light, and a lit ring on the floor that blooms out as it opens
        let mut h = 0.0;
        while h < COLUMN_TOP {
            p.glow(0.0, -h, COLUMN[0], c[5], COLUMN[1] * bloom * (1.0 - h / COLUMN_FADE) * self.light);
            h += COLUMN_STEP;
        }
        let k = clamp01((t - OPEN + 0.12) / 0.6);
        if k > 0.0 && k < 1.0 {
            band(p, 0.0, 0.5, RING[0] + RING[1] * ease::out_cubic(k), RING_FLAT, js::max(1.0, RING_W * (1.0 - k)), 1.1 - k, &[c[3], c[5], ht[2], ht[3]], |g| js::sin(g) < 0.0, false);
        }
        let fw = FLOOR_W[0] + FLOOR_W[1] * smooth(0.0, 0.8, t);
        let mut x = (-fw).floor();
        while x <= fw {
            let u = x.abs() / fw;
            let a = (1.0 - u).sqrt() * smooth(0.0, 0.4, t) * (1.0 - smooth(WILT, WILT + 0.6, t));
            p.dot(x, 0.0, if u < 0.3 { c[6] } else if u < 0.65 { c[5] } else { c[4] }, a);
            if x % FLOOR_EVERY == 0.0 {
                p.glow(x, 0.0, FLOOR_GLOW[0], c[5], FLOOR_GLOW[1] * a * (1.0 - u));
            }
            x += 1.0;
        }
        // the far petals sit behind the heart
        p.on(Layer::Base);
        if t > BUD - 0.05 {
            for q in &self.petals {
                if js::sin(q.az) < 0.0 && !q.gone {
                    self.petal(p, q, top);
                }
            }
        }
        self.ps.draw(p, Some(Pass::Back));
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, pt, ht, t) = (&self.c, &self.pt, &self.ht, self.t);
        let pts = self.stem();
        let top = pts[12];
        let g = self.grow();
        if g > 0.02 {
            // the stem: a 2 px shoot, lit down its left side
            for i in 1..pts.len() {
                let [x0, y0] = pts[i - 1];
                let [x1, y1] = pts[i];
                if y1 > 0.0 {
                    continue;
                }
                p.line(x0, y0, x1, y1, c[5], 1.0);
                p.line(x0 + 1.0, y0, x1 + 1.0, y1, c[3], 1.0);
            }
            // leaves unfurl off it
            for (i, sd, d) in [(4usize, -1.0, 0.1), (7, 1.0, 0.22)] {
                let lk = ease::out_back_s(clamp01((t - d - 0.12) / 0.3), LEAF_BACK) * (1.0 - smooth(WILT, WILT + 0.5, t) * 0.4);
                let [x, y] = pts[i];
                if lk <= 0.0 || y > -1.0 {
                    continue;
                }
                let la = if sd < 0.0 { -2.6 + 0.4 * (1.0 - lk) } else { -0.55 - 0.4 * (1.0 - lk) };
                draw_leaf(p, x + js::cos(la) * LEAF[1] * lk, y + js::sin(la) * LEAF[1] * lk, LEAF[0] * lk, 3.4, la, 0.25, &[c[1], c[3], c[5], c[6]], 1.0);
            }
            // the bud, then the heart once it opens
            if t > STEM - 0.1 && t < OPEN - 0.1 {
                let b = clamp01((t - STEM + 0.1) / (BUD - STEM));
                let w = BUD_W[0] + BUD_W[1] * b;
                let h = BUD_H[0] + BUD_H[1] * b;
                let (p0, p1, p2) = (pt[0], pt[1], pt[2]);
                p.ellipse(top[0], top[1] - h * BUD_RISE, w, h, |d: f64, a: f64| if js::cos(a) < -0.2 { p2 } else if d > 0.7 { p0 } else { p1 }, 1.0);
                p.glow(top[0], top[1] - h * BUD_RISE, BUD_GLOW[0] + BUD_GLOW[1] * b, ht[2], BUD_GLOW[2] * b);
            }
        }
        for q in &self.petals {
            if js::sin(q.az) >= 0.0 && !q.gone && t > BUD - 0.05 {
                self.petal(p, q, top);
            }
        }
        if t > OPEN - 0.12 && t < WILT + HEART_TAIL {
            let pulse = 0.85 + 0.15 * js::sin(t * 9.0);
            let k = 1.0 - smooth(WILT - HEART_TAIL, WILT + HEART_TAIL, t);
            let cy = top[1] - HEART_Y;
            p.circle(top[0], cy, HEART_R * k, ht[1], 1.0);
            p.circle(top[0] - 0.5, cy - 0.5, 2.2 * k, ht[2], 1.0);
            p.px(top[0] - 1.0, cy - 1.0, ht[3]);
            p.glow(top[0], cy, HEART_GLOW[0] * pulse, ht[2], HEART_GLOW[1] * k * self.light);
            p.glow(top[0], cy, HEART_HALO[0], c[5], HEART_HALO[1] * k * self.light);
        }
        let e = t - OPEN + 0.12;
        if e > 0.0 && e < 0.16 {
            sparkle(p, top[0], top[1] - CORE, FLARE[0] * (1.0 - e / 0.16), ht[3], ht[2], FLARE[1]);
        }
        for q in &self.flying {
            draw_leaf(p, q.x, q.y, FLY_LEAF[0], FLY_LEAF[1], q.a, q.fl, &[pt[0], pt[1], pt[2], pt[3]], js::min(1.0, q.life / 0.3));
        }
        for q in &self.glyphs {
            let k = (t - q.t0) / q.life;
            cross(p, q.x + js::sin(k * 5.0 + q.seed) * GLYPH_WOBBLE, q.y - k * GLYPH_RISE, q.l, c, js::sin(PI * k), js::sin(k * 14.0 + q.seed) > 0.8);
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
