// The flare, the twinkling glitter and the crackle are adapted from Sprite Fusion's open-source sparkle
// (https://www.spritefusion.com/pixel-art-vfx/sparkle), MIT License, Copyright (c) 2026 Hugo Duprez.
use super::lib_::cull;
use pixelfx::core::js;
use pixelfx::core::*;

const SIZE: [f64; 2] = [300.0, 300.0];
const ORIGIN: [f64; 2] = [150.0, 288.0];

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Firework rocket",
        desc: "A rocket fizzes off the ground on a sparkling gold trail, coasts, and bursts into a palm: heavy gold fronds arc out, droop on glittering trails and crackle at the tips.",
        tags: &["firework", "rocket", "celebration", "sparkle", "sky", "one-shot"],
        size: SIZE,
        origin: ORIGIN,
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
            "seed": 12
        }"##,
        controls: &[
            Control { key: "fronds", label: "Frond count", group: "Palm", help: "Heavy gold fronds thrown out of the burst.", kind: ControlKind::Count { min: 3, max: 21 } },
            Control { key: "speed", label: "Burst speed", group: "Palm", help: "How fast, and so how wide, the fronds fly.", kind: ControlKind::Num { min: 0.5, max: 1.1, step: 0.05 } },
            Control { key: "droop", label: "Droop", group: "Palm", help: "How hard gravity pulls the fronds down.", kind: ControlKind::Num { min: 20.0, max: 160.0, step: 5.0 } },
            Control { key: "trail", label: "Trail length", group: "Trails", help: "How long each frond's streak lingers.", kind: ControlKind::Num { min: 0.3, max: 1.6, step: 0.05 } },
            Control { key: "glitter", label: "Glitter", group: "Trails", help: "How much glitter the fronds shed.", kind: ControlKind::Num { min: 0.0, max: 3.0, step: 0.1 } },
            Control { key: "tail", label: "Rocket sparks", group: "Rocket", help: "Sparks spat off the climbing rocket.", kind: ControlKind::Num { min: 0.0, max: 2.5, step: 0.1 } },
            Control { key: "pops", label: "Crackle pops", group: "Palm", help: "White pops at the tip of each frond.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "palette", label: "Frond palette", group: "Colour", help: "Gold colours, dark to bright.", kind: ControlKind::Palette },
            Control { key: "tips", label: "Tip palette", group: "Colour", help: "Colours of the crackling tips, dark to bright.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const FLY: f64 = 1.05;
const HIGH: f64 = 192.0;
const DRAG: f64 = 1.35;

fn at(t: f64) -> [f64; 2] {
    [js::sin(t * 8.0) * 1.6 * (t / FLY), -8.0 - HIGH * ease::out_quad(clamp01(t / FLY))]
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
    lights: Lights,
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
    let mut lights = Lights::new();
    lights.add(0.0, -14.0, 24.0, c[4], 0.7, 0.35);
    // ignition: a puff of smoke and a spray of sparks off the ground
    for _ in 0..18 {
        let a = -PI / 2.0 + r.range(-1.2, 1.2);
        let sp = r.range(60.0, 180.0);
        let life = r.range(0.15, 0.4);
        ps.spawn(P::SPARK, 0.0, -2.0, js::cos(a) * sp, js::sin(a) * sp * 0.6, life, WHITE, 1.0, 0.0, 0);
    }
    for _ in 0..5 {
        let x = r.range(-3.0, 3.0);
        let vx = r.range(-20.0, 20.0);
        let vy = -r.range(2.0, 10.0);
        let life = r.range(0.6, 1.0);
        let sz = r.range(3.0, 5.0);
        ps.spawn(P::VAPOUR, x, -2.0, vx, vy, life, hex("#5a5468"), sz, 0.0, 0);
    }
    Box::new(Rocket { c, tt, r, ps, lights, fronds: Vec::new(), pops: Vec::new(), t: 0.0, burst: false, bx: 0.0, by: 0.0, acc: 0.0 })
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
                let a = PI / 2.0 + r.range(-0.45, 0.45);
                let sp = r.range(30.0, 110.0);
                let life = r.range(0.15, 0.4);
                self.ps.spawn(P::SPARK, x, y + 4.0, js::cos(a) * sp + vx * 0.2, js::sin(a) * sp + vy * 0.15, life, WHITE, 1.0, 0.0, 0);
                if r.chance(0.25) {
                    let sx = x + r.range(-1.5, 1.5);
                    let sy = y + r.range(2.0, 6.0);
                    let svx = r.range(-6.0, 6.0);
                    let svy = r.range(5.0, 20.0);
                    let life = r.range(0.4, 0.9);
                    let col = if r.chance(0.5) { c[5] } else { WHITE };
                    let sz = if r.chance(0.15) { 1.2 } else { 0.5 };
                    self.ps.spawn(P::STAR, sx, sy, svx, svy, life, col, sz, 0.0, 0);
                }
                if r.chance(0.18) {
                    let svx = r.range(-4.0, 4.0);
                    let svy = r.range(4.0, 12.0);
                    let life = r.range(0.6, 1.1);
                    let sz = r.range(1.2, 2.2);
                    self.ps.spawn(P::VAPOUR, x, y + 5.0, svx, svy, life, hex("#4a4458"), sz, 0.0, 0);
                }
                self.acc -= 1.0;
            }
        } else if !self.burst {
            self.burst = true;
            let [bx, by] = at(FLY);
            self.bx = bx;
            self.by = by;
            self.lights.add(bx, by, 82.0, c[4], 0.8, 1.6);
            self.lights.add(bx, by, 40.0, WHITE, 0.6, 0.08);
            // the palm: heavy comets thrown up and out, a few low ones to the sides
            let n = o.num("fronds");
            let half = (n - 1.0) / 2.0;
            for i in 0..n as i64 {
                let fi = i as f64;
                let a = -PI / 2.0 + ((fi - half) / half) * 1.4 + r.range(-0.1, 0.1);
                let sp = r.range(180.0, 210.0) * o.num("speed") * (1.0 - 0.12 * (fi - half).abs() / half);
                let life = r.range(1.8, 2.15);
                let acc = r.next();
                let seed = r.range(0.0, 100.0);
                self.fronds.push(Frond { x: bx, y: by, vx: js::cos(a) * sp, vy: js::sin(a) * sp, age: 0.0, life, pts: Vec::new(), acc, seed });
            }
            for _ in 0..6 {
                let x = bx + r.range(-4.0, 4.0);
                let y = by + r.range(-4.0, 4.0);
                let vx = r.range(-20.0, 20.0);
                let vy = r.range(-15.0, 15.0);
                let life = r.range(1.8, 2.6);
                let sz = r.range(6.0, 10.0);
                self.ps.spawn(P::VAPOUR, x, y, vx, vy, life, hex("#4a4458"), sz, 0.0, 0);
            }
            for _ in 0..30 {
                let a = r.range(0.0, TAU);
                let sp = r.range(40.0, 160.0);
                let life = r.range(0.15, 0.35);
                self.ps.spawn(P::SPARK, bx, by, js::cos(a) * sp, js::sin(a) * sp, life, WHITE, 1.0, 0.0, 0);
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
                    let x = f.x + r.range(-5.0, 5.0);
                    let y = f.y + r.range(-5.0, 5.0);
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
                let x = f.x + r.range(-1.0, 1.0);
                let y = f.y + r.range(-1.0, 1.0);
                let vx = f.vx * 0.1 + r.range(-5.0, 5.0);
                let vy = r.range(0.0, 14.0);
                let life = r.range(0.5, 1.1);
                let col = if r.chance(0.6) { c[5] } else { WHITE };
                let sz = if r.chance(0.12) { r.range(1.0, 1.5) } else { 0.5 };
                self.ps.spawn(P::STAR, x, y, vx, vy, life, col, sz, 0.0, 0);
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
        cull(&mut self.ps, -ORIGIN[0] + 2.0, -ORIGIN[1] + 2.0, SIZE[0] - ORIGIN[0] - 2.0, SIZE[1] - ORIGIN[1] - 2.0);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        self.ps.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, o: &Opts) {
        let trail = o.num("trail");
        let (c, tt, t, bx, by) = (&self.c, &self.tt, self.t, self.bx, self.by);
        if t < FLY {
            // the rocket: a little tube on a stick, a white-hot tail flickering under it
            let [x, y] = at(t);
            p.line(x, y + 4.0, x, y + 12.0, hex("#5a4030"), 1.0);
            p.rect(x - 1.0, y - 3.0, 3.0, 7.0, hex("#b8303a"), 1.0);
            p.px(x - 1.0, y - 3.0, hex("#e86070"));
            p.px(x, y - 4.0, hex("#d8d0c0"));
            let fl = 2.0 + if js::sin(t * 70.0) > 0.0 { 1.0 } else { 0.0 };
            p.line(x, y + 4.0, x, y + 4.0 + fl, |u: f64| if u < 0.4 { WHITE } else { c[5] }, 1.0);
            p.glow(x, y + 5.0, 9.0, c[4], 0.6);
        }
        for f in &self.fronds {
            let k = f.age / f.life;
            let n = f.pts.len();
            // the frond: a thick gold trail, hot near the head, cooling and dithering out behind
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
            if k > 0.8 && js::sin(t * 55.0 + f.seed) < 0.0 {
                continue;
            }
            p.rect(f.x - 0.5, f.y - 0.5, 2.0, 2.0, if k < 0.5 { WHITE } else { c[6] }, 1.0);
            if k < 0.6 {
                for [dx, dy] in [[-1.0, 0.0], [2.0, 0.0], [0.0, -1.0], [0.0, 2.0]] {
                    p.px(f.x + dx, f.y + dy, c[5]);
                }
            }
            p.glow(f.x, f.y, 10.0, c[4], 0.6 * (1.0 - k * 0.5));
        }
        for q in &self.pops {
            let u = (t - q.t0) / q.life;
            if !(0.0..=1.0).contains(&u) {
                continue;
            }
            sparkle(p, q.x, q.y, 2.8 * js::sin(PI * u), q.c, tt[2], 0.5);
        }
        // the burst: a white heart for two frames, a flare turning
        let b = t - FLY;
        if (0.0..0.26).contains(&b) {
            let u = b / 0.26;
            let l = 30.0 * js::pow(1.0 - u, 1.3);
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
                p.circle(bx, by, 2.5, WHITE, 1.0);
            }
            p.glow(bx, by, 4.0 + l * 1.2, c[4], 0.35);
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
