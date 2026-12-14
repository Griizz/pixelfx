// The spark, star and light recipes are adapted from Sprite Fusion's open-source explosion and sparkle
// (https://www.spritefusion.com/pixel-art-vfx/explosion), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{cloud, corners, puffs_reach, CloudOpts, Puffs, Smoke, SmokeAdd};
use pixelfx::core::bounds::{self, glow_reach, halo_reach, reach, rect, sweep, trace, Fly};
use pixelfx::core::fx::Step;
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Signal flare",
        desc: "A signal flare streaks up off the ground trailing sparks and smoke, bursts, and hangs as a pulsing red star that drips sparks under its own red-lit smoke, then gutters out.",
        tags: &["projectile", "flare", "signal", "fire", "smoke", "light", "one-shot"],
        canvas: reach!(extent),
        duration: 5.0,
        loop_: false,
        fps: 30.0,
        bg: "sky",
        options: r##"{
            "palette": ["#2a0610", "#5c0d1c", "#9a1428", "#d8243a", "#ff4d5e", "#ff8a94", "#ffd0d4", "#ffffff"],
            "smoke": ["#1e1a26", "#2e2938", "#433d4d", "#5b5466", "#77707f", "#958e9c", "#b3acb9"],
            "height": 150,
            "burn": 3.1,
            "burst_sparks": 30,
            "burst_smoke": 10,
            "drip": 26,
            "plume": 18,
            "star_size": 1,
            "trail_gap": 1.5,
            "flight_glow": 1,
            "burst_glow": 1,
            "star_glow": 1,
            "seed": 2
        }"##,
        steps: &[("burn", Step::Num(0.1)), ("star_size", Step::Num(0.1)), ("trail_gap", Step::Num(0.1))],
        controls: &[
            Control { key: "height", label: "Burst height", group: "Flight", help: "How high the flare climbs before it bursts.", kind: ControlKind::Num { min: 40.0, max: 200.0, step: 5.0 } },
            Control { key: "trail_gap", label: "Trail puff spacing", group: "Flight", help: "Pixels of climb between puffs of trail smoke; smaller is denser.", kind: ControlKind::Num { min: 0.8, max: 4.0, step: 0.1 } },
            Control::glow("flight_glow", "Flight"),
            Control { key: "burst_sparks", label: "Burst sparks", group: "Burst", help: "Sparks thrown out when the flare bursts.", kind: ControlKind::Count { min: 0, max: 80 } },
            Control { key: "burst_smoke", label: "Burst smoke", group: "Burst", help: "Puffs of smoke thrown out by the burst.", kind: ControlKind::Count { min: 0, max: 30 } },
            Control::glow("burst_glow", "Burst"),
            Control { key: "burn", label: "Burn time", group: "Star", help: "Seconds the star hangs burning before it gutters out.", kind: ControlKind::Num { min: 1.0, max: 4.0, step: 0.1 } },
            Control { key: "star_size", label: "Star size", group: "Star", help: "Size of the burning star and its cross of light.", kind: ControlKind::Num { min: 0.5, max: 2.0, step: 0.1 } },
            Control { key: "drip", label: "Dripping sparks", group: "Star", help: "Sparks per second dripping off the star.", kind: ControlKind::Num { min: 0.0, max: 60.0, step: 1.0 } },
            Control::glow("star_glow", "Star"),
            Control { key: "plume", label: "Smoke plume", group: "Smoke", help: "Puffs per second boiling up off the burning star.", kind: ControlKind::Num { min: 0.0, max: 40.0, step: 1.0 } },
            Control { key: "smoke", label: "Smoke colours", group: "Smoke", help: "Ramp of the smoke.", kind: ControlKind::Palette },
            Control { key: "palette", label: "Flare colours", group: "Colour", help: "Ramp of the flare, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const RISE: f64 = 0.85;

// what reaches (spread of `x` is a ± around the path): the rising head (the flame under it, its lights), the trail
// it leaves (spread, how far below, drift, size, life, rise, drag, growth) and the sparks it sheds, the first puffs, the
// burst (its lights, sparks, smoke), the star (its size and how much it flickers, the light round it, the flare
// of the burst), the sparks it drips and the plume
const HEAD_TAIL: f64 = 5.0;
// the most pixels that sit within one block of the halo's cells: the head, the burst, the star, a spark's line
const HEAD_PX: f64 = 8.0;
const BURST_PX: f64 = 60.0;
const STAR_PX: f64 = 130.0;
const SPARK_PX: f64 = 8.0;
const TRAIL: [f64; 3] = [0.6, 4.0, 6.0];
const TRAIL_VY: [f64; 2] = [0.0, 8.0];
const TRAIL_R: [f64; 3] = [1.3, 3.0, 4.8];
const TRAIL_LIFE: [f64; 2] = [1.4, 2.1];
const TRAIL_A: f64 = 0.5;
const TRAIL_RISE: f64 = 3.0;
const TRAIL_DRAG: f64 = 2.0;
const TRAIL_GROW: f64 = 1.4;
const TRAIL_SPARK: [f64; 4] = [3.0, 40.0, 20.0, 90.0];
const TRAIL_SPARK_LIFE: [f64; 2] = [0.2, 0.45];
const FIRST_LIGHT: [f64; 3] = [0.0, -3.0, 26.0];
const FIRST_LIGHT_K: f64 = 0.8;
const FIRST: [f64; 3] = [3.0, -2.0, 25.0];
const FIRST_VY: [f64; 2] = [5.0, 20.0];
const FIRST_R: [f64; 3] = [2.0, 4.0, 6.0];
const FIRST_LIFE: [f64; 2] = [1.0, 1.6];
const FIRST_A: f64 = 0.5;
const FIRST_RISE: f64 = 6.0;
const BURST_SPARK_V: [f64; 2] = [70.0, 190.0];
const BURST_SPARK_PUSH: f64 = -30.0;
const BURST_SPARK_LIFE: [f64; 2] = [0.25, 0.7];
const BURST_SMOKE: [f64; 2] = [3.0, 40.0];
const BURST_SMOKE_VY: [f64; 2] = [-40.0, 10.0];
const BURST_SMOKE_R: [f64; 3] = [2.5, 6.0, 9.0];
const BURST_SMOKE_LIFE: [f64; 2] = [1.6, 2.4];
const BURST_SMOKE_A: f64 = 0.55;
const BURST_SMOKE_RISE: f64 = 10.0;
const STAR_R: [f64; 2] = [2.0, 0.6];
const STAR_RING: f64 = 1.2;
const FLICKER: [f64; 3] = [0.8, 0.2, 0.08];
const SPARKLE: [f64; 3] = [5.0, 3.0, 0.5];
const SPARKLE_DIE: f64 = 0.15;
const BURST_TIME: f64 = 0.25;
const STAR_STEPS: usize = 512;
const BURST_FLARE: [f64; 2] = [22.0, 3.0];
const DRIP: [f64; 4] = [1.5, 2.0, 30.0, 0.0];
const DRIP_VY: [f64; 2] = [10.0, 60.0];
const DRIP_LIFE: [f64; 2] = [0.35, 0.8];
const PLUME: [f64; 3] = [1.5, -2.0, 8.0];
const PLUME_VY: [f64; 2] = [15.0, 30.0];
const PLUME_R: [f64; 3] = [2.0, 6.0, 10.0];
const PLUME_LIFE: [f64; 2] = [1.6, 2.4];
const PLUME_A: f64 = 0.5;
const PLUME_RISE: f64 = 14.0;
const PLUME_DRAG: f64 = 1.6;
const PLUME_GROW: f64 = 1.2;

// where the flare is `t` s after it left the ground: fast off it, slowing to the top; then the star hangs, sways and sinks
fn rise_at(h: f64, t: f64) -> [f64; 2] {
    [js::sin(t * 3.0) * 2.0 * (t / RISE), -h * ease::out_cubic(clamp01(t / RISE))]
}
fn star_at(h: f64, t: f64) -> [f64; 2] {
    let u = t - RISE;
    [js::sin(u * 1.6) * 3.0 + rise_at(h, RISE)[0], -h + u * 9.0 + js::sin(u * 2.3) * 1.5]
}

// the head's path and what it leaves, the burst where the star is born, the star's path while it burns and what it
// sheds and lights
fn extent(o: &Opts) -> Extent {
    let (h, burn) = (o.num("height"), o.num("burn"));
    let (fg, bg, sg) = (o.num("flight_glow"), o.num("burst_glow"), o.num("star_glow"));
    let (rx, ry) = trace(RISE, |t| rise_at(h, t));
    let (bx, by) = trace(SIM_STEP, |u| star_at(h, RISE + u));
    let (sx, sy) = trace(burn, |u| star_at(h, RISE + u));
    let around = |e: Extent, x: [f64; 2], y: [f64; 2]| sweep(e, x, y);
    let head = rect(rx, [ry[0] - 1.0, ry[1] + HEAD_TAIL]).grow(1.0);
    let mut e = head.union(halo_reach(head, HEAD_PX, fg));
    let puffs = |e: Extent, x: [f64; 2], y: [f64; 2], p: Puffs| e.union(puffs_reach(&Puffs { x, y, ..p }));
    let trail = Puffs { x: [0.0; 2], y: [0.0; 2], launch: corners([-TRAIL[2], TRAIL[2]], TRAIL_VY), rise: [TRAIL_RISE; 2], drag: [TRAIL_DRAG; 2], curl: [0.0; 2], life: TRAIL_LIFE[1], a: TRAIL_A, r: [TRAIL_R[0], TRAIL_R[2], TRAIL_GROW] };
    e = puffs(e, [rx[0] - TRAIL[0], rx[1] + TRAIL[0]], [ry[0] + TRAIL[1], ry[1] + TRAIL[1]], trail);
    let first_y = rise_at(h, SIM_STEP)[1];
    // the first step is already off the ground
    let drop = bounds::spark(&Fly::over(rx, [ry[0] + TRAIL_SPARK[0], first_y + TRAIL_SPARK[0]], [-TRAIL_SPARK[1], TRAIL_SPARK[1]], [TRAIL_SPARK[2], TRAIL_SPARK[3]], TRAIL_SPARK_LIFE[1]), 0.0);
    e = e.union(drop).union(halo_reach(drop, SPARK_PX, fg)).union(glow_reach(FIRST_LIGHT[0], FIRST_LIGHT[1], FIRST_LIGHT[2], FIRST_LIGHT_K * fg));
    let first = Puffs { x: [-FIRST[0], FIRST[0]], y: [FIRST[1]; 2], launch: corners([-FIRST[2], FIRST[2]], [-FIRST_VY[1], -FIRST_VY[0]]), rise: [FIRST_RISE; 2], drag: [SmokeAdd::DEFAULT.drag; 2], curl: [0.0; 2], life: FIRST_LIFE[1], a: FIRST_A, r: [FIRST_R[0], FIRST_R[2], SmokeAdd::DEFAULT.grow] };
    e = e.union(puffs_reach(&first));
    let flare = around(reach(0.0, 0.0, BURST_FLARE[0] + BURST_FLARE[1]), bx, by);
    e = e.union(halo_reach(flare, BURST_PX, bg));
    if o.num("burst_sparks") > 0.0 {
        let burst = Fly::over(bx, by, [0.0; 2], [0.0; 2], BURST_SPARK_LIFE[1]).polar([0.0, TAU], BURST_SPARK_V).push([0.0; 2], [BURST_SPARK_PUSH; 2]);
        let burst = bounds::spark(&burst, 0.0);
        e = e.union(burst).union(halo_reach(burst, SPARK_PX, bg));
    }
    if o.num("burst_smoke") > 0.0 {
        let smoke = Puffs { x: [0.0; 2], y: [0.0; 2], launch: corners([-BURST_SMOKE[1], BURST_SMOKE[1]], BURST_SMOKE_VY), rise: [BURST_SMOKE_RISE; 2], drag: [SmokeAdd::DEFAULT.drag; 2], curl: [0.0; 2], life: BURST_SMOKE_LIFE[1], a: BURST_SMOKE_A, r: [BURST_SMOKE_R[0], BURST_SMOKE_R[2], SmokeAdd::DEFAULT.grow] };
        e = puffs(e, [bx[0] - BURST_SMOKE[0], bx[1] + BURST_SMOKE[0]], [by[0] - BURST_SMOKE[0], by[1] + BURST_SMOKE[0]], smoke);
    }
    // the star over its life: it sinks as it dies, so its light is only wide while it is high
    let fl = FLICKER[0] + FLICKER[1] + FLICKER[2];
    let steps = if burn > 0.0 { STAR_STEPS } else { 0 };
    let mut star = Extent::ZERO;
    let mut burst_at = Extent::ZERO;
    for i in 0..=steps {
        let u = burn * i as f64 / STAR_STEPS as f64;
        let die = 1.0 - smooth(0.78, 1.0, u / burn);
        let [x, y] = star_at(h, RISE + u);
        star = star.union(reach(x, y, (STAR_R[0] + STAR_R[1] * fl) * (0.4 + 0.6 * die) * o.num("star_size") + STAR_RING));
        if die > SPARKLE_DIE {
            star = star.union(reach(x, y, js::round((SPARKLE[0] + SPARKLE[1] * fl) * die) + 1.0));
        }
        if u < BURST_TIME {
            burst_at = burst_at.union(reach(x, y, BURST_FLARE[0] + BURST_FLARE[1]));
        }
    }
    let star = star.grow(0.5);
    e = e.union(star).union(burst_at).union(halo_reach(star, STAR_PX, sg)).union(halo_reach(burst_at, BURST_PX, bg));
    if o.num("drip") > 0.0 {
        let drip = Fly::over([sx[0] - DRIP[0], sx[1] + DRIP[0]], [sy[0] + DRIP[1], sy[1] + DRIP[1]], [-DRIP[2], DRIP[2]], DRIP_VY, DRIP_LIFE[1]);
        let drip = bounds::spark(&drip, 0.0);
        e = e.union(drip).union(halo_reach(drip, SPARK_PX, sg));
    }
    if o.num("plume") > 0.0 {
        let plume = Puffs { x: [0.0; 2], y: [0.0; 2], launch: corners([-PLUME[2], PLUME[2]], [-PLUME_VY[1], -PLUME_VY[0]]), rise: [PLUME_RISE; 2], drag: [PLUME_DRAG; 2], curl: [0.0; 2], life: PLUME_LIFE[1], a: PLUME_A, r: [PLUME_R[0], PLUME_R[2], PLUME_GROW] };
        e = puffs(e, [sx[0] - PLUME[0], sx[1] + PLUME[0]], [sy[0] + PLUME[1], sy[1] + PLUME[1]], plume);
    }
    e
}

struct Flare {
    c: Vec<u32>,
    sm: Vec<u32>,
    wr: Vec<u32>,
    h: f64,
    burn: f64,
    burst_sparks: usize,
    burst_smoke: usize,
    drip_rate: f64,
    plume: f64,
    star_size: f64,
    trail_gap: f64,
    flight_glow: f64,
    burst_glow: f64,
    star_glow: f64,
    r: Rng,
    // the sparks of the flight, of the burst and of the star, each lit at its own group's strength
    ps: Particles,
    ps_burst: Particles,
    ps_drip: Particles,
    smoke: Smoke,
    lights: Lights,
    t: f64,
    burst: bool,
    emit: f64,
    drip: f64,
}

impl Flare {
    // the rise: fast off the ground, slowing to the top; then the star hangs, sways and sinks slowly
    fn rise(&self, t: f64) -> [f64; 2] {
        rise_at(self.h, t)
    }
    fn star(&self, t: f64) -> [f64; 2] {
        star_at(self.h, t)
    }
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 8);
    let sm = fit(&o.ramp("smoke"), 7);
    let h = o.num("height");
    let (burn, burst_sparks, burst_smoke) = (o.num("burn"), o.num("burst_sparks") as usize, o.num("burst_smoke") as usize);
    let (drip_rate, plume, star_size, trail_gap) = (o.num("drip"), o.num("plume"), o.num("star_size"), o.num("trail_gap"));
    let r = Rng::new(o.num("seed"));
    let sparks = |glow: f64| {
        let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![WHITE, c[6], c[4], c[2]]), ..Default::default() });
        ps.glow[P::SPARK as usize] = glow;
        ps
    };
    let (ps, ps_burst, ps_drip) = (sparks(o.num("flight_glow")), sparks(o.num("burst_glow")), sparks(o.num("star_glow")));
    let mut smoke = Smoke::new(r.clone());
    let mut lights = Lights::new();
    let wr = vec![c[0], c[1], mix(c[2], sm[2], 0.45), mix(c[3], sm[3], 0.35), c[4], c[5], c[6]];
    lights.add(FIRST_LIGHT[0], FIRST_LIGHT[1], FIRST_LIGHT[2], c[4], FIRST_LIGHT_K * o.num("flight_glow"), 0.25);
    for _ in 0..5 {
        smoke.add(SmokeAdd {
            x: r.range(-FIRST[0], FIRST[0]),
            y: FIRST[1],
            vx: r.range(-FIRST[2], FIRST[2]),
            vy: -r.range(FIRST_VY[0], FIRST_VY[1]),
            r0: FIRST_R[0],
            r1: r.range(FIRST_R[1], FIRST_R[2]),
            life: r.range(FIRST_LIFE[0], FIRST_LIFE[1]),
            a: FIRST_A,
            warm: 0.8,
            rise: FIRST_RISE,
            ..SmokeAdd::DEFAULT
        });
    }
    Box::new(Flare { c, sm, wr, h, burn, burst_sparks, burst_smoke, drip_rate, plume, star_size, trail_gap, flight_glow: o.num("flight_glow"), burst_glow: o.num("burst_glow"), star_glow: o.num("star_glow"), r, ps, ps_burst, ps_drip, smoke, lights, t: 0.0, burst: false, emit: 0.0, drip: 0.0 })
}

impl Sim for Flare {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let t = self.t;
        let r = self.r.clone();
        if t < RISE {
            let [x, y] = self.rise(t);
            let [px, py] = self.rise(js::max(0.0, t - dt));
            self.emit += js::hypot(x - px, y - py) / self.trail_gap;
            while self.emit > 1.0 {
                self.smoke.add(SmokeAdd {
                    x: x + r.range(-TRAIL[0], TRAIL[0]),
                    y: y + TRAIL[1],
                    vx: r.range(-TRAIL[2], TRAIL[2]),
                    vy: r.range(TRAIL_VY[0], TRAIL_VY[1]),
                    r0: TRAIL_R[0],
                    r1: r.range(TRAIL_R[1], TRAIL_R[2]),
                    life: r.range(TRAIL_LIFE[0], TRAIL_LIFE[1]),
                    a: TRAIL_A,
                    b: 0.95,
                    warm: 0.9,
                    rise: TRAIL_RISE,
                    drag: TRAIL_DRAG,
                    grow: TRAIL_GROW,
                    ..SmokeAdd::DEFAULT
                });
                self.emit -= 1.0;
            }
            if r.chance(0.5) {
                let vx = r.range(-TRAIL_SPARK[1], TRAIL_SPARK[1]);
                let vy = r.range(TRAIL_SPARK[2], TRAIL_SPARK[3]);
                let life = r.range(TRAIL_SPARK_LIFE[0], TRAIL_SPARK_LIFE[1]);
                self.ps.spawn(P::SPARK, x, y + TRAIL_SPARK[0], vx, vy, life, WHITE, 1.0, 0.0, 0);
            }
        } else if !self.burst {
            self.burst = true;
            let [x, y] = self.star(t);
            for _ in 0..self.burst_sparks {
                let a = r.range(0.0, TAU);
                let sp = r.range(BURST_SPARK_V[0], BURST_SPARK_V[1]);
                let life = r.range(BURST_SPARK_LIFE[0], BURST_SPARK_LIFE[1]);
                self.ps_burst.spawn(P::SPARK, x, y, js::cos(a) * sp, js::sin(a) * sp + BURST_SPARK_PUSH, life, WHITE, 1.0, 0.0, 0);
            }
            for _ in 0..self.burst_smoke {
                self.smoke.add(SmokeAdd {
                    x: x + r.range(-BURST_SMOKE[0], BURST_SMOKE[0]),
                    y: y + r.range(-BURST_SMOKE[0], BURST_SMOKE[0]),
                    vx: r.range(-BURST_SMOKE[1], BURST_SMOKE[1]),
                    vy: r.range(BURST_SMOKE_VY[0], BURST_SMOKE_VY[1]),
                    r0: BURST_SMOKE_R[0],
                    r1: r.range(BURST_SMOKE_R[1], BURST_SMOKE_R[2]),
                    life: r.range(BURST_SMOKE_LIFE[0], BURST_SMOKE_LIFE[1]),
                    a: BURST_SMOKE_A,
                    warm: 1.0,
                    rise: BURST_SMOKE_RISE,
                    drag: 2.5,
                    ..SmokeAdd::DEFAULT
                });
            }
        } else if t < RISE + self.burn {
            // the star burns: sparks drip off it, smoke boils up off it into a plume it lights from below
            let [x, y] = self.star(t);
            let k = (t - RISE) / self.burn;
            let power = 1.0 - smooth(0.75, 1.0, k);
            self.drip += dt * self.drip_rate * power;
            while self.drip > 1.0 {
                let px = x + r.range(-DRIP[0], DRIP[0]);
                let vx = r.range(-DRIP[2], DRIP[2]);
                let vy = r.range(DRIP_VY[0], DRIP_VY[1]);
                let life = r.range(DRIP_LIFE[0], DRIP_LIFE[1]);
                self.ps_drip.spawn(P::SPARK, px, y + DRIP[1], vx, vy, life, WHITE, 1.0, 0.0, 0);
                self.drip -= 1.0;
            }
            if r.chance(dt * self.plume * power) {
                self.smoke.add(SmokeAdd {
                    x: x + r.range(-PLUME[0], PLUME[0]),
                    y: y + PLUME[1],
                    vx: r.range(-PLUME[2], PLUME[2]),
                    vy: -r.range(PLUME_VY[0], PLUME_VY[1]),
                    r0: PLUME_R[0],
                    r1: r.range(PLUME_R[1], PLUME_R[2]),
                    life: r.range(PLUME_LIFE[0], PLUME_LIFE[1]) * (1.0 - 0.4 * k),
                    a: PLUME_A,
                    b: 0.85,
                    warm: 1.0,
                    rise: PLUME_RISE,
                    drag: PLUME_DRAG,
                    grow: PLUME_GROW,
                    ..SmokeAdd::DEFAULT
                });
            }
        }
        self.ps.update(dt);
        self.ps_burst.update(dt);
        self.ps_drip.update(dt);
        self.smoke.update(dt);
        self.lights.update(dt);
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (c, t, burn) = (&self.c, self.t, self.burn);
        // the smoke lit red by the star, more the closer and the brighter it burns
        let mut list = self.smoke.puffs();
        let lit = if t > RISE && t < RISE + burn { 1.0 - smooth(0.75, 1.0, (t - RISE) / burn) } else { 0.0 };
        if lit > 0.0 {
            let [sx, sy] = self.star(t);
            for q in list.iter_mut() {
                q.w = js::max(q.w, lit * js::exp(-js::hypot(q.x - sx, q.y - sy) / 26.0));
            }
        }
        cloud(p, &list, &self.sm, &self.wr, CloudOpts { dens: 1.4, max: 0.8, lit: 1.3, ..Default::default() });
        p.glowing(1.0, |p| {
            self.ps.draw(p, None);
            self.ps_burst.draw(p, None);
            self.ps_drip.draw(p, None);
        });
        if t < RISE {
            // the rising flare: a white-hot head, a short red flame under it
            let [x, y] = self.rise(t);
            p.glowing(self.flight_glow, |p| {
                p.line(x, y + 1.0, x, y + HEAD_TAIL, |u: f64| if u < 0.3 { c[6] } else if u < 0.7 { c[4] } else { c[3] }, 1.0);
                p.px(x, y, WHITE);
                p.px(x, y - 1.0, c[6]);
            });
        } else if t < RISE + burn {
            let [x, y] = self.star(t);
            let u = t - RISE;
            let k = u / burn;
            let fr = (t * 30.0).floor();
            let fl = FLICKER[0] + FLICKER[1] * rand!(fr, 3) + FLICKER[2] * js::sin(u * 19.0);
            let die = 1.0 - smooth(0.78, 1.0, k);
            // the burst: a flash of white and rays for a moment
            if u < BURST_TIME {
                let e = u / BURST_TIME;
                p.glowing(self.burst_glow * (1.0 - e), |p| {
                    flare(p, x, y, BURST_FLARE[0] * (1.0 - e) + BURST_FLARE[1], 1.0 - e, c);
                    if e < 0.25 {
                        p.circle(x, y, 5.0 * (1.0 - e * 3.0) + 1.0, WHITE, 1.0);
                    }
                });
            }
            // the star: a hot ball with a long cross of light that pulses, guttering at the end
            let r = (STAR_R[0] + STAR_R[1] * fl) * (0.4 + 0.6 * die) * self.star_size;
            p.glowing(self.star_glow * fl * die, |p| {
                p.circle(x, y, r + STAR_RING, c[3], 1.0);
                p.circle(x, y, r, if die > 0.4 { c[5] } else { c[4] }, 1.0);
                if die > 0.25 {
                    p.circle(x - 0.3, y - 0.3, r * 0.55, if die > 0.6 { WHITE } else { c[6] }, 1.0);
                }
                if die > SPARKLE_DIE && rand!(fr, 9) > 0.15 {
                    sparkle(p, x, y, js::round((SPARKLE[0] + SPARKLE[1] * fl) * die), c[6], c[4], 0.0);
                }
            });
        }
        self.lights.draw(p);
    }
}
