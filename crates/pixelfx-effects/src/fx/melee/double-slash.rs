// The crescent, trace, glint and spark recipe is adapted from Sprite Fusion's open-source slash
// (https://www.spritefusion.com/pixel-art-vfx/slash), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{band, between, heading, shavings, shavings_reach, slash, slash_end, slash_reach, sliver, sparkle_over, through, xs, ys, Span, Swing, Travel, OUT_BACK_PEAK, SLASH_END_IN};
use pixelfx::core::bounds::{self, halo_reach, ray_reach, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Double slash",
        desc: "A down cut, then an up cut that crosses it: the moment the X closes both strokes flash white, the crossing bursts with light and sparks, and a dotted X lingers.",
        tags: &["melee", "slash", "combo", "sword", "cross", "combat", "directional", "one-shot"],
        canvas: reach!(extent),
        duration: 0.8,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#2a0a22", "#5e1238", "#a01f4e", "#e0386a", "#ff86a6", "#ffd2dd", "#ffffff"],
            "sparks": ["#fff3a6", "#ffe26b", "#ff8a2a", "#f2561d"],
            "radius": 62,
            "thick": 1,
            "arc": 1,
            "shavings": 10,
            "cut_sparks": 6,
            "burst": 18,
            "stars": 5,
            "flare": 22,
            "cuts_glow": 1,
            "sparks_glow": 1,
            "crossing_glow": 1,
            "seed": 6
        }"##,
        controls: &[
            Control { key: "radius", label: "Slash radius", group: "Cuts", help: "How wide the curve of each cut is, in pixels.", kind: ControlKind::Num { min: 44.0, max: 70.0, step: 1.0 } },
            Control { key: "thick", label: "Slash thickness", group: "Cuts", help: "How thick each crescent is.", kind: ControlKind::Num { min: 0.5, max: 1.4, step: 0.05 } },
            Control { key: "arc", label: "Slash length", group: "Cuts", help: "How far round each cut sweeps.", kind: ControlKind::Num { min: 0.6, max: 1.1, step: 0.05 } },
            Control::glow("cuts_glow", "Cuts"),
            Control { key: "shavings", label: "Shavings", group: "Sparks", help: "Shavings flung off the down cut (the up cut throws two more).", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "cut_sparks", label: "Cut sparks", group: "Sparks", help: "Sparks off the end of the down cut.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control::glow("sparks_glow", "Sparks"),
            Control { key: "burst", label: "Crossing sparks", group: "Crossing", help: "Sparks that burst from the crossing.", kind: ControlKind::Count { min: 1, max: 36 } },
            Control { key: "stars", label: "Crossing stars", group: "Crossing", help: "Twinkles left hanging at the crossing.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "flare", label: "Flare size", group: "Crossing", help: "Size of the flare at the crossing, in pixels.", kind: ControlKind::Num { min: 8.0, max: 32.0, step: 1.0 } },
            Control::glow("crossing_glow", "Crossing"),
            Control { key: "palette", label: "Slash colours", group: "Colour", help: "Ramp for the crescents, dark to light.", kind: ControlKind::Palette },
            Control { key: "sparks", label: "Spark colours", group: "Colour", help: "Colours of the flung sparks.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let stance = pose! { ..READY, weapon: "sword", fx: 12, fy: -21, sa: -0.85 };
    let high = pose! { ..stance, x: -7, crouch: 4, lean: -4, fx: -7, fy: -35, sa: -2.65, bx: 9, by: -25, armsFront: true, ffx: 9, fbx: -8 };
    let low = pose! { ..stance, x: 3, crouch: 6, lean: 6, fx: 22, fy: -20, sa: 0.62, bx: -8, by: -24, ffx: 13, fbx: -10, toeB: true };
    Act {
        targets: vec![TargetDef { x: Some(62.0) }],
        poses: Some(vec![
            key(-0.42, pose! { ..stance, x: -7 }),
            key(-0.18, high.clone()),
            key(-0.04, pose! { ..high, crouch: 5 }),
            key_how(0.0, pose! { ..stance, x: 0, crouch: 2, lean: 3, fx: 16, fy: -37, sa: -1.45, bx: -7, by: -24, ffx: 11, fbx: -9, ghost: 1 }, "snap"),
            key_how(0.06, low.clone(), "snap"),
            key(0.14, pose! { ..low, x: 4, crouch: 6, lean: 5, fx: 20, fy: -17, sa: 0.85, ghost: 1 }),
            key_how(0.17, pose! { ..low, x: 5, crouch: 3, lean: 5, fx: 22, fy: -28, sa: 0.1, by: -18, toeB: true, ghost: 1 }, "snap"),
            key_how(0.21, pose! { ..low, x: 6, crouch: 1, lean: 6, fx: 19, fy: -37, sa: -0.95, by: -18, ffx: 13, fby: -6 }, "snap"),
            key(0.5, pose! { ..low, x: 6, crouch: 3, lean: 3, fx: 18, fy: -36, sa: -1.05, by: -19, ffx: 12 }),
            key(0.92, pose! { ..stance, x: -7 }),
        ]),
        hits: vec![
            Hit { t: 0.06, stop: Some(0.05), shake: Some(0.08), amp: Some(1.0), push: Some(1.4), straw: Some(8.0), ..Hit::DEFAULT },
            Hit { t: 0.16, stop: Some(0.14), shake: Some(0.2), amp: Some(2.0), push: Some(2.8), straw: Some(18.0), y: Some(-28.0), ..Hit::DEFAULT },
        ],
        dust: vec![Dust { t: 0.06, x: 16.0, n: Some(5.0), dir: Some(1.0), c: None }, Dust { t: 0.17, x: -8.0, n: Some(4.0), dir: Some(-1.0), c: None }],
        ..Act::DEFAULT
    }
}

const UP: f64 = 0.14; // the second cut starts
const X: f64 = 34.0;
const Y: f64 = -23.0;
const CLOSE: f64 = UP + 0.012;
// the down and the up cut: the way each is turned, how thick, and how much of the circle they cover and where along
// it the crossing sits
const DOWN_TURN: f64 = 0.72;
const UP_TURN: f64 = -0.66;
const DOWN_W: f64 = 10.0;
const UP_W: f64 = 11.0;
const CUT_SPAN: f64 = 0.84;
const CUT_AT: f64 = 0.55;
// the sparks off the down cut (aim spread, speed, life) and those bursting from the crossing (speed, life, lift)
const SPARK_AIM: f64 = 0.5;
const SPARK_V: Span = [120.0, 300.0];
const SPARK_LIFE: Span = [0.12, 0.3];
const BURST_V: Span = [140.0, 360.0];
const BURST_LIFE: Span = [0.14, 0.4];
const BURST_FAN: f64 = 0.8;
const BURST_LIFT: f64 = 40.0;
// the stars at the crossing (how far from it across and up, life, size, delay, rise), the glint at each cut's end (arm);
// the emitting pixels that can sit within one block of the halo's cells: the cuts', the crossing's flare, a spark's
// line, a shaving's mote, a star
const STAR_AT: [f64; 2] = [14.0, 12.0];
const STAR_LIFE: Span = [0.2, 0.4];
const STAR_SIZE: Span = [1.0, 2.2];
const STAR_DELAY: Span = [0.05, 0.2];
const STAR_VY: f64 = 4.0;
const GLINT: f64 = 7.0;
const CUT_PX: f64 = 500.0;
const FLARE_PX: f64 = 200.0;
const SPARK_PX: f64 = 10.0;
const MOTE_PX: f64 = 4.0;
const STAR_PX: f64 = 8.0;
// the slivers: aim off the crossing (and its spread), radius, speed, arc, and how long they fly
const SLIVER_A: [f64; 4] = [-2.4, -1.1, 0.2, 1.6];
const SLIVER_JIT: f64 = 0.2;
const SLIVER_R: Span = [5.0, 8.0];
const SLIVER_V: Span = [70.0, 120.0];
const SLIVER_ARC: Span = [0.4, 0.7];
const SLIVER_FLY: f64 = 0.12;

#[derive(Clone, Copy)]
struct Knobs {
    shavings: usize,
    sparks: usize,
    burst: usize,
    stars: usize,
    flare: f64,
    glow: [f64; 2],
}

struct SliverDef {
    a: f64,
    r: f64,
    v: f64,
    arc: f64,
}

struct DoubleSlash {
    c: Vec<u32>,
    rg: Rng,
    ps: Particles,
    cross_ps: Particles,
    down: Swing,
    up: Swing,
    ends: [Travel; 2],
    slivers: Vec<SliverDef>,
    t: f64,
    cut1: bool,
    cut2: bool,
    closed: bool,
    k: Knobs,
}

// the down cut and the up cut that crosses it
fn cuts(o: &Opts) -> (Swing, Swing) {
    let (r0, thick, arc) = (o.num("radius"), o.num("thick"), o.num("arc"));
    let down = Swing { w: DOWN_W * thick, t0: 0.0, sweep: 0.06, hold: 0.07, trail: 0.24, lens: true, ..through(X, Y, DOWN_TURN, 1.0, r0, CUT_SPAN * arc, CUT_AT) };
    let up = Swing { w: UP_W * thick, t0: UP, sweep: 0.06, hold: 0.06, trail: 0.26, lens: true, ..through(X, Y, UP_TURN, -1.0, r0, CUT_SPAN * arc, CUT_AT) };
    (down, up)
}

// both cuts (white-hot when the X closes) and their glints, the shavings and sparks, the crossing's flare, burst, stars
// and slivers, and the light they throw
fn extent(o: &Opts) -> Extent {
    let on = |key: &str| o.num(key) > 0.0;
    let (down, up) = cuts(o);
    let (mut e, mut cuts, mut bits, mut cross, mut cross_bits) = (Extent::ZERO, Extent::ZERO, Extent::ZERO, Extent::ZERO, Extent::ZERO);
    let (mut px, mut cross_px) = (0.0, FLARE_PX);
    for s in [&down, &up] {
        let s = Swing { hot: 1.0, ..s.clone() };
        cuts = cuts.union(slash_reach(&s));
        let end = Swing { r: s.r - SLASH_END_IN * s.w, ..s.clone() };
        let tip = band(&end, [s.span; 2], [end.r; 2]);
        cuts = cuts.union(sparkle_over(tip, GLINT * OUT_BACK_PEAK));
    }
    let end = Swing { r: down.r - SLASH_END_IN * down.w, ..down.clone() };
    if on("cut_sparks") {
        let at = band(&end, [down.span; 2], [end.r; 2]);
        let aim = heading(&end, [down.span; 2]);
        bits = bits.union(super::lib_::spark_reach(xs(at), ys(at), [aim[0] - SPARK_AIM, aim[1] + SPARK_AIM], SPARK_V, [0.0; 2], SPARK_LIFE[1]));
        px += SPARK_PX * o.num("cut_sparks");
    }
    if on("shavings") {
        bits = bits.union(shavings_reach(&down, down.r, 0.3)).union(shavings_reach(&up, up.r, 0.3));
        px += MOTE_PX * (o.num("shavings") + 2.0);
    }
    cross = cross.union(Extent::point(X, Y).grow(o.num("flare") + 1.0));
    if on("burst") {
        cross_px += SPARK_PX * o.num("burst");
        cross_bits = cross_bits.union(super::lib_::spark_reach([X; 2], [Y; 2], [-PI * BURST_FAN, PI * BURST_FAN], BURST_V, [BURST_LIFT; 2], BURST_LIFE[1]));
    }
    if on("stars") {
        let f = Fly::over([X - STAR_AT[0], X + STAR_AT[0]], [Y - STAR_AT[1], Y + STAR_AT[1]], [0.0; 2], [-STAR_VY; 2], STAR_LIFE[1]);
        cross_px += STAR_PX * o.num("stars");
        cross_bits = cross_bits.union(bounds::twinkle(&f, STAR_SIZE[1]));
    }
    let a = [SLIVER_A[0] - SLIVER_JIT - SLIVER_ARC[1] / 2.0, SLIVER_A[3] + SLIVER_JIT + SLIVER_ARC[1] / 2.0];
    let long = SLIVER_R[1] + SLIVER_V[1] * SLIVER_FLY;
    cross = cross.union(ray_reach(X, Y, a, long, 1.2));
    let (cg, sg, xg) = (o.num("cuts_glow"), o.num("sparks_glow"), o.num("crossing_glow"));
    e = e.union(cuts).union(halo_reach(cuts, CUT_PX, cg));
    e = e.union(bits).union(halo_reach(bits, px, sg));
    e = e.union(cross).union(halo_reach(cross, FLARE_PX, xg));
    e.union(cross_bits).union(halo_reach(cross_bits, cross_px, xg))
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
    let (ps, cross_ps) = (system(o.num("sparks_glow")), system(o.num("crossing_glow")));
    let (mut down, mut up) = cuts(o);
    down.ramp = c.clone();
    up.ramp = c.clone();
    let ends = [slash_end(&down), slash_end(&up)];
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
        shavings: o.num("shavings") as usize,
        sparks: o.num("cut_sparks") as usize,
        burst: o.num("burst") as usize,
        stars: o.num("stars") as usize,
        flare: o.num("flare"),
        glow: [o.num("cuts_glow"), o.num("crossing_glow")],
    };
    Box::new(DoubleSlash { c, rg, ps, cross_ps, down, up, ends, slivers, t: 0.0, cut1: false, cut2: false, closed: false, k })
}

impl Sim for DoubleSlash {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let (rg, c, t) = (&self.rg, &self.c, self.t);
        if !self.cut1 && t >= self.down.sweep {
            self.cut1 = true;
            shavings(&mut self.ps, rg, &self.down, self.k.shavings, &[c[4], c[5]], 0.3);
            let e = self.ends[0];
            for _ in 0..self.k.sparks {
                let a = js::atan2(e.dy, e.dx) + rg.range(-SPARK_AIM, SPARK_AIM);
                let sp = between(rg, SPARK_V);
                let life = between(rg, SPARK_LIFE);
                self.ps.spawn(P::SPARK, e.x, e.y, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
        }
        if !self.closed && t >= CLOSE {
            self.closed = true;
            for _ in 0..self.k.burst {
                let a = rg.range(-PI, PI) * BURST_FAN;
                let sp = between(rg, BURST_V);
                let life = between(rg, BURST_LIFE);
                self.cross_ps.spawn(P::SPARK, X, Y, js::cos(a) * sp, js::sin(a) * sp - BURST_LIFT, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..self.k.stars {
                let x = X + rg.range(-STAR_AT[0], STAR_AT[0]);
                let y = Y + rg.range(-STAR_AT[1], STAR_AT[1]);
                let life = between(rg, STAR_LIFE);
                let col = if rg.chance(0.5) { c[5] } else { WHITE };
                let size = between(rg, STAR_SIZE);
                let delay = between(rg, STAR_DELAY);
                self.cross_ps.spawn(P::STAR, x, y, 0.0, -STAR_VY, life, col, size, delay, 0);
            }
        }
        if !self.cut2 && t >= UP + self.up.sweep {
            self.cut2 = true;
            shavings(&mut self.ps, rg, &self.up, self.k.shavings + 2, &[c[4], c[5]], 0.3);
        }
        self.ps.update(dt);
        self.cross_ps.update(dt);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let t = self.t;
        // both strokes flash white for two frames when the X closes
        let flash = if (CLOSE..CLOSE + 0.07).contains(&t) { 1.0 } else { 0.0 };
        self.down.hot = flash;
        self.up.hot = flash;
        let (c, down, up) = (&self.c, &self.down, &self.up);
        p.glowing(self.k.glow[0], |p| {
            slash(p, down, t, 0.0);
            slash(p, up, t, 0.0);
            // glints at the ends of the strokes
            for (s, e) in [(down, &self.ends[0]), (up, &self.ends[1])] {
                let g = t - s.t0 - s.sweep * 0.6;
                if g > 0.0 && g < 0.2 {
                    sparkle(p, e.x, e.y, GLINT * ease::out_back(js::min(1.0, g / 0.05)) * (1.0 - g / 0.2), c[5], c[3], 0.0);
                }
            }
        });
        // the crossing: a flare and slivers flying off it
        let q = t - CLOSE;
        p.glowing(self.k.glow[1], |p| {
            if (0.0..0.26).contains(&q) {
                let k = q / 0.26;
                flare(p, X, Y, self.k.flare * js::pow(1.0 - k, 1.4), 1.0 - k, c);
            }
            if (0.03..0.15).contains(&q) {
                let k = (q - 0.03) / 0.12;
                for s in &self.slivers {
                    sliver(p, X, Y, s.a, s.r + s.v * (q - 0.03), s.arc * (1.0 - 0.4 * k), if k < 0.4 { c[6] } else if k < 0.7 { c[5] } else { c[4] }, 1.0 - k);
                }
            }
        });
        p.glowing(1.0, |p| self.ps.draw(p, None));
        p.glowing(1.0, |p| self.cross_ps.draw(p, None));
    }
}
