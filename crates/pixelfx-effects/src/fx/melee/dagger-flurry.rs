// The crescent, trace, glint and spark recipe is adapted from Sprite Fusion's open-source slash
// (https://www.spritefusion.com/pixel-art-vfx/slash), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{band, between, heading, shavings, shavings_reach, slash, slash_end, slash_over, slash_reach, sliver, sparkle_over, xs, ys, Span, Swing, Travel, OUT_BACK_PEAK, SLASH_END_IN};
use pixelfx::core::bounds::{self, halo_reach, ray_reach, sweep, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Dagger flurry",
        desc: "A flurry of small quick crescents at every angle in front of the fighter, each with a flick of sparks, finished by one big cut that glints and bursts.",
        tags: &["melee", "slash", "dagger", "combo", "flurry", "fast", "combat", "directional", "one-shot"],
        canvas: reach!(extent),
        duration: 0.95,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#1b1630", "#3a2f63", "#6150a3", "#9480d8", "#c7b8f5", "#efe9ff", "#ffffff"],
            "sparks": ["#ffffff", "#efe9ff", "#c7b8f5", "#9480d8"],
            "cut_size": 1,
            "cut_thick": 1,
            "big_r": 30,
            "big_w": 11,
            "cut_sparks": 3,
            "shavings": 4,
            "big_sparks": 12,
            "big_shavings": 14,
            "stars": 5,
            "quick_cuts_glow": 1,
            "finisher_glow": 1,
            "seed": 12
        }"##,
        controls: &[
            Control { key: "cut_size", label: "Quick-cut size", group: "Quick cuts", help: "How large the six small crescents are.", kind: ControlKind::Num { min: 0.6, max: 1.4, step: 0.05 } },
            Control { key: "cut_thick", label: "Quick-cut thickness", group: "Quick cuts", help: "How thick the small crescents are.", kind: ControlKind::Num { min: 0.6, max: 1.5, step: 0.05 } },
            Control { key: "cut_sparks", label: "Quick-cut sparks", group: "Quick cuts", help: "Sparks flicked off each small cut.", kind: ControlKind::Count { min: 1, max: 8 } },
            Control { key: "shavings", label: "Quick-cut shavings", group: "Quick cuts", help: "Shavings flung off each small cut.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control::glow("quick_cuts_glow", "Quick cuts"),
            Control { key: "big_r", label: "Finisher radius", group: "Finisher", help: "How wide the final cut's curve is, in pixels.", kind: ControlKind::Num { min: 20.0, max: 36.0, step: 1.0 } },
            Control { key: "big_w", label: "Finisher thickness", group: "Finisher", help: "How thick the final crescent is.", kind: ControlKind::Num { min: 6.0, max: 16.0, step: 0.5 } },
            Control { key: "big_sparks", label: "Finisher sparks", group: "Finisher", help: "Sparks bursting off the final cut.", kind: ControlKind::Count { min: 1, max: 24 } },
            Control { key: "big_shavings", label: "Finisher shavings", group: "Finisher", help: "Shavings flung off the final cut.", kind: ControlKind::Count { min: 0, max: 28 } },
            Control { key: "stars", label: "Finisher stars", group: "Finisher", help: "Twinkles left hanging where the finisher lands.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control::glow("finisher_glow", "Finisher"),
            Control { key: "palette", label: "Blade colours", group: "Colour", help: "Ramp for the crescents, dark to light.", kind: ControlKind::Palette },
            Control { key: "sparks", label: "Spark colours", group: "Colour", help: "Colours of the flung sparks.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let base = pose! { ..READY, weapon: "dagger", offWeapon: "dagger", sa: -0.5, sb: -0.9, crouch: 4, lean: 3, ffx: 11, fbx: -9, fx: 12, fy: -24, bx: 9, by: -24 };
    // a stab with one hand while the other comes back to the chest; the shoulders turn into each one
    let near = |fx: f64, fy: f64, sa: f64, x: f64, ghost: bool| {
        let mut p = pose! { ..base, fx: fx, fy: fy, sa: sa, bx: 4, by: -24, sb: -1, x: x };
        if ghost {
            p = pose! { ..p, ghost: 1 };
        }
        p
    };
    let far = |bx: f64, by: f64, sb: f64, x: f64| pose! { ..base, bx: bx, by: by, sb: sb, fx: 1, fy: -23, sa: -1, x: x };
    Act {
        targets: vec![TargetDef { x: Some(60.0) }],
        poses: Some(vec![
            key(-0.4, pose! { ..base, x: -4 }),
            key(-0.14, pose! { ..base, x: -6, lean: -2, crouch: 5, fx: 2, fy: -22, sa: -1.2, bx: 2, by: -26, sb: -1.5 }),
            key(-0.03, pose! { ..base, x: -6, lean: -3, crouch: 6, fx: 1, fy: -21, sa: -1.2, bx: 1, by: -25, sb: -1.5 }),
            key_how(0.0, near(20.0, -31.0, -0.5, 2.0, true), "snap"),
            key_how(0.055, far(21.0, -23.0, 0.5, 3.0), "snap"),
            key_how(0.11, near(18.0, -36.0, -1.0, 4.0, false), "snap"),
            key_how(0.165, far(22.0, -31.0, -0.6, 5.0), "snap"),
            key_how(0.22, near(20.0, -22.0, 0.2, 5.0, false), "snap"),
            key_how(0.275, far(21.0, -27.0, 0.05, 6.0), "snap"),
            key_how(0.33, pose! { ..base, x: 4, lean: -3, crouch: 5, fx: -1, fy: -33, sa: -2.5, bx: 2, by: -23, sb: -1.2 }, "snap"),
            key_how(0.37, pose! { ..base, x: 7, lean: 2, crouch: 4, fx: 16, fy: -34, sa: -1, bx: -7, by: -24, sb: -2.4, ghost: 1 }, "snap"),
            key_how(0.43, pose! { ..base, x: 9, lean: 6, crouch: 6, fx: 22, fy: -23, sa: 0.15, bx: -9, by: -24, sb: -2.6, ffx: 13, fbx: -10, toeB: true }, "snap"),
            key(0.68, pose! { ..base, x: 9, lean: 5, crouch: 5, fx: 21, fy: -22, sa: 0.2, bx: -8, by: -24, sb: -2.6 }),
            key(1.05, pose! { ..base, x: -4 }),
        ]),
        hits: vec![
            Hit { t: 0.05, stop: Some(0.015), push: Some(0.5), straw: Some(3.0), flash: Some(0.02), ..Hit::DEFAULT },
            Hit { t: 0.105, stop: Some(0.015), push: Some(-0.3), straw: Some(3.0), flash: Some(0.02), ..Hit::DEFAULT },
            Hit { t: 0.16, stop: Some(0.015), push: Some(0.5), straw: Some(3.0), flash: Some(0.02), ..Hit::DEFAULT },
            Hit { t: 0.215, stop: Some(0.015), push: Some(-0.3), straw: Some(3.0), flash: Some(0.02), ..Hit::DEFAULT },
            Hit { t: 0.27, stop: Some(0.015), push: Some(0.5), straw: Some(3.0), flash: Some(0.02), ..Hit::DEFAULT },
            Hit { t: 0.325, stop: Some(0.015), push: Some(-0.3), straw: Some(3.0), flash: Some(0.02), ..Hit::DEFAULT },
            Hit { t: 0.42, stop: Some(0.12), shake: Some(0.18), amp: Some(2.0), push: Some(2.6), straw: Some(16.0), ..Hit::DEFAULT },
        ],
        dust: vec![Dust { t: 0.43, x: 20.0, n: Some(7.0), dir: Some(1.0), c: None }, Dust { t: 0.0, x: -6.0, n: Some(3.0), dir: Some(-1.0), c: None }],
        ..Act::DEFAULT
    }
}

const EVERY: f64 = 0.055;
// small cuts: where, how they're turned, which way they go
const CUTS: [[f64; 4]; 6] = [[21.0, -27.0, -0.5, 1.0], [33.0, -16.0, 0.9, -1.0], [26.0, -38.0, 2.4, 1.0], [37.0, -30.0, -1.8, -1.0], [19.0, -17.0, 0.2, 1.0], [30.0, -24.0, 1.4, -1.0]];
// what each small cut picks at random: radius, how flat, where it starts, how far it sweeps, how thick
const CUT_R: Span = [12.0, 15.0];
const CUT_SY: Span = [0.55, 0.75];
const CUT_A0: Span = [-2.8, -2.2];
const CUT_SPAN: Span = [2.3, 2.8];
const CUT_W: Span = [5.2, 6.4];
// the finisher: its middle, how flat it is, its lift into a cone, its turn, where it starts and how far it sweeps
const BIG_AT: [f64; 2] = [24.0, -26.0];
const BIG_SY: f64 = 0.36;
const BIG_K: f64 = 0.24;
const BIG_ROT: f64 = 0.12;
const BIG_A0: f64 = 3.0;
const BIG_SPAN: f64 = 2.85;
// at a small cut's end and at the finisher's: the sparks' aim spread and speed and life, the glint's arm
const SPARK_AIM: f64 = 0.5;
const SPARK_V: [Span; 2] = [[100.0, 220.0], [100.0, 340.0]];
const SPARK_LIFE: [Span; 2] = [[0.1, 0.22], [0.1, 0.35]];
const GLINT: [f64; 2] = [4.0, 10.0];
// the emitting pixels that can sit within one block of the halo's cells: the quick cuts', the finisher's, a spark's
// line, a shaving's mote, a star
const QUICK_PX: f64 = 250.0;
const BIG_PX: f64 = 500.0;
const SPARK_PX: f64 = 10.0;
const MOTE_PX: f64 = 4.0;
const STAR_PX: f64 = 8.0;
// the stars left hanging by the finisher: how far from its middle, life, size, delay
const STAR_AT: [f64; 2] = [22.0, 14.0];
const STAR_LIFE: Span = [0.2, 0.45];
const STAR_SIZE: Span = [1.0, 2.2];
const STAR_DELAY: Span = [0.05, 0.25];
const STAR_VY: f64 = 4.0;
// the slivers: aim off the finisher's heading (and its spread), radius, speed, arc, and how long they fly
const SLIVER_A: [f64; 4] = [-2.6, -1.5, -0.4, 0.7];
const SLIVER_JIT: f64 = 0.2;
const SLIVER_R: Span = [4.0, 7.0];
const SLIVER_V: Span = [70.0, 110.0];
const SLIVER_ARC: Span = [0.4, 0.7];
const SLIVER_FLY: f64 = 0.12;

struct SliverDef {
    a: f64,
    r: f64,
    v: f64,
    arc: f64,
}

#[derive(Clone, Copy)]
struct Knobs {
    cut_sparks: usize,
    shavings: usize,
    big_sparks: usize,
    big_shavings: usize,
    stars: usize,
    glow: [f64; 2],
}

struct DaggerFlurry {
    c: Vec<u32>,
    rg: Rng,
    ps: Particles,
    big_ps: Particles,
    all: Vec<Swing>,
    ends: Vec<Travel>,
    done: Vec<bool>,
    slivers: Vec<SliverDef>,
    t: f64,
    k: Knobs,
}

fn big_swing(o: &Opts) -> Swing {
    Swing { cx: BIG_AT[0], cy: BIG_AT[1], r: o.num("big_r"), sy: BIG_SY, k: BIG_K, rot: BIG_ROT, a0: BIG_A0, dir: -1.0, span: BIG_SPAN, w: o.num("big_w"), ..Swing::DEFAULT }
}

// the six small cuts (each over every radius, flatness, start and sweep it may take), the finisher, their sparks,
// shavings, the glints, the stars and the slivers, and the light they throw
fn extent(o: &Opts) -> Extent {
    let on = |key: &str| o.num(key) > 0.0;
    let (size, thick) = (o.num("cut_size"), o.num("cut_thick"));
    let (r, w) = ([CUT_R[0] * size, CUT_R[1] * size], [CUT_W[0] * thick, CUT_W[1] * thick]);
    let (mut e, mut quick, mut quick_bits) = (Extent::ZERO, Extent::ZERO, Extent::ZERO);
    for [x, y, rot, dir] in CUTS {
        for sy in CUT_SY {
            let a0 = if dir > 0.0 { CUT_A0[0] } else { CUT_A0[1] };
            let s = Swing { cx: x, cy: y, r: r[1], sy, rot, a0, dir, span: CUT_A0[1] - CUT_A0[0] + CUT_SPAN[1], w: w[1], ..Swing::DEFAULT };
            quick = quick.union(slash_over(&s, r[0]));
            let to = [CUT_SPAN[0], s.span];
            let end = band(&s, to, [r[0] - SLASH_END_IN * w[1], r[1]]);
            let aim = heading(&s, to);
            quick = quick.union(sparkle_over(end, GLINT[0] * OUT_BACK_PEAK));
            if on("cut_sparks") {
                quick_bits = quick_bits.union(super::lib_::spark_reach(xs(end), ys(end), [aim[0] - SPARK_AIM, aim[1] + SPARK_AIM], SPARK_V[0], [0.0; 2], SPARK_LIFE[0][1]));
            }
            if on("shavings") {
                quick_bits = quick_bits.union(shavings_reach(&s, r[0], 0.3));
            }
        }
    }
    e = e.union(quick).union(halo_reach(quick, QUICK_PX, o.num("quick_cuts_glow")));
    let px = 3.0 * (SPARK_PX * o.num("cut_sparks") + MOTE_PX * o.num("shavings"));
    e = e.union(quick_bits).union(halo_reach(quick_bits, px, o.num("quick_cuts_glow")));
    let big = big_swing(o);
    let (r, w) = (big.r, big.w);
    let mut fin = slash_reach(&big);
    let mut fin_bits = Extent::ZERO;
    let end = band(&big, [big.span; 2], [r - SLASH_END_IN * w; 2]);
    let aim = heading(&Swing { r: r - SLASH_END_IN * w, ..big.clone() }, [big.span; 2]);
    fin = fin.union(sparkle_over(end, GLINT[1] * OUT_BACK_PEAK));
    let mut px = 0.0;
    if on("big_sparks") {
        px += SPARK_PX * o.num("big_sparks");
        fin_bits = fin_bits.union(super::lib_::spark_reach(xs(end), ys(end), [aim[0] - SPARK_AIM, aim[1] + SPARK_AIM], SPARK_V[1], [0.0; 2], SPARK_LIFE[1][1]));
    }
    if on("big_shavings") {
        px += MOTE_PX * o.num("big_shavings");
        fin_bits = fin_bits.union(shavings_reach(&big, r, 0.3));
    }
    if on("stars") {
        let f = Fly::over([BIG_AT[0] - STAR_AT[0], BIG_AT[0] + STAR_AT[0]], [BIG_AT[1] - STAR_AT[1], BIG_AT[1] + STAR_AT[1]], [0.0; 2], [-STAR_VY; 2], STAR_LIFE[1]);
        px += STAR_PX * o.num("stars");
        fin_bits = fin_bits.union(bounds::twinkle(&f, STAR_SIZE[1]));
    }
    let a = [SLIVER_A[0] - SLIVER_JIT + aim[0] - SLIVER_ARC[1] / 2.0, SLIVER_A[3] + SLIVER_JIT + aim[1] + SLIVER_ARC[1] / 2.0];
    let long = SLIVER_R[1] + SLIVER_V[1] * SLIVER_FLY;
    fin = fin.union(sweep(ray_reach(0.0, 0.0, a, long, 1.2), xs(end), ys(end)));
    let fg = o.num("finisher_glow");
    e = e.union(fin).union(halo_reach(fin, BIG_PX, fg));
    e.union(fin_bits).union(halo_reach(fin_bits, px, fg))
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let rg = Rng::new(o.num("seed"));
    let system = |glow: f64| {
        let mut ps = Particles::new(ParticlesOpts { rng: Some(rg.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(o.ramp("sparks")), ..Default::default() });
        for k in [P::SPARK, P::MOTE, P::STAR] {
            ps.glow[k as usize] = glow;
        }
        ps
    };
    let (ps, big_ps) = (system(o.num("quick_cuts_glow")), system(o.num("finisher_glow")));
    let (cut_size, cut_thick) = (o.num("cut_size"), o.num("cut_thick"));
    let mut all: Vec<Swing> = CUTS
        .iter()
        .enumerate()
        .map(|(i, &[x, y, rot, dir])| {
            let r = between(&rg, CUT_R) * cut_size;
            let sy = between(&rg, CUT_SY);
            let a0 = between(&rg, CUT_A0);
            let span = between(&rg, CUT_SPAN);
            let w = between(&rg, CUT_W) * cut_thick;
            Swing { cx: x, cy: y, r, sy, rot, a0, dir, span, w, t0: i as f64 * EVERY, sweep: 0.035, hold: 0.03, trail: 0.13, ramp: c.clone(), ..Swing::DEFAULT }
        })
        .collect();
    // the finisher: one wide flat cut right across the front, left to right
    let big_t0 = all.len() as f64 * EVERY + 0.04;
    all.push(Swing { t0: big_t0, sweep: 0.055, hold: 0.06, trail: 0.24, ramp: c.clone(), ..big_swing(o) });
    let ends: Vec<Travel> = all.iter().map(slash_end).collect();
    let done = vec![false; all.len()];
    let slivers = SLIVER_A
        .iter()
        .map(|&a| {
            let a = a + rg.range(-SLIVER_JIT, SLIVER_JIT);
            let r = between(&rg, SLIVER_R);
            let v = between(&rg, SLIVER_V);
            let arc = between(&rg, SLIVER_ARC);
            SliverDef { a, r, v, arc }
        })
        .collect();
    let k = Knobs {
        cut_sparks: o.num("cut_sparks") as usize,
        shavings: o.num("shavings") as usize,
        big_sparks: o.num("big_sparks") as usize,
        big_shavings: o.num("big_shavings") as usize,
        stars: o.num("stars") as usize,
        glow: [o.num("quick_cuts_glow"), o.num("finisher_glow")],
    };
    Box::new(DaggerFlurry { c, rg, ps, big_ps, all, ends, done, slivers, t: 0.0, k })
}

impl Sim for DaggerFlurry {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let (rg, c, t, k) = (&self.rg, &self.c, self.t, self.k);
        let nb = self.all.len() - 1;
        for i in 0..self.all.len() {
            let s = &self.all[i];
            if self.done[i] || t < s.t0 + s.sweep {
                continue;
            }
            self.done[i] = true;
            let e = self.ends[i];
            let last = i == nb;
            let ps = if last { &mut self.big_ps } else { &mut self.ps };
            for _ in 0..(if last { k.big_sparks } else { k.cut_sparks }) {
                let a = js::atan2(e.dy, e.dx) + rg.range(-SPARK_AIM, SPARK_AIM);
                let sp = between(rg, SPARK_V[last as usize]);
                let life = between(rg, SPARK_LIFE[last as usize]);
                ps.spawn(P::SPARK, e.x, e.y, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
            shavings(ps, rg, s, if last { k.big_shavings } else { k.shavings }, &[c[4], c[5]], 0.3);
            if last {
                for _ in 0..k.stars {
                    let x = s.cx + rg.range(-STAR_AT[0], STAR_AT[0]);
                    let y = s.cy + rg.range(-STAR_AT[1], STAR_AT[1]);
                    let life = between(rg, STAR_LIFE);
                    let col = if rg.chance(0.5) { c[5] } else { WHITE };
                    let size = between(rg, STAR_SIZE);
                    let delay = between(rg, STAR_DELAY);
                    ps.spawn(P::STAR, x, y, 0.0, -STAR_VY, life, col, size, delay, 0);
                }
            }
        }
        self.ps.update(dt);
        self.big_ps.update(dt);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t, k) = (&self.c, self.t, self.k);
        let nb = self.all.len() - 1;
        for (i, s) in self.all.iter().enumerate() {
            p.glowing(k.glow[(i == nb) as usize], |p| slash(p, s, t, 0.0));
        }
        for (i, s) in self.all.iter().enumerate() {
            let e = &self.ends[i];
            let g = t - s.t0 - s.sweep * 0.6;
            let last = i == nb;
            let life = if last { 0.24 } else { 0.12 };
            if g > 0.0 && g < life {
                p.glowing(k.glow[last as usize], |p| sparkle(p, e.x, e.y, GLINT[last as usize] * ease::out_back(js::min(1.0, g / 0.04)) * (1.0 - g / life), c[5], c[3], 0.0));
            }
        }
        // the finisher throws slivers off its end
        let big = &self.all[nb];
        let q = t - big.t0 - big.sweep;
        if q > 0.02 && q < 0.14 {
            let k_ = (q - 0.02) / 0.12;
            let e = &self.ends[nb];
            p.glowing(k.glow[1], |p| {
                for s in &self.slivers {
                    sliver(p, e.x, e.y, s.a + js::atan2(e.dy, e.dx), s.r + s.v * (q - 0.02), s.arc * (1.0 - 0.4 * k_), if k_ < 0.4 { c[6] } else if k_ < 0.7 { c[5] } else { c[4] }, 1.0 - k_);
                }
            });
        }
        p.glowing(1.0, |p| self.ps.draw(p, None));
        p.glowing(1.0, |p| self.big_ps.draw(p, None));
    }
}
