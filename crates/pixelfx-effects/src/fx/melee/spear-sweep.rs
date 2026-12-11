// The crescent, trace and glint recipe is adapted from Sprite Fusion's open-source slash, and the rolling dust and
// grit from his explosion (https://www.spritefusion.com/pixel-art-vfx), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{band, between, heading, lit, neg, on_swing, slash, slash_end, slash_reach, sparkle_over, stone, travel, xs, ys, Span, Stone, Swing, Travel, OUT_BACK_PEAK, SLASH_END_IN};
use pixelfx::core::bounds::{self, Fly};
use pixelfx::core::fx::Geometry;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Spear sweep",
        desc: "A wide low sweep at shin height: a long flat crescent swings from behind the legs round the front, and the wind of it kicks a wake of dust and grit along the floor.",
        tags: &["melee", "sweep", "spear", "polearm", "low", "aoe", "ground", "dust", "combat", "one-shot"],
        geometry,
        duration: 1.5,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        options: r##"{
            "palette": ["#0f2a2a", "#18504a", "#22806e", "#3fb894", "#8fe6c0", "#dcfff0", "#ffffff"],
            "sparks": ["#fff3a6", "#ffe26b", "#ff8a2a", "#f2561d"],
            "stone": "#4a3f69",
            "radius": 50,
            "width": 19,
            "grit": 0.6,
            "glints": 0.35,
            "tip_sparks": 8,
            "wake": 6,
            "glint": 9,
            "glow": 0.45,
            "seed": 10
        }"##,
        controls: &[
            Control { key: "radius", label: "Sweep radius", group: "Sweep", help: "How far the sweep reaches round the fighter, in pixels.", kind: ControlKind::Num { min: 34.0, max: 58.0, step: 1.0 } },
            Control { key: "width", label: "Sweep width", group: "Sweep", help: "How thick the crescent is.", kind: ControlKind::Num { min: 8.0, max: 26.0, step: 0.5 } },
            Control { key: "glow", label: "Edge glow", group: "Sweep", help: "Strength of the light riding the edge.", kind: ControlKind::Num { min: 0.0, max: 0.9, step: 0.01 } },
            Control { key: "glint", label: "Tip glint", group: "Sweep", help: "Size of the star glint at the tip, in pixels.", kind: ControlKind::Num { min: 0.0, max: 14.0, step: 0.5 } },
            Control { key: "grit", label: "Grit", group: "Dust", help: "How much grit the wind kicks up (chance per step).", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "wake", label: "Wake puffs", group: "Dust", help: "Big puffs piled up past the tip.", kind: ControlKind::Count { min: 0, max: 14 } },
            Control { key: "glints", label: "Glints", group: "Sparks", help: "How many glints fly off the blade (chance per step).", kind: ControlKind::Num { min: 0.0, max: 1.0, step: 0.05 } },
            Control { key: "tip_sparks", label: "Tip sparks", group: "Sparks", help: "Sparks thrown off the tip as it stops.", kind: ControlKind::Count { min: 1, max: 16 } },
            Control { key: "palette", label: "Sweep colours", group: "Colour", help: "Ramp for the crescent, dark to light.", kind: ControlKind::Palette },
            Control { key: "sparks", label: "Spark colours", group: "Colour", help: "Colours of the flung sparks.", kind: ControlKind::Palette },
            Control { key: "stone", label: "Dust colour", group: "Colour", help: "Base colour of the dust and grit.", kind: ControlKind::Color },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    // upright in one hand; two hands take it low across the belt, he winds right round, and it whips through the front
    let rest = pose! { ..READY, weapon: "spear", sa: -1.42, fx: 11, fy: -21, bx: 7, by: -16 };
    let cock = pose! { ..rest, two: true, yaw: 2.5, crouch: 6, lean: 2, fx: 15, fy: -17, sa: 0.05, ffx: 9, fbx: -8 };
    let out = pose! { ..rest, two: true, x: 2, crouch: 6, lean: 6, fx: 20, fy: -15, sa: 0.04, ffx: 12, fbx: -10, toeB: true };
    Act {
        targets: vec![TargetDef { x: Some(62.0) }],
        poses: Some(vec![
            key(-0.56, rest.clone()),
            key(-0.34, pose! { ..rest, two: true, crouch: 4, fx: 14, fy: -22, sa: -0.7 }),
            key(-0.14, cock.clone()),
            key(-0.02, pose! { ..cock, crouch: 7, yaw: 2.7 }),
            key_how(0.045, pose! { ..out, x: 1, yaw: 1.3, ghost: 1 }, "snap"),
            key_how(0.09, pose! { ..out, ghost: 1 }, "snap"),
            key_how(0.14, out.clone(), "snap"),
            key(0.62, pose! { ..out, crouch: 5, lean: 5 }),
            key(1.12, pose! { ..rest, two: true, crouch: 4, sa: -0.7, fx: 14, fy: -22 }),
            key(1.5, rest),
        ]),
        hits: vec![Hit { t: 0.1, stop: Some(0.12), shake: Some(0.18), amp: Some(2.0), push: Some(2.6), straw: Some(18.0), y: Some(-12.0), ..Hit::DEFAULT }],
        dust: vec![Dust { t: 0.09, x: 14.0, n: Some(6.0), dir: Some(1.0), c: None }, Dust { t: 0.09, x: -10.0, n: Some(5.0), dir: Some(-1.0), c: None }],
        ..Act::DEFAULT
    }
}

// the sweep: its middle, how flat it is, how far it lifts into a cone, its turn, where it starts, which way and how far it goes
const AT: [f64; 2] = [2.0, -12.0];
const SY: f64 = 0.2;
const K: f64 = 0.19;
const ROT: f64 = -0.04;
const A0: f64 = PI + 0.55;
const SPAN: f64 = PI + 0.35;
// the dust: how high it starts on the near and the far side, how far above that it is spread, speed along the sweep, rise,
// life, size; the grit: speed along, sideways spread, rise, life, its largest size
const DUST_AT: [f64; 2] = [-1.0, -3.0];
const DUST_UP: Span = [0.0, 2.0];
const DUST_V: Span = [30.0, 90.0];
const DUST_RISE: Span = [4.0, 16.0];
const DUST_LIFE: Span = [0.7, 1.15];
const DUST_SIZE: Span = [3.0, 5.5];
const GRIT_V: Span = [40.0, 120.0];
const GRIT_SIDE: Span = [-20.0, 20.0];
const GRIT_RISE: Span = [40.0, 130.0];
const GRIT_LIFE: Span = [0.6, 1.0];
const GRIT_SIZE: f64 = 2.0;
// the glints off the blade: speed along the sweep, how much of the sweep's own heading they keep up and down, lift, life,
// size
const GLINT_V: Span = [40.0, 100.0];
const GLINT_DY: f64 = 40.0;
const GLINT_LIFT: Span = [5.0, 20.0];
const GLINT_LIFE: Span = [0.2, 0.4];
const GLINT_SIZE: f64 = 0.6;
// the tip's sparks (aim off the heading, speed, lift, life) and light (up, radius, strength), the sparkle's strength, the
// light riding the edge (how far in, radius)
const TIP_AIM: Span = [-0.5, 0.3];
const TIP_V: Span = [120.0, 260.0];
const TIP_LIFT: f64 = 40.0;
const TIP_LIFE: Span = [0.12, 0.3];
const TIP_LIGHT: (f64, f64, f64) = (-4.0, 50.0, 0.5);
const SPARKLE_K: f64 = 0.55;
const RIDE: (f64, f64) = (5.0, 36.0);
// the wake past the tip: across from it, height, speed, rise, life, size
const WAKE_X: Span = [-6.0, 4.0];
const WAKE_Y: Span = [1.0, 4.0];
const WAKE_V: Span = [30.0, 90.0];
const WAKE_RISE: Span = [4.0, 14.0];
const WAKE_LIFE: Span = [0.9, 1.25];
const WAKE_SIZE: Span = [4.5, 7.0];

// from behind the left leg, round the front, out to the right; the far part is behind the fighter
fn sweep(o: &Opts) -> Swing {
    Swing { cx: AT[0], cy: AT[1], r: o.num("radius"), sy: SY, k: K, rot: ROT, a0: A0, dir: -1.0, span: SPAN, w: o.num("width"), t0: 0.0, sweep: 0.13, hold: 0.05, trail: 0.3, ..Swing::DEFAULT }
}

// the crescent, its light, the dust and grit it kicks along its way, the glints off it and what the tip throws and piles up
fn geometry(o: &Opts) -> Geometry {
    let on = |key: &str| o.num(key) > 0.0;
    let a = sweep(o);
    let mut e = slash_reach(&a);
    let path = band(&a, [0.0, a.span], [a.r; 2]);
    let end = Swing { r: a.r - SLASH_END_IN * a.w, ..a.clone() };
    let tip = band(&end, [a.span; 2], [end.r; 2]);
    e = e.union(lit(band(&a, [0.0, a.span], [a.r - RIDE.0; 2]), RIDE.1, o.num("glow")));
    e = e.union(sparkle_over(tip, o.num("glint") * OUT_BACK_PEAK, SPARKLE_K));
    let dust = Fly::over(xs(path), [DUST_AT[1] - DUST_UP[1], DUST_AT[0] - DUST_UP[0]], [-DUST_V[1], DUST_V[1]], neg(DUST_RISE), DUST_LIFE[1]);
    e = e.union(bounds::smoke(&dust, DUST_SIZE[1], false));
    if on("grit") {
        let f = Fly::over(xs(path), [DUST_AT[1], DUST_AT[0]], [-GRIT_V[1] + GRIT_SIDE[0], GRIT_V[1] + GRIT_SIDE[1]], neg(GRIT_RISE), GRIT_LIFE[1]);
        e = e.union(bounds::grit(&f, 0.0, GRIT_SIZE));
    }
    if on("glints") {
        let f = Fly::over(xs(path), ys(path), [-GLINT_V[1], GLINT_V[1]], [-GLINT_DY - GLINT_LIFT[1], GLINT_DY - GLINT_LIFT[0]], GLINT_LIFE[1]);
        e = e.union(bounds::mote(&f, GLINT_SIZE));
    }
    e = e.union(lit(Extent::point(-tip.l, -tip.t + TIP_LIGHT.0).union(Extent::point(tip.r, tip.b + TIP_LIGHT.0)), TIP_LIGHT.1, TIP_LIGHT.2));
    if on("tip_sparks") {
        let aim = heading(&end, [a.span; 2]);
        e = e.union(super::lib_::spark_reach(xs(tip), ys(tip), [aim[0] + TIP_AIM[0], aim[1] + TIP_AIM[1]], TIP_V, [TIP_LIFT; 2], TIP_LIFE[1]));
    }
    if on("wake") {
        let f = Fly::over([-tip.l + WAKE_X[0], tip.r + WAKE_X[1]], neg(WAKE_Y), WAKE_V, neg(WAKE_RISE), WAKE_LIFE[1]);
        e = e.union(bounds::smoke(&f, WAKE_SIZE[1], true));
    }
    e.slack().geometry()
}

#[derive(Clone, Copy)]
struct Knobs {
    grit: f64,
    glints: f64,
    tip_sparks: usize,
    wake: usize,
    glint: f64,
    glow: f64,
}

struct SpearSweep {
    c: Vec<u32>,
    rg: Rng,
    st: Stone,
    ps: Particles,
    lights: Lights,
    a: Swing,
    end: Travel,
    t: f64,
    last_u: f64,
    done: bool,
    k: Knobs,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let rg = Rng::new(o.num("seed"));
    let st = stone(o.color("stone"));
    let ps = Particles::new(ParticlesOpts { rng: Some(rg.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(o.ramp("sparks")), ..Default::default() });
    let a = Swing { ramp: c.clone(), ..sweep(o) };
    let end = slash_end(&a);
    let k = Knobs { grit: o.num("grit"), glints: o.num("glints"), tip_sparks: o.num("tip_sparks") as usize, wake: o.num("wake") as usize, glint: o.num("glint"), glow: o.num("glow") };
    Box::new(SpearSweep { c, rg, st, ps, lights: Lights::new(), a, end, t: 0.0, last_u: 0.0, done: false, k })
}

impl Sim for SpearSweep {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let (rg, c, t, a, st, end) = (&self.rg, &self.c, self.t, &self.a, &self.st, self.end);
        // the wind under the blade kicks dust up off the floor as it passes, rolling on the way it goes
        let uu = a.span * ease::out_expo(clamp01(t / a.sweep));
        let mut u = self.last_u;
        while u < uu {
            let tr = travel(a, u);
            let near = js::sin(tr.a) >= 0.0;
            let fy = if near { DUST_AT[0] } else { DUST_AT[1] };
            let sp = between(rg, DUST_V);
            let y = fy - between(rg, DUST_UP);
            let vy = -between(rg, DUST_RISE);
            let life = between(rg, DUST_LIFE);
            let size = between(rg, DUST_SIZE);
            let delay = rg.range(0.0, 0.05);
            self.ps.spawn(P::SMOKE, tr.x, y, tr.dx * sp, vy, life, st.dust, size, delay, 0);
            if rg.chance(self.k.grit) {
                let vx = tr.dx * between(rg, GRIT_V) + between(rg, GRIT_SIDE);
                let vy = -between(rg, GRIT_RISE);
                let life = between(rg, GRIT_LIFE);
                let col = rg.pick(&[st.light, st.body, st.shade]);
                let size = if rg.chance(0.3) { GRIT_SIZE } else { 1.0 };
                self.ps.spawn(P::GRIT, tr.x, fy, vx, vy, life, col, size, 0.0, 0);
            }
            if rg.chance(self.k.glints) {
                let vx = tr.dx * between(rg, GLINT_V);
                let vy = tr.dy * GLINT_DY - between(rg, GLINT_LIFT);
                let life = between(rg, GLINT_LIFE);
                let col = if rg.chance(0.5) { c[4] } else { c[5] };
                self.ps.spawn(P::MOTE, tr.x, tr.y, vx, vy, life, col, GLINT_SIZE, 0.0, if near { 0 } else { PF::BACK });
            }
            u += 0.09;
        }
        self.last_u = uu;
        if !self.done && t >= a.sweep {
            self.done = true;
            self.lights.add(end.x, end.y + TIP_LIGHT.0, TIP_LIGHT.1, c[3], TIP_LIGHT.2, 0.35);
            for _ in 0..self.k.tip_sparks {
                let an = js::atan2(end.dy, end.dx) + between(rg, TIP_AIM);
                let sp = between(rg, TIP_V);
                let life = between(rg, TIP_LIFE);
                self.ps.spawn(P::SPARK, end.x, end.y, js::cos(an) * sp, js::sin(an) * sp - TIP_LIFT, life, WHITE, 1.0, 0.0, 0);
            }
            // the wake piles up and rolls on past the tip
            for _ in 0..self.k.wake {
                let x = end.x + between(rg, WAKE_X);
                let y = -between(rg, WAKE_Y);
                let vx = between(rg, WAKE_V);
                let vy = -between(rg, WAKE_RISE);
                let life = between(rg, WAKE_LIFE);
                let size = between(rg, WAKE_SIZE);
                let delay = rg.range(0.0, 0.08);
                self.ps.spawn(P::SMOKE, x, y, vx, vy, life, st.dust, size, delay, PF::BIG);
            }
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        slash(p, &self.a, self.t, -1.0);
        self.ps.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t, a, end) = (&self.c, self.t, &self.a, &self.end);
        slash(p, a, t, 1.0);
        let g = t - a.sweep * 0.6;
        if g > 0.0 && g < 0.24 {
            sparkle(p, end.x, end.y, self.k.glint * ease::out_back(js::min(1.0, g / 0.05)) * (1.0 - g / 0.24), c[5], c[3], SPARKLE_K);
        }
        // light rides the edge
        if t < a.sweep + 0.12 {
            let [x, y] = on_swing(a, a.r - RIDE.0, a.span * ease::out_expo(clamp01(t / a.sweep)));
            p.glow(x, y, RIDE.1, c[3], self.k.glow * (1.0 - t / (a.sweep + 0.12)));
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
