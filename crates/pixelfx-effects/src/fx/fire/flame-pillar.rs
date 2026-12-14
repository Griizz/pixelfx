// The flame-puff, smoke, spark, debris and floor-ring recipe is adapted from Sprite Fusion's open-source explosion
// (https://www.spritefusion.com/pixel-art-vfx/explosion), and the column's levels, pulses and strands from its
// holy light (https://www.spritefusion.com/pixel-art-vfx/holy-light), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{between, ember_box, ember_r, fire_chain, flame_tongue, floor_light, floor_light_reach, hot_first, neg, plus, sim_draw, tongue_box, Span, LAYERS};
use pixelfx::core::bounds::{self, ellipse_reach, halo_reach, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

const D: f64 = 5.0;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Flame pillar",
        desc: "The floor cracks and glows, a column of fire erupts white-hot and roars, spewing embers and shedding flame, then collapses into rolling smoke.",
        tags: &["fire", "pillar", "eruption", "spell", "ground", "one-shot"],
        canvas: reach!(extent),
        duration: D,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#4a1712", "#8a1f17", "#c9281f", "#f2561d", "#ff8a2a", "#ffc23d", "#ffe26b", "#fff3a6", "#ffffff"],
            "stone": "#4a3f69",
            "pillar_glow": 1,
            "floor_glow": 1,
            "sparks_glow": 1,
            "height": 140,
            "width": 1,
            "cracks": 9,
            "flames": 1,
            "embers": 1,
            "sparks": 70,
            "chunks": 18,
            "grit": 60,
            "seed": 5
        }"##,
        controls: &[
            Control { key: "height", label: "Pillar height", group: "Pillar", help: "How high the column of fire climbs.", kind: ControlKind::Num { min: 60.0, max: 200.0, step: 5.0 } },
            Control { key: "width", label: "Pillar width", group: "Pillar", help: "How thick the column is.", kind: ControlKind::Num { min: 0.6, max: 1.5, step: 0.05 } },
            Control { key: "flames", label: "Flame density", group: "Pillar", help: "Flame shed off the sides and top.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control::glow("pillar_glow", "Pillar"),
            Control { key: "cracks", label: "Floor cracks", group: "Floor", help: "Cracks racing out across the floor.", kind: ControlKind::Count { min: 3, max: 16 } },
            Control::glow("floor_glow", "Floor"),
            Control { key: "embers", label: "Ember density", group: "Sparks", help: "Embers spewed high.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "sparks", label: "Spark count", group: "Sparks", help: "Sparks thrown up at the eruption.", kind: ControlKind::Count { min: 0, max: 150 } },
            Control::glow("sparks_glow", "Sparks"),
            Control { key: "chunks", label: "Rock chunks", group: "Debris", help: "Chunks of floor thrown out.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "grit", label: "Grit", group: "Debris", help: "Specks of grit thrown up.", kind: ControlKind::Count { min: 0, max: 150 } },
            Control { key: "palette", label: "Fire palette", group: "Colour", help: "Fire colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "stone", label: "Rock colour", group: "Colour", help: "Colour of the rocks and dust.", kind: ControlKind::Color },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const ERUPT: f64 = 0.55;
const RISE: f64 = 0.12;
const FALL: f64 = 1.95;
const GONE: f64 = 2.45;

// the column: width (base, how much wider at the start), shimmer of its width and its height, sway of its spine, a wider
// foot (extra, over how many rows), the thinning at its top, how far its licks bulge, how far out it is drawn in widths
const WIDTH: f64 = 12.0;
const WIDTH_PEAK: f64 = 0.45;
const WOBBLE: f64 = 0.06;
const SWAY: f64 = 0.05;
const SPINE: f64 = 1.6;
const FOOT: (f64, f64) = (0.7, 12.0);
const TOP_THIN: f64 = 0.7;
const BULGE: f64 = 0.65;
const EDGE: f64 = 1.15;
// the pixels of the column, of the cracks and of the sparks and embers that can sit in one block of the halo's cells
const PILLAR_PX: f64 = 1500.0;
const CRACK_PX: f64 = 100.0;
const SPARK_PX: f64 = 200.0;
// the crown: tongues (count, height base and range, scale of the middle, of the outer pair, of the rest), spread over the
// width, wander, root below the top, half-width, lean (by offset, noise)
const CROWN_N: usize = 5;
const CROWN_H: (f64, f64) = (12.0, 12.0);
const CROWN_SCALE: (f64, f64, f64) = (1.2, 0.6, 0.9);
const CROWN_SPREAD: f64 = 0.4;
const CROWN_JIT: f64 = 1.5;
const CROWN_ROOT: f64 = 12.0;
const CROWN_W: f64 = 3.4;
const CROWN_LEAN: (f64, f64) = (0.3, 3.0);
// cracks: how far from the middle they start (across, down), length, turn per step, step (across, down), branch length and
// where it may start (steps from the start, steps from the end); the floor light, which has no drawn source
const CRACK_X: f64 = 1.0;
const CRACK_Y: f64 = 0.3;
const CRACK_LEN: Span = [20.0, 40.0];
const CRACK_TURN: f64 = 0.55;
const CRACK_STEP: (f64, f64) = (2.0, 0.76);
const CRACK_BRANCH: Span = [6.0, 14.0];
const CRACK_SKIP: (f64, f64) = (3.0, 6.0);
const FLOOR: (f64, f64, f64, f64, f64) = (0.0, 0.5, 44.0, 8.0, 0.35);
// the charge: fire off the middle (across, sideways, rise, life, size), fire and embers leaking up the cracks
const CHARGE_X: f64 = 5.0;
const CHARGE_VX: Span = [-6.0, 6.0];
const CHARGE_VY: Span = [20.0, 45.0];
const CHARGE_LIFE: Span = [0.15, 0.3];
const CHARGE_SIZE: Span = [1.0, 2.2];
const LEAK_VX: Span = [-5.0, 5.0];
const LEAK_VY: Span = [15.0, 35.0];
const LEAK_LIFE: Span = [0.15, 0.3];
const LEAK_SIZE: Span = [0.8, 1.6];
const LEAK_EMBER_VX: Span = [-15.0, 15.0];
const LEAK_EMBER_VY: Span = [30.0, 70.0];
const LEAK_EMBER_LIFE: Span = [0.5, 1.0];
// the burst: sparks (aim off up, speed, across, height, life), chunks (across, speed,
// life, size, physics: gravity, drag, bounce), grit (aim, speed, across, life), smoke puffs (across, height, speed, life, size)
const SPARK_AIM: f64 = 1.1;
const SPARK_V: Span = [100.0, 260.0];
const SPARK_X: f64 = 4.0;
const SPARK_Y: f64 = -2.0;
const SPARK_LIFE: Span = [0.25, 0.7];
const CHUNK_X: f64 = 6.0;
const CHUNK_VX: Span = [-110.0, 110.0];
const CHUNK_VY: Span = [150.0, 330.0];
const CHUNK_LIFE: Span = [1.6, 2.4];
const CHUNK_SIZE: Span = [1.0, 3.0];
const CHUNK_PHYS: (f64, f64, f64) = (1.0, 0.4, 0.3);
const GRIT_AIM: f64 = 0.9;
const GRIT_V: Span = [80.0, 260.0];
const GRIT_X: f64 = 5.0;
const GRIT_LIFE: Span = [1.0, 1.8];
const PUFF_X: Span = [2.0, 10.0];
const PUFF_Y: Span = [1.0, 4.0];
const PUFF_VX: Span = [40.0, 110.0];
const PUFF_VY: Span = [2.0, 10.0];
const PUFF_LIFE: Span = [1.0, 1.8];
const PUFF_SIZE: Span = [4.0, 7.0];
// dust where a chunk lands: spread, height, speed, life, size
const DUST_X: f64 = 1.5;
const DUST_Y: f64 = -0.5;
const DUST_VX: Span = [8.0, 35.0];
const DUST_VY: Span = [2.0, 18.0];
const DUST_LIFE: Span = [0.3, 0.6];
const DUST_SIZE: Span = [1.3, 2.6];
// the roar: flames shed off the sides (lowest, highest share of the height, out share of the width, speed, life, size), the
// cap (depth, speed, life, size), embers (out share of the width, height over the top, speed, life)
const SHED_Y: f64 = 4.0;
const SHED_UP: f64 = 0.9;
const SHED_X: Span = [0.7, 1.1];
const SHED_VX: Span = [15.0, 40.0];
const SHED_VY: Span = [30.0, 70.0];
const SHED_LIFE: Span = [0.25, 0.5];
const SHED_SIZE: Span = [1.6, 3.2];
const CAP_Y: f64 = 6.0;
const CAP_VX: Span = [-20.0, 20.0];
const CAP_VY: Span = [30.0, 80.0];
const CAP_LIFE: Span = [0.35, 0.7];
const CAP_SIZE: Span = [3.0, 5.5];
const EMBER_X: f64 = 0.6;
const EMBER_Y: f64 = 4.0;
const EMBER_VX: Span = [-60.0, 60.0];
const EMBER_VY: Span = [50.0, 110.0];
const EMBER_LIFE: Span = [0.7, 1.3];
// the collapse: how far past the width, how far over the top, speed, life, size
const COLLAPSE_X: f64 = 2.0;
const COLLAPSE_Y: Span = [0.0, 8.0];
const COLLAPSE_VX: Span = [-30.0, 30.0];
const COLLAPSE_VY: Span = [10.0, 50.0];
const COLLAPSE_LIFE: Span = [0.4, 0.75];
const COLLAPSE_SIZE: Span = [3.5, 6.5];
// the floor ring (radius, squash, width) and the flash at the foot (length, two ellipses)
const BAND: (f64, f64, f64) = (84.0, 0.18, 4.0);
const FLASH_LIFE: f64 = 0.08;
const FLASH_A: (f64, f64) = (16.0, 6.0);
const FLASH_B: (f64, f64) = (11.0, 4.0);
// how far a rock reaches from its middle
const ROCK_R: f64 = 4.0;

// the column and what spills off it, the cracks and rock thrown out; sizes follow `height` and `width`
fn extent(o: &Opts) -> Extent {
    let (hmax, wk) = (o.num("height"), o.num("width"));
    let on = |key: &str| o.num(key) > 0.0;
    let top = hmax * (1.0 + SWAY);
    let w0 = WIDTH * wk * (1.0 + WIDTH_PEAK);
    let wide = w0 * (1.0 + FOOT.0) * (1.0 + BULGE);
    let half = SPINE + EDGE * wide + 1.0;
    let column = Extent::new(half, top + 1.0, half, 1.0);
    let mut e = column;
    // the crown of tongues
    let sc = CROWN_SCALE.0.max(CROWN_SCALE.1).max(CROWN_SCALE.2);
    let tall = (CROWN_H.0 + CROWN_H.1) * sc;
    let dx = 2.0 * w0 * CROWN_SPREAD;
    e = e.union(Extent::new(dx + CROWN_JIT, top - CROWN_ROOT, dx + CROWN_JIT, 0.0).plus(tongue_box(0.0, 0.0, tall, CROWN_W, CROWN_LEAN.0 * dx + CROWN_LEAN.1, 0.5, 1.1)));
    let (pg, fg, sg) = (o.num("pillar_glow"), o.num("floor_glow"), o.num("sparks_glow"));
    // the cracks: a main run and a branch, as far across as they can wander
    let steps = (CRACK_LEN[1] / CRACK_STEP.0).ceil();
    let (j, branch) = (CRACK_SKIP.0 + steps + 1.0 - CRACK_SKIP.1, (CRACK_BRANCH[1] / CRACK_STEP.0).ceil());
    let (cx, cy) = (CRACK_X + CRACK_STEP.0 * (j + branch), CRACK_Y + CRACK_STEP.1 * (j + branch));
    let cracks = Extent::new(cx + 1.0, cy + 1.0, cx + 1.0, cy + 1.0);
    e = e.union(cracks).union(halo_reach(cracks, CRACK_PX, fg));
    e = e.union(floor_light_reach(FLOOR.0, FLOOR.1, FLOOR.2, FLOOR.3, FLOOR.4 * fg));
    e = e.union(ellipse_reach(0.0, 0.5, BAND.0 + 1.0, BAND.0 * BAND.1 + 1.0));
    let flash = ellipse_reach(0.0, -2.0, FLASH_A.0, FLASH_A.1);
    e = e.union(flash);
    // what throws light with the column: its crown, the flash at its foot, the flames it sheds
    let mut lit = column.union(flash).union(Extent::new(dx + CROWN_JIT, top - CROWN_ROOT, dx + CROWN_JIT, 0.0).plus(tongue_box(0.0, 0.0, tall, CROWN_W, CROWN_LEAN.0 * dx + CROWN_LEAN.1, 0.5, 1.1)));
    // the charge and what leaks up the cracks
    e = e.union(fire_chain([-CHARGE_X, CHARGE_X], [-1.0; 2], CHARGE_VX, neg(CHARGE_VY), CHARGE_LIFE[1], CHARGE_SIZE[1], None));
    let crack = ([-cx, cx], [-cy, cy]);
    e = e.union(fire_chain(crack.0, plus(crack.1, [-1.0; 2]), LEAK_VX, neg(LEAK_VY), LEAK_LIFE[1], LEAK_SIZE[1], None));
    e = e.union(ember_box(crack.0, plus(crack.1, [-1.0; 2]), LEAK_EMBER_VX, neg(LEAK_EMBER_VY), LEAK_EMBER_LIFE[1]).grow(ember_r()));
    // the burst
    if on("sparks") {
        let f = Fly::at(0.0, SPARK_Y, SPARK_LIFE[1]).x(-SPARK_X, SPARK_X).polar([-PI / 2.0 - SPARK_AIM, -PI / 2.0 + SPARK_AIM], SPARK_V);
        let sparks = bounds::spark(&f, 0.0);
        e = e.union(sparks).union(halo_reach(sparks, SPARK_PX, sg));
    }
    if on("chunks") {
        let f = Fly::at(0.0, -2.0, CHUNK_LIFE[1]).x(-CHUNK_X, CHUNK_X).speed(CHUNK_VX, neg(CHUNK_VY));
        let landed = bounds::bits(B::CHUNK, &f, CHUNK_PHYS.0, CHUNK_PHYS.1, CHUNK_PHYS.2, CHUNK_SIZE[1], ROCK_R);
        e = e.union(landed);
        // the dust where they land
        let d = Fly::at(0.0, DUST_Y, DUST_LIFE[1]).x(-landed.l - DUST_X, landed.r + DUST_X).speed([-DUST_VX[1], DUST_VX[1]], neg(DUST_VY));
        e = e.union(bounds::dust(&d, DUST_SIZE[1]));
    }
    if on("grit") {
        let f = Fly::at(0.0, -1.0, GRIT_LIFE[1]).x(-GRIT_X, GRIT_X).polar([-PI / 2.0 - GRIT_AIM, -PI / 2.0 + GRIT_AIM], GRIT_V);
        e = e.union(bounds::grit(&f, 0.0, 2.0));
    }
    let f = Fly::at(0.0, -(PUFF_Y[0] + PUFF_Y[1]) / 2.0, PUFF_LIFE[1]).x(-PUFF_X[1], PUFF_X[1]).y(-(PUFF_Y[1] - PUFF_Y[0]) / 2.0, (PUFF_Y[1] - PUFF_Y[0]) / 2.0).speed([-PUFF_VX[1], PUFF_VX[1]], neg(PUFF_VY));
    e = e.union(bounds::smoke(&f, PUFF_SIZE[1], true));
    // the roar
    let (w_max, up) = (WIDTH * wk * (1.0 + WIDTH_PEAK), [-top, 2.0]);
    if on("flames") {
        let shed = fire_chain([-w_max * SHED_X[1], w_max * SHED_X[1]], [-top * SHED_UP, -SHED_Y], [-SHED_VX[1], SHED_VX[1]], neg(SHED_VY), SHED_LIFE[1], SHED_SIZE[1], Some(false));
        e = e.union(shed);
        lit = lit.union(shed);
    }
    let cap = fire_chain([-w_max, w_max], up, CAP_VX, neg(CAP_VY), CAP_LIFE[1], CAP_SIZE[1], Some(true));
    e = e.union(cap);
    lit = lit.union(cap);
    if on("embers") {
        let embers = ember_box([-w_max * EMBER_X, w_max * EMBER_X], [-top + EMBER_Y, 0.0], EMBER_VX, neg(EMBER_VY), EMBER_LIFE[1]).grow(ember_r());
        e = e.union(embers).union(halo_reach(embers, SPARK_PX, sg));
    }
    let collapse = fire_chain([-w_max - COLLAPSE_X, w_max + COLLAPSE_X], [-top - COLLAPSE_Y[1], 0.0], COLLAPSE_VX, neg(COLLAPSE_VY), COLLAPSE_LIFE[1], COLLAPSE_SIZE[1], Some(false));
    e = e.union(collapse);
    lit = lit.union(collapse);
    e.union(halo_reach(lit, PILLAR_PX, pg))
}

struct Stone {
    light: u32,
    body: u32,
    shade: u32,
    dust: u32,
}
fn stone(c: u32) -> Stone {
    Stone { light: mix(scale(c, 1.35), WHITE, 0.08), body: c, shade: scale(c, 0.64), dust: mix(scale(c, 1.2), rgb(150.0, 140.0, 150.0), 0.3) }
}
fn rock(p: &mut Painter, b: &Bit, st: &Stone, outline: u32) {
    let r = 0.6 + b.s * 0.75;
    let fade = js::min(1.0, b.life / 0.5);
    let lx = js::cos(b.a) * r * 0.4;
    let ly = js::sin(b.a) * r * 0.4;
    p.shade(b.x - r - 1.0, b.y - r - 1.0, b.x + r + 1.0, b.y + r + 1.0, |x, y, out| {
        let dx = x - b.x;
        let dy = y - b.y;
        let d = js::hypot(dx * 1.15, dy);
        if d > r + 0.9 {
            return 0;
        }
        let lit = dx * lx + dy * ly;
        out.c = if d > r {
            outline
        } else if lit < -0.4 {
            st.light
        } else if lit > 0.6 {
            st.shade
        } else {
            st.body
        };
        out.a = fade;
        0
    });
}

struct Crack {
    pts: Vec<[f64; 2]>,
    t0: f64,
    grow: f64,
    w: f64,
}
struct Strand {
    o: f64,
    w: f64,
    f: f64,
}

struct FlamePillar {
    h: Vec<u32>,
    hmax: f64,
    wk: f64,
    st: Stone,
    r: Rng,
    ps: Particles,
    bits: Bits,
    dusted: Vec<bool>,
    glow: u32,
    // how strongly the pillar and the floor light what is round them
    pillar_glow: f64,
    floor_glow: f64,
    s: f64,
    soot: u32,
    outline: u32,
    cracks: Vec<Crack>,
    strands: Vec<Strand>,
    t: f64,
    erupted: bool,
    fell: bool,
}

#[allow(clippy::too_many_arguments)]
fn crack(r: &Rng, cracks: &mut Vec<Crack>, mut x: f64, mut y: f64, mut a: f64, len: f64, t0: f64, w: f64) -> Vec<[f64; 2]> {
    let mut pts = vec![[x, y]];
    let mut d = 0.0;
    while d < len {
        a += r.range(-CRACK_TURN, CRACK_TURN);
        x += js::cos(a) * CRACK_STEP.0;
        y += js::sin(a) * CRACK_STEP.1;
        pts.push([x, y]);
        d += CRACK_STEP.0;
    }
    let grow = r.range(0.22, 0.36);
    cracks.push(Crack { pts: pts.clone(), t0, grow, w });
    pts
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let f = fit(&o.ramp("palette"), 9);
    let h = hot_first(&f);
    let hmax = o.num("height");
    let st = stone(o.color("stone"));
    let r = Rng::new(o.num("seed"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![h[1], h[2], h[4], h[5]]), ..Default::default() });
    let (pillar_glow, floor_glow, sparks_glow) = (o.num("pillar_glow"), o.num("floor_glow"), o.num("sparks_glow"));
    ps.glow[P::FIRE as usize] = pillar_glow;
    ps.glow[P::EMBER as usize] = sparks_glow;
    ps.glow[P::SPARK as usize] = sparks_glow;
    let bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    let glow = mix(mix(h[3], h[4], 0.5), WHITE, 0.25);
    let s = o.num("seed") * 13.0;
    // the cracks: jagged lines racing out from the middle across the floor (squashed for perspective), with branches
    let mut cracks = Vec::new();
    let n_cracks = o.num("cracks") as i64;
    for i in 0..n_cracks {
        let a = (i as f64 / n_cracks as f64) * TAU + r.range(-0.25, 0.25);
        let x = r.range(-CRACK_X, CRACK_X);
        let y = r.range(-CRACK_Y, CRACK_Y);
        let len = between(&r, CRACK_LEN);
        let t0 = r.range(0.0, 0.16);
        let pts = crack(&r, &mut cracks, x, y, a, len, t0, 1.0);
        let j = (CRACK_SKIP.0 + r.int(0.0, pts.len() as f64 - CRACK_SKIP.1)) as usize;
        if pts.len() > 8 {
            let a2 = a + r.sign() * r.range(0.5, 1.0);
            let len2 = between(&r, CRACK_BRANCH);
            let t02 = 0.18 + r.range(0.0, 0.15);
            crack(&r, &mut cracks, pts[j][0], pts[j][1], a2, len2, t02, 0.0);
        }
    }
    // strands of hotter flame running up the column
    let strands = (0..7)
        .map(|i| {
            let i = i as f64;
            Strand { o: (rand!(i, s, 1) - 0.5) * 1.4, w: 0.05 + rand!(i, s, 2) * 0.06, f: 1.0 + rand!(i, s, 3) * 2.0 }
        })
        .collect();
    Box::new(FlamePillar {
        h,
        hmax,
        wk: o.num("width"),
        st,
        r,
        ps,
        bits,
        dusted: Vec::new(),
        glow,
        pillar_glow,
        floor_glow,
        s,
        soot: hex("#0d0a12"),
        outline: hex("#1a1422"),
        cracks,
        strands,
        t: 0.0,
        erupted: false,
        fell: false,
    })
}

impl FlamePillar {
    fn height(&self, tt: f64) -> f64 {
        if tt < ERUPT {
            0.0
        } else if tt < ERUPT + RISE {
            self.hmax * ease::out_cubic((tt - ERUPT) / RISE)
        } else if tt < FALL {
            self.hmax * (1.0 + SWAY * noise(tt * 3.0, self.s))
        } else {
            self.hmax * (1.0 - ease::in_quad(clamp01((tt - FALL) / (GONE - FALL))))
        }
    }
    fn width(&self, tt: f64) -> f64 {
        if tt < ERUPT {
            0.0
        } else if tt < FALL {
            WIDTH * self.wk * (1.0 + WIDTH_PEAK * js::exp(-(tt - ERUPT) * 7.0)) * (1.0 - WOBBLE + WOBBLE * noise(tt * 9.0, self.s + 1.0))
        } else {
            12.0 * self.wk * (1.0 - smooth(FALL, GONE, tt)) + 1.5 * (1.0 - smooth(GONE - 0.1, GONE, tt))
        }
    }
    fn heat(&self, tt: f64) -> f64 {
        smooth(0.0, ERUPT, tt) * 0.75 + 0.25 * smooth(ERUPT - 0.05, ERUPT + 0.1, tt) - smooth(GONE - 0.3, D - 0.6, tt) * 1.05
    }

    fn column(&self, p: &mut Painter) {
        let (t, hh, s) = (self.t, &self.h, self.s);
        let h = self.height(t);
        let w0 = self.width(t);
        if h < 1.0 || w0 < 0.3 {
            return;
        }
        // a crown of tongues where the column breaks into the air, drawn first so the column flows up into them
        if t < FALL + 0.25 {
            let k = clamp01(w0 / WIDTH);
            let nz = |rate: f64, seed: f64, off: f64| noise(t * rate + off, seed);
            for i in 0..CROWN_N {
                let fi = i as f64;
                let n = (s + fi) * 17.0;
                let dx = (fi - 2.0) * w0 * CROWN_SPREAD;
                let th = (CROWN_H.0 + CROWN_H.1 * (0.5 + 0.5 * noise(t * 3.3 + fi, n)))
                    * k
                    * (if i == 2 {
                        CROWN_SCALE.0
                    } else if i % 4 == 0 {
                        CROWN_SCALE.1
                    } else {
                        CROWN_SCALE.2
                    });
                flame_tongue(
                    p,
                    dx + noise(t * 2.0, n + 2.0) * CROWN_JIT,
                    -h + CROWN_ROOT,
                    th,
                    CROWN_W * k * (if i % 4 == 0 { 0.7 } else { 1.0 }),
                    -dx * CROWN_LEAN.0 + noise(t * 2.2, n + 1.0) * CROWN_LEAN.1,
                    &nz,
                    n,
                    hh,
                    LAYERS,
                    0.5,
                    1.1,
                );
            }
        }
        let lvl_c = [hh[0], hh[1], hh[2], hh[3], hh[4], hh[5], hh[6], hh[7]];
        let mut y = 0.0;
        while y >= -h {
            let v = -y / h;
            let cx = noise(-y * 0.04 + t * 1.6, s + 2.0) * SPINE * v;
            // licks bulge out of the sides and run up them; a wider splash at the foot; the top thins into tongues
            let foot = 1.0 + FOOT.0 * js::pow(js::max(0.0, 1.0 - -y / FOOT.1), 2.0);
            let top = 1.0 - smooth(0.82, 1.0, v) * TOP_THIN;
            let wl = w0 * foot * top * (1.0 + BULGE * js::pow(js::max(0.0, noise(y * 0.2 + t * 8.0, s + 3.0)), 1.5));
            let wr = w0 * foot * top * (1.0 + BULGE * js::pow(js::max(0.0, noise(y * 0.2 + t * 8.0, s + 4.0)), 1.5));
            let pulse = if (-y * 0.032 + t * 3.6) % 1.0 < 0.09 { 1.0 } else { 0.0 };
            let mut x = (cx - wl * EDGE).floor();
            while x <= (cx + wr * EDGE).ceil() {
                let dx = x + 0.5 - cx;
                let q = dx.abs() / (if dx < 0.0 { wl } else { wr });
                if q <= 1.15 {
                    let mut lvl: f64 = if q < 0.12 {
                        0.0
                    } else if q < 0.26 {
                        1.0
                    } else if q < 0.42 {
                        2.0
                    } else if q < 0.56 {
                        3.0
                    } else if q < 0.7 {
                        4.0
                    } else if q < 0.84 {
                        5.0
                    } else if q < 0.96 {
                        6.0
                    } else {
                        7.0
                    };
                    for sd in &self.strands {
                        if (dx / w0 - sd.o - 0.06 * js::sin(t * sd.f * 3.0 + sd.o * 9.0)).abs() < sd.w {
                            lvl = js::max(0.0, lvl - 1.0);
                        }
                    }
                    lvl = js::max(0.0, lvl - pulse);
                    if !(lvl == 7.0 && rand!(x, y, (t * 20.0).floor()) < 0.5) {
                        p.px(x, y, lvl_c[lvl as usize]);
                    }
                }
                x += 1.0;
            }
            y -= 1.0;
        }
    }

    fn cracks_draw(&self, p: &mut Painter) {
        let (t, h, glow, soot) = (self.t, &self.h, self.glow, self.soot);
        let k = self.heat(t);
        if k <= -0.05 {
            return;
        }
        for c in &self.cracks {
            let len = c.pts.len();
            let n = (len as f64 * clamp01((t - c.t0) / c.grow)).floor() as usize;
            for i in 1..n {
                let u = i as f64 / len as f64;
                let hot = k * (1.0 - 0.45 * u);
                let [x0, y0] = c.pts[i - 1];
                let [x1, y1] = c.pts[i];
                if hot < 0.0 {
                    // cooled: soot that fades away
                    let a = 1.0 + hot * 3.0;
                    if a > 0.0 {
                        // soot is dark: it throws no light
                        p.glowing(0.0, |p| p.line(x0, y0, x1, y1, soot, a));
                    }
                    continue;
                }
                let col = if hot > 0.85 {
                    h[1]
                } else if hot > 0.65 {
                    h[2]
                } else if hot > 0.45 {
                    h[4]
                } else if hot > 0.25 {
                    h[5]
                } else if hot > 0.1 {
                    h[6]
                } else {
                    h[7]
                };
                // the crack: a hot seam with a darker glowing lip, wider near the middle
                if c.w != 0.0 && (i as f64) < len as f64 * 0.5 && hot > 0.2 {
                    p.line(x0, y0 + 1.0, x1, y1 + 1.0, if hot > 0.6 { h[5] } else { h[6] }, 1.0);
                    p.line(x0, y0 - 1.0, x1, y1 - 1.0, h[7], 1.0);
                }
                p.line(x0, y0, x1, y1, col, 1.0);
            }
        }
        // the floor glows from beneath while it's hot
        if k > 0.0 {
            floor_light(p, FLOOR.0, FLOOR.1, FLOOR.2, FLOOR.3, glow, FLOOR.4 * k * self.floor_glow);
        }
    }
}

impl Sim for FlamePillar {
    fn update(&mut self, dt: f64, o: &Opts) {
        let (k_flames, k_embers) = (o.num("flames"), o.num("embers"));
        self.t += dt;
        let t = self.t;
        let hgt = self.height(t);
        let w = self.width(t);
        let (r, h, st) = (&self.r, &self.h, &self.st);
        // the charge: the crust in the middle glows, little flames lick out of it, heat leaks up the cracks
        if t < ERUPT && r.chance(0.6 * dt * 60.0 * smooth(0.15, ERUPT, t)) {
            let x = r.range(-CHARGE_X, CHARGE_X);
            let vx = between(r, CHARGE_VX);
            let vy = -between(r, CHARGE_VY);
            let life = between(r, CHARGE_LIFE);
            let size = between(r, CHARGE_SIZE);
            self.ps.spawn(P::FIRE, x, -1.0, vx, vy, life, 0, size, 0.0, 0);
        }
        if t < ERUPT && r.chance(0.5 * dt * 60.0 * smooth(0.0, ERUPT, t)) {
            let c = &self.cracks[r.pick_index(self.cracks.len())];
            let i = r.int(0.0, (c.pts.len() as f64 * clamp01((t - c.t0) / c.grow)).floor() - 1.0);
            if i >= 0.0 {
                let [x, y] = c.pts[i as usize];
                if r.chance(0.5) {
                    let vx = between(r, LEAK_VX);
                    let vy = -between(r, LEAK_VY);
                    let life = between(r, LEAK_LIFE);
                    let size = between(r, LEAK_SIZE);
                    self.ps.spawn(P::FIRE, x, y - 1.0, vx, vy, life, 0, size, 0.0, 0);
                } else {
                    let vx = between(r, LEAK_EMBER_VX);
                    let vy = -between(r, LEAK_EMBER_VY);
                    let life = between(r, LEAK_EMBER_LIFE);
                    self.ps.spawn(P::EMBER, x, y - 1.0, vx, vy, life, h[3], 1.0, 0.0, 0);
                }
            }
        }
        if !self.erupted && t >= ERUPT {
            self.erupted = true;
            for _ in 0..o.num("sparks") as i64 {
                let a = -PI / 2.0 + r.range(-SPARK_AIM, SPARK_AIM);
                let sp = between(r, SPARK_V);
                let x = r.range(-SPARK_X, SPARK_X);
                let life = between(r, SPARK_LIFE);
                self.ps.spawn(P::SPARK, x, SPARK_Y, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..o.num("chunks") as i64 {
                let x = r.range(-CHUNK_X, CHUNK_X);
                let vx = between(r, CHUNK_VX);
                let vy = -between(r, CHUNK_VY);
                let life = between(r, CHUNK_LIFE);
                let a = r.range(0.0, TAU);
                let va = r.range(-16.0, 16.0);
                let sz = r.int(CHUNK_SIZE[0], CHUNK_SIZE[1]);
                self.bits.add(Bit { kind: B::CHUNK, x, y: -2.0, vx, vy, g: CHUNK_PHYS.0, drag: CHUNK_PHYS.1, bounce: CHUNK_PHYS.2, life, a, va, s: sz, ..Bit::default() });
                self.dusted.push(false);
            }
            for _ in 0..o.num("grit") as i64 {
                let a = -PI / 2.0 + r.range(-GRIT_AIM, GRIT_AIM);
                let sp = between(r, GRIT_V);
                let x = r.range(-GRIT_X, GRIT_X);
                let life = between(r, GRIT_LIFE);
                let col = r.pick(&[st.light, st.body, st.body, st.shade]);
                let size = if r.chance(0.4) { 2.0 } else { 1.0 };
                self.ps.spawn(P::GRIT, x, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, col, size, 0.0, 0);
            }
            for _ in 0..14 {
                let s = r.sign();
                let x = s * between(r, PUFF_X);
                let y = -between(r, PUFF_Y);
                let vx = s * between(r, PUFF_VX);
                let vy = -between(r, PUFF_VY);
                let life = between(r, PUFF_LIFE);
                let size = between(r, PUFF_SIZE);
                let delay = r.range(0.0, 0.06);
                self.ps.spawn(P::SMOKE, x, y, vx, vy, life, st.dust, size, delay, PF::BIG);
            }
        }
        // the roar: flame shed off the sides, a billowing cap, embers spewed high
        if t > ERUPT && t < GONE && hgt > 4.0 {
            if r.chance(0.9 * k_flames * dt * 60.0) {
                let s = r.sign();
                let y = -r.range(SHED_Y, hgt * SHED_UP);
                let x = s * w * between(r, SHED_X);
                let vx = s * between(r, SHED_VX);
                let vy = -between(r, SHED_VY);
                let life = between(r, SHED_LIFE);
                let size = between(r, SHED_SIZE);
                let flag = if r.chance(0.35) { PF::SMOKES } else { 0 };
                self.ps.spawn(P::FIRE, x, y, vx, vy, life, 0, size, 0.0, flag);
            }
            if r.chance(0.7 * dt * 60.0) {
                let x = r.range(-w, w);
                let y = -hgt + r.range(0.0, CAP_Y);
                let vx = between(r, CAP_VX);
                let vy = -between(r, CAP_VY);
                let life = between(r, CAP_LIFE);
                let size = between(r, CAP_SIZE);
                let flag = if r.chance(0.6) { PF::SMOKES | (if t < FALL - 0.3 { PF::BIG } else { 0 }) } else { 0 };
                self.ps.spawn(P::FIRE, x, y, vx, vy, life, 0, size, 0.0, flag);
            }
            if t < FALL && r.chance(0.5 * k_embers * dt * 60.0) {
                let x = r.range(-w, w) * EMBER_X;
                let vx = between(r, EMBER_VX);
                let vy = -between(r, EMBER_VY);
                let life = between(r, EMBER_LIFE);
                let size = if r.chance(0.2) { 2.0 } else { 1.0 };
                self.ps.spawn(P::EMBER, x, -hgt + EMBER_Y, vx, vy, life, h[3], size, 0.0, 0);
            }
        }
        // the collapse: the falling top breaks into puffs that roll off as smoke
        if t >= FALL && !self.fell {
            self.fell = true;
        }
        if self.fell && t < GONE - 0.1 && r.chance(1.6 * dt * 60.0) {
            let x = r.range(-w - COLLAPSE_X, w + COLLAPSE_X);
            let y = -hgt - between(r, COLLAPSE_Y);
            let vx = between(r, COLLAPSE_VX);
            let vy = -between(r, COLLAPSE_VY);
            let life = between(r, COLLAPSE_LIFE);
            let size = between(r, COLLAPSE_SIZE);
            self.ps.spawn(P::FIRE, x, y, vx, vy, life, 0, size, 0.0, PF::SMOKES);
        }
        // Bits has no room for the JS `dusted` mark: keep it alongside, dropping what update() removes
        let keep: Vec<bool> = self.bits.list.iter().map(|b| b.life - dt > 0.0).collect();
        let mut kk = keep.iter();
        self.dusted.retain(|_| *kk.next().unwrap());
        self.bits.update(dt);
        for (i, b) in self.bits.list.iter().enumerate() {
            if b.rest && !self.dusted[i] {
                self.dusted[i] = true;
                for _ in 0..3 {
                    let x = b.x + r.range(-DUST_X, DUST_X);
                    let vx = r.sign() * between(r, DUST_VX);
                    let vy = -between(r, DUST_VY);
                    let life = between(r, DUST_LIFE);
                    let size = between(r, DUST_SIZE);
                    self.ps.spawn(P::DUST, x, DUST_Y, vx, vy, life, st.dust, size, 0.0, 0);
                }
            }
        }
        self.ps.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        p.glowing(self.floor_glow, |p| self.cracks_draw(p));
        sim_draw(p, &mut self.ps, &self.h, Some(Pass::Back));
        let (t, h, st) = (self.t, &self.h, &self.st);
        let k = (t - ERUPT) / 0.45;
        if k > 0.0 && k < 1.0 {
            band(p, 0.0, 0.5, BAND.0 * ease::out_cubic(k), BAND.1, js::max(1.0, BAND.2 * (1.0 - k)), 1.15 - k, &[st.body, st.light, h[4], h[1]], |g| js::sin(g) < 0.0, false);
        }
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        p.glowing(self.pillar_glow, |p| self.column(p));
        for b in &self.bits.list {
            rock(p, b, &self.st, self.outline);
        }
        sim_draw(p, &mut self.ps, &self.h, Some(Pass::Front));
        let (t, h, st) = (self.t, &self.h, &self.st);
        let k = (t - ERUPT) / 0.45;
        if k > 0.0 && k < 1.0 {
            band(p, 0.0, 0.5, BAND.0 * ease::out_cubic(k), BAND.1, js::max(1.0, BAND.2 * (1.0 - k)), 1.15 - k, &[st.body, st.light, h[4], h[1]], |g| js::sin(g) >= 0.0, k < 0.15);
        }
        // the eruption's white flash at the foot
        let f = (t - ERUPT) / FLASH_LIFE;
        if f > 0.0 && f < 1.0 {
            p.glowing(self.pillar_glow, |p| {
                p.ellipse(0.0, -2.0, FLASH_A.0 * (1.0 - f * 0.3), FLASH_A.1, h[2], 1.0);
                p.ellipse(0.0, -3.0, FLASH_B.0 * (1.0 - f * 0.3), FLASH_B.1, if f < 0.5 { WHITE } else { h[1] }, 1.0);
            });
        }
    }
}
