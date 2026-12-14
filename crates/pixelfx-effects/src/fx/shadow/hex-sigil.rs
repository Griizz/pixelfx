use super::lib_::{puff_reach, ring_fast, PuffLight, Puffs, PuffsOpts, PK};
use pixelfx::core::bounds::{self, halo_reach, reach, rect, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Hex sigil",
        desc: "A burning pen traces a cursed sigil in the air, its glyphs pop in one by one, then it flares white and crumbles into falling embers.",
        tags: &["shadow", "hex", "sigil", "rune", "curse", "magic", "circle", "one-shot"],
        canvas: reach!(extent),
        duration: 4.2,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        // palette: VOID
        options: r##"{ "palette": ["#06040b", "#150c26", "#2a1150", "#461a84", "#6f2cc0", "#9d5cec", "#cfa6ff", "#f6eaff"], "size": 1, "pen_sparks": 1, "pen_embers": 1, "streaks": 1, "glyph_sparks": 4, "flare_sparks": 24, "smoke": 8, "sigil_glow": 1, "pen_glow": 1, "glyphs_glow": 1, "flare_glow": 1, "seed": 7 }"##,
        controls: &[
            Control { key: "size", label: "Sigil size", group: "Sigil", help: "How large the traced sigil is.", kind: ControlKind::Num { min: 0.6, max: 1.3, step: 0.05 } },
            Control::glow("sigil_glow", "Sigil"),
            Control { key: "pen_sparks", label: "Pen sparks", group: "Pen", help: "How many sparks the burning pen spits.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "pen_embers", label: "Pen embers", group: "Pen", help: "How many burning embers drip from the pen.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "streaks", label: "Power streaks", group: "Pen", help: "How many streaks of power race in to the sigil.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control::glow("pen_glow", "Pen"),
            Control { key: "glyph_sparks", label: "Glyph sparks", group: "Glyphs", help: "Sparks as each glyph pops in.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control::glow("glyphs_glow", "Glyphs"),
            Control { key: "flare_sparks", label: "Flare sparks", group: "Flare", help: "Sparks sprayed when the sigil flares white.", kind: ControlKind::Count { min: 0, max: 60 } },
            Control { key: "smoke", label: "Smoke puffs", group: "Flare", help: "Smoke rising as the sigil crumbles.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control::glow("flare_glow", "Flare"),
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

// a range: low and high
type Rg = (f64, f64);
const CY: f64 = -50.0;
const RO: f64 = 28.0;
const RI: f64 = 22.0;
const RC: f64 = 6.0;
const GLYPH: f64 = 1.62;
const FLARE: f64 = 2.6;
const BREAK: f64 = 2.74;

// the pen's sparks and embers (sideways speed, vertical speed, life), the streaks' start distance, the glyphs' pop
// (sparks, ring radius and growth), the flare (sparks: start radius, speed, life, lift; sparkle, ring radius from the
// sigil and growth) and the pen's sparkle
const PEN_SPARK: (f64, Rg, Rg) = (70.0, (-100.0, 20.0), (0.12, 0.35));
const PEN_EMBER: (f64, Rg, Rg) = (12.0, (5.0, 25.0), (0.5, 0.9));
const STREAK_D: Rg = (40.0, 60.0);
const GLYPH_SPARK: (f64, Rg, Rg) = (60.0, (-70.0, 20.0), (0.1, 0.25));
const GLYPH_RING: Rg = (2.0, 4.0);
const FLARE_SPARK: (f64, Rg, Rg, f64) = (13.0, (60.0, 130.0), (0.2, 0.45), 30.0);
const FLARE_SPARKLE: f64 = 18.0;
const FLARE_RING: Rg = (3.0, 12.0);
const PEN_SPARKLE: f64 = 3.0;
// the lit pixels that can sit within one block of the halo's cells: the sigil's strokes, the pen's sparkle and a pen
// spark's, a streak's, the glyphs, a glyph spark's, the flare's ring and a flare spark's
const SIGIL_PX: f64 = 600.0;
const PEN_PX: f64 = 30.0;
const PEN_SPARK_PX: f64 = 60.0;
const STREAK_PX: f64 = 40.0;
const GLYPHS_PX: f64 = 160.0;
const GLYPH_SPARK_PX: f64 = 3.0;
const FLARE_PX: f64 = 500.0;
const FLARE_SPARK_PX: f64 = 3.0;
// the crumble: the shards (sideways speed, vertical speed, gravity, drag, bounce, size), the embers they drip
// (sideways speed, rise, life), the glyphs' soot (sideways speed, rise, life, size) and the smoke (spread, sideways
// speed, rise, life, size, delay)
const SHARD: (f64, Rg, Rg, f64, f64, Rg) = (8.0, (-12.0, 6.0), (0.22, 0.45), 0.6, 0.25, (2.5, 3.5));
const CRUMBLE_EMBER: (f64, Rg, Rg) = (10.0, (10.0, 40.0), (0.6, 1.1));
const GLYPH_SOOT: (f64, Rg, Rg, Rg) = (6.0, (8.0, 18.0), (0.7, 1.1), (3.0, 5.0));
const SMOKE: (f64, f64, Rg, Rg, Rg, f64) = (20.0, 8.0, (6.0, 16.0), (0.8, 1.2), (3.0, 6.0), 0.15);

// the sigil's strokes (a box round the outer ring, which holds every point of them), its glyphs on the ring between
// the two, the pen's sparks and embers, the streaks, the flare, the crumble, and the light they throw
fn extent(o: &Opts) -> Extent {
    let s = o.num("size");
    let ring = rect([-RO * s, RO * s], [CY - RO * s, CY + RO * s]);
    let rr = (RO + RI) / 2.0 * s + 3.0;
    let glyphs = rect([-rr, rr], [CY - rr, CY + rr]);
    let sigil = ring.grow(1.0).union(glyphs.grow(1.0)).union(ring.grow(PEN_SPARKLE + 1.0 + 3.0));
    let glyph = glyphs.grow(GLYPH_RING.0 + GLYPH_RING.1 + 1.0);
    let at = |b: Extent, vx: f64, vy: (f64, f64), life: f64| Fly::over([-b.l, b.r], [-b.t, b.b], [-vx, vx], [vy.0, vy.1], life);
    let pen = bounds::spark(&at(ring, PEN_SPARK.0, PEN_SPARK.1, PEN_SPARK.2.1), 0.0).union(bounds::ember(&at(ring, PEN_EMBER.0, PEN_EMBER.1, PEN_EMBER.2.1), 1.0));
    let glyph_sparks = bounds::spark(&at(glyphs, GLYPH_SPARK.0, GLYPH_SPARK.1, GLYPH_SPARK.2.1), 0.0);
    let streaks = reach(0.0, CY, STREAK_D.1 + 4.0);
    let flare = Extent::point(0.0, CY).grow(FLARE_SPARKLE + 4.0).union(Extent::point(0.0, CY).grow(RO * s + FLARE_RING.0 + FLARE_RING.1 + 2.0));
    let spray = Fly::over([-FLARE_SPARK.0, FLARE_SPARK.0], [CY - FLARE_SPARK.0, CY + FLARE_SPARK.0], [0.0; 2], [0.0; 2], (FLARE_SPARK.2).1).polar([0.0, TAU], [(FLARE_SPARK.1).0, (FLARE_SPARK.1).1]).push([0.0; 2], [-FLARE_SPARK.3; 2]);
    let shards = bounds::shard(&at(ring, SHARD.0, SHARD.1, 1.2), (SHARD.2).1, SHARD.3, SHARD.4, (SHARD.5).1);
    let drips = bounds::ember(&at(ring, CRUMBLE_EMBER.0, (-(CRUMBLE_EMBER.1).1, -(CRUMBLE_EMBER.1).0), (CRUMBLE_EMBER.2).1), 1.0);
    let soot = puff_reach(PK::SOOT, &at(glyphs, GLYPH_SOOT.0, (-(GLYPH_SOOT.1).1, -(GLYPH_SOOT.1).0), (GLYPH_SOOT.2).1), (GLYPH_SOOT.3).1);
    let smoke = puff_reach(PK::SOOT, &Fly::over([-SMOKE.0, SMOKE.0], [CY - SMOKE.0, CY + SMOKE.0], [-SMOKE.1, SMOKE.1], [-(SMOKE.2).1, -(SMOKE.2).0], (SMOKE.3).1 + SMOKE.5), (SMOKE.4).1);
    let flare_sparks = bounds::spark(&spray, 0.0);
    let (sg, pg, gg, fg) = (o.num("sigil_glow"), o.num("pen_glow"), o.num("glyphs_glow"), o.num("flare_glow"));
    let lit_by = halo_reach(ring, SIGIL_PX, sg)
        .union(halo_reach(ring.grow(PEN_SPARKLE + 1.0), PEN_PX, pg))
        .union(halo_reach(pen, PEN_SPARK_PX * o.num("pen_sparks"), pg))
        .union(halo_reach(streaks, STREAK_PX * o.num("streaks"), pg))
        .union(halo_reach(glyph, GLYPHS_PX + GLYPH_SPARK_PX * o.num("glyph_sparks"), gg))
        .union(halo_reach(glyph_sparks, GLYPH_SPARK_PX * o.num("glyph_sparks"), gg))
        .union(halo_reach(flare, FLARE_PX, fg))
        .union(halo_reach(flare_sparks, FLARE_SPARK_PX * o.num("flare_sparks"), fg))
        .union(halo_reach(drips, 2.0, fg));
    sigil.union(glyph).union(pen).union(glyph_sparks).union(streaks).union(flare).union(flare_sparks).union(shards).union(drips).union(soot).union(smoke).union(lit_by)
}

#[derive(Clone, Copy)]
struct SPt {
    x: f64,
    y: f64,
    t: f64,
}

fn circle(r: f64, a0: f64) -> Vec<[f64; 2]> {
    let n = (r * TAU).ceil();
    (0..=(n as usize))
        .map(|i| {
            let i = i as f64;
            [js::cos(a0 + (i / n) * TAU) * r, CY + js::sin(a0 + (i / n) * TAU) * r]
        })
        .collect()
}

// the strokes, in the order the pen draws them, as points with the moment the pen passes each
fn strokes(s: f64) -> (Vec<SPt>, f64) {
    let mut paths: Vec<Vec<[f64; 2]>> = Vec::new();
    paths.push(circle(RO * s, -PI / 2.0));
    // a seven-pointed star, drawn in one stroke, three points round each time
    let mut star = Vec::new();
    for i in 0..=7 {
        let a = -PI / 2.0 + ((i * 3) % 7) as f64 * (TAU / 7.0);
        star.push([js::cos(a) * RI * s, CY + js::sin(a) * RI * s]);
    }
    paths.push(star);
    paths.push(circle(RI * s, -PI / 2.0));
    paths.push(circle(RC * s, PI / 2.0));
    paths.push(vec![[0.0, CY - 3.5], [2.0, CY], [0.0, CY + 3.5], [-2.0, CY], [0.0, CY - 3.5]]);
    // sample every half pixel, timing the pen along it
    let mut pts = Vec::new();
    let speeds = [420.0, 700.0, 550.0, 380.0, 300.0];
    let mut t = 0.12;
    for (k, path) in paths.iter().enumerate() {
        for i in 1..path.len() {
            let [x0, y0] = path[i - 1];
            let [x1, y1] = path[i];
            let l = js::hypot(x1 - x0, y1 - y0);
            let mut d = 0.0;
            while d < l {
                pts.push(SPt { x: x0 + ((x1 - x0) * d) / l, y: y0 + ((y1 - y0) * d) / l, t: t + d / speeds[k] });
                d += 0.5;
            }
            t += l / speeds[k];
        }
        t += 0.04;
    }
    (pts, t)
}

struct Glyph {
    x: f64,
    y: f64,
    segs: Vec<[[f64; 2]; 2]>,
    t: f64,
    popped: bool,
}

// seven small glyphs of our own: a spine and two or three branches on a 3x3 grid of nodes
fn glyphs(seed: f64, size: f64) -> Vec<Glyph> {
    (0..7)
        .map(|i| {
            let r = rng!(seed, i, 31);
            let mut segs = vec![[[1.0, 0.0], [1.0, 2.0]]];
            let mut k = 0.0;
            loop {
                let lim = 2.0 + if r.next() < 0.5 { 1.0 } else { 0.0 };
                if !(k < lim) {
                    break;
                }
                let a = [r.int(0.0, 2.0), r.int(0.0, 2.0)];
                let b0 = js::max(0.0, js::min(2.0, a[0] + r.int(-1.0, 1.0)));
                let b1 = js::max(0.0, js::min(2.0, a[1] + r.int(-1.0, 1.0)));
                let b = [b0, b1];
                if a[0] != b[0] || a[1] != b[1] {
                    segs.push([a, b]);
                }
                k += 1.0;
            }
            let ang = -PI / 2.0 + (i as f64 * TAU) / 7.0 + PI / 7.0;
            let rr = ((RO + RI) / 2.0) * size;
            Glyph { x: js::cos(ang) * rr, y: CY + js::sin(ang) * rr, segs, t: GLYPH + i as f64 * 0.07, popped: false }
        })
        .collect()
}

struct HexSigil {
    c: Vec<u32>,
    r: Rng,
    pts: Vec<SPt>,
    end: f64,
    g: Vec<Glyph>,
    ps: Particles,
    glyph_ps: Particles,
    flare_ps: Particles,
    embers: Particles,
    puffs: Puffs,
    bits: Bits,
    t: f64,
    pi: usize,
    flared: bool,
    broke: bool,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let size = o.num("size");
    let (pts, end) = strokes(size);
    let g = glyphs(o.num("seed"), size);
    // the pen's sparks and streaks, the glyphs' sparks and the flare's each throw the light of their own group
    let spark_sys = || Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![WHITE, c[7], c[6], c[5]]), ..Default::default() });
    let (ps, glyph_ps, flare_ps) = (spark_sys(), spark_sys(), spark_sys());
    let embers = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![c[7], c[6], c[5], c[4]]), ..Default::default() });
    let puffs = Puffs::new(PuffsOpts {
        rng: r.clone(),
        flame: vec![WHITE, c[7], c[6], c[5], c[4], c[3], c[2], c[1], c[0]],
        soot: vec![mix(c[3], c[2], 0.5), mix(c[2], c[1], 0.5)],
        cap: mix(c[4], c[2], 0.5),
        rim: vec![c[6], c[5], c[4]],
        floor: Some(Box::new(|_| 0.0)),
    });
    let bits = Bits::new(BitsOpts { ground: Some(Box::new(|_| 0.0)) });
    Box::new(HexSigil { c, r, pts, end, g, ps, glyph_ps, flare_ps, embers, puffs, bits, t: 0.0, pi: 0, flared: false, broke: false })
}

impl HexSigil {
    fn pen(&self) -> SPt {
        self.pts[std::cmp::min(self.pts.len() - 1, self.pi)]
    }
}

impl Sim for HexSigil {
    fn update(&mut self, dt: f64, o: &Opts) {
        self.t += dt;
        let t = self.t;
        let c = self.c.clone();
        let r = self.r.clone();
        let (pen_sparks, pen_embers, streaks) = (o.num("pen_sparks"), o.num("pen_embers"), o.num("streaks"));
        // the pen: it spits sparks and drips burning embers as it writes
        while self.pi < self.pts.len() - 1 && self.pts[self.pi + 1].t <= t {
            self.pi += 1;
        }
        if t > 0.12 && t < self.end {
            let q = self.pen();
            if r.chance(dt * 70.0 * pen_sparks) {
                let vx = r.range(-PEN_SPARK.0, PEN_SPARK.0);
                let vy = r.range(PEN_SPARK.1.0, PEN_SPARK.1.1);
                let life = r.range(PEN_SPARK.2.0, PEN_SPARK.2.1);
                self.ps.spawn(P::SPARK, q.x, q.y, vx, vy, life, WHITE, 1.0, 0.0, 0);
            }
            if r.chance(dt * 10.0 * pen_embers) {
                let vx = r.range(-PEN_EMBER.0, PEN_EMBER.0);
                let vy = r.range(PEN_EMBER.1.0, PEN_EMBER.1.1);
                let life = r.range(PEN_EMBER.2.0, PEN_EMBER.2.1);
                self.embers.spawn(P::EMBER, q.x, q.y, vx, vy, life, WHITE, 1.0, 0.0, 0);
            }
        }
        // power drawn into the sigil while it's written and held: streaks racing in to its heart
        if t > 0.2 && t < FLARE - 0.05 && r.chance(dt * (8.0 + 14.0 * smooth(0.2, FLARE, t)) * streaks) {
            let a = r.range(0.0, TAU);
            let d0 = r.range(STREAK_D.0, STREAK_D.1);
            let tt = r.range(0.22, 0.32);
            let v = (d0 * 3.0) / (js::exp(3.0 * tt) - 1.0);
            let col = if r.chance(0.5) { c[7] } else { c[6] };
            self.ps.spawn(P::STREAK, js::cos(a) * d0, CY + js::sin(a) * d0, -js::cos(a) * v, -js::sin(a) * v, tt, col, 1.0, 0.0, 0);
        }
        for g in self.g.iter_mut() {
            if !g.popped && t >= g.t {
                g.popped = true;
                for _ in 0..o.num("glyph_sparks") as usize {
                    let vx = r.range(-GLYPH_SPARK.0, GLYPH_SPARK.0);
                    let vy = r.range(GLYPH_SPARK.1.0, GLYPH_SPARK.1.1);
                    let life = r.range(GLYPH_SPARK.2.0, GLYPH_SPARK.2.1);
                    self.glyph_ps.spawn(P::SPARK, g.x, g.y, vx, vy, life, WHITE, 1.0, 0.0, 0);
                }
            }
        }
        if t >= FLARE && !self.flared {
            self.flared = true;
            for _ in 0..o.num("flare_sparks") as usize {
                let a = r.range(0.0, TAU);
                let sp = r.range(FLARE_SPARK.1.0, FLARE_SPARK.1.1);
                let life = r.range(FLARE_SPARK.2.0, FLARE_SPARK.2.1);
                self.flare_ps.spawn(P::SPARK, js::cos(a) * FLARE_SPARK.0, CY + js::sin(a) * FLARE_SPARK.0, js::cos(a) * sp, js::sin(a) * sp - FLARE_SPARK.3, life, WHITE, 1.0, 0.0, 0);
            }
        }
        if t >= BREAK && !self.broke {
            // it crumbles: every stroke breaks into burning fragments that tumble down and bounce
            self.broke = true;
            let mut i = 0;
            while i < self.pts.len() - 1 {
                let q = self.pts[i];
                let n = self.pts[i + 1];
                let a = js::atan2(n.y - q.y, n.x - q.x);
                self.bits.add(Bit {
                    kind: B::SHARD,
                    x: q.x,
                    y: q.y,
                    vx: r.range(-SHARD.0, SHARD.0),
                    vy: r.range(SHARD.1.0, SHARD.1.1),
                    g: r.range(SHARD.2.0, SHARD.2.1),
                    drag: SHARD.3,
                    bounce: SHARD.4,
                    life: r.range(0.8, 1.2),
                    a,
                    va: r.range(-3.0, 3.0),
                    s: r.range(SHARD.5.0, SHARD.5.1),
                    c: r.pick(&[c[7], c[6], c[6], c[5]]),
                    ..Bit::default()
                });
                if i % 27 == 0 {
                    let vx = r.range(-CRUMBLE_EMBER.0, CRUMBLE_EMBER.0);
                    let vy = -r.range(CRUMBLE_EMBER.1.0, CRUMBLE_EMBER.1.1);
                    let life = r.range(CRUMBLE_EMBER.2.0, CRUMBLE_EMBER.2.1);
                    self.embers.spawn(P::EMBER, q.x, q.y, vx, vy, life, WHITE, 1.0, 0.0, 0);
                }
                i += 7;
            }
            for g in &self.g {
                let vx = r.range(-GLYPH_SOOT.0, GLYPH_SOOT.0);
                let vy = -r.range(GLYPH_SOOT.1.0, GLYPH_SOOT.1.1);
                let life = r.range(GLYPH_SOOT.2.0, GLYPH_SOOT.2.1);
                let size = r.range(GLYPH_SOOT.3.0, GLYPH_SOOT.3.1);
                self.puffs.spawn(PK::SOOT, g.x, g.y, vx, vy, life, size, 0.0, false);
            }
            for _ in 0..o.num("smoke") as usize {
                let x = r.range(-SMOKE.0, SMOKE.0);
                let y = CY + r.range(-SMOKE.0, SMOKE.0);
                let vx = r.range(-SMOKE.1, SMOKE.1);
                let vy = -r.range(SMOKE.2.0, SMOKE.2.1);
                let life = r.range(SMOKE.3.0, SMOKE.3.1);
                let size = r.range(SMOKE.4.0, SMOKE.4.1);
                let delay = r.range(0.0, SMOKE.5);
                self.puffs.spawn(PK::SOOT, x, y, vx, vy, life, size, delay, false);
            }
        }
        self.bits.update(dt);
        self.ps.update(dt);
        self.glyph_ps.update(dt);
        self.flare_ps.update(dt);
        self.embers.update(dt);
        self.puffs.update(dt);
        // the embers are the pen's until the sigil crumbles, then the flare's
        let (pg, gg, fg) = (o.num("pen_glow"), o.num("glyphs_glow"), o.num("flare_glow"));
        self.ps.glow[P::SPARK as usize] = pg;
        self.ps.glow[P::STREAK as usize] = pg;
        self.glyph_ps.glow[P::SPARK as usize] = gg;
        self.flare_ps.glow[P::SPARK as usize] = fg;
        self.embers.glow[P::EMBER as usize] = if self.broke { fg } else { pg };
    }

    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        p.on(Layer::Front);
        self.puffs.draw(p, PK::SOOT, Some(PuffLight { x: 0.0, y: CY, k: if self.broke { 0.3 } else { 0.0 }, reach: 50.0 }));
    }

    fn draw(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let (c, t) = (&self.c, self.t);
        if !self.broke {
            // the traced lines
            let hold = if t > self.end { 0.5 + 0.5 * js::sin((t - self.end) * 9.0) } else { 0.0 };
            let white = t >= FLARE;
            p.glowing(o.num("sigil_glow"), |p| {
                for q in &self.pts {
                    if q.t > t {
                        break;
                    }
                    let age = t - q.t;
                    p.px(
                        q.x,
                        q.y,
                        if white || age < 0.05 {
                            WHITE
                        } else if age < 0.15 {
                            c[7]
                        } else if age < 0.35 || hold > 0.75 {
                            c[6]
                        } else {
                            c[5]
                        },
                    );
                }
            });
            // glyphs: each pops in white and settles
            p.glowing(o.num("glyphs_glow"), |p| {
                for g in &self.g {
                    if t < g.t {
                        continue;
                    }
                    let age = t - g.t;
                    let col = if white || age < 0.06 {
                        WHITE
                    } else if age < 0.2 || hold > 0.75 {
                        c[7]
                    } else {
                        c[6]
                    };
                    for [a, b] in &g.segs {
                        p.line(g.x - 2.0 + a[0] * 2.0, g.y - 2.0 + a[1] * 2.0, g.x - 2.0 + b[0] * 2.0, g.y - 2.0 + b[1] * 2.0, col, 1.0);
                    }
                    if age < 0.18 {
                        ring_fast(p, g.x, g.y, GLYPH_RING.0 + GLYPH_RING.1 * (age / 0.18), 1.0, if age < 0.09 { c[7] } else { c[5] }, 1.0);
                    }
                }
            });
            // the pen: a white-hot point with a little cross of light
            if t > 0.12 && t < self.end + 0.05 {
                let q = self.pen();
                p.glowing(o.num("pen_glow"), |p| sparkle(p, q.x, q.y, PEN_SPARKLE + js::sin(t * 60.0), c[7], c[6], 0.0));
            }
        }
        // the flare: a burst ring as it goes white
        let fu = (t - FLARE) / 0.35;
        let bu = (t - FLARE) / 0.22;
        p.glowing(o.num("flare_glow"), |p| {
            if bu > 0.0 && bu < 1.0 {
                sparkle(p, 0.0, CY, FLARE_SPARKLE * (1.0 - bu), c[7], c[5], 0.0);
            }
            if fu > 0.0 && fu < 1.0 {
                ring_fast(p, 0.0, CY, RO * o.num("size") + FLARE_RING.0 + FLARE_RING.1 * ease::out_cubic(fu), js::max(1.0, 3.0 * (1.0 - fu)), if fu < 0.4 { WHITE } else if fu < 0.7 { c[6] } else { c[4] }, 1.0);
            }
        });
        self.bits.draw(p);
        self.puffs.draw(p, PK::FLAME, None);
        p.glowing(1.0, |p| {
            self.ps.draw(p, None);
            self.glyph_ps.draw(p, None);
            self.flare_ps.draw(p, None);
            self.embers.draw(p, None);
        });
    }
}
