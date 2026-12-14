// The flare, the twinkling glitter and the crackle are adapted from Sprite Fusion's open-source sparkle
// (https://www.spritefusion.com/pixel-art-vfx/sparkle), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::{cull, fan, slices, Pen, Roll, SPARK_R};
use pixelfx::core::bounds::{self, box_reach, drift, glow_reach, halo_reach, reach, sweep, Fly};
use pixelfx::core::js;
use pixelfx::core::*;

const SIZE: [f64; 2] = [300.0, 300.0];
const ORIGIN: [f64; 2] = [150.0, 288.0];

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Firework rocket",
        desc: "A rocket fizzes off the ground on a sparkling gold trail, coasts, and bursts into a palm: heavy gold fronds arc out, droop on glittering trails and crackle at the tips.",
        tags: &["firework", "rocket", "celebration", "sparkle", "sky", "one-shot"],
        canvas: reach!(extent),
        duration: 3.8,
        loop_: false,
        fps: 30.0,
        bg: "sky",
        options: r##"{
            "palette": ["#2a1406", "#6a3a0c", "#b8701a", "#f0a830", "#ffd860", "#fff2b0", "#ffffff"],
            "tips": ["#0c2a3a", "#1a5a78", "#36a2c8", "#7cd8f0", "#c8f4ff", "#ffffff"],
            "fronds": 9,
            "speed": 1,
            "droop": 105,
            "trail": 1.15,
            "glitter": 1,
            "tail": 1,
            "pops": 4,
            "palm_glow": 1,
            "trails_glow": 1,
            "rocket_glow": 1,
            "seed": 12
        }"##,
        controls: &[
            Control { key: "fronds", label: "Frond count", group: "Palm", help: "Heavy gold fronds thrown out of the burst.", kind: ControlKind::Count { min: 3, max: 21 } },
            Control { key: "speed", label: "Burst speed", group: "Palm", help: "How fast, and so how wide, the fronds fly.", kind: ControlKind::Num { min: 0.5, max: 1.1, step: 0.05 } },
            Control { key: "droop", label: "Droop", group: "Palm", help: "How hard gravity pulls the fronds down.", kind: ControlKind::Num { min: 20.0, max: 160.0, step: 5.0 } },
            Control { key: "trail", label: "Trail length", group: "Trails", help: "How long each frond's streak lingers.", kind: ControlKind::Num { min: 0.3, max: 1.6, step: 0.05 } },
            Control { key: "glitter", label: "Glitter", group: "Trails", help: "How much glitter the fronds shed.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control::glow("trails_glow", "Trails"),
            Control { key: "tail", label: "Rocket sparks", group: "Rocket", help: "Sparks spat off the climbing rocket.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control::glow("rocket_glow", "Rocket"),
            Control { key: "pops", label: "Crackle pops", group: "Palm", help: "White pops at the tip of each frond.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control::glow("palm_glow", "Palm"),
            Control { key: "palette", label: "Frond palette", group: "Colour", help: "Gold colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "tips", label: "Tip palette", group: "Colour", help: "Colours of the crackling tips, dark to bright.", kind: ControlKind::Palette },
        ],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const FLY: f64 = 1.05;
const HIGH: f64 = 192.0;
const DRAG: f64 = 1.35;
const X0: f64 = -ORIGIN[0] + 2.0;
const Y0: f64 = -ORIGIN[1] + 2.0;
const X1: f64 = SIZE[0] - ORIGIN[0] - 2.0;
const Y1: f64 = SIZE[1] - ORIGIN[1] - 2.0;

// what reaches, as drawn and rolled: the climb (a sway and a height), the rocket and its tail, the sparks, glitter and
// smoke it sheds, the ignition, the burst (flare, smoke, sparks), the fronds and what they shed
const AT_SWAY: [f64; 2] = [8.0, 1.6];
const AT_Y: f64 = -8.0;
const BODY: [f64; 4] = [-1.0, -3.0, 3.0, 7.0];
const STICK: [f64; 2] = [4.0, 12.0];
const CAP: f64 = -4.0;
const FLAME: f64 = 3.0;
const IGNITE_FAN: f64 = 1.2;
const IGNITE_SP: [f64; 2] = [60.0, 180.0];
const IGNITE_FLAT: f64 = 0.6;
const IGNITE_LIFE: [f64; 2] = [0.15, 0.4];
const SMOKE_X: [f64; 2] = [-3.0, 3.0];
const SMOKE_VX: [f64; 2] = [-20.0, 20.0];
const SMOKE_VY: [f64; 2] = [2.0, 10.0];
const SMOKE_LIFE: [f64; 2] = [0.6, 1.0];
const SMOKE_SIZE: [f64; 2] = [3.0, 5.0];
const TAIL_FAN: f64 = 0.45;
const TAIL_SP: [f64; 2] = [30.0, 110.0];
const TAIL_LIFE: [f64; 2] = [0.15, 0.4];
const TAIL_Y: f64 = 4.0;
const TAIL_PUSH: [f64; 2] = [0.2, 0.15];
const TAIL_STAR_X: [f64; 2] = [-1.5, 1.5];
const TAIL_STAR_Y: [f64; 2] = [2.0, 6.0];
const TAIL_STAR_VX: [f64; 2] = [-6.0, 6.0];
const TAIL_STAR_VY: [f64; 2] = [5.0, 20.0];
const TAIL_STAR_LIFE: [f64; 2] = [0.4, 0.9];
const TAIL_STAR_SIZE: f64 = 1.2;
const TAIL_VAP_VX: [f64; 2] = [-4.0, 4.0];
const TAIL_VAP_VY: [f64; 2] = [4.0, 12.0];
const TAIL_VAP_LIFE: [f64; 2] = [0.6, 1.1];
const TAIL_VAP_SIZE: [f64; 2] = [1.2, 2.2];
const TAIL_VAP_Y: f64 = 5.0;
const BURST_AT: [f64; 2] = [-4.0, 4.0];
const BURST_VX: [f64; 2] = [-20.0, 20.0];
const BURST_VY: [f64; 2] = [-15.0, 15.0];
const BURST_LIFE: [f64; 2] = [1.8, 2.6];
const BURST_SIZE: [f64; 2] = [6.0, 10.0];
const CRACK_SP: [f64; 2] = [40.0, 160.0];
const CRACK_LIFE: [f64; 2] = [0.15, 0.35];
const FROND_FAN: f64 = 1.4;
const FROND_JITTER: f64 = 0.1;
const FROND_SP: [f64; 2] = [180.0, 210.0];
const FROND_SLOW: f64 = 0.12;
const FROND_LIFE: [f64; 2] = [1.8, 2.15];
const FROND_PAD: f64 = 3.5;
const POP_AT: [f64; 2] = [-5.0, 5.0];
const POP_ARM: f64 = 2.8;
const GLITTER_AT: [f64; 2] = [-1.0, 1.0];
const GLITTER_V: f64 = 0.1;
const GLITTER_VX: [f64; 2] = [-5.0, 5.0];
const GLITTER_VY: [f64; 2] = [0.0, 14.0];
const GLITTER_LIFE: [f64; 2] = [0.5, 1.1];
const GLITTER_SIZE: [f64; 2] = [1.0, 1.5];
const FLARE_L: f64 = 30.0;
const HEART_R: f64 = 2.5;
const PAD_LIGHT: [f64; 3] = [-14.0, 24.0, 0.7];

fn at(t: f64) -> [f64; 2] {
    [js::sin(t * AT_SWAY[0]) * AT_SWAY[1] * (t / FLY), AT_Y - HIGH * ease::out_quad(clamp01(t / FLY))]
}

fn extent(o: &Opts) -> Extent {
    let pen = Pen::cull(X0, Y0, X1, Y1);
    let droop = o.num("droop");
    // the climb: where the rocket is and how fast it goes (as the sim takes it, over 0.02 s)
    let (px, py) = bounds::trace(FLY, at);
    let (mut vx, mut vy) = ([0.0_f64, 0.0_f64], [0.0_f64, 0.0_f64]);
    for i in 0..1024 {
        let t = FLY * i as f64 / 1024.0;
        let [x, y] = at(t);
        let [x2, y2] = at(js::max(0.0, t - 0.02));
        vx = [js::min(vx[0], (x - x2) / 0.02), js::max(vx[1], (x - x2) / 0.02)];
        vy = [js::min(vy[0], (y - y2) / 0.02), js::max(vy[1], (y - y2) / 0.02)];
    }
    let (rg, pg, tg) = (o.num("rocket_glow"), o.num("palm_glow"), o.num("trails_glow"));
    let rocket = sweep(box_reach(BODY[0] - 0.5, CAP - 1.0, BODY[0] + BODY[2] + 0.5, STICK[1] + 0.5), px, py).union(sweep(box_reach(-1.0, -1.0, 1.0, STICK[0] + FLAME + 1.0), px, py));
    let mut e = rocket.union(halo_reach(rocket, 50.0, rg));
    // the tail's sparks, glitter and smoke
    let a = [PI / 2.0 - TAIL_FAN, PI / 2.0 + TAIL_FAN];
    let (c, s) = bounds::trig_range(a);
    let (tx, ty) = (bounds::times(c, TAIL_SP), bounds::times(s, TAIL_SP));
    if o.num("tail") > 0.0 {
        let f = Fly::over(px, [py[0] + TAIL_Y, py[1] + TAIL_Y], [tx[0] + TAIL_PUSH[0] * vx[0], tx[1] + TAIL_PUSH[0] * vx[1]], [ty[0] + TAIL_PUSH[1] * vy[0], ty[1] + TAIL_PUSH[1] * vy[1]], TAIL_LIFE[1]);
        e = e.union(pen.clip(bounds::spark(&f, 1.0e6), SPARK_R));
        e = e.union(halo_reach(pen.clip(bounds::spark(&f, 1.0e6), SPARK_R), 10.0, rg));
        let star = Fly::over([px[0] + TAIL_STAR_X[0], px[1] + TAIL_STAR_X[1]], [py[0] + TAIL_STAR_Y[0], py[1] + TAIL_STAR_Y[1]], TAIL_STAR_VX, TAIL_STAR_VY, TAIL_STAR_LIFE[1]);
        e = e.union(pen.clip(bounds::twinkle(&star, TAIL_STAR_SIZE), 4.0 + 2.0 * js::round(TAIL_STAR_SIZE) + 0.5));
        let vap = Fly::over(px, [py[0] + TAIL_VAP_Y, py[1] + TAIL_VAP_Y], TAIL_VAP_VX, TAIL_VAP_VY, TAIL_VAP_LIFE[1]);
        e = e.union(pen.clip_soft(bounds::dust(&vap, TAIL_VAP_SIZE[1]), TAIL_VAP_SIZE[1], 1.5 * TAIL_VAP_SIZE[1] + 0.5));
    }
    // the ignition, off the ground
    let ignite = fan([0.0, -2.0], [-PI / 2.0 - IGNITE_FAN, -PI / 2.0 + IGNITE_FAN], [0.0; 2], IGNITE_SP, IGNITE_FLAT, 0.0, IGNITE_LIFE[1]);
    e = e.union(pen.clip(bounds::spark(&ignite, 1.0e6), SPARK_R));
    let puff = Fly::over(SMOKE_X, [-2.0; 2], SMOKE_VX, [-SMOKE_VY[1], -SMOKE_VY[0]], SMOKE_LIFE[1]);
    e = e.union(pen.clip_soft(bounds::dust(&puff, SMOKE_SIZE[1]), SMOKE_SIZE[1], 1.5 * SMOKE_SIZE[1] + 0.5));
    // the burst: where the rocket ends, the flare, its smoke and its sparks, and the lights
    let [bx, by] = at(FLY);
    let flare = reach(bx, by, FLARE_L + 1.0).union(reach(bx, by, HEART_R));
    e = e.union(flare).union(halo_reach(flare, 300.0, pg));
    let cloud = Fly::over([bx + BURST_AT[0], bx + BURST_AT[1]], [by + BURST_AT[0], by + BURST_AT[1]], BURST_VX, BURST_VY, BURST_LIFE[1]);
    e = e.union(pen.clip_soft(bounds::dust(&cloud, BURST_SIZE[1]), BURST_SIZE[1], 1.5 * BURST_SIZE[1] + 0.5));
    e = e.union(pen.clip(bounds::spark(&Fly::at(bx, by, CRACK_LIFE[1]).polar([0.0, TAU], CRACK_SP), 1.0e6), SPARK_R));
    e = e.union(glow_reach(0.0, PAD_LIGHT[0], PAD_LIGHT[1], PAD_LIGHT[2] * rg));
    // the fronds: a fan that slows to the sides, dragged and drooping; a pop and glitter where each ends up
    let speed = o.num("speed");
    e = e.union(slices([0.0, 1.0], 8, |u| {
        let edge = [u[0], u[1]];
        let a = [-PI / 2.0 - FROND_FAN * edge[1] - FROND_JITTER, -PI / 2.0 + FROND_FAN * edge[1] + FROND_JITTER];
        let (lo, hi) = (FROND_SP[0] * speed * (1.0 - FROND_SLOW * edge[1]), FROND_SP[1] * speed * (1.0 - FROND_SLOW * edge[0]));
        let path = drift(&Fly::at(bx, by, FROND_LIFE[1]).polar(a, [lo, hi]), [0.0; 2], [droop; 2], DRAG, DRAG);
        let mut e = path.grow(FROND_PAD).union(halo_reach(path.grow(FROND_PAD), 100.0, js::max(pg, tg))).union(path.grow(POP_AT[1] + POP_ARM + 1.5));
        if o.num("glitter") > 0.0 {
            let (gx, gy) = ([-path.l, path.r], [-path.t, path.b]);
            let f = Fly::over([gx[0] + GLITTER_AT[0], gx[1] + GLITTER_AT[1]], [gy[0] + GLITTER_AT[0], gy[1] + GLITTER_AT[1]], [-GLITTER_V * hi + GLITTER_VX[0], GLITTER_V * hi + GLITTER_VX[1]], GLITTER_VY, GLITTER_LIFE[1]);
            e = e.union(pen.clip(bounds::twinkle(&f, GLITTER_SIZE[1]), 4.0 + 2.0 * js::round(GLITTER_SIZE[1]) + 0.5));
        }
        e
    }));
    e
}

struct Frond {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    age: f64,
    life: f64,
    pts: Vec<[f64; 3]>,
    acc: f64,
    seed: f64,
}
struct Pop {
    x: f64,
    y: f64,
    t0: f64,
    life: f64,
    c: u32,
}

struct Rocket {
    c: Vec<u32>,
    tt: Vec<u32>,
    r: Rng,
    ps: Particles,
    burst_ps: Particles,
    lights: Lights,
    palm_glow: f64,
    trails_glow: f64,
    rocket_glow: f64,
    fronds: Vec<Frond>,
    pops: Vec<Pop>,
    t: f64,
    burst: bool,
    bx: f64,
    by: f64,
    acc: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 7);
    let tt = fit(&o.ramp("tips"), 6);
    let r = Rng::new(o.num("seed"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), sparks: Some(vec![c[6], c[5], c[4], c[3]]), ..Default::default() });
    let (palm_glow, trails_glow, rocket_glow) = (o.num("palm_glow"), o.num("trails_glow"), o.num("rocket_glow"));
    // the ignition and the climb light as the Rocket; the burst's crackle and the fronds' glitter as Palm and Trails
    ps.glow[P::SPARK as usize] = rocket_glow;
    ps.glow[P::STAR as usize] = rocket_glow;
    let mut burst_ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), sparks: Some(vec![c[6], c[5], c[4], c[3]]), ..Default::default() });
    burst_ps.glow[P::SPARK as usize] = palm_glow;
    burst_ps.glow[P::STAR as usize] = trails_glow;
    // the launch pad lit under the ignition: light with no drawn source
    let mut lights = Lights::new();
    lights.add(0.0, PAD_LIGHT[0], PAD_LIGHT[1], c[4], PAD_LIGHT[2] * rocket_glow, 0.35);
    // ignition: a puff of smoke and a spray of sparks off the ground
    for _ in 0..18 {
        let a = -PI / 2.0 + r.range(-IGNITE_FAN, IGNITE_FAN);
        let sp = r.roll(IGNITE_SP);
        let life = r.roll(IGNITE_LIFE);
        ps.spawn(P::SPARK, 0.0, -2.0, js::cos(a) * sp, js::sin(a) * sp * IGNITE_FLAT, life, WHITE, 1.0, 0.0, 0);
    }
    for _ in 0..5 {
        let x = r.roll(SMOKE_X);
        let vx = r.roll(SMOKE_VX);
        let vy = -r.roll(SMOKE_VY);
        let life = r.roll(SMOKE_LIFE);
        let sz = r.roll(SMOKE_SIZE);
        ps.spawn(P::VAPOUR, x, -2.0, vx, vy, life, hex("#5a5468"), sz, 0.0, 0);
    }
    Box::new(Rocket { c, tt, r, ps, burst_ps, lights, palm_glow, trails_glow, rocket_glow, fronds: Vec::new(), pops: Vec::new(), t: 0.0, burst: false, bx: 0.0, by: 0.0, acc: 0.0 })
}

impl Sim for Rocket {
    fn update(&mut self, dt: f64, o: &Opts) {
        let (g, trail, glitter, tail, pops) = (o.num("droop"), o.num("trail"), o.num("glitter"), o.num("tail"), o.num("pops") as i64);
        self.t += dt;
        let t = self.t;
        let (r, c, tt) = (&self.r, &self.c, &self.tt);
        if t < FLY {
            // the climb: a hot tail spitting gold sparks, glitter left hanging, a thread of smoke
            let [x, y] = at(t);
            let [x2, y2] = at(js::max(0.0, t - 0.02));
            let vy = (y - y2) / 0.02;
            let vx = (x - x2) / 0.02;
            self.acc += dt * 90.0 * tail;
            while self.acc > 1.0 {
                let a = PI / 2.0 + r.range(-TAIL_FAN, TAIL_FAN);
                let sp = r.roll(TAIL_SP);
                let life = r.roll(TAIL_LIFE);
                self.ps.spawn(P::SPARK, x, y + TAIL_Y, js::cos(a) * sp + vx * TAIL_PUSH[0], js::sin(a) * sp + vy * TAIL_PUSH[1], life, WHITE, 1.0, 0.0, 0);
                if r.chance(0.25) {
                    let sx = x + r.roll(TAIL_STAR_X);
                    let sy = y + r.roll(TAIL_STAR_Y);
                    let svx = r.roll(TAIL_STAR_VX);
                    let svy = r.roll(TAIL_STAR_VY);
                    let life = r.roll(TAIL_STAR_LIFE);
                    let col = if r.chance(0.5) { c[5] } else { WHITE };
                    let sz = if r.chance(0.15) { TAIL_STAR_SIZE } else { 0.5 };
                    self.ps.spawn(P::STAR, sx, sy, svx, svy, life, col, sz, 0.0, 0);
                }
                if r.chance(0.18) {
                    let svx = r.roll(TAIL_VAP_VX);
                    let svy = r.roll(TAIL_VAP_VY);
                    let life = r.roll(TAIL_VAP_LIFE);
                    let sz = r.roll(TAIL_VAP_SIZE);
                    self.ps.spawn(P::VAPOUR, x, y + TAIL_VAP_Y, svx, svy, life, hex("#4a4458"), sz, 0.0, 0);
                }
                self.acc -= 1.0;
            }
        } else if !self.burst {
            self.burst = true;
            let [bx, by] = at(FLY);
            self.bx = bx;
            self.by = by;
            // the palm: heavy comets thrown up and out, a few low ones to the sides
            let n = o.num("fronds");
            let half = (n - 1.0) / 2.0;
            for i in 0..n as i64 {
                let fi = i as f64;
                let a = -PI / 2.0 + ((fi - half) / half) * FROND_FAN + r.range(-FROND_JITTER, FROND_JITTER);
                let sp = r.roll(FROND_SP) * o.num("speed") * (1.0 - FROND_SLOW * (fi - half).abs() / half);
                let life = r.roll(FROND_LIFE);
                let acc = r.next();
                let seed = r.range(0.0, 100.0);
                self.fronds.push(Frond { x: bx, y: by, vx: js::cos(a) * sp, vy: js::sin(a) * sp, age: 0.0, life, pts: Vec::new(), acc, seed });
            }
            for _ in 0..6 {
                let x = bx + r.roll(BURST_AT);
                let y = by + r.roll(BURST_AT);
                let vx = r.roll(BURST_VX);
                let vy = r.roll(BURST_VY);
                let life = r.roll(BURST_LIFE);
                let sz = r.roll(BURST_SIZE);
                self.ps.spawn(P::VAPOUR, x, y, vx, vy, life, hex("#4a4458"), sz, 0.0, 0);
            }
            for _ in 0..30 {
                let a = r.range(0.0, TAU);
                let sp = r.roll(CRACK_SP);
                let life = r.roll(CRACK_LIFE);
                self.burst_ps.spawn(P::SPARK, bx, by, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
            }
        }
        let mut i = self.fronds.len();
        while i > 0 {
            i -= 1;
            let f = &mut self.fronds[i];
            f.age += dt;
            let k = f.age / f.life;
            if k >= 1.0 {
                for _ in 0..pops {
                    let x = f.x + r.range(POP_AT[0], POP_AT[1]);
                    let y = f.y + r.range(POP_AT[0], POP_AT[1]);
                    let t0 = t + r.range(0.0, 0.2);
                    let life = r.range(0.06, 0.12);
                    let col = if r.chance(0.5) { WHITE } else { tt[3] };
                    self.pops.push(Pop { x, y, t0, life, c: col });
                }
                self.fronds.remove(i);
                continue;
            }
            f.vx -= f.vx * DRAG * dt;
            f.vy -= f.vy * DRAG * dt - g * dt;
            f.x += f.vx * dt;
            f.y += f.vy * dt;
            f.pts.push([f.x, f.y, t]);
            while f.pts.len() > 1 && t - f.pts[0][2] > trail {
                f.pts.remove(0);
            }
            // glitter shed all along: specks that hang, twinkle and drift down
            f.acc += dt * 34.0 * glitter;
            while f.acc > 1.0 {
                let x = f.x + r.range(GLITTER_AT[0], GLITTER_AT[1]);
                let y = f.y + r.range(GLITTER_AT[0], GLITTER_AT[1]);
                let vx = f.vx * GLITTER_V + r.roll(GLITTER_VX);
                let vy = r.roll(GLITTER_VY);
                let life = r.roll(GLITTER_LIFE);
                let col = if r.chance(0.6) { c[5] } else { WHITE };
                let sz = if r.chance(0.12) { r.roll(GLITTER_SIZE) } else { 0.5 };
                self.burst_ps.spawn(P::STAR, x, y, vx, vy, life, col, sz, 0.0, 0);
                f.acc -= 1.0;
            }
        }
        let mut i = self.pops.len();
        while i > 0 {
            i -= 1;
            if t > self.pops[i].t0 + self.pops[i].life {
                self.pops.remove(i);
            }
        }
        self.ps.update(dt);
        self.burst_ps.update(dt);
        cull(&mut self.ps, X0, Y0, X1, Y1);
        cull(&mut self.burst_ps, X0, Y0, X1, Y1);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        p.glowing(1.0, |p| {
            self.ps.draw(p, Some(Pass::Back));
            self.burst_ps.draw(p, Some(Pass::Back));
        });
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let trail = o.num("trail");
        let (c, tt, t, bx, by) = (&self.c, &self.tt, self.t, self.bx, self.by);
        let (pg, tg, rg) = (self.palm_glow, self.trails_glow, self.rocket_glow);
        if t < FLY {
            // the rocket: a little tube on a stick, a white-hot tail flickering under it
            let [x, y] = at(t);
            p.glowing(rg, |p| {
                p.line(x, y + STICK[0], x, y + STICK[1], hex("#5a4030"), 1.0);
                p.rect(x + BODY[0], y + BODY[1], BODY[2], BODY[3], hex("#b8303a"), 1.0);
                p.px(x - 1.0, y - 3.0, hex("#e86070"));
                p.px(x, y + CAP, hex("#d8d0c0"));
                let fl = 2.0 + if js::sin(t * 70.0) > 0.0 { 1.0 } else { 0.0 };
                p.line(x, y + STICK[0], x, y + STICK[0] + fl, |u: f64| if u < 0.4 { WHITE } else { c[5] }, 1.0);
            });
        }
        for f in &self.fronds {
            let k = f.age / f.life;
            let n = f.pts.len();
            // the frond: a thick gold trail, hot near the head, cooling and dithering out behind
            p.glowing(tg, |p| {
                let mut j = n as isize - 1;
                while j > 0 {
                    let ju = j as usize;
                    let [x1, y1, t1] = f.pts[ju];
                    let [x0, y0, _] = f.pts[ju - 1];
                    let u = (t - t1) / trail;
                    if u >= 1.0 {
                        break;
                    }
                    let col = if u < 0.08 {
                        c[6]
                    } else if u < 0.25 {
                        c[5]
                    } else if u < 0.5 {
                        c[4]
                    } else if u < 0.75 {
                        c[3]
                    } else {
                        c[2]
                    };
                    let a = js::pow(1.0 - u, 0.6) * (1.25 - k * 0.45);
                    p.line(x1, y1, x0, y0, col, a);
                    if u < 0.7 {
                        p.line(x1 + 1.0, y1, x0 + 1.0, y0, if u < 0.25 { c[5] } else if u < 0.5 { c[3] } else { c[2] }, a * 0.85);
                    }
                    if u < 0.35 {
                        p.line(x1, y1 + 1.0, x0, y0 + 1.0, c[3], a * 0.6);
                    }
                    j -= 1;
                }
            });
            if k > 0.8 && js::sin(t * 55.0 + f.seed) < 0.0 {
                continue;
            }
            p.glowing(pg * (1.0 - k * 0.5), |p| {
                p.rect(f.x - 0.5, f.y - 0.5, 2.0, 2.0, if k < 0.5 { WHITE } else { c[6] }, 1.0);
                if k < 0.6 {
                    for [dx, dy] in [[-1.0, 0.0], [2.0, 0.0], [0.0, -1.0], [0.0, 2.0]] {
                        p.px(f.x + dx, f.y + dy, c[5]);
                    }
                }
            });
        }
        p.glowing(pg, |p| {
            for q in &self.pops {
                let u = (t - q.t0) / q.life;
                if !(0.0..=1.0).contains(&u) {
                    continue;
                }
                sparkle(p, q.x, q.y, POP_ARM * js::sin(PI * u), q.c, tt[2], 0.0);
            }
            // the burst: a white heart for two frames, a flare turning
            let b = t - FLY;
            if (0.0..0.26).contains(&b) {
                let u = b / 0.26;
                let l = FLARE_L * js::pow(1.0 - u, 1.3);
                for i in 0..8 {
                    let diag = i % 2 == 1;
                    let an = u * 0.5 + (i as f64 * TAU) / 8.0;
                    let len = if diag { l * 0.45 } else { l };
                    let ca = js::cos(an);
                    let sa = js::sin(an);
                    let mut d = 0.0;
                    while d <= len {
                        let v = d / len;
                        p.dot(bx + ca * d, by + sa * d, if v < 0.3 { WHITE } else if v < 0.65 { c[5] } else { c[4] }, if v < 0.7 { 1.0 } else { 1.0 - (v - 0.7) / 0.35 });
                        d += 0.5;
                    }
                }
                if b < 0.07 {
                    p.circle(bx, by, HEART_R, WHITE, 1.0);
                }
            }
        });
        p.glowing(1.0, |p| {
            self.ps.draw(p, Some(Pass::Front));
            self.burst_ps.draw(p, Some(Pass::Front));
        });
        self.lights.draw(p);
    }
}
