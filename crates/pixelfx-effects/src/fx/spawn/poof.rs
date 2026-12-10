// The soft, top-lit smoke puffs (a body, a denser core, a lit cap) follow Sprite Fusion's open-source explosion
// (https://www.spritefusion.com/pixel-art-vfx/explosion), MIT License, Copyright (c) 2026 Hugo Duprez.
use pixelfx::core::js;
use pixelfx::core::*;

pub static EFFECT: Effect = Effect {
    meta: Meta {
        name: "Poof",
        desc: "A cartoon death poof: a white pop, a ring of soft round smoke balls bursting out between speed lines, little stars spinning off, and the cloud lifting and thinning away.",
        tags: &["spawn", "death", "despawn", "smoke", "poof", "cartoon", "one-shot"],
        size: [112.0, 92.0],
        origin: [56.0, 80.0],
        duration: 1.6,
        loop_: false,
        fps: 30.0,
        bg: "ground",
        options: r##"{
            "palette": ["#2a2440", "#5e5878", "#9a94b4", "#cdc8e0", "#f2f0fa", "#ffffff"],
            "stars": ["#ffd84a", "#fff3a6", "#ffffff"],
            "puffs": 9,
            "puff_size": 1,
            "puff_speed": 1,
            "lingering": 5,
            "streaks": 12,
            "star_count": 7,
            "sparkles": 10,
            "dust": 6,
            "seed": 21
        }"##,
        controls: &[
            Control { key: "puffs", label: "Smoke puffs", group: "Smoke", help: "Round smoke balls bursting out in a ring.", kind: ControlKind::Count { min: 3, max: 16 } },
            Control { key: "lingering", label: "Slow puffs", group: "Smoke", help: "Big puffs that stay and lift away.", kind: ControlKind::Count { min: 0, max: 10 } },
            Control { key: "puff_size", label: "Puff size", group: "Smoke", help: "Scales every smoke ball.", kind: ControlKind::Num { min: 0.5, max: 1.5, step: 0.05 } },
            Control { key: "puff_speed", label: "Burst speed", group: "Smoke", help: "How fast the puffs fly out.", kind: ControlKind::Num { min: 0.4, max: 1.5, step: 0.05 } },
            Control { key: "streaks", label: "Speed lines", group: "Streaks", help: "Lines shooting out of the pop.", kind: ControlKind::Count { min: 0, max: 20 } },
            Control { key: "star_count", label: "Big stars", group: "Stars", help: "Stars spinning up and away.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "sparkles", label: "Sparkles", group: "Stars", help: "Tiny stars scattered around.", kind: ControlKind::Count { min: 0, max: 24 } },
            Control { key: "dust", label: "Ground dust", group: "Dust", help: "Specks kicked up along the floor.", kind: ControlKind::Count { min: 0, max: 16 } },
            Control { key: "palette", label: "Smoke colours", group: "Colour", help: "Smoke ramp, dark to light.", kind: ControlKind::Palette },
            Control { key: "stars", label: "Star colours", group: "Colour", help: "Colours of the stars and sparkles.", kind: ControlKind::Palette },
        ],
        layers: &[Layer::Base, Layer::Front, Layer::Light],
        ..Meta::DEFAULT
    },
    create: Some(create),
    ..Effect::EMPTY
};

const CY: f64 = -17.0;

struct Ball {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    r0: f64,
    r1: f64,
    life: f64,
    max: f64,
    delay: f64,
}
struct Line {
    a: f64,
    r1: f64,
    d: f64,
}

fn radius(b: &Ball) -> f64 {
    let age = b.max - b.life;
    let u = age / b.max;
    let grow = b.r0 + (b.r1 - b.r0) * ease::out_back_s(clamp01(age / 0.22), 2.0);
    let breathe = 1.0 + 0.06 * js::sin(age * 14.0 + b.r1);
    grow * breathe * (if u < 0.62 { 1.0 } else { 1.0 - ease::in_back_s(clamp01((u - 0.62) / 0.38), 1.4) })
}

fn draw_ball(p: &mut Painter, c: &[u32], b: &Ball, layer: u8) {
    let age = b.max - b.life;
    let r = radius(b);
    let a = js::min(1.0, age * 20.0);
    let lit = age < 0.12;
    if r < 0.6 {
        return;
    }
    let hy = (b.y - CY + 6.0) / 14.0;
    let lo = hy > 0.4;
    let hi = hy < -0.3;
    if layer == 0 {
        p.disc(b.x + r * 0.16, b.y + r * 0.2, r, if lit { c[3] } else if lo { c[1] } else { c[2] }, 0.8 * a);
    } else if layer == 1 {
        p.disc(b.x - r * 0.06, b.y - r * 0.08, r * 0.86, if lit { c[4] } else if lo { c[2] } else { c[3] }, 0.88 * a);
    } else if !lo || lit {
        p.disc(b.x - r * 0.28, b.y - r * 0.34, r * 0.42, if lit || hi { WHITE } else { c[4] }, 0.85 * a);
        if age < 0.25 {
            p.disc(b.x - r * 0.3, b.y - r * 0.38, r * 0.2, WHITE, 0.9 * a * (1.0 - age / 0.25));
        }
    }
}

struct Poof {
    c: Vec<u32>,
    ps: Particles,
    lights: Lights,
    balls: Vec<Ball>,
    lines: Vec<Line>,
    t: f64,
}

pub fn create(o: &Opts) -> Box<dyn Sim> {
    let c = fit(&o.ramp("palette"), 6);
    let s = fit(&o.ramp("stars"), 3);
    let r = Rng::new(o.num("seed"));
    let mut ps = Particles::new(ParticlesOpts { rng: Some(r.clone()), ground: Some(Box::new(|_| 0.0)), sparks: Some(vec![WHITE, s[1], s[0], c[2]]), ..Default::default() });
    let mut lights = Lights::new();
    let mut balls = Vec::new();
    let mut lines = Vec::new();
    let ring = o.num("puffs") as usize;
    let (size, spd) = (o.num("puff_size"), o.num("puff_speed"));
    for i in 0..ring {
        let a = (i as f64 / ring as f64) * TAU + r.range(-0.2, 0.2);
        let sp = r.range(95.0, 140.0) * spd;
        let rr = r.range(5.0, 7.0) * size;
        let life = r.range(0.7, 1.05);
        let delay = r.range(0.0, 0.03);
        balls.push(Ball { x: js::cos(a) * 3.0, y: CY + js::sin(a) * 3.0, vx: js::cos(a) * sp, vy: js::sin(a) * sp * 0.8 - 12.0, r0: rr * 0.5, r1: rr, life, max: 0.0, delay });
    }
    for _ in 0..o.num("lingering") as usize {
        let a = r.range(0.0, TAU);
        let sp = r.range(20.0, 60.0) * spd;
        let r1 = r.range(6.5, 8.5) * size;
        let life = r.range(0.85, 1.2);
        let delay = r.range(0.02, 0.06);
        balls.push(Ball { x: js::cos(a) * 2.0, y: CY + js::sin(a) * 2.0, vx: js::cos(a) * sp, vy: js::sin(a) * sp - 16.0, r0: 4.0 * size, r1, life, max: 0.0, delay });
    }
    for _ in 0..7 {
        let a = r.range(0.0, TAU);
        let sp = r.range(170.0, 240.0) * spd;
        let rr = r.range(2.2, 3.6) * size;
        let life = r.range(0.32, 0.5);
        let delay = r.range(0.01, 0.04);
        balls.push(Ball { x: js::cos(a) * 4.0, y: CY + js::sin(a) * 4.0, vx: js::cos(a) * sp, vy: js::sin(a) * sp * 0.75 - 10.0, r0: rr * 0.6, r1: rr, life, max: 0.0, delay });
    }
    for b in &mut balls {
        b.max = b.life;
    }
    let nl = o.num("streaks") as usize;
    for i in 0..nl {
        let a = (i as f64 / nl as f64) * TAU + r.range(-0.12, 0.12) + 0.13;
        let sa = js::sin(a);
        let r1 = js::min(r.range(24.0, 34.0), if sa > 0.1 { (-2.0 - CY) / sa } else { 99.0 });
        let d = r.range(0.0, 0.04);
        lines.push(Line { a, r1, d });
    }
    for _ in 0..o.num("star_count") as usize {
        let a = r.range(-PI, 0.3);
        let sp = r.range(70.0, 125.0);
        ps.spawn(P::STAR, js::cos(a) * 6.0, CY + js::sin(a) * 6.0, js::cos(a) * sp, js::sin(a) * sp - 30.0, r.range(0.55, 0.95), r.pick(&[s[2], s[1], s[1], s[0]]), r.range(1.3, 2.4), r.range(0.02, 0.1), 0);
    }
    for _ in 0..o.num("sparkles") as usize {
        let a = r.range(0.0, TAU);
        let sp = r.range(40.0, 110.0);
        ps.spawn(P::STAR, js::cos(a) * 5.0, CY + js::sin(a) * 5.0, js::cos(a) * sp, js::sin(a) * sp - 20.0, r.range(0.3, 0.6), r.pick(&[WHITE, s[1]]), 0.6, r.range(0.0, 0.08), 0);
    }
    for _ in 0..o.num("dust") as usize {
        let sg = r.sign();
        ps.spawn(P::DUST, sg * r.range(1.0, 6.0), -1.0, sg * r.range(25.0, 70.0), -r.range(2.0, 10.0), r.range(0.4, 0.7), c[2], r.range(1.6, 3.0), r.range(0.02, 0.08), 0);
    }
    lights.add(0.0, CY, 46.0, c[4], 0.8, 0.4);
    lights.add(0.0, CY, 22.0, WHITE, 0.8, 0.1);
    Box::new(Poof { c, ps, lights, balls, lines, t: 0.0 })
}

impl Sim for Poof {
    fn update(&mut self, dt: f64, _o: &Opts) {
        self.t += dt;
        let mut i = self.balls.len();
        while i > 0 {
            i -= 1;
            let b = &mut self.balls[i];
            if b.delay > 0.0 {
                b.delay -= dt;
                continue;
            }
            b.life -= dt;
            if b.life <= 0.0 {
                if b.r1 > 4.0 {
                    let (x, y) = (b.x, b.y);
                    self.ps.spawn(P::STAR, x, y, 0.0, -8.0, 0.22, WHITE, 0.6, 0.0, 0);
                }
                self.balls.remove(i);
                continue;
            }
            b.vx -= b.vx * 7.0 * dt;
            b.vy -= b.vy * 7.0 * dt + 30.0 * dt;
            b.x += b.vx * dt;
            b.y = js::min(b.y + b.vy * dt, -radius(b) * 0.7);
        }
        self.ps.update(dt);
        self.lights.update(dt);
    }
    fn has_draw_back(&self) -> bool {
        true
    }
    fn draw_back(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let s = 1.0 - smooth(0.1, 0.9, self.t);
        if s > 0.0 {
            p.glow(0.0, -1.0, 26.0, self.c[4], 0.25 * s);
        }
        self.ps.draw(p, Some(Pass::Back));
    }
    fn draw(&mut self, p: &mut Painter, _t: f64, _o: &Opts) {
        let (t, c) = (self.t, &self.c);
        p.on(Layer::Front);
        for layer in 0..3 {
            for b in self.balls.iter().filter(|b| b.delay <= 0.0) {
                draw_ball(p, c, b, layer);
            }
        }
        p.on(Layer::Base);
        if t < 0.07 {
            let k = t / 0.07;
            p.circle(0.0, CY, 9.0 + 3.0 * k, c[4], 1.0);
            p.circle(0.0, CY, 7.0 + 3.0 * k, WHITE, 1.0);
            flare(p, 0.0, CY, 20.0 * (1.0 - k * 0.5), 1.0 - k, c);
        }
        let rk = (t - 0.03) / 0.2;
        if rk > 0.0 && rk < 1.0 {
            p.ring(0.0, CY, 8.0 + 18.0 * ease::out_cubic(rk), js::max(1.0, 2.5 * (1.0 - rk)), if rk < 0.3 { WHITE } else { c[4] }, 1.1 - rk);
        }
        for l in &self.lines {
            let u = (t - l.d) / 0.2;
            if u <= 0.0 || u >= 1.0 {
                continue;
            }
            let head = 8.0 + (l.r1 - 8.0) * ease::out_expo(clamp01(u / 0.6));
            let tail = 8.0 + (l.r1 - 8.0) * ease::in_cubic(u);
            let ca = js::cos(l.a);
            let sa = js::sin(l.a);
            p.line(ca * tail, CY + sa * tail, ca * head, CY + sa * head, |v: f64| if v > 0.6 { WHITE } else { c[4] }, 1.0);
            p.glow_line(ca * tail, CY + sa * tail, ca * head, CY + sa * head, 3.0, c[4], 0.25);
        }
        self.ps.draw(p, Some(Pass::Front));
        self.lights.draw(p);
    }
}
