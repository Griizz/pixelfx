//! The flash and flare, the bolts and their flicker, the plasma spray, the scorch where bolts land and the dust
//! thrown along the floor follow Sprite Fusion's open-source lightning and explosion
//! (https://www.spritefusion.com/pixel-art-vfx/lightning), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{crackle, CRACKLE_MARGIN, scorch, scorch_reach, stroke, stroke_margin, zigzag, zigzag_dev, zigzag_fan, StrokeOpts};
use pixelfx::core::bounds::{ellipse_reach, grit, halo_reach, reach, smoke, spark, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Thunderclap",
        desc: "A thunderclap round the caster: a white flash, forked bolts burst out and stab the floor, a heavy shock ring tears across the ground raising dust and grit, sparks streak away.",
        tags: &["lightning", "electric", "nova", "aoe", "spell", "shockwave", "one-shot"],
        canvas: reach!(extent),
        duration: 1.9,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        actor: 2,
        // palette: VOLT, sparks: PLASMA
        options: r##"{ "palette": ["#120a33", "#2a1b78", "#4630c0", "#5a62f0", "#58a6ff", "#9ed8ff", "#e4f6ff", "#ffffff"], "sparks": ["#ffffff", "#c8f8ff", "#7ff3ff", "#1ab8e6"], "reach": 104, "flash": 44, "bolt_reach": 1, "spray": 64, "strike_sparks": 12, "embers": 5, "smoke": 8, "dust": 1, "grit": 1, "flash_glow": 1, "bolts_glow": 1, "shockwave_glow": 1, "seed": 6 }"##,
        controls: &[
            Control { key: "flash", label: "Flash size", group: "Flash", help: "Radius of the white flash at the clap.", kind: ControlKind::Num { min: 20.0, max: 70.0, step: 1.0 } },
            Control { key: "spray", label: "Spark spray", group: "Flash", help: "Sparks sprayed out by the clap.", kind: ControlKind::Count { min: 0, max: 140 } },
            Control { key: "smoke", label: "Smoke puffs", group: "Flash", help: "Smoke rising from the clap.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control::glow("flash_glow", "Flash"),
            Control { key: "bolt_reach", label: "Bolt reach", group: "Bolts", help: "How far the bolts that tear into the air reach.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "strike_sparks", label: "Strike sparks", group: "Bolts", help: "Sparks thrown up where a bolt stabs the floor.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control { key: "embers", label: "Embers", group: "Bolts", help: "Hot embers thrown up where a bolt stabs the floor.", kind: ControlKind::Count { min: 0, max: 12 } },
            Control::glow("bolts_glow", "Bolts"),
            Control { key: "reach", label: "Shockwave reach", group: "Shockwave", help: "How far the shock ring tears across the ground.", kind: ControlKind::Num { min: 50.0, max: 130.0, step: 1.0 } },
            Control { key: "dust", label: "Dust", group: "Shockwave", help: "How much dust the ring throws up.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control { key: "grit", label: "Grit", group: "Shockwave", help: "How much grit the ring throws up.", kind: ControlKind::Num { min: 0.0, max: 2.0, step: 0.1 } },
            Control::glow("shockwave_glow", "Shockwave"),
            Control { key: "palette", label: "Palette", group: "Colour", help: "Colours from dark to bright.", kind: ControlKind::Palette },
            Control { key: "sparks", label: "Spark colours", group: "Colour", help: "Colours of the sparks, bright to dark.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    act: Some(act),
    ..Effect::EMPTY
};

pub fn act() -> Act {
    let wide = pose! { turn: 1.15, crouch: 5, lean: -1, fx: -15, fy: -33, bx: 15, by: -33, ffx: -7, fbx: 8 };
    let clap = pose! { turn: 1.15, y: -2, crouch: 0, fx: -1, fy: -45, bx: 1, by: -45, ffx: -3, ffy: -5, fbx: 4, fby: -5 };
    Act {
        on_body: true,
        follow: Some(0.0),
        targets: vec![TargetDef { x: Some(104.0) }],
        poses: Some(vec![
            key(-0.46, READY.clone()),
            key(-0.18, wide.clone()),
            key(0.08, pose! { ..wide, crouch: 6 }),
            key_how(0.12, clap.clone(), "snap"),
            key(0.55, pose! { ..clap, y: 0, ffy: -4, fby: -4, crouch: 1 }),
            key(1.05, pose! { turn: 1, crouch: 3, fx: -10, fy: -28, bx: 11, by: -28, ffx: -4, fbx: 5 }),
            key(1.7, READY.clone()),
        ]),
        hits: vec![
            Hit { t: 0.12, stop: Some(0.13), shake: Some(0.3), amp: Some(3.0), target: false, ..Hit::DEFAULT },
            Hit { t: 0.42, push: Some(2.0), straw: Some(14.0), y: Some(-8.0), skin: Skin::Is("shock"), shiver: Some(0.5), ..Hit::DEFAULT },
            Hit { t: 1.2, push: Some(0.0), straw: Some(0.0), flash: Some(0.0), skin: Skin::Null, ..Hit::DEFAULT },
        ],
        ..Act::DEFAULT
    }
}

const CLAP: f64 = 0.12;
const CY: f64 = -22.0;
const BK: [f64; 6] = [1.0, 0.7, 0.95, 0.5, 0.8, 0.3];
// the bolts that stab the floor leave at this angle off the ground (so land `-CY / tan` off the centre), the ones
// that tear into the air this far up; those are this long (times the option); the strokes' look
const DOWN_A: [f64; 2] = [0.35, 0.75];
const UP_A: [f64; 2] = [0.15, 1.2];
const BOLT_L: [f64; 2] = [40.0, 62.0];
const BOLT_JAG: f64 = 0.25;
// the breath before: where streaks start, how far their trail reaches
const STREAK_D: [f64; 2] = [16.0, 30.0];
const STREAK_TRAIL: f64 = 7.0;
// the pixels each group can put inside one block of the halo's cells: the flash with its flare and spray, the bolts
// with what they throw up, the ring and the band along the floor; a spark's line
const FLASH_PX: f64 = 700.0;
const BOLTS_PX: f64 = 1000.0;
const SHOCK_PX: f64 = 800.0;
const SPARK_PX: f64 = 8.0;
// the clap's sparks (start ring, speed, slowed downward, lift, life) and smoke (spread, rise, life, delay, size)
const SPRAY_R: f64 = 6.0;
const SPRAY_V: [f64; 2] = [170.0, 380.0];
const SPRAY_SLOW: f64 = 0.5;
const SPRAY_LIFT: f64 = 40.0;
const SPRAY_LIFE: [f64; 2] = [0.2, 0.55];
const SMOKE_X: f64 = 8.0;
const SMOKE_Y: f64 = 6.0;
const SMOKE_VX: f64 = 25.0;
const SMOKE_VY: [f64; 2] = [10.0, 30.0];
const SMOKE_LIFE: [f64; 2] = [0.8, 1.3];
const SMOKE_DELAY: [f64; 2] = [0.05, 0.2];
const SMOKE_SIZE: [f64; 2] = [4.0, 7.0];
// where a bolt lands: its sparks (spread, speed, life) and embers (spread, speed, rise, life)
const STRIKE_SPREAD: f64 = 1.2;
const STRIKE_V: [f64; 2] = [70.0, 240.0];
const STRIKE_LIFE: [f64; 2] = [0.2, 0.5];
const HOT_X: f64 = 2.0;
const HOT_VX: f64 = 80.0;
const HOT_VY: [f64; 2] = [60.0, 180.0];
const HOT_LIFE: [f64; 2] = [0.4, 0.8];
// the ring along the floor: it starts this far out, is this flat and thick; the dust and grit it throws
const FRONT0: f64 = 8.0;
const BAND_SY: f64 = 0.18;
const BAND_TH: f64 = 16.0;
const DUST_X: f64 = 3.0;
const DUST_Y: [f64; 2] = [1.0, 4.0];
const DUST_VX: [f64; 2] = [10.0, 40.0];
const DUST_VY: [f64; 2] = [5.0, 20.0];
const DUST_LIFE: [f64; 2] = [0.6, 1.1];
const DUST_SIZE: [f64; 2] = [3.0, 6.0];
const GRIT_VX: [f64; 2] = [10.0, 60.0];
const GRIT_VY: [f64; 2] = [60.0, 180.0];
const GRIT_LIFE: [f64; 2] = [0.8, 1.3];
// the round ring (starts at, grows by), the hum after (spread, height, length)
const RING_R: [f64; 2] = [8.0, 60.0];
const HUM_X: f64 = 14.0;
const HUM_Y: [f64; 2] = [-34.0, -4.0];
const HUM_L: [f64; 2] = [6.0, 13.0];

// the character's mask, the flash and flare, the bolts, the ring along the floor with its dust and grit,
// the hum and the sparks and smoke
fn extent(o: &Opts) -> Extent {
    let a = o.actor().unwrap();
    let (span, flash, bolt_k, dust_k, grit_k) = (o.num("reach"), o.num("flash"), o.num("bolt_reach"), o.num("dust"), o.num("grit"));
    let sky = |e: Extent, bottom: f64| e.intersect(Extent::new(1e9, 1e9, 1e9, bottom));
    let (flash_k, bolts_k, shock_k) = (o.num("flash_glow"), o.num("bolts_glow"), o.num("shockwave_glow"));
    let mut e = Extent::new(1.0 - a.x, 1.0 - a.y, a.x + a.w + 1.0, a.y + a.h + 1.0);
    let mut flash_src = reach(0.0, CY, (STREAK_D[1] + STREAK_TRAIL + 4.0).max(flash + 1.0));
    let mut shock = reach(0.0, CY, RING_R[0] + RING_R[1] + 3.0);
    let mut bolts_src = Extent::ZERO;
    // the bolts leave the centre and reach the floor (or the air); the landing ones are at most this far out
    let down = [-CY / js::tan(DOWN_A[1]), -CY / js::tan(DOWN_A[0])];
    let len = (-CY / js::sin(DOWN_A[0])).max(BOLT_L[1] * bolt_k);
    let bolts = zigzag_fan([-PI, PI], len, BOLT_JAG, true, 0.0).translate(0.0, CY).grow(stroke_margin(1.0, 0.0));
    bolts_src = bolts_src.union(sky(bolts, 2.0 * zigzag_dev(len, BOLT_JAG) + 4.0));
    for x in [-down[1], down[1]] {
        bolts_src = bolts_src.union(reach(x, -1.0, 4.5)).union(scorch_reach(x, 9.0));
    }
    // the shock along the floor
    shock = shock.union(ellipse_reach(0.0, 0.5, span + 1.0, BAND_SY * span + 1.0));
    let hum = zigzag_fan([-PI, PI], HUM_L[1], 0.4, true, 0.0).grow(CRACKLE_MARGIN);
    flash_src = flash_src.union(Extent::new(HUM_X + hum.l, -HUM_Y[0] + hum.t, HUM_X + hum.r, (HUM_Y[1] + hum.b).max(0.0)));
    let both = |d: Extent| d.union(Extent::new(d.r, d.t, d.l, d.b));
    if o.num("spray") >= 1.0 {
        flash_src = flash_src.union(spark(&Fly::at(0.0, CY, SPRAY_LIFE[1]).x(-SPRAY_R, SPRAY_R).y(-SPRAY_R, SPRAY_R).polar([-PI, PI], SPRAY_V).push([0.0; 2], [-SPRAY_LIFT; 2]), 0.0));
    }
    if o.num("smoke") >= 1.0 {
        e = e.union(smoke(&Fly::at(0.0, CY, SMOKE_LIFE[1] + SMOKE_DELAY[1]).x(-SMOKE_X, SMOKE_X).y(-SMOKE_Y, SMOKE_Y).speed([-SMOKE_VX, SMOKE_VX], [-SMOKE_VY[1], -SMOKE_VY[0]]), SMOKE_SIZE[1], false));
    }
    // sparks and embers off the landing points
    let (lo, hi) = (down[0], down[1]);
    if o.num("strike_sparks") >= 1.0 {
        let f = Fly::at(lo, -1.0, STRIKE_LIFE[1]).x(0.0, hi - lo).polar([-PI / 2.0 - STRIKE_SPREAD, -PI / 2.0 + STRIKE_SPREAD], STRIKE_V);
        bolts_src = bolts_src.union(both(spark(&f, 0.0)));
    }
    if o.num("embers") >= 1.0 {
        let f = Fly::at(lo - HOT_X, -1.0, HOT_LIFE[1]).x(0.0, hi - lo + 2.0 * HOT_X).speed([-HOT_VX, HOT_VX], [-HOT_VY[1], -HOT_VY[0]]);
        bolts_src = bolts_src.union(both(spark(&f, 0.0)));
    }
    // the ring throws dust and grit out from where its front is
    if dust_k > 0.0 {
        let f = Fly::at(FRONT0 - DUST_X, -DUST_Y[1], DUST_LIFE[1]).x(0.0, span - FRONT0 + 2.0 * DUST_X).y(0.0, DUST_Y[1] - DUST_Y[0]).speed(DUST_VX, [-DUST_VY[1], -DUST_VY[0]]);
        e = e.union(both(smoke(&f, DUST_SIZE[1], true)));
    }
    if grit_k > 0.0 {
        let f = Fly::at(FRONT0, -1.0, GRIT_LIFE[1]).x(0.0, span - FRONT0).speed(GRIT_VX, [-GRIT_VY[1], -GRIT_VY[0]]);
        e = e.union(both(grit(&f, 0.0, 2.0)));
    }
    let n_bolts = o.num("strike_sparks") + o.num("embers");
    e = e.union(flash_src).union(shock).union(bolts_src);
    e = e.union(halo_reach(flash_src, FLASH_PX + SPARK_PX * o.num("spray"), flash_k)).union(halo_reach(shock, SHOCK_PX, shock_k));
    e.union(halo_reach(bolts_src, BOLTS_PX + SPARK_PX * n_bolts, bolts_k))
}

struct BoltDef {
    down: bool,
    x1: f64,
    y1: f64,
    t0: f64,
}

struct Thunderclap {
    c: Vec<u32>,
    r: Rng,
    reach: f64,
    ps: Particles,
    hot: Particles,
    strike: Particles,
    bolts: Vec<BoltDef>,
    t: f64,
    clapped: bool,
    landed: Vec<bool>,
    seed: f64,
    n_spray: usize,
    n_smoke: usize,
    n_strike: usize,
    n_hot: usize,
    dust: f64,
    grit: f64,
    glow: [f64; 3],
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let r = Rng::new(o.num("seed"));
    let reach = o.num("reach");
    let bolt_k = o.num("bolt_reach");
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(o.ramp("sparks")), ..Default::default() });
    let mut hot = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), ..Default::default() });
    // the sparks where the bolts land are the bolts', apart from the clap's spray
    let mut strike = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(o.ramp("sparks")), ..Default::default() });
    ps.glow[P::STREAK as usize] = o.num("flash_glow");
    ps.glow[P::SPARK as usize] = o.num("flash_glow");
    strike.glow[P::SPARK as usize] = o.num("bolts_glow");
    hot.glow[P::SPARK as usize] = o.num("bolts_glow");
    // eight bolts: the lower ones stab the floor, the upper ones tear into the air
    let bolts: Vec<BoltDef> = (0..8)
        .map(|i| {
            let down = i % 2 == 0;
            let side = if i % 4 < 2 { -1.0 } else { 1.0 };
            let a = if down {
                if side > 0.0 {
                    r.range(DOWN_A[0], DOWN_A[1])
                } else {
                    PI - r.range(DOWN_A[0], DOWN_A[1])
                }
            } else if side > 0.0 {
                -r.range(UP_A[0], UP_A[1])
            } else {
                PI + r.range(UP_A[0], UP_A[1])
            };
            let l = if down { -CY / js::sin(a) } else { r.range(BOLT_L[0], BOLT_L[1]) * bolt_k };
            let x1 = js::cos(a) * l;
            let y1 = if down { 0.0 } else { CY + js::sin(a) * l };
            BoltDef { down, x1, y1, t0: CLAP + r.range(0.0, 0.06) }
        })
        .collect();
    let landed = vec![false; bolts.len()];
    Box::new(Thunderclap {
        c,
        r,
        reach,
        ps,
        hot,
        strike,
        bolts,
        t: 0.0,
        clapped: false,
        landed,
        seed: o.num("seed"),
        n_spray: o.num("spray") as usize,
        n_smoke: o.num("smoke") as usize,
        n_strike: o.num("strike_sparks") as usize,
        n_hot: o.num("embers") as usize,
        dust: o.num("dust"),
        grit: o.num("grit"),
        glow: [o.num("flash_glow"), o.num("bolts_glow"), o.num("shockwave_glow")],
    })
}

impl Thunderclap {
    fn front(&self, t: f64) -> f64 {
        if t < CLAP {
            0.0
        } else {
            8.0 + (self.reach - 8.0) * ease::out_cubic(clamp01((t - CLAP) / 0.5))
        }
    }
}

impl Sim for Thunderclap {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let fr = self.front(t);
        let (c, r) = (&self.c, &self.r);
        let (n_spray, n_smoke, n_strike, n_hot, dust_k, grit_k) = (self.n_spray, self.n_smoke, self.n_strike, self.n_hot, self.dust, self.grit);
        let ash = hex("#5b5566");
        let dust = hex("#6e6382");
        let stone = ramp(&["#655b7a", "#4a4263", "#342d45"]);
        // the breath before
        if t < CLAP && r.chance(60.0 * dt) {
            let a = r.range(0.0, TAU);
            let d = r.range(STREAK_D[0], STREAK_D[1]);
            let tt = r.range(0.07, 0.1);
            let v = (d * 3.0) / (js::exp(3.0 * tt) - 1.0);
            let col = if r.chance(0.5) { c[6] } else { c[5] };
            self.ps.spawn(P::STREAK, js::cos(a) * d, CY + js::sin(a) * d * 0.8, -js::cos(a) * v, -js::sin(a) * v * 0.8, tt, col, 1.0, 0.0, 0);
        }
        if t >= CLAP && !self.clapped {
            self.clapped = true;
            for _ in 0..n_spray {
                let a = r.range(0.0, TAU);
                let sp = r.range(SPRAY_V[0], SPRAY_V[1]) * if js::sin(a) > 0.4 { SPRAY_SLOW } else { 1.0 };
                let life = r.range(SPRAY_LIFE[0], SPRAY_LIFE[1]);
                self.ps.spawn(P::SPARK, js::cos(a) * SPRAY_R, CY + js::sin(a) * SPRAY_R, js::cos(a) * sp, js::sin(a) * sp - SPRAY_LIFT, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..n_smoke {
                let x = r.range(-SMOKE_X, SMOKE_X);
                let y = CY + r.range(-SMOKE_Y, SMOKE_Y);
                let vx = r.range(-SMOKE_VX, SMOKE_VX);
                let vy = -r.range(SMOKE_VY[0], SMOKE_VY[1]);
                let life = r.range(SMOKE_LIFE[0], SMOKE_LIFE[1]);
                let col = mix(ash, c[4], 0.3);
                let size = r.range(SMOKE_SIZE[0], SMOKE_SIZE[1]);
                let delay = r.range(SMOKE_DELAY[0], SMOKE_DELAY[1]);
                self.ps.spawn(P::SMOKE, x, y, vx, vy, life, col, size, delay, 0);
            }
        }
        for (i, b) in self.bolts.iter().enumerate() {
            if b.down && !self.landed[i] && t >= b.t0 {
                self.landed[i] = true;
                for _ in 0..n_strike {
                    let a = -PI / 2.0 + r.range(-STRIKE_SPREAD, STRIKE_SPREAD);
                    let sp = r.range(STRIKE_V[0], STRIKE_V[1]);
                    let life = r.range(STRIKE_LIFE[0], STRIKE_LIFE[1]);
                    self.strike.spawn(P::SPARK, b.x1, -1.0, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
                }
                for _ in 0..n_hot {
                    let x = b.x1 + r.range(-HOT_X, HOT_X);
                    let vx = r.range(-HOT_VX, HOT_VX);
                    let vy = -r.range(HOT_VY[0], HOT_VY[1]);
                    let life = r.range(HOT_LIFE[0], HOT_LIFE[1]);
                    self.hot.spawn(P::SPARK, x, -1.0, vx, vy, life, WHITE, 1.0, 0.0, 0);
                }
            }
        }
        // the ring tears the floor up as it passes
        if t > CLAP && t < CLAP + 0.5 {
            for s in [-1.0, 1.0] {
                if r.chance(70.0 * dt * dust_k) {
                    let x = s * fr + r.range(-DUST_X, DUST_X);
                    let y = -r.range(DUST_Y[0], DUST_Y[1]);
                    let vx = s * r.range(DUST_VX[0], DUST_VX[1]);
                    let vy = -r.range(DUST_VY[0], DUST_VY[1]);
                    let life = r.range(DUST_LIFE[0], DUST_LIFE[1]);
                    let size = r.range(DUST_SIZE[0], DUST_SIZE[1]) * (1.0 - 0.4 * (fr / self.reach));
                    self.ps.spawn(P::SMOKE, x, y, vx, vy, life, dust, size, 0.0, PF::BIG);
                }
                if r.chance(50.0 * dt * grit_k) {
                    let vx = s * r.range(GRIT_VX[0], GRIT_VX[1]);
                    let vy = -r.range(GRIT_VY[0], GRIT_VY[1]);
                    let life = r.range(GRIT_LIFE[0], GRIT_LIFE[1]);
                    let col = r.pick(&stone);
                    let size = if r.chance(0.3) { 2.0 } else { 1.0 };
                    self.ps.spawn(P::GRIT, s * fr, -1.0, vx, vy, life, col, size, 0.0, 0);
                }
            }
        }
        self.ps.update(dt);
        self.hot.update(dt);
        self.strike.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t) = (&self.c, self.t);
        let glow = self.glow;
        for b in &self.bolts {
            if b.down && t >= b.t0 {
                p.glowing(glow[1], |p| scorch(p, b.x1, 0.0, 9.0, js::pow(clamp01(1.0 - (t - b.t0) / 1.1), 1.3), 1.0 - smooth(1.4, 1.85, t), None));
            }
        }
        let u = (t - CLAP) / 0.5;
        if u > 0.0 && u < 1.0 {
            p.glowing(glow[2], |p| band(p, 0.0, 0.5, self.front(t), BAND_SY, js::max(2.0, BAND_TH * (1.0 - u)), 1.25 - u, &[c[1], c[2], c[4], c[6]], |g| js::sin(g) < 0.0, u < 0.15));
        }
        p.on(Layer::Base);
        p.glowing(1.0, |p| {
            self.ps.draw(p, Some(Pass::Back));
            self.hot.draw(p, Some(Pass::Back));
            self.strike.draw(p, Some(Pass::Back));
        });
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let (c, t, seed) = (&self.c, self.t, self.seed);
        let f = (t * 30.0 + 1e-4).floor();
        let u = (t - CLAP) / 0.5;
        let a_ = o.actor().unwrap();
        let glow = self.glow;
        // the flash
        let a = t - CLAP;
        if (0.0..0.07).contains(&a) {
            p.glowing(0.0, |p| p.mask(&a_.mask, a_.x, a_.y, if a < 0.035 { WHITE } else { c[6] }, 1.0));
        }
        p.glowing(glow[0], |p| {
        if (0.0..0.2).contains(&a) {
            let q = a / 0.2;
            flare(p, 0.0, CY, o.num("flash") * js::pow(1.0 - q, 1.4), 1.0 - q, c);
            if q < 0.35 {
                p.circle(0.0, CY, 10.0 * (1.0 - q * 2.0) + 2.0, WHITE, 1.0);
            }
        }
        });
        // the bolts
        p.glowing(glow[1], |p| {
        for (i, b) in self.bolts.iter().enumerate() {
            let ba = ((t - b.t0) * 30.0 + 1e-4).floor();
            if t < b.t0 || ba >= BK.len() as f64 {
                continue;
            }
            let r = rng!(seed, 3, i, js::i32(ba) >> 1);
            let bolt = zigzag(&r, 0.0, CY, b.x1, b.y1, BOLT_JAG, if b.down { 0.5 } else { 0.8 }, 1.0, 0.0);
            let bk = BK[ba as usize];
            stroke(p, &bolt, bk, c, if ba == 0.0 { 1.0 } else { 0.8 }, &StrokeOpts { hero: ba == 0.0, ..StrokeOpts::default() });
            if b.down {
                p.circle(b.x1, -1.0, 3.0 * bk + 1.0, c[5], 1.0);
                p.px(b.x1, -1.0, WHITE);
            } else if ba < 2.0 {
                sparkle(p, b.x1, b.y1, 4.0, c[6], c[4], 0.0);
            }
        }
        });
        // the shock
        p.glowing(glow[2], |p| {
        if u > 0.0 && u < 1.0 {
            let fr = self.front(t);
            band(p, 0.0, 0.5, fr, BAND_SY, js::max(2.0, BAND_TH * (1.0 - u)), 1.25 - u, &[c[1], c[2], c[4], c[6]], |g| js::sin(g) >= 0.0, u < 0.15);
            let ua = (t - CLAP) / 0.26;
            let ra = RING_R[0] + RING_R[1] * ease::out_cubic(ua);
            if ua < 1.0 {
                p.ring(
                    0.0,
                    CY,
                    ra,
                    js::max(1.0, 2.0 * (1.0 - ua)),
                    if ua < 0.25 {
                        c[5]
                    } else if ua < 0.6 {
                        c[4]
                    } else {
                        c[3]
                    },
                    |_v: f64, g: f64| if CY + js::sin(g) * ra > -1.0 { 0.0 } else { 0.85 - 0.85 * ua },
                );
            }
        }
        });
        // the hum after
        if a > 0.2 && a < 0.9 {
            let r = rng!(seed, 9, f);
            let k = 1.0 - (a - 0.2) / 0.7;
            if r.next() < 0.8 {
                let x0 = r.range(-HUM_X, HUM_X);
                let y0 = r.range(HUM_Y[0], HUM_Y[1]);
                let b = r.range(0.0, TAU);
                let l = r.range(HUM_L[0], HUM_L[1]);
                let bolt = zigzag(&r, x0, y0, x0 + js::cos(b) * l, y0 + js::sin(b) * l, 0.4, 0.3, 1.0, 0.0);
                p.glowing(glow[0], |p| crackle(p, &bolt, 0.85 * k + 0.1, c, 1.0));
            }
        }
        p.glowing(1.0, |p| {
            self.ps.draw(p, Some(Pass::Front));
            self.hot.draw(p, Some(Pass::Front));
            self.strike.draw(p, Some(Pass::Front));
        });
    }
}
