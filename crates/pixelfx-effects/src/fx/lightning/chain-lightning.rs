//! The hop timing, the link shapes that re-strike every other frame, the glowing nodes and the crawling arcs
//! follow Sprite Fusion's open-source lightning (https://www.spritefusion.com/pixel-art-vfx/lightning),
//! MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{bowed, bowed_reach, crackle, scorch, scorch_reach, stroke, stroke_margin, trace, zigzag, zigzag_dev, zigzag_fan, zigzag_reach, Bolt, StrokeOpts, CRACKLE_MARGIN};
use pixelfx::core::bounds::{glow_reach, halo_reach, reach, smoke, spark, twinkle, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Chain lightning",
        desc: "A bolt leaps from the caster's hand through three targets in turn; each flashes, sparks and grounds itself to the floor while the arcs between them flicker, then the chain snaps.",
        tags: &["lightning", "electric", "chain", "spell", "combat", "directional", "one-shot"],
        canvas: reach!(extent),
        duration: 1.8,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        // palette: VOLT, sparks: PLASMA
        options: r##"{ "palette": ["#120a33", "#2a1b78", "#4630c0", "#5a62f0", "#58a6ff", "#9ed8ff", "#e4f6ff", "#ffffff"], "sparks": ["#ffffff", "#c8f8ff", "#7ff3ff", "#1ab8e6"], "bend": 1, "node": 2.6, "charge": 1, "hit_sparks": 18, "embers": 5, "smoke": 2, "crackle": 1, "pop_sparks": 7, "arcs_glow": 1, "sparks_glow": 1, "seed": 3 }"##,
        controls: &[
            Control { key: "bend", label: "Arc bend", group: "Arcs", help: "How much the arcs between targets bow.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.05 } },
            Control { key: "node", label: "Node size", group: "Arcs", help: "Size of the glowing ball on each target.", kind: ControlKind::Num { min: 1.5, max: 4.5, step: 0.1 } },
            Control { key: "charge", label: "Charge streaks", group: "Arcs", help: "How many streaks gather at the caster's hand.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control::glow("arcs_glow", "Arcs"),
            Control { key: "hit_sparks", label: "Hit sparks", group: "Sparks", help: "Sparks thrown off when the chain lands on a target.", kind: ControlKind::Count { min: 0, max: 40 } },
            Control { key: "embers", label: "Hot embers", group: "Sparks", help: "Hot embers that drop from each target.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control { key: "pop_sparks", label: "Final pop sparks", group: "Sparks", help: "Sparks when the chain gives out on a target.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "crackle", label: "Crackle rate", group: "Sparks", help: "How often loose sparks fly off the held chain.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control::glow("sparks_glow", "Sparks"),
            Control { key: "smoke", label: "Smoke puffs", group: "Smoke", help: "Puffs of smoke rising from each target.", kind: ControlKind::Count { min: 0, max: 6 } },
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
            Control { key: "sparks", label: "Spark colours", group: "Colour", help: "Colours of the sparks, bright to dark.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

/// `zap(at, t, stop = 0.03)`
fn zap(at: f64, t: f64, stop: f64) -> Hit {
    Hit { t, at: Some(at), stop: Some(stop), push: Some(1.2), straw: Some(6.0), skin: Skin::Is("shock"), shiver: Some(0.7), y: Some(-22.0), ..Hit::DEFAULT }
}

pub fn act() -> Act {
    let aim = pose! { ..READY, x: -6, crouch: 4, lean: 4, fx: 16, fy: -16, bx: -6, by: -23, ffx: 11, fbx: -9 };
    let back = pose! { ..READY, x: -6, crouch: 4, lean: -3, fx: -5, fy: -32, bx: 8, by: -24, armsFront: true, ffx: 9, fbx: -7 };
    Act {
        targets: vec![TargetDef { x: Some(58.0) }, TargetDef { x: Some(104.0) }, TargetDef { x: Some(150.0) }],
        poses: Some(vec![
            key(-0.46, pose! { ..READY, x: -6 }),
            key(-0.22, back.clone()),
            key(0.0, pose! { ..back, crouch: 5 }),
            key_how(0.04, aim.clone(), "snap"),
            key(0.7, pose! { ..aim, crouch: 3 }),
            key(1.35, pose! { ..aim, crouch: 3, fy: -18 }),
            key(1.8, pose! { ..READY, x: -6 }),
        ]),
        hits: vec![
            zap(0.0, 0.05, 0.03),
            zap(1.0, 0.14, 0.03),
            Hit { shake: Some(0.14), amp: Some(1.0), ..zap(2.0, 0.23, 0.07) },
            Hit { t: 1.35, push: Some(0.0), straw: Some(0.0), flash: Some(0.0), skin: Skin::Null, ..Hit::DEFAULT },
        ],
        ..Act::DEFAULT
    }
}

const HAND: [f64; 2] = [10.0, -16.0];
const HOPS: [[f64; 2]; 3] = [[58.0, -22.0], [104.0, -30.0], [150.0, -19.0]];
const PTS: [[f64; 2]; 4] = [HAND, HOPS[0], HOPS[1], HOPS[2]];
const WIND: f64 = 0.12;
const LEAP: f64 = 0.05;
const GAP: f64 = 0.075;
const HOLD: f64 = 0.78;
const BREAK: f64 = 0.16;
// a target grounds itself this far off its x (and arcs to a point this far off that), the floor scorch there
const HOP_JIT: f64 = 5.0;
const GROUND_JIT: f64 = 3.0;
const SCORCH_R: f64 = 7.0;
// the links: how far they bow (times the option), how they stray and fork, their scale; the leap's head
const LINK_BOW: [f64; 2] = [0.05, 0.15];
const LINK_JAG: f64 = 0.2;
const LINK_FORKS: f64 = 0.08;
const LINK_S: f64 = 0.75;
// the hand: its ball (radius terms), the crackle on it, the streaks that gather (start distance, trail)
const HAND_R: [f64; 3] = [1.2, 1.6, 0.4];
const HAND_ARC: [f64; 2] = [4.0, 8.0];
const HAND_JAG: f64 = 0.4;
const HAND_FORKS: f64 = 0.3;
const CHARGE_D: [f64; 2] = [10.0, 24.0];
const STREAK_TRAIL: f64 = 7.0;
// a target: the ring of its pop and the arm of its sparkle, the sway of its node,
// the crackles on it (start and end distance) and the arc down to the floor
const POP_R: f64 = 6.0;
const POP_ARM: f64 = 10.0;
const NODE_WOBBLE: f64 = 0.7;
const NODE_D: [[f64; 2]; 2] = [[4.0, 6.0], [5.0, 8.0]];
const NODE_JAG: f64 = 0.35;
const DROP_X: f64 = 2.0;
const DROP_DY: f64 = 3.0;
const DROP_END: f64 = -0.5;
const DROP_JAG: f64 = 0.3;
const DROP_FORKS: f64 = 0.35;
// the light of the final pop (radius, strength): the spent target has nothing drawn left to light, so it stays raw
const LIGHT_POP: [f64; 2] = [30.0, 0.5];
// the pixels each group can put inside one block of the halo's cells: the links, hand and targets; a spark's line
const ARCS_PX: f64 = 350.0;
const SPARK_PX: f64 = 8.0;
// sparks: a hit's (speed, lift, life), hot embers, the star and the smoke at a hit, loose sparks off the chain,
// off the floor and hot ones while it holds, the final pop's sparks and smoke
const HIT_V: [f64; 2] = [70.0, 230.0];
const HIT_LIFT: f64 = 40.0;
const HIT_LIFE: [f64; 2] = [0.15, 0.4];
const HOT_X: f64 = 2.0;
const HOT_VX: f64 = 50.0;
const HOT_VY: [f64; 2] = [-60.0, 20.0];
const HOT_LIFE: [f64; 2] = [0.5, 0.9];
const HOT_DY: f64 = 2.0;
const STAR_X: f64 = 4.0;
const STAR_Y: [f64; 2] = [3.0, 7.0];
const STAR_LIFE: [f64; 2] = [0.25, 0.4];
const STAR_SIZE: [f64; 2] = [1.5, 2.5];
const STAR_RISE: f64 = 6.0;
const SMOKE_X: f64 = 4.0;
const SMOKE_Y: [f64; 2] = [-2.0, 3.0];
const SMOKE_VX: f64 = 6.0;
const SMOKE_VY: [f64; 2] = [8.0, 16.0];
const SMOKE_LIFE: [f64; 2] = [0.7, 1.0];
const SMOKE_SIZE: [f64; 2] = [2.0, 3.5];
const LOOSE_VX: f64 = 60.0;
const LOOSE_VY: [f64; 2] = [-90.0, 20.0];
const LOOSE_LIFE: [f64; 2] = [0.1, 0.25];
const LOOSE_DY: f64 = 2.0;
const FLOOR_VX: f64 = 70.0;
const FLOOR_VY: [f64; 2] = [40.0, 140.0];
const FLOOR_LIFE: [f64; 2] = [0.12, 0.3];
const HOLD_X: f64 = 3.0;
const HOLD_VX: f64 = 30.0;
const HOLD_VY: [f64; 2] = [-30.0, 10.0];
const HOLD_LIFE: [f64; 2] = [0.5, 0.8];
const HOLD_DY: f64 = 3.0;
const POP_V: [f64; 2] = [40.0, 140.0];
const POP_LIFT: f64 = 30.0;
const POP_LIFE: [f64; 2] = [0.12, 0.3];
const POP_SMOKE_VX: f64 = 4.0;
const POP_SMOKE_VY: [f64; 2] = [10.0, 16.0];
const POP_SMOKE_LIFE: [f64; 2] = [0.55, 0.7];
const POP_SMOKE_SIZE: [f64; 2] = [2.5, 3.5];

// the links, the hand and its charge, each target with its sparks, smoke and the light it throws
fn extent(o: &Opts) -> Extent {
    let (bend, node) = (o.num("bend"), o.num("node"));
    let mut links = Extent::ZERO;
    for i in 0..3 {
        let ([x0, y0], [x1, y1]) = (PTS[i], PTS[i + 1]);
        let l = js::hypot(x1 - x0, y1 - y0);
        for k in LINK_BOW {
            links = links.union(bowed_reach(x0, y0, x1, y1, -l * k * bend, LINK_JAG, true));
        }
    }
    // the arcs light themselves (links, hand, charge, targets, floor heat), the sparks too; the smoke throws none
    let (arcs_k, sparks_k) = (o.num("arcs_glow"), o.num("sparks_glow"));
    let mut e = Extent::ZERO;
    let mut arcs = links.grow(stroke_margin(LINK_S, 0.0));
    let mut sparks = Extent::ZERO;
    let [hx, hy] = HAND;
    arcs = arcs.union(reach(hx, hy, HAND_R[0] + HAND_R[1] + HAND_R[2] + 1.2));
    arcs = arcs.union(zigzag_fan([-PI, PI], HAND_ARC[1], HAND_JAG, true, 0.0).translate(hx, hy).grow(CRACKLE_MARGIN));
    if o.num("charge") > 0.0 {
        arcs = arcs.union(reach(hx, hy, CHARGE_D[1] + STREAK_TRAIL + 4.0));
    }
    let (hit, hot, pop, smoking, loose) = (o.num("hit_sparks") >= 1.0, o.num("embers") >= 1.0, o.num("pop_sparks") >= 1.0, o.num("smoke") >= 1.0, o.num("crackle") > 0.0);
    for (i, &[x, y]) in HOPS.iter().enumerate() {
        let ground = [x - HOP_JIT, x + HOP_JIT];
        arcs = arcs.union(reach(x, y, (node + NODE_WOBBLE + 1.5).max(POP_R + 1.5).max(POP_ARM + 1.0)));
        e = e.union(glow_reach(x, y, LIGHT_POP[0], LIGHT_POP[1] * sparks_k));
        arcs = arcs.union(reach(x, y, NODE_D[1][1] + zigzag_dev(NODE_D[0][1] + NODE_D[1][1], NODE_JAG)).grow(CRACKLE_MARGIN));
        for g in ground {
            arcs = arcs.union(scorch_reach(g, SCORCH_R));
            for gx in [g - GROUND_JIT, g + GROUND_JIT] {
                for x0 in [x - DROP_X, x + DROP_X] {
                    arcs = arcs.union(zigzag_reach(x0, y + DROP_DY, gx, DROP_END, DROP_JAG, true, 0.0).grow(CRACKLE_MARGIN));
                }
            }
        }
        if hit {
            sparks = sparks.union(spark(&Fly::at(x, y, HIT_LIFE[1]).polar([-PI, PI], HIT_V).push([0.0; 2], [-HIT_LIFT; 2]), 0.0));
        }
        if hot {
            sparks = sparks.union(spark(&Fly::at(x, y + HOT_DY, HOT_LIFE[1]).x(-HOT_X, HOT_X).speed([-HOT_VX, HOT_VX], HOT_VY), 0.0));
        }
        arcs = arcs.union(twinkle(&Fly::at(x, y, STAR_LIFE[1]).x(-STAR_X, STAR_X).y(-STAR_Y[1], -STAR_Y[0]).speed([0.0; 2], [-STAR_RISE; 2]), STAR_SIZE[1]));
        if smoking {
            e = e.union(smoke(&Fly::at(x, y, SMOKE_LIFE[1]).x(-SMOKE_X, SMOKE_X).y(SMOKE_Y[0], SMOKE_Y[1]).speed([-SMOKE_VX, SMOKE_VX], [-SMOKE_VY[1], -SMOKE_VY[0]]), SMOKE_SIZE[1], false));
        }
        if pop {
            sparks = sparks.union(spark(&Fly::at(x, y, POP_LIFE[1]).polar([-PI, PI], POP_V).push([0.0; 2], [-POP_LIFT; 2]), 0.0));
        }
        e = e.union(smoke(&Fly::at(x, y, POP_SMOKE_LIFE[1]).speed([-POP_SMOKE_VX, POP_SMOKE_VX], [-POP_SMOKE_VY[1], -POP_SMOKE_VY[0]]), POP_SMOKE_SIZE[1], false));
        if loose {
            let ([x0, y0], [lx, ly]) = (PTS[i], [x, y]);
            let from = Fly::at(x0.min(lx), y0.min(ly) - LOOSE_DY, LOOSE_LIFE[1]).x(0.0, (x0 - lx).abs()).y(0.0, (y0 - ly).abs());
            sparks = sparks.union(spark(&from.speed([-LOOSE_VX, LOOSE_VX], LOOSE_VY), 0.0));
            sparks = sparks.union(spark(&Fly::at(ground[0], -1.0, FLOOR_LIFE[1]).x(0.0, ground[1] - ground[0]).speed([-FLOOR_VX, FLOOR_VX], [-FLOOR_VY[1], -FLOOR_VY[0]]), 0.0));
            sparks = sparks.union(spark(&Fly::at(x, y + HOLD_DY, HOLD_LIFE[1]).x(-HOLD_X, HOLD_X).speed([-HOLD_VX, HOLD_VX], HOLD_VY), 0.0));
        }
    }
    let n_sparks = o.num("hit_sparks") + o.num("embers") + o.num("pop_sparks");
    e.union(halo_reach(arcs, ARCS_PX, arcs_k)).union(halo_reach(sparks, SPARK_PX * n_sparks.max(1.0), sparks_k))
}
// when link i lands on its target
fn on(i: f64) -> f64 {
    WIND + i * GAP + LEAP
}
// when it starts to give out
fn off(i: f64) -> f64 {
    HOLD + i * 0.05
}

// a link's strength: a hard first flash, a restless hum, then it stutters out
fn level(i: f64, t: f64) -> f64 {
    let a = t - on(i);
    if a < 0.0 {
        return 0.0;
    }
    let hum = if a < 0.1 {
        *[1.0, 0.55, 1.0].get((a * 30.0).floor() as usize).unwrap_or(&1.0)
    } else {
        0.78 + 0.22 * js::sin(t * 61.0 + i) * js::sin(t * 23.0 + i * 2.0)
    };
    let b = t - off(i);
    if b < 0.0 {
        hum
    } else if b < BREAK {
        hum * (1.0 - b / BREAK) * if (b * 60.0).floor() % 3.0 == 1.0 { 0.5 } else { 1.0 }
    } else {
        0.0
    }
}

struct Chain {
    c: Vec<u32>,
    r: Rng,
    ps: Particles,
    hot: Particles,
    lights: Lights,
    arcs_glow: f64,
    sparks_glow: f64,
    hit: [bool; 3],
    popped: [bool; 3],
    ground: Vec<f64>,
    t: f64,
    seed: f64,
    bend: f64,
    node: f64,
    charge: f64,
    n_hit: usize,
    n_hot: usize,
    n_smoke: usize,
    n_pop: usize,
    rate: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(o.ramp("sparks")), ..Default::default() });
    let mut hot = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), ..Default::default() });
    let (arcs_glow, sparks_glow) = (o.num("arcs_glow"), o.num("sparks_glow"));
    ps.glow[P::STREAK as usize] = arcs_glow;
    ps.glow[P::STAR as usize] = arcs_glow;
    ps.glow[P::SPARK as usize] = sparks_glow;
    hot.glow[P::SPARK as usize] = sparks_glow;
    let lights = Lights::new();
    // where each target grounds itself
    let ground = HOPS.iter().map(|&[x, _]| x + r.range(-HOP_JIT, HOP_JIT)).collect();
    Box::new(Chain {
        c,
        r,
        ps,
        hot,
        lights,
        arcs_glow,
        sparks_glow,
        hit: [false; 3],
        popped: [false; 3],
        ground,
        t: 0.0,
        seed: o.num("seed"),
        bend: o.num("bend"),
        node: o.num("node"),
        charge: o.num("charge"),
        n_hit: o.num("hit_sparks") as usize,
        n_hot: o.num("embers") as usize,
        n_smoke: o.num("smoke") as usize,
        n_pop: o.num("pop_sparks") as usize,
        rate: o.num("crackle"),
    })
}

impl Chain {
    /// JS default salt 0.
    fn shape(&self, i: usize, f: f64, salt: f64) -> Bolt {
        let r = rng!(self.seed, 31.0 + salt, i, f);
        let [x0, y0] = PTS[i];
        let [x1, y1] = PTS[i + 1];
        let l = js::hypot(x1 - x0, y1 - y0);
        let bow = -l * r.range(LINK_BOW[0], LINK_BOW[1]) * self.bend;
        bowed(&r, x0, y0, x1, y1, bow, LINK_JAG, LINK_FORKS)
    }
}

impl Sim for Chain {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let (c, r, t) = (&self.c, &self.r, self.t);
        let ash = hex("#5b5566");
        let (n_hit, n_hot, n_smoke, n_pop, rate, charge) = (self.n_hit, self.n_hot, self.n_smoke, self.n_pop, self.rate, self.charge);
        // the charge gathers at the hand
        if t < WIND && r.chance(70.0 * dt * charge) {
            let a = r.range(0.0, TAU);
            let d = r.range(CHARGE_D[0], CHARGE_D[1]);
            let tt = r.range(0.06, 0.1);
            let v = (d * 3.0) / (js::exp(3.0 * tt) - 1.0);
            let col = if r.chance(0.5) { c[6] } else { c[5] };
            self.ps.spawn(P::STREAK, HAND[0] + js::cos(a) * d, HAND[1] + js::sin(a) * d, -js::cos(a) * v, -js::sin(a) * v, tt, col, 1.0, 0.0, 0);
        }
        for (i, &[x, y]) in HOPS.iter().enumerate() {
            let fi = i as f64;
            if !self.hit[i] && t >= on(fi) {
                self.hit[i] = true;
                let [px, py] = PTS[i];
                let dir = js::atan2(y - py, x - px);
                for _ in 0..n_hit {
                    let a = if r.chance(0.6) { dir + r.range(-1.1, 1.1) } else { r.range(0.0, TAU) };
                    let sp = r.range(HIT_V[0], HIT_V[1]);
                    let life = r.range(HIT_LIFE[0], HIT_LIFE[1]);
                    self.ps.spawn(P::SPARK, x, y, js::cos(a) * sp, js::sin(a) * sp - HIT_LIFT, life, WHITE, 1.0, 0.0, 0);
                }
                for _ in 0..n_hot {
                    let hx = x + r.range(-HOT_X, HOT_X);
                    let vx = r.range(-HOT_VX, HOT_VX);
                    let vy = r.range(HOT_VY[0], HOT_VY[1]);
                    let life = r.range(HOT_LIFE[0], HOT_LIFE[1]);
                    self.hot.spawn(P::SPARK, hx, y + HOT_DY, vx, vy, life, WHITE, 1.0, 0.0, 0);
                }
                let sx = x + r.range(-STAR_X, STAR_X);
                let sy = y - r.range(STAR_Y[0], STAR_Y[1]);
                let life = r.range(STAR_LIFE[0], STAR_LIFE[1]);
                let size = r.range(STAR_SIZE[0], STAR_SIZE[1]);
                self.ps.spawn(P::STAR, sx, sy, 0.0, -STAR_RISE, life, c[6], size, 0.0, 0);
                for _ in 0..n_smoke {
                    let sx = x + r.range(-SMOKE_X, SMOKE_X);
                    let sy = y + r.range(SMOKE_Y[0], SMOKE_Y[1]);
                    let vx = r.range(-SMOKE_VX, SMOKE_VX);
                    let vy = -r.range(SMOKE_VY[0], SMOKE_VY[1]);
                    let life = r.range(SMOKE_LIFE[0], SMOKE_LIFE[1]);
                    let col = mix(ash, c[2], 0.35);
                    let size = r.range(SMOKE_SIZE[0], SMOKE_SIZE[1]);
                    let delay = r.range(0.1, 0.25);
                    self.ps.spawn(P::SMOKE, sx, sy, vx, vy, life, col, size, delay, 0);
                }
            }
            // while the chain holds
            if self.hit[i] && t < off(fi) {
                if r.chance(9.0 * dt * rate) {
                    let u = r.next();
                    let [x0, y0] = PTS[i];
                    let vx = r.range(-LOOSE_VX, LOOSE_VX);
                    let vy = r.range(LOOSE_VY[0], LOOSE_VY[1]);
                    let life = r.range(LOOSE_LIFE[0], LOOSE_LIFE[1]);
                    self.ps.spawn(P::SPARK, lerp(x0, x, u), lerp(y0, y, u) - LOOSE_DY, vx, vy, life, WHITE, 1.0, 0.0, 0);
                }
                if r.chance(7.0 * dt * rate) {
                    let vx = r.range(-FLOOR_VX, FLOOR_VX);
                    let vy = -r.range(FLOOR_VY[0], FLOOR_VY[1]);
                    let life = r.range(FLOOR_LIFE[0], FLOOR_LIFE[1]);
                    self.ps.spawn(P::SPARK, self.ground[i], -1.0, vx, vy, life, WHITE, 1.0, 0.0, 0);
                }
                if r.chance(2.0 * dt * rate) {
                    let hx = x + r.range(-HOLD_X, HOLD_X);
                    let vx = r.range(-HOLD_VX, HOLD_VX);
                    let vy = r.range(HOLD_VY[0], HOLD_VY[1]);
                    let life = r.range(HOLD_LIFE[0], HOLD_LIFE[1]);
                    self.hot.spawn(P::SPARK, hx, y + HOLD_DY, vx, vy, life, WHITE, 1.0, 0.0, 0);
                }
            }
            // when it gives out, the target pops once more and smokes
            if !self.popped[i] && t >= off(fi) + BREAK {
                self.popped[i] = true;
                for _ in 0..n_pop {
                    let a = r.range(0.0, TAU);
                    let sp = r.range(POP_V[0], POP_V[1]);
                    let life = r.range(POP_LIFE[0], POP_LIFE[1]);
                    self.ps.spawn(P::SPARK, x, y, js::cos(a) * sp, js::sin(a) * sp - POP_LIFT, life, WHITE, 1.0, 0.0, 0);
                }
                let vx = r.range(-POP_SMOKE_VX, POP_SMOKE_VX);
                let vy = -r.range(POP_SMOKE_VY[0], POP_SMOKE_VY[1]);
                let life = r.range(POP_SMOKE_LIFE[0], POP_SMOKE_LIFE[1]);
                let col = mix(ash, c[2], 0.35);
                let size = r.range(POP_SMOKE_SIZE[0], POP_SMOKE_SIZE[1]);
                self.ps.spawn(P::SMOKE, x, y, vx, vy, life, col, size, 0.0, 0);
                self.lights.add(x, y, LIGHT_POP[0], c[4], LIGHT_POP[1] * self.sparks_glow, 0.12);
            }
        }
        self.ps.update(dt);
        self.hot.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let t = self.t;
        // the floor scorches where the targets ground themselves
        for (i, &gx) in self.ground.iter().enumerate() {
            let fi = i as f64;
            let a = t - on(fi);
            if a < 0.0 {
                continue;
            }
            let t0 = js::min(1.0, a / 0.2) * js::pow(clamp01(1.0 - (t - off(fi)) / 0.7), 1.3) * 0.9;
            p.glowing(self.arcs_glow, |p| scorch(p, gx, 0.0, SCORCH_R, t0, 1.0 - smooth(1.35, 1.75, t), None));
        }
        p.on(Layer::Base);
        p.glowing(1.0, |p| {
            self.ps.draw(p, Some(Pass::Back));
            self.hot.draw(p, Some(Pass::Back));
        });
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t, seed) = (&self.c, self.t, self.seed);
        let f = (t * 30.0 + 1e-4).floor();
        let f2 = (js::i32(f) >> 1) as f64;
        let arcs_glow = self.arcs_glow;
        p.glowing(arcs_glow, |p| {
        // the hand
        let kh = if t < WIND { t / WIND } else { level(0.0, t) };
        if kh > 0.02 {
            let r = (HAND_R[0] + HAND_R[1] * kh + js::sin(t * 53.0) * HAND_R[2]) * js::min(1.0, kh * 1.5);
            p.circle(HAND[0], HAND[1], r + 1.2, c[4], 1.0);
            p.circle(HAND[0], HAND[1], r, c[6], 1.0);
            p.circle(HAND[0], HAND[1], r * 0.5, WHITE, 1.0);
            if t > WIND * 0.5 {
                let r2 = rng!(seed, 5, f);
                let a = r2.range(0.0, TAU);
                let d = r2.range(HAND_ARC[0], HAND_ARC[1]);
                let b = zigzag(&r2, HAND[0], HAND[1], HAND[0] + js::cos(a) * d, HAND[1] + js::sin(a) * d, HAND_JAG, HAND_FORKS, 1.0, 0.0);
                crackle(p, &b, 0.6 * kh, c, 1.0);
            }
        }
        for (i, &[x, y]) in HOPS.iter().enumerate() {
            let fi = i as f64;
            let t0 = WIND + fi * GAP;
            // the leap
            if t >= t0 && t < on(fi) {
                let u = ease::out_quad((t - t0) / LEAP);
                let b = self.shape(i, -1.0, 0.0);
                let trunk = Bolt { paths: vec![b.paths[0].clone()] };
                stroke(p, &trunk, 1.0, c, 0.75, &StrokeOpts { up_to: Some(u), ..StrokeOpts::default() });
                let tp = &b.paths[0].pts;
                let [hx, hy] = tp[js::min(tp.len() as f64 - 1.0, (u * (tp.len() as f64 - 1.0)).floor()) as usize];
                p.circle(hx, hy, 2.0, WHITE, 1.0);
            }
            let k = level(fi, t);
            if k > 0.0 {
                stroke(p, &self.shape(i, f2, 0.0), k, c, 0.75, &StrokeOpts::default());
            } else if t >= off(fi) + BREAK && t < off(fi) + BREAK + 0.35 {
                // the spent channel
                let g = 1.0 - (t - off(fi) - BREAK) / 0.35;
                let b = self.shape(i, ((off(fi) + BREAK) * 15.0).floor(), 0.0);
                let pts = &b.paths[0].pts;
                trace(p, pts, if g > 0.5 { c[4] } else { c[2] }, g * 0.9, 0.0, pts.len() as f64 - 1.0);
            }
            // the target
            let a = t - on(fi);
            if (0.0..0.09).contains(&a) {
                let q = a / 0.09;
                p.circle(x, y, POP_R * (1.0 - q) + 1.5, c[5], 1.0);
                p.circle(x, y, 5.0 * (1.0 - q), WHITE, 1.0);
                sparkle(p, x, y, js::round(POP_ARM * (1.0 - q)), c[6], c[4], 0.0);
            }
            if k > 0.05 {
                let r = (self.node + js::sin(t * 47.0 + fi) * NODE_WOBBLE) * k;
                p.circle(x, y, r + 1.5, c[2], 1.0);
                p.circle(x, y, r + 0.7, c[5], 1.0);
                p.circle(x, y, r * 0.6, WHITE, 1.0);
                let r2 = rng!(seed, 11, i, f);
                let n = if t - on(fi) < 0.12 { 2 } else { 1 };
                for _ in 0..n {
                    let a0 = r2.range(0.0, TAU);
                    let a1 = a0 + r2.sign() * r2.range(0.5, 1.0);
                    let d0 = r2.range(NODE_D[0][0], NODE_D[0][1]);
                    let d1 = r2.range(NODE_D[1][0], NODE_D[1][1]);
                    let b = zigzag(&r2, x + js::cos(a0) * d0, y + js::sin(a0) * d0, x + js::cos(a1) * d1, y + js::sin(a1) * d1, NODE_JAG, 0.0, 1.0, 0.0);
                    let kk = r2.range(0.45, 0.7) * k;
                    crackle(p, &b, kk, c, 1.0);
                }
                if r2.next() < 0.3 * k {
                    let gx = self.ground[i] + r2.range(-GROUND_JIT, GROUND_JIT);
                    let x0 = x + r2.range(-DROP_X, DROP_X);
                    let b = zigzag(&r2, x0, y + DROP_DY, gx, DROP_END, DROP_JAG, DROP_FORKS, 1.0, 0.0);
                    crackle(p, &b, 0.75 * k, c, 1.0);
                    p.px(gx, -1.0, WHITE);
                }
            }
        }
        });
        p.glowing(1.0, |p| {
            self.ps.draw(p, Some(Pass::Front));
            self.hot.draw(p, Some(Pass::Front));
        });
        self.lights.draw(p);
    }
}
